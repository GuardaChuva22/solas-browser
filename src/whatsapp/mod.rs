//! Cliente WhatsApp nativo em Rust embutido no Solas (protocolo Multi-Device via `whatsapp-rust`).
//!
//! v2/v3:
//! - Sincronização completa de AppState: fixados (`PinUpdate`), silenciados (`MuteUpdate`),
//!   arquivados (`ArchiveUpdate`), lido/não lido (`MarkChatAsReadUpdate`), presença online/visto por último.
//! - Resolução LID ↔ PN para nomes reais de contatos e sem chats duplicados.
//! - Ações de conversa: fixar, silenciar, arquivar, marcar como lida/não lida, info do grupo/contato.
//! - Edição de mensagem, encaminhamento, mídia (imagem, vídeo, áudio PTT com duração, documento),
//!   e busca de avatares em lote com rate-limit suave.

pub mod bridge;
mod store;

use base64::Engine as _;
use qrcode::{render::svg, QrCode};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use store::{
    normalize_jid, parse_wa_message, should_ignore_jid, ParsedWaPayload, WaMediaMeta, WaMessage,
    WaParticipant, WaQuote, WaStore,
};
use tokio::sync::mpsc;
use whatsapp_rust::download::{DownloadLimits, DownloadParams, MediaType};
use whatsapp_rust::pair_code::PairCodeOptions;
use whatsapp_rust::prelude::*;
use whatsapp_rust::types::presence::ReceiptType;
use whatsapp_rust::wacore_binary::JidExt;
use whatsapp_rust::waproto::protobuf::MessageField;
use whatsapp_rust::waproto::whatsapp as wa;
use whatsapp_rust::{
    ChatActivity, MediaReuploadRequest, MediaRetryResult, PresenceStatus, ProfilePictureRequest,
    ProfilePictureTarget, ProfilePictureType, RevokeType, UploadOptions,
};

pub type EventCallback = Arc<dyn Fn(Value) + Send + Sync>;

enum WaCmd {
    PairCode {
        phone: String,
    },
    SendText {
        jid: String,
        text: String,
        reply_id: Option<String>,
        reply_sender: Option<String>,
        reply_text: Option<String>,
        /// Resultado para a ponte da Área de IA (id da mensagem ou erro).
        done: Option<std::sync::mpsc::Sender<Result<String, String>>>,
    },
    SendMedia {
        jid: String,
        kind: String,
        mime: String,
        filename: String,
        data_b64: String,
        caption: String,
        ptt: bool,
        duration: u32,
        waveform: Vec<u8>,
    },
    DownloadMedia {
        jid: String,
        msg_id: String,
        save_to_downloads: bool,
        silent: bool,
    },
    StarMessage {
        jid: String,
        msg_id: String,
        sender: String,
        from_me: bool,
        starred: bool,
    },
    React {
        jid: String,
        msg_id: String,
        sender: String,
        from_me: bool,
        emoji: String,
    },
    EditMessage {
        jid: String,
        msg_id: String,
        text: String,
    },
    Revoke {
        jid: String,
        msg_id: String,
    },
    Forward {
        from_jid: String,
        msg_id: String,
        to_jid: String,
    },
    MarkRead {
        jid: String,
    },
    MarkUnread {
        jid: String,
    },
    PinChat {
        jid: String,
        pinned: bool,
    },
    MuteChat {
        jid: String,
        muted: bool,
    },
    ArchiveChat {
        jid: String,
        archived: bool,
    },
    Typing {
        jid: String,
        composing: bool,
    },
    FetchAvatar {
        jid: String,
        is_group: bool,
    },
    BatchAvatars {
        items: Vec<(String, bool)>,
    },
    FetchChatInfo {
        jid: String,
    },
    SubscribePresence {
        jid: String,
    },
    Logout,
    Shutdown,
}

struct ActiveWorker {
    tx: mpsc::UnboundedSender<WaCmd>,
    stop: Arc<AtomicBool>,
}

pub struct WhatsappClient {
    db_path: PathBuf,
    cache_path: PathBuf,
    paired_flag: PathBuf,
    media_dir: PathBuf,
    downloads_dir: PathBuf,
    store: Arc<Mutex<WaStore>>,
    worker: Arc<Mutex<Option<ActiveWorker>>>,
    avatar_attempted: Arc<Mutex<HashSet<String>>>,
    emit: EventCallback,
    ai_pending: bridge::Pending,
    ai_ro_path: PathBuf,
}

impl WhatsappClient {
    pub fn new(
        data_dir: &Path,
        downloads_dir: PathBuf,
        emit: impl Fn(Value) + Send + Sync + 'static,
    ) -> Self {
        let wa_dir = data_dir.join("whatsapp");
        let _ = std::fs::create_dir_all(&wa_dir);
        let cache_path = wa_dir.join("cache.json");
        let loaded = WaStore::load(&cache_path);
        let me = Self {
            db_path: wa_dir.join("session.db"),
            cache_path,
            paired_flag: wa_dir.join("paired.flag"),
            media_dir: wa_dir.join("media"),
            downloads_dir,
            store: Arc::new(Mutex::new(loaded)),
            worker: Arc::new(Mutex::new(None)),
            avatar_attempted: Arc::new(Mutex::new(HashSet::new())),
            emit: Arc::new(emit),
            ai_pending: Arc::new(Mutex::new(std::collections::HashMap::new())),
            ai_ro_path: wa_dir.join("ai.json"),
        };
        // Ponte local para os agentes da Área de IA (o MCP Hub roda em outro processo)
        bridge::start(
            data_dir.join("ai"),
            bridge::Ctx {
                store: me.store.clone(),
                worker: me.worker.clone(),
                emit: me.emit.clone(),
                paired_flag: me.paired_flag.clone(),
                db_path: me.db_path.clone(),
                ro_path: me.ai_ro_path.clone(),
                pending: me.ai_pending.clone(),
            },
        );
        me
    }

    pub fn has_saved_session(&self) -> bool {
        self.paired_flag.exists() && self.db_path.exists()
    }

    pub fn shutdown(&self) {
        self.stop_worker();
        if let Ok(s) = self.store.lock() {
            s.save(&self.cache_path);
        }
    }

    fn emit_wa(&self, ev: &str, d: Value) {
        (self.emit)(json!({ "t": "wa", "ev": ev, "d": d }));
    }

    fn stop_worker(&self) {
        if let Ok(mut g) = self.worker.lock() {
            if let Some(w) = g.take() {
                w.stop.store(true, Ordering::Relaxed);
                let _ = w.tx.send(WaCmd::Shutdown);
            }
        }
    }

    fn send_cmd(&self, cmd: WaCmd) -> bool {
        if let Ok(g) = self.worker.lock() {
            if let Some(w) = g.as_ref() {
                return w.tx.send(cmd).is_ok();
            }
        }
        false
    }

    fn start_worker(&self) {
        if let Ok(g) = self.worker.lock() {
            if g.is_some() {
                self.emit_snapshot();
                return;
            }
        }

        let (tx, rx) = mpsc::unbounded_channel::<WaCmd>();
        let stop = Arc::new(AtomicBool::new(false));
        if let Ok(mut g) = self.worker.lock() {
            *g = Some(ActiveWorker { tx, stop: stop.clone() });
        }

        let db_path = self.db_path.clone();
        let cache_path = self.cache_path.clone();
        let paired_flag = self.paired_flag.clone();
        let media_dir = self.media_dir.clone();
        let downloads_dir = self.downloads_dir.clone();
        let store = self.store.clone();
        let emit = self.emit.clone();
        let worker_slot = self.worker.clone();
        let avatar_attempted = self.avatar_attempted.clone();

        self.emit_wa("status", json!({ "state": "connecting", "detail": "Conectando ao WhatsApp…" }));
        if self.has_saved_session() {
            self.emit_snapshot();
        }

        let _ = std::thread::Builder::new()
            .name("solas-whatsapp".into())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_multi_thread()
                    .worker_threads(2)
                    .thread_name("solas-wa-rt")
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => {
                        (emit)(json!({
                            "t": "wa", "ev": "error",
                            "d": { "msg": format!("Falha ao iniciar runtime: {e}") }
                        }));
                        return;
                    }
                };

                rt.block_on(run_wa_session(
                    db_path,
                    cache_path,
                    paired_flag,
                    media_dir,
                    downloads_dir,
                    store,
                    emit.clone(),
                    avatar_attempted,
                    stop,
                    rx,
                ));

                if let Ok(mut g) = worker_slot.lock() {
                    *g = None;
                }
            });
    }

    fn emit_snapshot(&self) {
        if let Ok(s) = self.store.lock() {
            self.emit_wa(
                "snapshot",
                json!({
                    "me": { "jid": s.me_jid, "name": s.me_name },
                    "chats": s.sorted_chats_json(),
                }),
            );
        }
    }

    pub fn handle(&self, v: &Value) {
        let op = v["op"].as_str().unwrap_or("");
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();

        match op {
            "aiConfirmReply" => bridge::resolve(&self.ai_pending, &s("id"), v["ok"].as_bool() == Some(true)),
            "aiReadOnly" | "aiReadOnlyGet" => {
                if op == "aiReadOnly" {
                    bridge::set_read_only(&self.ai_ro_path, v["on"].as_bool() == Some(true));
                }
                self.emit_wa("aiReadOnly", json!({ "on": bridge::read_only(&self.ai_ro_path) }));
            }
            "init" => {
                self.emit_wa("aiReadOnly", json!({ "on": bridge::read_only(&self.ai_ro_path) }));
                let auto = v["autoConnect"].as_bool().unwrap_or(false);
                if self.has_saved_session() {
                    self.emit_snapshot();
                    if auto {
                        self.start_worker();
                    }
                } else {
                    self.emit_wa("status", json!({ "state": "disconnected", "saved": false }));
                }
            }
            "connect" => self.start_worker(),
            "disconnect" => {
                self.stop_worker();
                self.emit_wa("status", json!({ "state": "disconnected", "detail": "Desconectado" }));
            }
            "logout" => {
                if !self.send_cmd(WaCmd::Logout) {
                    self.wipe_local_session();
                    self.emit_wa("loggedOut", json!({ "reason": "Sessão encerrada" }));
                }
            }
            "pairCode" => {
                let phone = s("phone");
                if phone.trim().is_empty() {
                    self.emit_wa("pairError", json!({ "msg": "Informe o número com DDI e DDD (ex: 5511999998888)" }));
                    return;
                }
                if !self.send_cmd(WaCmd::PairCode { phone: phone.clone() }) {
                    self.start_worker();
                    let w = self.worker.clone();
                    let _ = std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(900));
                        if let Ok(g) = w.lock() {
                            if let Some(wk) = g.as_ref() {
                                let _ = wk.tx.send(WaCmd::PairCode { phone });
                            }
                        }
                    });
                }
            }
            "getMessages" => {
                let raw_jid = s("jid");
                let (jid, msgs, is_group, need_avatar, senders_to_enrich) = if let Ok(st) = self.store.lock() {
                    let jid = st.canonical_jid(&raw_jid);
                    let limit = v["limit"].as_u64().unwrap_or(150).min(200) as usize;
                    let chat = st.chats.get(&jid);
                    let is_group = chat.map(|c| c.is_group).unwrap_or_else(|| jid.ends_with("@g.us"));
                    let need_avatar = st.avatar_for(&jid).is_empty();
                    let senders = if is_group { st.recent_senders_in_chat(&jid, 18) } else { Vec::new() };
                    (jid.clone(), st.messages_json(&jid, limit), is_group, need_avatar, senders)
                } else {
                    return;
                };
                self.emit_wa("messages", json!({ "jid": jid, "messages": msgs }));
                if is_group {
                    self.send_cmd(WaCmd::FetchChatInfo { jid: jid.clone() });
                    if !senders_to_enrich.is_empty() {
                        let items: Vec<(String, bool)> = senders_to_enrich.into_iter().map(|sj| (sj, false)).collect();
                        self.send_cmd(WaCmd::BatchAvatars { items });
                    }
                } else {
                    self.send_cmd(WaCmd::SubscribePresence { jid: jid.clone() });
                }
                if need_avatar {
                    self.send_cmd(WaCmd::FetchAvatar { jid, is_group });
                }
            }
            "getChatInfo" => {
                let raw_jid = s("jid");
                let jid = self.store.lock().ok().map(|st| st.canonical_jid(&raw_jid)).unwrap_or(raw_jid);
                if !jid.is_empty() {
                    let _ = self.send_cmd(WaCmd::FetchChatInfo { jid });
                }
            }
            "batchAvatars" => {
                if let Some(arr) = v["items"].as_array() {
                    let items: Vec<(String, bool)> = arr
                        .iter()
                        .filter_map(|x| {
                            let j = x["jid"].as_str()?.to_string();
                            let g = x["isGroup"].as_bool().unwrap_or_else(|| j.ends_with("@g.us"));
                            Some((j, g))
                        })
                        .take(24)
                        .collect();
                    if !items.is_empty() {
                        let _ = self.send_cmd(WaCmd::BatchAvatars { items });
                    }
                }
            }
            "sendText" => {
                let jid = normalize_jid(&s("jid"));
                let text = s("text");
                if jid.is_empty() || text.trim().is_empty() {
                    return;
                }
                let reply_id = v["replyToId"].as_str().filter(|x| !x.is_empty()).map(String::from);
                let reply_sender = v["replyToSender"].as_str().filter(|x| !x.is_empty()).map(String::from);
                let reply_text = v["replyToText"].as_str().filter(|x| !x.is_empty()).map(String::from);
                if !self.send_cmd(WaCmd::SendText { jid, text, reply_id, reply_sender, reply_text, done: None }) {
                    self.emit_wa("error", json!({ "msg": "WhatsApp não está conectado" }));
                }
            }
            "sendMedia" => {
                let jid = normalize_jid(&s("jid"));
                let kind = s("kind");
                let mime = s("mime");
                let filename = s("filename");
                let data_b64 = s("dataB64");
                let caption = s("caption");
                let ptt = v["ptt"].as_bool().unwrap_or(false);
                let duration = v["duration"].as_u64().unwrap_or(0) as u32;
                let waveform: Vec<u8> = v["waveform"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n.min(100) as u8)).take(64).collect())
                    .unwrap_or_default();
                if jid.is_empty() || data_b64.is_empty() {
                    return;
                }
                if !self.send_cmd(WaCmd::SendMedia {
                    jid, kind, mime, filename, data_b64, caption, ptt, duration, waveform,
                }) {
                    self.emit_wa("error", json!({ "msg": "WhatsApp não está conectado" }));
                }
            }
            "downloadMedia" => {
                let jid = normalize_jid(&s("jid"));
                let msg_id = s("msgId");
                let save_to_downloads = v["save"].as_bool().unwrap_or(false);
                let silent = v["silent"].as_bool().unwrap_or(false);
                if !jid.is_empty() && !msg_id.is_empty() {
                    let _ = self.send_cmd(WaCmd::DownloadMedia { jid, msg_id, save_to_downloads, silent });
                }
            }
            "starMessage" => {
                let jid = normalize_jid(&s("jid"));
                let msg_id = s("msgId");
                let sender = s("sender");
                let from_me = v["fromMe"].as_bool().unwrap_or(false);
                let starred = v["starred"].as_bool().unwrap_or(true);
                if !jid.is_empty() && !msg_id.is_empty() {
                    let _ = self.send_cmd(WaCmd::StarMessage { jid, msg_id, sender, from_me, starred });
                }
            }
            "react" => {
                let jid = normalize_jid(&s("jid"));
                let msg_id = s("msgId");
                let sender = s("sender");
                let from_me = v["fromMe"].as_bool().unwrap_or(false);
                let emoji = s("emoji");
                if !jid.is_empty() && !msg_id.is_empty() {
                    let _ = self.send_cmd(WaCmd::React { jid, msg_id, sender, from_me, emoji });
                }
            }
            "editMessage" => {
                let jid = normalize_jid(&s("jid"));
                let msg_id = s("msgId");
                let text = s("text");
                if !jid.is_empty() && !msg_id.is_empty() && !text.trim().is_empty() {
                    let _ = self.send_cmd(WaCmd::EditMessage { jid, msg_id, text });
                }
            }
            "revoke" => {
                let jid = normalize_jid(&s("jid"));
                let msg_id = s("msgId");
                if !jid.is_empty() && !msg_id.is_empty() {
                    let _ = self.send_cmd(WaCmd::Revoke { jid, msg_id });
                }
            }
            "forward" => {
                let from_jid = normalize_jid(&s("fromJid"));
                let msg_id = s("msgId");
                let to_jid = normalize_jid(&s("toJid"));
                if !from_jid.is_empty() && !msg_id.is_empty() && !to_jid.is_empty() {
                    let _ = self.send_cmd(WaCmd::Forward { from_jid, msg_id, to_jid });
                }
            }
            "markRead" => {
                let jid = normalize_jid(&s("jid"));
                if jid.is_empty() {
                    return;
                }
                if let Ok(mut st) = self.store.lock() {
                    let c_jid = st.canonical_jid(&jid);
                    if let Some(c) = st.chats.get_mut(&c_jid) {
                        c.unread = 0;
                    }
                    st.save(&self.cache_path);
                }
                self.emit_wa("chatRead", json!({ "jid": jid }));
                let _ = self.send_cmd(WaCmd::MarkRead { jid });
            }
            "markUnread" => {
                let jid = normalize_jid(&s("jid"));
                if jid.is_empty() {
                    return;
                }
                let chat_json = if let Ok(mut st) = self.store.lock() {
                    let c_jid = st.canonical_jid(&jid);
                    if let Some(c) = st.chats.get_mut(&c_jid) {
                        c.unread = c.unread.max(1);
                    }
                    let cj = st.chats.get(&c_jid).map(|c| c.to_ui_json_with(&st));
                    st.save(&self.cache_path);
                    cj
                } else {
                    None
                };
                if let Some(cj) = chat_json {
                    self.emit_wa("chatUpsert", cj);
                }
                let _ = self.send_cmd(WaCmd::MarkUnread { jid });
            }
            "pinChat" => {
                let jid = normalize_jid(&s("jid"));
                let pinned = v["pinned"].as_bool().unwrap_or(true);
                if !jid.is_empty() {
                    let _ = self.send_cmd(WaCmd::PinChat { jid, pinned });
                }
            }
            "muteChat" => {
                let jid = normalize_jid(&s("jid"));
                let muted = v["muted"].as_bool().unwrap_or(true);
                if !jid.is_empty() {
                    let _ = self.send_cmd(WaCmd::MuteChat { jid, muted });
                }
            }
            "archiveChat" => {
                let jid = normalize_jid(&s("jid"));
                let archived = v["archived"].as_bool().unwrap_or(true);
                if !jid.is_empty() {
                    let _ = self.send_cmd(WaCmd::ArchiveChat { jid, archived });
                }
            }
            "typing" => {
                let jid = normalize_jid(&s("jid"));
                let composing = s("state") == "composing";
                if !jid.is_empty() {
                    let _ = self.send_cmd(WaCmd::Typing { jid, composing });
                }
            }
            "startChat" => {
                let digits: String = s("phone").chars().filter(|c| c.is_ascii_digit()).collect();
                if digits.len() < 8 {
                    self.emit_wa("error", json!({ "msg": "Número inválido. Use DDI + DDD + número." }));
                    return;
                }
                let jid = format!("{digits}@s.whatsapp.net");
                let chat_json = if let Ok(mut st) = self.store.lock() {
                    let now = now_secs();
                    {
                        let c = st.ensure_chat(&jid, None, false);
                        if c.last_ts == 0 {
                            c.last_ts = now;
                        }
                    }
                    let cj = st.chats.get(&jid).map(|c| c.to_ui_json_with(&st));
                    st.save(&self.cache_path);
                    cj
                } else {
                    return;
                };
                if let Some(cj) = chat_json {
                    self.emit_wa("chatUpsert", cj);
                }
                self.emit_wa("selectChat", json!({ "jid": jid }));
                let _ = self.send_cmd(WaCmd::FetchAvatar { jid, is_group: false });
            }
            "fetchAvatar" => {
                let jid = normalize_jid(&s("jid"));
                let is_group = v["isGroup"].as_bool().unwrap_or_else(|| jid.ends_with("@g.us"));
                if !jid.is_empty() {
                    let _ = self.send_cmd(WaCmd::FetchAvatar { jid, is_group });
                }
            }
            _ => {}
        }
    }

    fn wipe_local_session(&self) {
        let _ = std::fs::remove_file(&self.paired_flag);
        let _ = std::fs::remove_file(&self.db_path);
        let _ = std::fs::remove_file(self.db_path.with_extension("db-wal"));
        let _ = std::fs::remove_file(self.db_path.with_extension("db-shm"));
        if let Ok(mut st) = self.store.lock() {
            st.clear(&self.cache_path, &self.media_dir);
        }
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn qr_to_svg(code: &str) -> Option<String> {
    let qr = QrCode::new(code.as_bytes()).ok()?;
    let img = qr
        .render::<svg::Color>()
        .min_dimensions(220, 220)
        .quiet_zone(true)
        .dark_color(svg::Color("#111318"))
        .light_color(svg::Color("#ffffff"))
        .build();
    Some(img)
}

fn send_ui(emit: &EventCallback, ev: &str, d: Value) {
    (emit)(json!({ "t": "wa", "ev": ev, "d": d }));
}

async fn fetch_and_store_avatar(
    client: &Client,
    store: &Arc<Mutex<WaStore>>,
    cache_path: &Path,
    emit: &EventCallback,
    avatar_attempted: &Arc<Mutex<HashSet<String>>>,
    jid: &str,
    is_group: bool,
    force: bool,
) {
    let canon = store.lock().ok().map(|s| s.canonical_jid(jid)).unwrap_or_else(|| jid.to_string());
    if !force {
        if let Ok(mut set) = avatar_attempted.lock() {
            if !set.insert(canon.clone()) {
                return;
            }
        }
    }
    let Ok(target_jid) = Jid::from_str(&canon) else {
        return;
    };
    let target = if is_group {
        ProfilePictureTarget::Group(&target_jid)
    } else {
        ProfilePictureTarget::Contact(&target_jid)
    };
    let req = ProfilePictureRequest::new(target, ProfilePictureType::Preview);
    if let Ok(lookup) = client.pictures().lookup(req).await {
        if let Some(pic) = lookup.into_found() {
            if !pic.url.is_empty() {
                let cj = if let Ok(mut st) = store.lock() {
                    st.set_avatar(&canon, &pic.url);
                    let cj = st.chats.get(&canon).map(|c| c.to_ui_json_with(&st));
                    st.save(cache_path);
                    cj
                } else {
                    None
                };
                send_ui(emit, "avatarUpdate", json!({ "jid": canon, "url": pic.url }));
                if let Some(cj) = cj {
                    send_ui(emit, "chatUpsert", cj);
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_wa_session(
    db_path: PathBuf,
    cache_path: PathBuf,
    paired_flag: PathBuf,
    media_dir: PathBuf,
    downloads_dir: PathBuf,
    store: Arc<Mutex<WaStore>>,
    emit: EventCallback,
    avatar_attempted: Arc<Mutex<HashSet<String>>>,
    stop: Arc<AtomicBool>,
    mut cmd_rx: mpsc::UnboundedReceiver<WaCmd>,
) {
    let db_str = db_path.to_string_lossy().to_string();
    let backend = match SqliteStore::open(&db_str).await {
        Ok(b) => b,
        Err(e) => {
            send_ui(&emit, "error", json!({ "msg": format!("Erro ao abrir banco do WhatsApp: {e}") }));
            send_ui(&emit, "status", json!({ "state": "disconnected", "detail": "Erro no banco local" }));
            return;
        }
    };

    let emit_ev = emit.clone();
    let store_ev = store.clone();
    let cache_ev = cache_path.clone();
    let flag_ev = paired_flag.clone();
    let db_ev = db_path.clone();
    let media_ev = media_dir.clone();
    let av_ev = avatar_attempted.clone();

    let bot = match Bot::builder()
        .with_backend(backend)
        .on_event(move |event, client| {
            let emit = emit_ev.clone();
            let store = store_ev.clone();
            let cache_path = cache_ev.clone();
            let paired_flag = flag_ev.clone();
            let db_path = db_ev.clone();
            let media_dir = media_ev.clone();
            let av_set = av_ev.clone();
            async move {
                handle_wa_event(
                    event,
                    client,
                    emit,
                    store,
                    cache_path,
                    paired_flag,
                    db_path,
                    media_dir,
                    av_set,
                )
                .await;
            }
        })
        .build()
        .await
    {
        Ok(b) => b,
        Err(e) => {
            send_ui(&emit, "error", json!({ "msg": format!("Erro ao iniciar WhatsApp: {e}") }));
            send_ui(&emit, "status", json!({ "state": "disconnected", "detail": "Falha ao inicializar" }));
            return;
        }
    };

    let handle = bot.spawn();
    let client = handle.client();

    while let Some(cmd) = cmd_rx.recv().await {
        if stop.load(Ordering::Relaxed) {
            break;
        }
        match cmd {
            WaCmd::Shutdown => break,
            WaCmd::Logout => {
                let _ = client.logout().await;
                let _ = std::fs::remove_file(&paired_flag);
                let _ = std::fs::remove_file(&db_path);
                let _ = std::fs::remove_file(db_path.with_extension("db-wal"));
                let _ = std::fs::remove_file(db_path.with_extension("db-shm"));
                if let Ok(mut st) = store.lock() {
                    st.clear(&cache_path, &media_dir);
                }
                send_ui(&emit, "loggedOut", json!({ "reason": "Você desconectou do WhatsApp" }));
                break;
            }
            WaCmd::PairCode { phone } => {
                let digits: String = phone.chars().filter(|c| c.is_ascii_digit()).collect();
                let opts = PairCodeOptions {
                    phone_number: digits,
                    ..Default::default()
                };
                match client.pair_with_code(opts).await {
                    Ok(code) => send_ui(&emit, "pairCode", json!({ "code": code, "timeoutSec": 180 })),
                    Err(e) => send_ui(&emit, "pairError", json!({ "msg": format!("Não foi possível gerar o código: {e}") })),
                }
            }
            WaCmd::SendText { jid, text, reply_id, reply_sender, reply_text, done } => {
                let Ok(target_jid) = Jid::from_str(&jid) else {
                    send_ui(&emit, "error", json!({ "msg": "Destinatário inválido" }));
                    if let Some(d) = done {
                        let _ = d.send(Err("Destinatário inválido".into()));
                    }
                    continue;
                };
                let wa_msg = if let Some(rid) = reply_id.as_deref() {
                    let mut ctx = wa::ContextInfo::default();
                    ctx.stanza_id = Some(rid.to_string());
                    if let Some(rs) = reply_sender.as_deref() {
                        ctx.participant = Some(rs.to_string());
                    }
                    if let Some(rt) = reply_text.as_deref() {
                        ctx.quoted_message = MessageField::some(wa::Message::text(rt));
                    }
                    wa::Message::text_with_context(text.clone(), ctx)
                } else {
                    wa::Message::text(text.clone())
                };
                let sent = client.send(SendRequest::new(&target_jid, wa_msg)).await;
                if let Some(d) = done {
                    let _ = d.send(sent.as_ref().map(|r| r.message_id.to_string()).map_err(|e| e.to_string()));
                }
                match sent {
                    Ok(res) => {
                        let ts = now_secs();
                        let (me_jid, me_name) = store
                            .lock()
                            .ok()
                            .map(|s| (s.me_jid.clone(), if s.me_name.is_empty() { "Você".into() } else { s.me_name.clone() }))
                            .unwrap_or_else(|| (String::new(), "Você".into()));
                        let quote = reply_id.map(|id| WaQuote {
                            id,
                            sender: reply_sender.unwrap_or_default(),
                            text: reply_text.unwrap_or_default(),
                        });
                        let msg = WaMessage {
                            id: res.message_id.to_string(),
                            chat: jid.clone(),
                            sender: me_jid,
                            sender_name: me_name,
                            from_me: true,
                            ts,
                            text,
                            kind: "text".into(),
                            status: 1,
                            deleted: false,
                            edited: false,
                            starred: false,
                            mentions: Vec::new(),
                            quote,
                            media: None,
                            reactions: Vec::new(),
                        };
                        let (msg_json, chat_json) = if let Ok(mut st) = store.lock() {
                            st.upsert_message(msg.clone(), false);
                            st.save(&cache_path);
                            (msg.to_ui_json_with(&st), st.chat_json(&jid))
                        } else {
                            continue;
                        };
                        send_ui(&emit, "message", json!({ "msg": msg_json, "chat": chat_json, "live": true }));
                    }
                    Err(e) => send_ui(&emit, "error", json!({ "msg": format!("Falha ao enviar mensagem: {e}") })),
                }
            }
            WaCmd::SendMedia { jid, kind, mime, filename, data_b64, caption, ptt, duration, waveform } => {
                let Ok(target_jid) = Jid::from_str(&jid) else { continue };
                let Ok(raw_bytes) = base64::engine::general_purpose::STANDARD.decode(&data_b64) else {
                    send_ui(&emit, "error", json!({ "msg": "Arquivo inválido para envio" }));
                    continue;
                };
                let media_type = match kind.as_str() {
                    "image" => MediaType::Image,
                    "audio" => MediaType::Audio,
                    "video" => MediaType::Video,
                    _ => MediaType::Document,
                };
                let file_len = raw_bytes.len() as u64;
                let upload = match client.upload(raw_bytes.clone(), media_type, UploadOptions::default()).await {
                    Ok(u) => u,
                    Err(_) => {
                        send_ui(&emit, "error", json!({ "msg": "Não foi possível enviar a mídia agora. Tente novamente." }));
                        continue;
                    }
                };

                let mut wa_msg = wa::Message::default();
                let mut media_meta = WaMediaMeta {
                    kind: kind.clone(),
                    mime: mime.clone(),
                    filename: filename.clone(),
                    size: file_len,
                    duration,
                    ptt,
                    waveform: waveform.clone(),
                    thumb_b64: String::new(),
                    direct_path: upload.direct_path.clone(),
                    media_key_b64: base64::engine::general_purpose::STANDARD.encode(&upload.media_key),
                    file_sha256_b64: base64::engine::general_purpose::STANDARD.encode(&upload.file_sha256),
                    file_enc_sha256_b64: base64::engine::general_purpose::STANDARD.encode(&upload.file_enc_sha256),
                    local_file: String::new(),
                };

                match kind.as_str() {
                    "image" => {
                        let mut im = wa::message::ImageMessage::default();
                        im.url = Some(upload.url);
                        im.direct_path = Some(upload.direct_path);
                        im.media_key = Some(upload.media_key.to_vec());
                        im.file_sha256 = Some(upload.file_sha256.to_vec());
                        im.file_enc_sha256 = Some(upload.file_enc_sha256.to_vec());
                        im.file_length = Some(file_len);
                        im.mimetype = Some(if mime.is_empty() { "image/jpeg".into() } else { mime.clone() });
                        if !caption.is_empty() { im.caption = Some(caption.clone()); }
                        wa_msg.image_message = MessageField::some(im);
                    }
                    "audio" => {
                        let mut am = wa::message::AudioMessage::default();
                        am.url = Some(upload.url);
                        am.direct_path = Some(upload.direct_path);
                        am.media_key = Some(upload.media_key.to_vec());
                        am.file_sha256 = Some(upload.file_sha256.to_vec());
                        am.file_enc_sha256 = Some(upload.file_enc_sha256.to_vec());
                        am.file_length = Some(file_len);
                        am.ptt = Some(ptt);
                        if duration > 0 { am.seconds = Some(duration); }
                        if !waveform.is_empty() { am.waveform = Some(waveform); }
                        am.mimetype = Some(if mime.is_empty() { "audio/ogg; codecs=opus".into() } else { mime.clone() });
                        wa_msg.audio_message = MessageField::some(am);
                    }
                    "video" => {
                        let mut vm = wa::message::VideoMessage::default();
                        vm.url = Some(upload.url);
                        vm.direct_path = Some(upload.direct_path);
                        vm.media_key = Some(upload.media_key.to_vec());
                        vm.file_sha256 = Some(upload.file_sha256.to_vec());
                        vm.file_enc_sha256 = Some(upload.file_enc_sha256.to_vec());
                        vm.file_length = Some(file_len);
                        if duration > 0 { vm.seconds = Some(duration); }
                        vm.mimetype = Some(if mime.is_empty() { "video/mp4".into() } else { mime.clone() });
                        if !caption.is_empty() { vm.caption = Some(caption.clone()); }
                        wa_msg.video_message = MessageField::some(vm);
                    }
                    _ => {
                        let mut dm = wa::message::DocumentMessage::default();
                        dm.url = Some(upload.url);
                        dm.direct_path = Some(upload.direct_path);
                        dm.media_key = Some(upload.media_key.to_vec());
                        dm.file_sha256 = Some(upload.file_sha256.to_vec());
                        dm.file_enc_sha256 = Some(upload.file_enc_sha256.to_vec());
                        dm.file_length = Some(file_len);
                        dm.mimetype = Some(if mime.is_empty() { "application/octet-stream".into() } else { mime.clone() });
                        if !filename.is_empty() {
                            dm.file_name = Some(filename.clone());
                            dm.title = Some(filename.clone());
                        }
                        if !caption.is_empty() { dm.caption = Some(caption.clone()); }
                        wa_msg.document_message = MessageField::some(dm);
                    }
                }

                match client.send(SendRequest::new(&target_jid, wa_msg)).await {
                    Ok(res) => {
                        let msg_id = res.message_id.to_string();
                        let _ = std::fs::create_dir_all(&media_dir);
                        let ext = ext_for_mime(&mime, &filename);
                        let local_path = media_dir.join(format!("{msg_id}.{ext}"));
                        if std::fs::write(&local_path, &raw_bytes).is_ok() {
                            media_meta.local_file = local_path.to_string_lossy().to_string();
                        }
                        let ts = now_secs();
                        let (me_jid, me_name) = store
                            .lock()
                            .ok()
                            .map(|s| (s.me_jid.clone(), if s.me_name.is_empty() { "Você".into() } else { s.me_name.clone() }))
                            .unwrap_or_else(|| (String::new(), "Você".into()));
                        let msg = WaMessage {
                            id: msg_id.clone(),
                            chat: jid.clone(),
                            sender: me_jid,
                            sender_name: me_name,
                            from_me: true,
                            ts,
                            text: caption,
                            kind: kind.clone(),
                            status: 1,
                            deleted: false,
                            edited: false,
                            starred: false,
                            mentions: Vec::new(),
                            quote: None,
                            media: Some(media_meta),
                            reactions: Vec::new(),
                        };
                        let (msg_json, chat_json) = if let Ok(mut st) = store.lock() {
                            st.upsert_message(msg.clone(), false);
                            st.save(&cache_path);
                            (msg.to_ui_json_with(&st), st.chat_json(&jid))
                        } else {
                            continue;
                        };
                        send_ui(&emit, "message", json!({ "msg": msg_json, "chat": chat_json, "live": true }));
                        if matches!(kind.as_str(), "image" | "audio" | "video") {
                            send_ui(&emit, "mediaReady", json!({
                                "jid": jid,
                                "msgId": msg_id,
                                "kind": kind,
                                "mime": mime,
                                "dataUrl": format!("data:{};base64,{}", mime, data_b64),
                            }));
                        }
                    }
                    Err(e) => send_ui(&emit, "error", json!({ "msg": format!("Falha ao enviar mídia: {e}") })),
                }
            }
            WaCmd::DownloadMedia { jid, msg_id, save_to_downloads, silent } => {
                let c = client.clone();
                let st = store.clone();
                let em = emit.clone();
                let cp = cache_path.clone();
                let md = media_dir.clone();
                let dd = downloads_dir.clone();
                tokio::spawn(async move {
                    download_media_task(c, st, em, cp, md, dd, jid, msg_id, save_to_downloads, silent).await;
                });
            }
            WaCmd::StarMessage { jid, msg_id, sender, from_me, starred } => {
                let Ok(chat_jid) = Jid::from_str(&jid) else { continue };
                let Ok(mid) = MessageId::new(&msg_id) else { continue };
                let sender_jid = (!from_me && chat_jid.is_group()).then(|| Jid::from_str(&sender).ok()).flatten();
                if let Ok(target) = MessageRef::new(&chat_jid, mid, sender_jid.as_ref(), from_me) {
                    let res = if starred {
                        client.chat_actions().star_message(&target).await
                    } else {
                        client.chat_actions().unstar_message(&target).await
                    };
                    if res.is_ok() {
                        if let Ok(mut st) = store.lock() {
                            if let Some(updated) = st.set_starred(&jid, &msg_id, starred) {
                                st.save(&cache_path);
                                send_ui(&emit, "msgUpdate", updated.to_ui_json_with(&st));
                            }
                        }
                    }
                }
            }
            WaCmd::React { jid, msg_id, sender, from_me, emoji } => {
                let Ok(chat_jid) = Jid::from_str(&jid) else { continue };
                let mut key = wa::MessageKey::default();
                key.remote_jid = Some(jid.clone());
                key.from_me = Some(from_me);
                key.id = Some(msg_id.clone());
                if chat_jid.is_group() && !sender.is_empty() {
                    key.participant = Some(sender.clone());
                }
                if let Err(e) = client.send_reaction_raw(chat_jid, key, &emoji).await {
                    send_ui(&emit, "error", json!({ "msg": format!("Falha ao reagir: {e}") }));
                } else if let Ok(mut st) = store.lock() {
                    let me = st.me_jid.clone();
                    if let Some(updated) = st.apply_reaction(&jid, &msg_id, &me, &emoji) {
                        st.save(&cache_path);
                        send_ui(&emit, "msgUpdate", updated.to_ui_json_with(&st));
                    }
                }
            }
            WaCmd::EditMessage { jid, msg_id, text } => {
                let Ok(chat_jid) = Jid::from_str(&jid) else { continue };
                let Ok(mid) = MessageId::new(&msg_id) else { continue };
                let Ok(target) = MessageRef::new(&chat_jid, mid, None, true) else { continue };
                let req = EditRequest::new(target, wa::Message::text(text.clone()));
                if let Err(e) = client.edit_message(req).await {
                    send_ui(&emit, "error", json!({ "msg": format!("Não foi possível editar: {e}") }));
                } else if let Ok(mut st) = store.lock() {
                    if let Some(updated) = st.apply_edit(&jid, &msg_id, &text) {
                        let cj = st.chat_json(&jid);
                        st.save(&cache_path);
                        send_ui(&emit, "msgUpdate", updated.to_ui_json_with(&st));
                        if let Some(cj) = cj { send_ui(&emit, "chatUpsert", cj); }
                    }
                }
            }
            WaCmd::Revoke { jid, msg_id } => {
                let Ok(chat_jid) = Jid::from_str(&jid) else { continue };
                if let Err(e) = client.revoke_message_raw(chat_jid, &msg_id, RevokeType::Sender).await {
                    send_ui(&emit, "error", json!({ "msg": format!("Falha ao apagar mensagem: {e}") }));
                } else if let Ok(mut st) = store.lock() {
                    if let Some(updated) = st.apply_revoke(&jid, &msg_id) {
                        let cj = st.chat_json(&jid);
                        st.save(&cache_path);
                        send_ui(&emit, "msgUpdate", updated.to_ui_json_with(&st));
                        if let Some(cj) = cj { send_ui(&emit, "chatUpsert", cj); }
                    }
                }
            }
            WaCmd::Forward { from_jid, msg_id, to_jid } => {
                let Some(orig) = store.lock().ok().and_then(|s| s.find_message(&from_jid, &msg_id)) else {
                    send_ui(&emit, "error", json!({ "msg": "Mensagem original não encontrada" }));
                    continue;
                };
                let Ok(target_jid) = Jid::from_str(&to_jid) else { continue };
                let fwd_text = if !orig.text.is_empty() {
                    orig.text.clone()
                } else {
                    store::preview_for_message(&orig)
                };
                let mut ctx = wa::ContextInfo::default();
                ctx.is_forwarded = Some(true);
                ctx.forwarding_score = Some(1);
                let wa_msg = wa::Message::text_with_context(fwd_text.clone(), ctx);
                match client.send(SendRequest::new(&target_jid, wa_msg)).await {
                    Ok(res) => {
                        let ts = now_secs();
                        let (me_jid, me_name) = store
                            .lock()
                            .ok()
                            .map(|s| (s.me_jid.clone(), if s.me_name.is_empty() { "Você".into() } else { s.me_name.clone() }))
                            .unwrap_or_else(|| (String::new(), "Você".into()));
                        let msg = WaMessage {
                            id: res.message_id.to_string(),
                            chat: to_jid.clone(),
                            sender: me_jid,
                            sender_name: me_name,
                            from_me: true,
                            ts,
                            text: fwd_text,
                            kind: "text".into(),
                            status: 1,
                            deleted: false,
                            edited: false,
                            starred: false,
                            mentions: Vec::new(),
                            quote: None,
                            media: None,
                            reactions: Vec::new(),
                        };
                        let (msg_json, cj) = if let Ok(mut st) = store.lock() {
                            st.upsert_message(msg.clone(), false);
                            st.save(&cache_path);
                            (msg.to_ui_json_with(&st), st.chat_json(&to_jid))
                        } else {
                            continue;
                        };
                        send_ui(&emit, "message", json!({ "msg": msg_json, "chat": cj, "live": true }));
                        send_ui(&emit, "infoToast", json!({ "msg": "Mensagem encaminhada" }));
                    }
                    Err(e) => send_ui(&emit, "error", json!({ "msg": format!("Falha ao encaminhar: {e}") })),
                }
            }
            WaCmd::MarkRead { jid } => {
                let Ok(chat_jid) = Jid::from_str(&jid) else { continue };
                let ids: Vec<String> = store
                    .lock()
                    .ok()
                    .and_then(|st| {
                        let c_jid = st.canonical_jid(&jid);
                        st.messages.get(&c_jid).map(|list| {
                            list.iter()
                                .rev()
                                .filter(|m| !m.from_me)
                                .take(20)
                                .map(|m| m.id.clone())
                                .collect()
                        })
                    })
                    .unwrap_or_default();
                if !ids.is_empty() {
                    let refs: Vec<&str> = ids.iter().map(|s| s.as_str()).collect();
                    let _ = client.mark_as_read(&chat_jid, None, &refs).await;
                }
                let _ = client.chat_actions().mark_chat_as_read(&chat_jid, true, None).await;
            }
            WaCmd::MarkUnread { jid } => {
                if let Ok(chat_jid) = Jid::from_str(&jid) {
                    let _ = client.chat_actions().mark_chat_as_read(&chat_jid, false, None).await;
                }
            }
            WaCmd::PinChat { jid, pinned } => {
                let Ok(chat_jid) = Jid::from_str(&jid) else { continue };
                let res = if pinned {
                    client.chat_actions().pin_chat(&chat_jid).await
                } else {
                    client.chat_actions().unpin_chat(&chat_jid).await
                };
                if let Err(e) = res {
                    send_ui(&emit, "error", json!({ "msg": format!("Erro ao fixar conversa: {e}") }));
                } else if let Ok(mut st) = store.lock() {
                    let c_jid = st.canonical_jid(&jid);
                    if let Some(c) = st.chats.get_mut(&c_jid) {
                        c.pinned = pinned;
                        c.pin_ts = if pinned { now_secs() } else { 0 };
                    }
                    if let Some(cj) = st.chat_json(&c_jid) {
                        st.save(&cache_path);
                        send_ui(&emit, "chatUpsert", cj);
                    }
                }
            }
            WaCmd::MuteChat { jid, muted } => {
                let Ok(chat_jid) = Jid::from_str(&jid) else { continue };
                let res = if muted {
                    client.chat_actions().mute_chat(&chat_jid).await
                } else {
                    client.chat_actions().unmute_chat(&chat_jid).await
                };
                if let Err(e) = res {
                    send_ui(&emit, "error", json!({ "msg": format!("Erro ao silenciar conversa: {e}") }));
                } else if let Ok(mut st) = store.lock() {
                    let c_jid = st.canonical_jid(&jid);
                    if let Some(c) = st.chats.get_mut(&c_jid) {
                        c.muted = muted;
                    }
                    if let Some(cj) = st.chat_json(&c_jid) {
                        st.save(&cache_path);
                        send_ui(&emit, "chatUpsert", cj);
                    }
                }
            }
            WaCmd::ArchiveChat { jid, archived } => {
                let Ok(chat_jid) = Jid::from_str(&jid) else { continue };
                let res = if archived {
                    client.chat_actions().archive_chat(&chat_jid, None).await
                } else {
                    client.chat_actions().unarchive_chat(&chat_jid, None).await
                };
                if let Err(e) = res {
                    send_ui(&emit, "error", json!({ "msg": format!("Erro ao arquivar conversa: {e}") }));
                } else if let Ok(mut st) = store.lock() {
                    let c_jid = st.canonical_jid(&jid);
                    if let Some(c) = st.chats.get_mut(&c_jid) {
                        c.archived = archived;
                    }
                    if let Some(cj) = st.chat_json(&c_jid) {
                        st.save(&cache_path);
                        send_ui(&emit, "chatUpsert", cj);
                    }
                }
            }
            WaCmd::Typing { jid, composing } => {
                if let Ok(chat_jid) = Jid::from_str(&jid) {
                    if composing {
                        let _ = client.chatstate().send_composing(&chat_jid).await;
                    } else {
                        let _ = client.chatstate().send_paused(&chat_jid).await;
                    }
                }
            }
            WaCmd::FetchAvatar { jid, is_group } => {
                fetch_and_store_avatar(&client, &store, &cache_path, &emit, &avatar_attempted, &jid, is_group, false).await;
            }
            WaCmd::BatchAvatars { items } => {
                let c = client.clone();
                let st = store.clone();
                let cp = cache_path.clone();
                let em = emit.clone();
                let av = avatar_attempted.clone();
                tokio::spawn(async move {
                    for (jid, is_group) in items {
                        fetch_and_store_avatar(&c, &st, &cp, &em, &av, &jid, is_group, false).await;
                        tokio::time::sleep(Duration::from_millis(140)).await;
                    }
                });
            }
            WaCmd::SubscribePresence { jid } => {
                if let Ok(target_jid) = Jid::from_str(&jid) {
                    let _ = client.presence().subscribe(target_jid).await;
                }
            }
            WaCmd::FetchChatInfo { jid } => {
                let Ok(target_jid) = Jid::from_str(&jid) else { continue };
                if target_jid.is_group() {
                    let c = client.clone();
                    let st = store.clone();
                    let cp = cache_path.clone();
                    let em = emit.clone();
                    let av = avatar_attempted.clone();
                    tokio::spawn(async move {
                        if let Ok(mut meta) = c.groups().fetch_metadata(&target_jid).await {
                            // Resolve LIDs -> PNs usando o cache interno do whatsapp-rust!
                            c.groups().resolve_participant_addresses(&mut meta).await;

                            let mut unresolved_lids: Vec<Jid> = Vec::new();
                            if let Ok(mut guard) = st.lock() {
                                for p in &meta.participants {
                                    if let (Some(lid), Some(pn)) = (p.lid.as_ref(), p.phone_number.as_ref()) {
                                        guard.register_lid_pair(&lid.to_string(), &pn.to_string());
                                    }
                                    if let Some(pn) = p.phone_number.as_ref() {
                                        guard.register_lid_pair(&p.jid.to_string(), &pn.to_string());
                                    }
                                    if let Some(uname) = p.username.as_deref() {
                                        let best = p.phone_number.as_ref().unwrap_or(&p.jid).to_string();
                                        guard.set_contact_name(&best, uname);
                                    }
                                }
                                for sj in guard.recent_senders_in_chat(&jid, 25) {
                                    if sj.ends_with("@lid") {
                                        if let Ok(lj) = Jid::from_str(&sj) {
                                            unresolved_lids.push(lj);
                                        }
                                    }
                                }
                                for ml in guard.unresolved_mention_lids_in_chat(&jid, 20) {
                                    if let Ok(lj) = Jid::from_str(&ml) {
                                        if !unresolved_lids.contains(&lj) {
                                            unresolved_lids.push(lj);
                                        }
                                    }
                                }
                            }

                            // Resolve qualquer LID restante nas mensagens recentes via usync em lote
                            if !unresolved_lids.is_empty() {
                                if let Ok(infos) = c.contacts().get_user_info(&unresolved_lids).await {
                                    if let Ok(mut guard) = st.lock() {
                                        for (orig_jid, info) in infos {
                                            if let Some(pn) = info.pn_jid.as_ref() {
                                                guard.register_lid_pair(&orig_jid.to_string(), &pn.to_string());
                                            }
                                            if let Some(lid) = info.lid.as_ref() {
                                                guard.register_lid_pair(&lid.to_string(), &info.jid.to_string());
                                            }
                                            if let Some(vn) = info.verified_name.as_ref() {
                                                if let Some(vname) = vn.name.as_deref().filter(|s| !s.is_empty()) {
                                                    let target = info.pn_jid.as_ref().unwrap_or(&info.jid);
                                                    guard.set_contact_name(&target.to_string(), vname);
                                                }
                                            }
                                        }
                                    }
                                }
                            }

                            let (cj, info_json, senders_for_av, refreshed_msgs) = if let Ok(mut guard) = st.lock() {
                                let participants: Vec<WaParticipant> = meta
                                    .participants
                                    .iter()
                                    .map(|p| {
                                        let best_jid = p.phone_number.as_ref().unwrap_or(&p.jid).to_string();
                                        let canon = guard.canonical_jid(&best_jid);
                                        let uname = p.username.as_deref().unwrap_or("");
                                        let name = guard.resolve_name(&canon, uname);
                                        WaParticipant {
                                            jid: canon,
                                            name,
                                            admin: p.is_admin(),
                                            super_admin: p.is_super_admin(),
                                        }
                                    })
                                    .collect();
                                let subj = meta.subject.as_deref().filter(|s| !s.is_empty());
                                let desc = meta.description.clone().unwrap_or_default();
                                {
                                    let ch = guard.ensure_chat(&jid, subj, true);
                                    ch.description = desc.clone();
                                    ch.participants = participants.clone();
                                }
                                let cj = guard.chats.get(&jid).map(|ch| ch.to_ui_json_with(&guard));
                                let senders = guard.recent_senders_in_chat(&jid, 18);
                                let msgs = guard.messages_json(&jid, 150);
                                guard.save(&cp);
                                (
                                    cj,
                                    json!({
                                        "jid": jid,
                                        "isGroup": true,
                                        "name": meta.subject.unwrap_or_default(),
                                        "description": desc,
                                        "isAnnouncement": meta.is_announcement,
                                        "isLocked": meta.is_locked,
                                        "participants": participants.iter().map(|p| json!({
                                            "jid": p.jid,
                                            "name": p.name,
                                            "avatar": guard.avatar_for(&p.jid),
                                            "admin": p.admin,
                                            "superAdmin": p.super_admin,
                                        })).collect::<Vec<_>>(),
                                    }),
                                    senders,
                                    msgs,
                                )
                            } else {
                                return;
                            };

                            if let Some(cj) = cj { send_ui(&em, "chatUpsert", cj); }
                            send_ui(&em, "chatInfo", info_json);
                            send_ui(&em, "messagesPatch", json!({ "jid": jid, "messages": refreshed_msgs }));

                            // Busca fotos de perfil dos participantes ativos no grupo com pausa suave
                            for sj in senders_for_av {
                                let has_av = st.lock().ok().map(|g| !g.avatar_for(&sj).is_empty()).unwrap_or(true);
                                if !has_av {
                                    fetch_and_store_avatar(&c, &st, &cp, &em, &av, &sj, false, false).await;
                                    tokio::time::sleep(Duration::from_millis(120)).await;
                                }
                            }
                        }
                    });
                } else {
                    let _ = client.presence().subscribe(target_jid.clone()).await;
                    fetch_and_store_avatar(&client, &store, &cache_path, &emit, &avatar_attempted, &jid, false, false).await;
                    if let Ok(st) = store.lock() {
                        let key = st.canonical_jid(&jid);
                        if let Some(c) = st.chats.get(&key) {
                            send_ui(
                                &emit,
                                "chatInfo",
                                json!({
                                    "jid": c.jid,
                                    "isGroup": false,
                                    "name": st.resolve_name(&c.jid, &c.name),
                                    "avatar": st.avatar_for(&c.jid),
                                    "description": "",
                                    "participants": [],
                                }),
                            );
                        }
                    }
                }
            }
        }
    }

    let _ = handle.shutdown().await;
}

#[allow(clippy::too_many_arguments)]
async fn handle_wa_event(
    event: Arc<Event>,
    client: Arc<Client>,
    emit: EventCallback,
    store: Arc<Mutex<WaStore>>,
    cache_path: PathBuf,
    paired_flag: PathBuf,
    db_path: PathBuf,
    media_dir: PathBuf,
    avatar_attempted: Arc<Mutex<HashSet<String>>>,
) {
    match &*event {
        Event::PairingQrCode(qr) => {
            let svg_str = qr_to_svg(&qr.code).unwrap_or_default();
            send_ui(&emit, "qr", json!({ "svg": svg_str, "code": qr.code, "timeoutSec": qr.timeout.as_secs() }));
        }
        Event::PairingCode(pc) => {
            send_ui(&emit, "pairCode", json!({ "code": pc.code, "timeoutSec": pc.timeout.as_secs() }));
        }
        Event::PairingCodeError(err) => {
            send_ui(&emit, "pairError", json!({ "msg": format!("{err:?}") }));
        }
        Event::PairSuccess(ps) => {
            let _ = std::fs::write(&paired_flag, b"1");
            if let Ok(mut st) = store.lock() {
                st.me_jid = normalize_jid(&ps.id.to_string());
                st.me_lid = normalize_jid(&ps.lid.to_string());
                st.register_lid_pair(&ps.lid.to_string(), &ps.id.to_string());
                if !ps.business_name.is_empty() {
                    st.me_name = ps.business_name.clone();
                }
                st.save(&cache_path);
            }
            send_ui(&emit, "status", json!({ "state": "connecting", "detail": "Pareado! Sincronizando conversas…" }));
        }
        Event::Connected(_) => {
            let _ = std::fs::write(&paired_flag, b"1");
            let pn = client.pn().map(|j| normalize_jid(&j.to_string())).unwrap_or_default();
            let lid = client.lid().map(|j| normalize_jid(&j.to_string())).unwrap_or_default();
            let push = client.push_name();
            if let Ok(mut st) = store.lock() {
                if !pn.is_empty() { st.me_jid = pn.clone(); }
                if !lid.is_empty() { st.me_lid = lid.clone(); }
                if !pn.is_empty() && !lid.is_empty() {
                    st.register_lid_pair(&lid, &pn);
                }
                if !push.is_empty() { st.me_name = push; }
                st.save(&cache_path);
                send_ui(
                    &emit,
                    "ready",
                    json!({
                        "me": { "jid": st.me_jid, "name": st.me_name },
                        "chats": st.sorted_chats_json(),
                    }),
                );
            }
            send_ui(&emit, "status", json!({ "state": "connected", "detail": "Conectado" }));

            // Busca grupos + resolve todos os chats @lid pendentes em segundo plano
            let client_g = client.clone();
            let store_g = store.clone();
            let cache_g = cache_path.clone();
            let emit_g = emit.clone();
            tokio::spawn(async move {
                if let Ok(groups) = client_g.groups().list_participating().await {
                    if let Ok(mut st) = store_g.lock() {
                        for g in groups {
                            let jid = normalize_jid(&g.id.to_string());
                            let _ = st.ensure_chat(&jid, g.subject.as_deref(), true);
                        }
                        st.deduplicate_lid_chats();
                        st.save(&cache_g);
                    }
                }
                // Resolve chats @lid + chats comerciais sem nome via usync em lote (elimina duplicatas e traz verified_name!)
                let jids_to_query: Vec<Jid> = store_g
                    .lock()
                    .ok()
                    .map(|st| {
                        st.chats
                            .values()
                            .filter(|c| !c.is_group && (c.jid.ends_with("@lid") || (c.name.is_empty() && !st.saved_contacts.contains_key(&c.jid) && !st.contacts.contains_key(&c.jid))))
                            .filter_map(|c| Jid::from_str(&c.jid).ok())
                            .take(60)
                            .collect()
                    })
                    .unwrap_or_default();
                if !jids_to_query.is_empty() {
                    if let Ok(infos) = client_g.contacts().get_user_info(&jids_to_query).await {
                        if let Ok(mut st) = store_g.lock() {
                            for (orig_jid, info) in infos {
                                if let Some(pn) = info.pn_jid.as_ref() {
                                    st.register_lid_pair(&orig_jid.to_string(), &pn.to_string());
                                }
                                if let Some(lid) = info.lid.as_ref() {
                                    st.register_lid_pair(&lid.to_string(), &info.jid.to_string());
                                }
                                if let Some(vn) = info.verified_name.as_ref() {
                                    if let Some(vname) = vn.name.as_deref().filter(|s| !s.is_empty()) {
                                        let target = info.pn_jid.as_ref().unwrap_or(&info.jid);
                                        st.set_contact_name(&target.to_string(), vname);
                                        st.set_contact_name(&orig_jid.to_string(), vname);
                                    }
                                }
                            }
                            st.deduplicate_lid_chats();
                            st.save(&cache_g);
                        }
                    }
                }
                if let Ok(mut st) = store_g.lock() {
                    st.deduplicate_lid_chats();
                    st.save(&cache_g);
                    let chats = st.sorted_chats_json();
                    send_ui(&emit_g, "chatsSync", json!({ "chats": chats }));
                }
            });
        }
        Event::Disconnected(_) => {
            send_ui(&emit, "status", json!({ "state": "connecting", "detail": "Reconectando…" }));
        }
        Event::LoggedOut(lo) => {
            let _ = std::fs::remove_file(&paired_flag);
            let _ = std::fs::remove_file(&db_path);
            let _ = std::fs::remove_file(db_path.with_extension("db-wal"));
            let _ = std::fs::remove_file(db_path.with_extension("db-shm"));
            if let Ok(mut st) = store.lock() {
                st.clear(&cache_path, &media_dir);
            }
            send_ui(&emit, "loggedOut", json!({ "reason": format!("Sessão encerrada ({:?})", lo.reason) }));
        }
        Event::PinUpdate(pu) => {
            let pinned = pu.action.pinned.unwrap_or(false);
            let pin_ts = pu.timestamp.as_secs().max(0) as u64;
            let raw = normalize_jid(&pu.jid.to_string());
            if !should_ignore_jid(&raw) {
                let cj = if let Ok(mut st) = store.lock() {
                    let jid = st.canonical_jid(&raw);
                    let is_group = jid.ends_with("@g.us");
                    {
                        let c = st.ensure_chat(&jid, None, is_group);
                        c.pinned = pinned;
                        c.pin_ts = if pinned { pin_ts.max(1) } else { 0 };
                    }
                    let cj = st.chat_json(&jid);
                    st.save(&cache_path);
                    cj
                } else {
                    None
                };
                if let Some(cj) = cj { send_ui(&emit, "chatUpsert", cj); }
            }
        }
        Event::MuteUpdate(mu) => {
            let muted = mu.action.muted.unwrap_or(false);
            let raw = normalize_jid(&mu.jid.to_string());
            if !should_ignore_jid(&raw) {
                let cj = if let Ok(mut st) = store.lock() {
                    let jid = st.canonical_jid(&raw);
                    if let Some(c) = st.chats.get_mut(&jid) { c.muted = muted; }
                    let cj = st.chat_json(&jid);
                    st.save(&cache_path);
                    cj
                } else {
                    None
                };
                if let Some(cj) = cj { send_ui(&emit, "chatUpsert", cj); }
            }
        }
        Event::ArchiveUpdate(au) => {
            let archived = au.action.archived.unwrap_or(false);
            let raw = normalize_jid(&au.jid.to_string());
            if !should_ignore_jid(&raw) {
                let cj = if let Ok(mut st) = store.lock() {
                    let jid = st.canonical_jid(&raw);
                    if let Some(c) = st.chats.get_mut(&jid) { c.archived = archived; }
                    let cj = st.chat_json(&jid);
                    st.save(&cache_path);
                    cj
                } else {
                    None
                };
                if let Some(cj) = cj { send_ui(&emit, "chatUpsert", cj); }
            }
        }
        Event::MarkChatAsReadUpdate(ru) => {
            let read = ru.action.read.unwrap_or(true);
            let raw = normalize_jid(&ru.jid.to_string());
            if !should_ignore_jid(&raw) {
                let cj = if let Ok(mut st) = store.lock() {
                    let jid = st.canonical_jid(&raw);
                    if let Some(c) = st.chats.get_mut(&jid) {
                        c.unread = if read { 0 } else { c.unread.max(1) };
                    }
                    let cj = st.chat_json(&jid);
                    st.save(&cache_path);
                    cj
                } else {
                    None
                };
                if let Some(cj) = cj { send_ui(&emit, "chatUpsert", cj); }
            }
        }
        Event::StarUpdate(su) => {
            let starred = su.action.starred.unwrap_or(false);
            let raw = normalize_jid(&su.chat_jid.to_string());
            if let Ok(mut st) = store.lock() {
                if let Some(updated) = st.set_starred(&raw, &su.message_id, starred) {
                    st.save(&cache_path);
                    send_ui(&emit, "msgUpdate", updated.to_ui_json_with(&st));
                }
            }
        }
        Event::Presence(p) => {
            let raw = normalize_jid(&p.from.to_string());
            let jid = store.lock().ok().map(|s| s.canonical_jid(&raw)).unwrap_or(raw);
            let online = matches!(p.status, PresenceStatus::Available);
            let last_seen = p.last_seen.map(|t| t.as_secs().max(0) as u64).unwrap_or(0);
            send_ui(&emit, "presence", json!({ "jid": jid, "online": online, "lastSeen": last_seen }));
        }
        Event::PictureUpdate(pu) => {
            let raw = normalize_jid(&pu.jid.to_string());
            let is_group = raw.ends_with("@g.us");
            if pu.removed {
                let cj = if let Ok(mut st) = store.lock() {
                    st.set_avatar(&raw, "");
                    let cj = st.chat_json(&raw);
                    st.save(&cache_path);
                    cj
                } else {
                    None
                };
                send_ui(&emit, "avatarUpdate", json!({ "jid": raw, "url": "" }));
                if let Some(cj) = cj { send_ui(&emit, "chatUpsert", cj); }
            } else {
                fetch_and_store_avatar(&client, &store, &cache_path, &emit, &avatar_attempted, &raw, is_group, true).await;
            }
        }
        Event::HistorySync(hs) => {
            if let Some(decoded) = hs.get() {
                let mut changed = false;
                if let Ok(mut st) = store.lock() {
                    // Mapeamentos LID ↔ PN enviados no HistorySync
                    for map in &decoded.phone_number_to_lid_mappings {
                        if let (Some(pn), Some(lid)) = (map.pn_jid.as_deref(), map.lid_jid.as_deref()) {
                            st.register_lid_pair(lid, pn);
                        }
                    }
                    for pn in &decoded.pushnames {
                        if let (Some(id), Some(name)) = (pn.id.as_deref(), pn.pushname.as_deref()) {
                            st.set_contact_name(id, name);
                        }
                    }
                    for conv in &decoded.conversations {
                        if conv.id.is_empty() {
                            continue;
                        }
                        if let (Some(pn), Some(lid)) = (conv.pn_jid.as_deref(), conv.lid_jid.as_deref()) {
                            st.register_lid_pair(lid, pn);
                        }
                        if let Some(pn) = conv.pn_jid.as_deref() {
                            st.register_lid_pair(&conv.id, pn);
                        }
                        if let Some(lid) = conv.lid_jid.as_deref() {
                            st.register_lid_pair(lid, &conv.id);
                        }
                        let chat_jid = st.canonical_jid(&conv.id);
                        if should_ignore_jid(&chat_jid) {
                            continue;
                        }
                        let is_group = chat_jid.ends_with("@g.us");
                        let conv_name = conv
                            .name
                            .as_deref()
                            .or(conv.display_name.as_deref())
                            .or(conv.username.as_deref());
                        {
                            let c = st.ensure_chat(&chat_jid, conv_name, is_group);
                            if let Some(u) = conv.unread_count {
                                c.unread = c.unread.max(u);
                            }
                            if let Some(ts) = conv.conversation_timestamp {
                                if ts > c.last_ts { c.last_ts = ts; }
                            }
                            if let Some(pin_val) = conv.pinned {
                                if pin_val > 0 {
                                    c.pinned = true;
                                    c.pin_ts = c.pin_ts.max(pin_val as u64);
                                }
                            }
                            if conv.archived.unwrap_or(false) {
                                c.archived = true;
                            }
                            if conv.mute_end_time.unwrap_or(0) > 0 {
                                c.muted = true;
                            }
                        }
                        changed = true;

                        for hm in &conv.messages {
                            let Some(wmi) = hm.message.as_option() else { continue };
                            let Some(key) = wmi.key.as_option() else { continue };
                            let Some(msg_id) = key.id.clone().filter(|s| !s.is_empty()) else { continue };
                            let Some(raw_msg) = wmi.message.as_option() else { continue };
                            let from_me = key.from_me.unwrap_or(false);
                            let sender = key
                                .participant
                                .clone()
                                .or_else(|| wmi.participant.clone())
                                .unwrap_or_else(|| if from_me { st.me_jid.clone() } else { chat_jid.clone() });
                            let push_name = wmi.push_name.as_deref().unwrap_or("");
                            let sender_name = if from_me {
                                if st.me_name.is_empty() { "Você".into() } else { st.me_name.clone() }
                            } else {
                                st.resolve_name(&sender, push_name)
                            };
                            let ts = wmi.message_timestamp.unwrap_or(0);
                            match parse_wa_message(
                                raw_msg,
                                msg_id,
                                chat_jid.clone(),
                                normalize_jid(&sender),
                                sender_name,
                                from_me,
                                ts,
                            ) {
                                ParsedWaPayload::Message(mut parsed) => {
                                    if let Some(st_val) = wmi.status {
                                        use wa::web_message_info::Status;
                                        parsed.status = match st_val {
                                            Status::Read | Status::Played => 3,
                                            Status::DeliveryAck => 2,
                                            Status::ServerAck => 1,
                                            _ => parsed.status,
                                        };
                                    }
                                    st.upsert_message(parsed, false);
                                }
                                ParsedWaPayload::Reaction { target_id, emoji } => {
                                    st.apply_reaction(&chat_jid, &target_id, &sender, &emoji);
                                }
                                ParsedWaPayload::Revoke { target_id } => {
                                    st.apply_revoke(&chat_jid, &target_id);
                                }
                                ParsedWaPayload::Edit { target_id, new_text } => {
                                    st.apply_edit(&chat_jid, &target_id, &new_text);
                                }
                                ParsedWaPayload::Ignore => {}
                            }
                        }
                    }
                    if changed {
                        st.deduplicate_lid_chats();
                        st.save(&cache_path);
                        let chats = st.sorted_chats_json();
                        send_ui(&emit, "chatsSync", json!({ "chats": chats }));
                    }
                }
            }
        }
        Event::Messages(batch) => {
            let live = matches!(batch.origin, BatchOrigin::Live);
            let mut dirty = false;
            for item in batch.iter() {
                let raw_chat = normalize_jid(&item.info.source.chat.to_string());
                let raw_sender = normalize_jid(&item.info.source.sender.to_string());
                if let Ok(mut st) = store.lock() {
                    if let Some(alt) = item.info.source.sender_alt.as_ref() {
                        st.register_lid_pair(&raw_sender, &alt.to_string());
                    }
                    if let Some(alt) = item.info.source.recipient_alt.as_ref() {
                        st.register_lid_pair(&raw_chat, &alt.to_string());
                    }
                }
                let (chat_jid, sender_jid) = if let Ok(st) = store.lock() {
                    (st.canonical_jid(&raw_chat), st.canonical_jid(&raw_sender))
                } else {
                    (raw_chat, raw_sender)
                };
                if should_ignore_jid(&chat_jid) {
                    continue;
                }
                let from_me = item.info.source.is_from_me;
                let push_name = item.info.push_name.as_str();
                let biz_name = item.info.verified_name.as_ref().and_then(|v| v.name.as_deref()).unwrap_or("");
                let effective_name = if !biz_name.is_empty() { biz_name } else { push_name };
                let ts = item.info.timestamp.as_secs().max(0) as u64;
                let msg_id = item.info.id.to_string();

                let sender_name = if let Ok(mut st) = store.lock() {
                    if !from_me && !effective_name.is_empty() {
                        st.set_contact_name(&sender_jid, effective_name);
                    }
                    if from_me {
                        if st.me_name.is_empty() { "Você".into() } else { st.me_name.clone() }
                    } else {
                        st.resolve_name(&sender_jid, effective_name)
                    }
                } else {
                    effective_name.to_string()
                };

                match parse_wa_message(
                    &item.message,
                    msg_id,
                    chat_jid.clone(),
                    sender_jid.clone(),
                    sender_name,
                    from_me,
                    ts,
                ) {
                    ParsedWaPayload::Message(parsed) => {
                        let (is_new, msg_json, chat_json) = if let Ok(mut st) = store.lock() {
                            let is_new = st.upsert_message(parsed.clone(), !from_me);
                            let mj = parsed.to_ui_json_with(&st);
                            let cj = st.chat_json(&chat_jid);
                            dirty = true;
                            (is_new, mj, cj)
                        } else {
                            (false, Value::Null, None)
                        };
                        if is_new || live {
                            send_ui(
                                &emit,
                                "message",
                                json!({
                                    "msg": msg_json,
                                    "chat": chat_json,
                                    "live": live && !item.info.is_offline,
                                }),
                            );
                        }
                    }
                    ParsedWaPayload::Reaction { target_id, emoji } => {
                        if let Ok(mut st) = store.lock() {
                            if let Some(updated) = st.apply_reaction(&chat_jid, &target_id, &sender_jid, &emoji) {
                                dirty = true;
                                send_ui(&emit, "msgUpdate", updated.to_ui_json_with(&st));
                            }
                        }
                    }
                    ParsedWaPayload::Revoke { target_id } => {
                        if let Ok(mut st) = store.lock() {
                            if let Some(updated) = st.apply_revoke(&chat_jid, &target_id) {
                                let cj = st.chat_json(&chat_jid);
                                dirty = true;
                                send_ui(&emit, "msgUpdate", updated.to_ui_json_with(&st));
                                if let Some(cj) = cj { send_ui(&emit, "chatUpsert", cj); }
                            }
                        }
                    }
                    ParsedWaPayload::Edit { target_id, new_text } => {
                        if let Ok(mut st) = store.lock() {
                            if let Some(updated) = st.apply_edit(&chat_jid, &target_id, &new_text) {
                                let cj = st.chat_json(&chat_jid);
                                dirty = true;
                                send_ui(&emit, "msgUpdate", updated.to_ui_json_with(&st));
                                if let Some(cj) = cj { send_ui(&emit, "chatUpsert", cj); }
                            }
                        }
                    }
                    ParsedWaPayload::Ignore => {}
                }
            }
            if dirty {
                if let Ok(st) = store.lock() {
                    st.save(&cache_path);
                }
            }
        }
        Event::Receipt(r) => {
            let status: u8 = match r.r#type {
                ReceiptType::Read | ReceiptType::ReadSelf | ReceiptType::Played | ReceiptType::PlayedSelf => 3,
                ReceiptType::Delivered => 2,
                _ => 0,
            };
            if status > 0 {
                let raw = normalize_jid(&r.source.chat.to_string());
                let ids: Vec<String> = r.message_ids.iter().map(|id| id.to_string()).collect();
                let (chat_jid, updated) = if let Ok(mut st) = store.lock() {
                    let cj = st.canonical_jid(&raw);
                    let u = st.apply_receipt(&cj, &ids, status);
                    if !u.is_empty() { st.save(&cache_path); }
                    (cj, u)
                } else {
                    (raw, Vec::new())
                };
                if !updated.is_empty() {
                    send_ui(&emit, "receipt", json!({ "jid": chat_jid, "ids": updated, "status": status }));
                }
            }
        }
        Event::ChatPresence(cp) => {
            let raw_chat = normalize_jid(&cp.source.chat.to_string());
            let raw_sender = normalize_jid(&cp.source.sender.to_string());
            let state = match cp.state {
                ChatActivity::Typing => "composing",
                ChatActivity::RecordingAudio => "recording",
                _ => "paused",
            };
            let (chat_jid, sender_jid, name) = store
                .lock()
                .ok()
                .map(|s| {
                    let cj = s.canonical_jid(&raw_chat);
                    let sj = s.canonical_jid(&raw_sender);
                    let n = s.resolve_name(&sj, "");
                    (cj, sj, n)
                })
                .unwrap_or_else(|| (raw_chat, raw_sender, String::new()));
            send_ui(&emit, "typing", json!({ "jid": chat_jid, "sender": sender_jid, "name": name, "state": state }));
        }
        Event::ContactUpdate(cu) => {
            if let Ok(mut st) = store.lock() {
                let mut merged = Vec::new();
                if let Some(lid) = cu.action.lid_jid.as_deref() {
                    st.register_lid_pair(lid, &cu.jid.to_string());
                    merged = st.deduplicate_lid_chats();
                }
                if let Some(name) = cu.action.full_name.as_deref().or(cu.action.first_name.as_deref()) {
                    st.set_saved_contact(&cu.jid.to_string(), name);
                    let key = st.canonical_jid(&cu.jid.to_string());
                    if let Some(cj) = st.chats.get(&key).map(|c| c.to_ui_json_with(&st)) {
                        send_ui(&emit, "chatUpsert", cj);
                    }
                    st.save(&cache_path);
                }
                if !merged.is_empty() {
                    st.save(&cache_path);
                    send_ui(&emit, "chatsSync", json!({ "chats": st.sorted_chats_json() }));
                }
            }
        }
        Event::TemporaryBan(ban) => {
            send_ui(&emit, "error", json!({ "msg": format!("WhatsApp temporariamente restrito: {ban:?}") }));
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
async fn download_media_task(
    client: Arc<Client>,
    store: Arc<Mutex<WaStore>>,
    emit: EventCallback,
    cache_path: PathBuf,
    media_dir: PathBuf,
    downloads_dir: PathBuf,
    jid: String,
    msg_id: String,
    save_to_downloads: bool,
    silent: bool,
) {
    let Some(msg) = store.lock().ok().and_then(|s| s.find_message(&jid, &msg_id)) else {
        send_ui(&emit, "mediaFailed", json!({ "jid": jid, "msgId": msg_id }));
        return;
    };
    let Some(meta) = msg.media.clone() else {
        send_ui(&emit, "mediaFailed", json!({ "jid": jid, "msgId": msg_id }));
        return;
    };

    // 1. Já existe em cache local em disco?
    let cached_bytes = if !meta.local_file.is_empty() {
        std::fs::read(&meta.local_file).ok()
    } else {
        None
    };

    let bytes = if let Some(b) = cached_bytes {
        b
    } else {
        let b64 = &base64::engine::general_purpose::STANDARD;
        let (Ok(mk), Ok(sha), Ok(esha)) = (
            b64.decode(&meta.media_key_b64),
            b64.decode(&meta.file_sha256_b64),
            b64.decode(&meta.file_enc_sha256_b64),
        ) else {
            send_ui(&emit, "mediaFailed", json!({ "jid": jid, "msgId": msg_id }));
            return;
        };

        let mut downloaded = match DownloadParams::encrypted(
            meta.direct_path.clone(),
            &mk,
            &sha,
            &esha,
            meta.size,
            meta.media_type(),
        ) {
            Ok(p) => client.download(&p, DownloadLimits::default()).await.ok(),
            Err(_) => None,
        };

        // 2. Se o CDN rejeitou (ex.: 403/410 de mídia antiga do HistorySync),
        //    solicita automaticamente re-upload ao celular principal (igual ao WA Web)!
        if downloaded.is_none() && mk.len() == 32 {
            if let (Ok(chat_jid), Ok(mid)) = (Jid::from_str(&msg.chat), MessageId::new(&msg.id)) {
                let sender_jid = (!msg.from_me && chat_jid.is_group())
                    .then(|| Jid::from_str(&msg.sender).ok())
                    .flatten();
                if let Ok(target) = MessageRef::new(&chat_jid, mid, sender_jid.as_ref(), msg.from_me) {
                    let mut mk_arr = [0u8; 32];
                    mk_arr.copy_from_slice(&mk);
                    let req = MediaReuploadRequest { target, media_key: &mk_arr };
                    if let Ok(MediaRetryResult::Success { direct_path: new_path, .. }) =
                        client.media_reupload().request(&req).await
                    {
                        if let Ok(mut st) = store.lock() {
                            st.update_media_direct_path(&jid, &msg_id, &new_path);
                            st.save(&cache_path);
                        }
                        if let Ok(rp) = DownloadParams::reupload(
                            new_path,
                            &mk,
                            &sha,
                            meta.size,
                            meta.media_type(),
                        ) {
                            downloaded = client.download(&rp, DownloadLimits::default()).await.ok();
                        }
                    }
                }
            }
        }

        let Some(b) = downloaded else {
            send_ui(&emit, "mediaFailed", json!({ "jid": jid, "msgId": msg_id, "expired": true }));
            if !silent {
                send_ui(&emit, "error", json!({ "msg": "Mídia expirada no servidor — verifique se o celular está online e tente novamente." }));
            }
            return;
        };

        let _ = std::fs::create_dir_all(&media_dir);
        let ext = ext_for_mime(&meta.mime, &meta.filename);
        let safe_id: String = msg_id
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        let local_path = media_dir.join(format!("{safe_id}.{ext}"));
        if std::fs::write(&local_path, &b).is_ok() {
            if let Ok(mut st) = store.lock() {
                st.set_media_local_file(&jid, &msg_id, &local_path);
                st.save(&cache_path);
            }
        }
        b
    };

    if save_to_downloads {
        let _ = std::fs::create_dir_all(&downloads_dir);
        let name = if !meta.filename.is_empty() {
            meta.filename.clone()
        } else {
            format!("whatsapp_{}.{}", msg_id, ext_for_mime(&meta.mime, ""))
        };
        let out_path = downloads_dir.join(sanitize_filename(&name));
        if std::fs::write(&out_path, &bytes).is_ok() {
            send_ui(&emit, "savedFile", json!({
                "msgId": msg_id,
                "path": out_path.to_string_lossy().to_string(),
                "filename": name,
            }));
        }
    } else if bytes.len() <= 24 * 1024 * 1024 {
        let data_url = format!(
            "data:{};base64,{}",
            if meta.mime.is_empty() { "application/octet-stream" } else { &meta.mime },
            base64::engine::general_purpose::STANDARD.encode(&bytes)
        );
        send_ui(&emit, "mediaReady", json!({
            "jid": jid,
            "msgId": msg_id,
            "kind": meta.kind,
            "mime": meta.mime,
            "filename": meta.filename,
            "dataUrl": data_url,
        }));
    } else {
        send_ui(&emit, "mediaFailed", json!({ "jid": jid, "msgId": msg_id }));
        if !silent {
            send_ui(&emit, "error", json!({ "msg": "Arquivo muito grande para prévia — clique com o botão salvar." }));
        }
    }
}

fn ext_for_mime(mime: &str, filename: &str) -> String {
    if let Some((_, ext)) = filename.rsplit_once('.') {
        let clean: String = ext.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect();
        if !clean.is_empty() {
            return clean.to_lowercase();
        }
    }
    let m = mime.split(';').next().unwrap_or("").trim().to_lowercase();
    match m.as_str() {
        "image/jpeg" | "image/jpg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "audio/ogg" => "ogg",
        "audio/mpeg" => "mp3",
        "audio/mp4" | "audio/aac" => "m4a",
        "audio/webm" => "webm",
        "video/mp4" => "mp4",
        "application/pdf" => "pdf",
        _ => "bin",
    }
    .to_string()
}

fn sanitize_filename(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') { '_' } else { c })
        .collect();
    if clean.trim().is_empty() { "arquivo_whatsapp.bin".into() } else { clean }
}

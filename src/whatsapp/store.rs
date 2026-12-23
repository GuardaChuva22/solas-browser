//! Cache local compacto de conversas, mensagens, contatos, mapeamento LID↔PN, recibos,
//! figurinhas, enquetes, eventos, mensagens fixadas e avatares do WhatsApp (V2).

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use whatsapp_rust::download::MediaType;
use whatsapp_rust::prelude::MessageExt;
use whatsapp_rust::waproto::whatsapp as wa;

const MAX_CHATS: usize = 350;
const MAX_MSGS_PER_CHAT: usize = 250;
const MAX_STICKERS: usize = 120;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaReaction {
    pub sender: String,
    pub emoji: String,
    #[serde(default)]
    pub ts: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaQuote {
    pub id: String,
    pub sender: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaParticipant {
    pub jid: String,
    pub name: String,
    pub admin: bool,
    pub super_admin: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WaMsgReceipt {
    pub jid: String,
    #[serde(default)]
    pub delivered_ts: u64,
    #[serde(default)]
    pub read_ts: u64,
    #[serde(default)]
    pub played_ts: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaPinnedMsg {
    pub msg_id: String,
    #[serde(default)]
    pub pinned_by: String,
    #[serde(default)]
    pub pinned_ts: u64,
    #[serde(default)]
    pub expires_ts: u64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WaPollData {
    pub name: String,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub selectable_count: u32,
    #[serde(default)]
    pub secret_b64: String,
    /// voter canonical JID -> selected option names
    #[serde(default)]
    pub votes: HashMap<String, Vec<String>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WaEventData {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub start_time: i64,
    #[serde(default)]
    pub end_time: i64,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub join_link: String,
    #[serde(default)]
    pub canceled: bool,
    #[serde(default)]
    pub secret_b64: String,
    /// responder canonical JID -> "going" | "not_going" | "maybe"
    #[serde(default)]
    pub rsvps: HashMap<String, String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WaContactCard {
    pub display_name: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub vcard: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WaPixData {
    pub key: String,
    #[serde(default)]
    pub key_type: String,
    #[serde(default)]
    pub merchant_name: String,
    #[serde(default)]
    pub amount: String,
    #[serde(default)]
    pub reference: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WaStickerItem {
    pub hash: String,
    #[serde(default)]
    pub mime: String,
    #[serde(default)]
    pub direct_path: String,
    #[serde(default)]
    pub media_key_b64: String,
    #[serde(default)]
    pub file_sha256_b64: String,
    #[serde(default)]
    pub file_enc_sha256_b64: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub local_file: String,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default)]
    pub ts: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaMediaMeta {
    pub kind: String, // "image" | "audio" | "video" | "document" | "sticker"
    pub mime: String,
    #[serde(default)]
    pub filename: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub duration: u32,
    #[serde(default)]
    pub ptt: bool,
    #[serde(default)]
    pub waveform: Vec<u8>,
    #[serde(default)]
    pub thumb_b64: String,
    #[serde(default)]
    pub direct_path: String,
    #[serde(default)]
    pub media_key_b64: String,
    #[serde(default)]
    pub file_sha256_b64: String,
    #[serde(default)]
    pub file_enc_sha256_b64: String,
    #[serde(default)]
    pub local_file: String,
    #[serde(default)]
    pub view_once: bool,
    #[serde(default)]
    pub view_once_opened: bool,
}

impl WaMediaMeta {
    pub fn media_type(&self) -> MediaType {
        match self.kind.as_str() {
            "image" => MediaType::Image,
            "audio" => MediaType::Audio,
            "video" => MediaType::Video,
            "sticker" => MediaType::Sticker,
            _ => MediaType::Document,
        }
    }

    pub fn to_ui_json(&self) -> Value {
        json!({
            "kind": self.kind,
            "mime": self.mime,
            "filename": self.filename,
            "size": self.size,
            "duration": self.duration,
            "ptt": self.ptt,
            "waveform": self.waveform,
            "thumb": if self.thumb_b64.is_empty() || self.view_once { Value::Null } else { Value::String(format!("data:image/jpeg;base64,{}", self.thumb_b64)) },
            "canDownload": !self.direct_path.is_empty() && !self.media_key_b64.is_empty(),
            "downloaded": !self.local_file.is_empty(),
            "viewOnce": self.view_once,
            "viewOnceOpened": self.view_once_opened,
            "fileHash": self.file_sha256_b64,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaMessage {
    pub id: String,
    pub chat: String,
    pub sender: String,
    #[serde(default)]
    pub sender_name: String,
    pub from_me: bool,
    pub ts: u64,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub kind: String, // text | image | audio | video | document | sticker | poll | event | contact | pix | location
    #[serde(default)]
    pub status: u8, // 0=pending, 1=server, 2=delivered, 3=read
    #[serde(default)]
    pub deleted: bool,
    #[serde(default)]
    pub edited: bool,
    #[serde(default)]
    pub starred: bool,
    #[serde(default)]
    pub forwarded: bool,
    #[serde(default)]
    pub mentions: Vec<String>,
    #[serde(default)]
    pub quote: Option<WaQuote>,
    #[serde(default)]
    pub media: Option<WaMediaMeta>,
    #[serde(default)]
    pub reactions: Vec<WaReaction>,
    #[serde(default)]
    pub receipts: Vec<WaMsgReceipt>,
    #[serde(default)]
    pub poll: Option<WaPollData>,
    #[serde(default)]
    pub event: Option<WaEventData>,
    #[serde(default)]
    pub contact: Option<WaContactCard>,
    #[serde(default)]
    pub pix: Option<WaPixData>,
}

impl WaMessage {
    pub fn to_ui_json_with(&self, store: &WaStore) -> Value {
        let sender_canon = store.canonical_jid(&self.sender);
        let resolved_sender_name = if self.from_me {
            if store.me_name.is_empty() { "Você".into() } else { store.me_name.clone() }
        } else {
            store.resolve_name(&sender_canon, &self.sender_name)
        };
        let sender_avatar = store.avatar_for(&sender_canon);
        let quote_val = self.quote.as_ref().map(|q| {
            let mut q_sender = store.canonical_jid(&q.sender);
            // Se o quote veio sem participant (comum em algumas respostas 1:1), tenta achar a mensagem original
            if q_sender.is_empty() {
                if let Some(orig) = store.find_message(&self.chat, &q.id) {
                    q_sender = if orig.from_me { store.me_jid.clone() } else { store.canonical_jid(&orig.sender) };
                }
            }
            let raw_q = normalize_jid(&q.sender);
            let is_me_quote = (!store.me_jid.is_empty() && q_sender == store.me_jid)
                || (!store.me_lid.is_empty() && (q_sender == store.me_lid || raw_q == store.me_lid));
            let q_name = if is_me_quote {
                "Você".into()
            } else if q_sender.is_empty() {
                String::new()
            } else {
                store.resolve_name(&q_sender, "")
            };
            json!({
                "id": q.id,
                "sender": q_sender,
                "senderName": q_name,
                "text": q.text,
            })
        });
        let mentions_map = store.resolve_mentions_for_text(&self.text, &self.mentions);

        let poll_val = self.poll.as_ref().map(|p| {
            let mut counts: HashMap<&str, Vec<Value>> = HashMap::new();
            for opt in &p.options {
                counts.insert(opt.as_str(), Vec::new());
            }
            let mut my_votes: Vec<String> = Vec::new();
            for (voter, opts) in &p.votes {
                let vc = store.canonical_jid(voter);
                let is_me = (!store.me_jid.is_empty() && vc == store.me_jid)
                    || (!store.me_lid.is_empty() && vc == store.me_lid);
                if is_me {
                    my_votes = opts.clone();
                }
                let vname = if is_me { "Você".into() } else { store.resolve_name(&vc, "") };
                for o in opts {
                    counts.entry(o.as_str()).or_default().push(json!({
                        "jid": vc,
                        "name": vname,
                    }));
                }
            }
            let options_json: Vec<Value> = p
                .options
                .iter()
                .map(|o| {
                    let voters = counts.remove(o.as_str()).unwrap_or_default();
                    json!({
                        "name": o,
                        "count": voters.len(),
                        "voters": voters,
                        "voted": my_votes.iter().any(|mv| mv == o),
                    })
                })
                .collect();
            json!({
                "name": p.name,
                "selectableCount": p.selectable_count,
                "options": options_json,
                "totalVoters": p.votes.values().filter(|v| !v.is_empty()).count(),
                "canVote": !p.secret_b64.is_empty(),
            })
        });

        let event_val = self.event.as_ref().map(|e| {
            let mut going = Vec::new();
            let mut maybe = Vec::new();
            let mut not_going = Vec::new();
            let mut my_rsvp = String::new();
            for (jid, st) in &e.rsvps {
                let jc = store.canonical_jid(jid);
                let is_me = (!store.me_jid.is_empty() && jc == store.me_jid)
                    || (!store.me_lid.is_empty() && jc == store.me_lid);
                if is_me {
                    my_rsvp = st.clone();
                }
                let item = json!({
                    "jid": jc,
                    "name": if is_me { "Você".into() } else { store.resolve_name(&jc, "") },
                });
                match st.as_str() {
                    "going" => going.push(item),
                    "maybe" => maybe.push(item),
                    "not_going" => not_going.push(item),
                    _ => {}
                }
            }
            json!({
                "name": e.name,
                "description": e.description,
                "startTime": e.start_time,
                "endTime": e.end_time,
                "location": e.location,
                "joinLink": e.join_link,
                "canceled": e.canceled,
                "going": going,
                "maybe": maybe,
                "notGoing": not_going,
                "myRsvp": my_rsvp,
                "canRespond": !e.secret_b64.is_empty(),
            })
        });

        let contact_val = self.contact.as_ref().map(|c| {
            json!({
                "displayName": c.display_name,
                "phone": c.phone,
            })
        });

        let pix_val = self.pix.as_ref().map(|p| {
            json!({
                "key": p.key,
                "keyType": p.key_type,
                "merchantName": p.merchant_name,
                "amount": p.amount,
                "reference": p.reference,
            })
        });

        let read_count = self.receipts.iter().filter(|r| r.read_ts > 0 || r.played_ts > 0).count();
        let delivered_count = self.receipts.iter().filter(|r| r.delivered_ts > 0 || r.read_ts > 0 || r.played_ts > 0).count();

        json!({
            "id": self.id,
            "chat": self.chat,
            "sender": sender_canon,
            "senderName": resolved_sender_name,
            "senderAvatar": sender_avatar,
            "fromMe": self.from_me,
            "ts": self.ts,
            "text": self.text,
            "mentions": mentions_map,
            "kind": self.kind,
            "status": self.status,
            "deleted": self.deleted,
            "edited": self.edited,
            "starred": self.starred,
            "forwarded": self.forwarded,
            "quote": quote_val,
            "media": self.media.as_ref().map(|m| m.to_ui_json()),
            "reactions": self.reactions.iter().map(|r| {
                let rc = store.canonical_jid(&r.sender);
                let is_me = (!store.me_jid.is_empty() && rc == store.me_jid)
                    || (!store.me_lid.is_empty() && rc == store.me_lid);
                json!({
                    "sender": rc,
                    "senderName": if is_me { "Você".into() } else { store.resolve_name(&rc, "") },
                    "senderAvatar": store.avatar_for(&rc),
                    "emoji": r.emoji,
                    "ts": r.ts,
                    "isMe": is_me,
                })
            }).collect::<Vec<_>>(),
            "readCount": read_count,
            "deliveredCount": delivered_count,
            "poll": poll_val,
            "event": event_val,
            "contact": contact_val,
            "pix": pix_val,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaChat {
    pub jid: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub is_group: bool,
    #[serde(default)]
    pub unread: u32,
    #[serde(default)]
    pub last_ts: u64,
    #[serde(default)]
    pub last_preview: String,
    #[serde(default)]
    pub last_from_me: bool,
    #[serde(default)]
    pub last_status: u8,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub pin_ts: u64,
    #[serde(default)]
    pub muted: bool,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub avatar: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub participants: Vec<WaParticipant>,
    #[serde(default)]
    pub pinned_messages: Vec<WaPinnedMsg>,
}

impl WaChat {
    pub fn to_ui_json_with(&self, store: &WaStore) -> Value {
        let name = if self.is_group {
            if !self.name.trim().is_empty() { self.name.clone() } else { format_jid_fallback(&self.jid) }
        } else {
            store.resolve_name(&self.jid, &self.name)
        };
        let avatar = if !self.avatar.is_empty() {
            self.avatar.clone()
        } else {
            store.avatar_for(&self.jid)
        };
        let preview = store.resolve_mentions_in_preview(&self.last_preview);
        let now = now_secs_local();
        let pinned_msgs: Vec<Value> = self
            .pinned_messages
            .iter()
            .filter(|pm| pm.expires_ts == 0 || pm.expires_ts > now)
            .map(|pm| {
                let found = store.find_message(&self.jid, &pm.msg_id);
                let text = found
                    .as_ref()
                    .map(|m| preview_for_message(m))
                    .unwrap_or_else(|| "Mensagem fixada".into());
                let sender_name = found
                    .as_ref()
                    .map(|m| {
                        if m.from_me {
                            "Você".into()
                        } else {
                            store.resolve_name(&m.sender, &m.sender_name)
                        }
                    })
                    .unwrap_or_default();
                let pinned_by = if pm.pinned_by.is_empty() {
                    String::new()
                } else if pm.pinned_by == store.me_jid || pm.pinned_by == store.me_lid {
                    "Você".into()
                } else {
                    store.resolve_name(&pm.pinned_by, "")
                };
                json!({
                    "msgId": pm.msg_id,
                    "text": store.resolve_mentions_in_preview(&text),
                    "senderName": sender_name,
                    "pinnedBy": pinned_by,
                    "pinnedTs": pm.pinned_ts,
                    "expiresTs": pm.expires_ts,
                })
            })
            .collect();
        let starred_count = store
            .messages
            .get(&self.jid)
            .map(|l| l.iter().filter(|m| m.starred && !m.deleted).count())
            .unwrap_or(0);
        json!({
            "jid": self.jid,
            "name": name,
            "isGroup": self.is_group,
            "unread": self.unread,
            "lastTs": self.last_ts,
            "lastPreview": preview,
            "lastFromMe": self.last_from_me,
            "lastStatus": self.last_status,
            "pinned": self.pinned,
            "pinTs": self.pin_ts,
            "muted": self.muted,
            "archived": self.archived,
            "avatar": avatar,
            "description": self.description,
            "participantCount": self.participants.len(),
            "pinnedMessages": pinned_msgs,
            "starredCount": starred_count,
        })
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WaStore {
    #[serde(default)]
    pub me_jid: String,
    #[serde(default)]
    pub me_lid: String,
    #[serde(default)]
    pub me_name: String,
    /// Contatos salvos da agenda (maior prioridade — AppState ContactUpdate).
    #[serde(default)]
    pub saved_contacts: HashMap<String, String>,
    /// Push names / nomes descobertos de contatos (menor prioridade que agenda).
    #[serde(default)]
    pub contacts: HashMap<String, String>,
    /// Avatares por JID canônico (compartilhados entre DMs e membros de grupo).
    #[serde(default)]
    pub avatars: HashMap<String, String>,
    /// Mapeamento LID -> PN (`12345@lid` -> `5511999998888@s.whatsapp.net`).
    #[serde(default)]
    pub lid_to_pn: HashMap<String, String>,
    #[serde(default)]
    pub chats: HashMap<String, WaChat>,
    #[serde(default)]
    pub messages: HashMap<String, Vec<WaMessage>>,
    /// Índice de mensagens favoritadas (chat_jid -> msg_ids) para sobreviver à ordem de sync.
    #[serde(default)]
    pub starred_index: HashMap<String, Vec<String>>,
    /// Figurinhas favoritas e recentes (hash -> item).
    #[serde(default)]
    pub stickers: HashMap<String, WaStickerItem>,
}

fn now_secs_local() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Gera variante brasileira com/sem 9º dígito (`55DD9XXXXXXXX` ↔ `55DDXXXXXXXX`) para
/// resolver contatos salvos na agenda cujo número tem ou não o 9 adicional.
pub fn br_ninth_digit_variant(jid: &str) -> Option<String> {
    let (user, domain) = jid.split_once('@')?;
    if domain != "s.whatsapp.net" {
        return None;
    }
    if !user.starts_with("55") || !user.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    if user.len() == 13 && user.as_bytes()[4] == b'9' {
        // Remove 9º dígito
        Some(format!("{}{}@s.whatsapp.net", &user[..4], &user[5..]))
    } else if user.len() == 12 {
        // Adiciona 9º dígito (celulares normalmente começam com 6-9)
        let first_local = user.as_bytes()[4];
        if (b'6'..=b'9').contains(&first_local) {
            Some(format!("{}9{}@s.whatsapp.net", &user[..4], &user[4..]))
        } else {
            None
        }
    } else {
        None
    }
}

impl WaStore {
    pub fn load(path: &Path) -> Self {
        let Ok(bytes) = std::fs::read(path) else {
            return Self::default();
        };
        let mut s: Self = serde_json::from_slice(&bytes).unwrap_or_default();
        for c in s.chats.values() {
            if !c.avatar.is_empty() {
                s.avatars.entry(c.jid.clone()).or_insert_with(|| c.avatar.clone());
            }
        }
        // Reconstrói starred_index com quaisquer mensagens já marcadas como starred
        for (cjid, list) in &s.messages {
            for m in list {
                if m.starred {
                    let e = s.starred_index.entry(cjid.clone()).or_default();
                    if !e.contains(&m.id) {
                        e.push(m.id.clone());
                    }
                }
            }
        }
        s.deduplicate_lid_chats();
        s
    }

    pub fn save(&self, path: &Path) {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(bytes) = serde_json::to_vec(self) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, &bytes).is_ok() {
                let _ = std::fs::rename(&tmp, path);
            }
        }
    }

    pub fn clear(&mut self, cache_path: &Path, media_dir: &Path) {
        *self = Self::default();
        let _ = std::fs::remove_file(cache_path);
        let _ = std::fs::remove_dir_all(media_dir);
    }

    pub fn register_lid_pair(&mut self, a: &str, b: &str) {
        let na = normalize_jid(a);
        let nb = normalize_jid(b);
        let (lid, pn) = if na.ends_with("@lid") && nb.ends_with("@s.whatsapp.net") {
            (na, nb)
        } else if nb.ends_with("@lid") && na.ends_with("@s.whatsapp.net") {
            (nb, na)
        } else {
            return;
        };
        self.lid_to_pn.insert(lid.clone(), pn.clone());

        if let Some(n) = self.saved_contacts.get(&lid).cloned() {
            self.saved_contacts.entry(pn.clone()).or_insert(n);
        } else if let Some(n) = self.saved_contacts.get(&pn).cloned() {
            self.saved_contacts.entry(lid.clone()).or_insert(n);
        } else if let Some(alt) = br_ninth_digit_variant(&pn) {
            if let Some(n) = self.saved_contacts.get(&alt).cloned() {
                self.saved_contacts.entry(pn.clone()).or_insert(n.clone());
                self.saved_contacts.entry(lid.clone()).or_insert(n);
            }
        }
        if let Some(n) = self.contacts.get(&lid).cloned() {
            self.contacts.entry(pn.clone()).or_insert(n);
        } else if let Some(n) = self.contacts.get(&pn).cloned() {
            self.contacts.entry(lid.clone()).or_insert(n);
        }
        if let Some(av) = self.avatars.get(&lid).cloned() {
            self.avatars.entry(pn.clone()).or_insert(av);
        } else if let Some(av) = self.avatars.get(&pn).cloned() {
            self.avatars.entry(lid.clone()).or_insert(av);
        }

        if let Some(lid_chat) = self.chats.remove(&lid) {
            let hint = (!lid_chat.name.is_empty() && !looks_like_raw_id(&lid_chat.name))
                .then_some(lid_chat.name.as_str());
            let target = self.ensure_chat(&pn, hint, false);
            target.pinned |= lid_chat.pinned;
            target.pin_ts = target.pin_ts.max(lid_chat.pin_ts);
            target.muted |= lid_chat.muted;
            target.archived |= lid_chat.archived;
            target.unread = target.unread.max(lid_chat.unread);
            if target.avatar.is_empty() && !lid_chat.avatar.is_empty() {
                target.avatar = lid_chat.avatar;
            }
            for pm in lid_chat.pinned_messages {
                if !target.pinned_messages.iter().any(|x| x.msg_id == pm.msg_id) {
                    target.pinned_messages.push(pm);
                }
            }
            if lid_chat.last_ts > target.last_ts {
                target.last_ts = lid_chat.last_ts;
                target.last_preview = lid_chat.last_preview;
                target.last_from_me = lid_chat.last_from_me;
                target.last_status = lid_chat.last_status;
            }
            if let Some(lid_msgs) = self.messages.remove(&lid) {
                let dst = self.messages.entry(pn.clone()).or_default();
                for mut m in lid_msgs {
                    m.chat = pn.clone();
                    if !dst.iter().any(|x| x.id == m.id) {
                        dst.push(m);
                    }
                }
                dst.sort_by_key(|m| m.ts);
                if dst.len() > MAX_MSGS_PER_CHAT {
                    let drop_n = dst.len() - MAX_MSGS_PER_CHAT;
                    dst.drain(0..drop_n);
                }
            }
            if let Some(lid_stars) = self.starred_index.remove(&lid) {
                let dst = self.starred_index.entry(pn.clone()).or_default();
                for sid in lid_stars {
                    if !dst.contains(&sid) {
                        dst.push(sid);
                    }
                }
            }
        }
    }

    pub fn deduplicate_lid_chats(&mut self) -> Vec<(String, String)> {
        let mut pairs: Vec<(String, String)> = Vec::new();
        let lid_chats: Vec<String> = self
            .chats
            .keys()
            .filter(|k| k.ends_with("@lid"))
            .cloned()
            .collect();
        for lid in &lid_chats {
            if let Some(pn) = self.lid_to_pn.get(lid).cloned() {
                pairs.push((lid.clone(), pn));
            }
        }

        let pn_chats: Vec<(String, u64, String)> = self
            .chats
            .values()
            .filter(|c| c.jid.ends_with("@s.whatsapp.net"))
            .map(|c| (c.jid.clone(), c.last_ts, c.last_preview.clone()))
            .collect();

        for lid in &lid_chats {
            if pairs.iter().any(|(l, _)| l == lid) {
                continue;
            }
            let Some(lc) = self.chats.get(lid) else { continue };
            let lid_msg_ids: HashSet<&str> = self
                .messages
                .get(lid)
                .map(|v| v.iter().map(|m| m.id.as_str()).collect())
                .unwrap_or_default();

            let mut matched_pn: Option<String> = None;
            for (pn_jid, pn_ts, pn_prev) in &pn_chats {
                let shares_msg = !lid_msg_ids.is_empty()
                    && self
                        .messages
                        .get(pn_jid)
                        .is_some_and(|v| v.iter().any(|m| lid_msg_ids.contains(m.id.as_str())));
                let shares_tail = lc.last_ts > 0
                    && lc.last_ts == *pn_ts
                    && !lc.last_preview.is_empty()
                    && lc.last_preview == *pn_prev;
                if shares_msg || shares_tail {
                    matched_pn = Some(pn_jid.clone());
                    break;
                }
            }
            if let Some(pn) = matched_pn {
                pairs.push((lid.clone(), pn));
            }
        }

        let mut merged = Vec::new();
        for (lid, pn) in pairs {
            if self.chats.contains_key(&lid) {
                self.register_lid_pair(&lid, &pn);
                merged.push((lid, pn));
            }
        }
        merged
    }

    pub fn canonical_jid(&self, raw: &str) -> String {
        let key = normalize_jid(raw);
        if key.ends_with("@lid") {
            if let Some(pn) = self.lid_to_pn.get(&key) {
                return pn.clone();
            }
        }
        key
    }

    pub fn is_me_jid(&self, jid: &str) -> bool {
        let norm = normalize_jid(jid);
        let canon = self.canonical_jid(&norm);
        (!self.me_jid.is_empty() && (canon == self.me_jid || norm == self.me_jid))
            || (!self.me_lid.is_empty() && (canon == self.me_lid || norm == self.me_lid))
    }

    pub fn set_saved_contact(&mut self, jid: &str, name: &str) {
        let n = name.trim();
        if jid.is_empty() || n.is_empty() || looks_like_raw_id(n) {
            return;
        }
        let canon = self.canonical_jid(jid);
        let raw = normalize_jid(jid);
        self.saved_contacts.insert(canon.clone(), n.to_string());
        if raw != canon {
            self.saved_contacts.insert(raw, n.to_string());
        }
        if let Some(alt) = br_ninth_digit_variant(&canon) {
            self.saved_contacts.entry(alt).or_insert_with(|| n.to_string());
        }
        if let Some(c) = self.chats.get_mut(&canon) {
            if !c.is_group {
                c.name = n.to_string();
            }
        }
        // Também propaga para qualquer LID mapeado para este PN
        let mapped_lids: Vec<String> = self
            .lid_to_pn
            .iter()
            .filter(|(_, pn)| *pn == &canon)
            .map(|(lid, _)| lid.clone())
            .collect();
        for lid in mapped_lids {
            self.saved_contacts.insert(lid, n.to_string());
        }
    }

    pub fn set_contact_name(&mut self, jid: &str, name: &str) {
        let n = name.trim();
        if jid.is_empty() || n.is_empty() || looks_like_raw_id(n) {
            return;
        }
        let canon = self.canonical_jid(jid);
        let raw = normalize_jid(jid);
        self.contacts.insert(canon.clone(), n.to_string());
        if raw != canon {
            self.contacts.insert(raw, n.to_string());
        }
        let has_saved = self.has_saved_contact(&canon);
        if let Some(c) = self.chats.get_mut(&canon) {
            if !c.is_group && !has_saved {
                c.name = n.to_string();
            }
        }
    }

    fn lookup_saved_contact(&self, canon: &str, raw: &str) -> Option<&String> {
        if let Some(n) = self.saved_contacts.get(canon).filter(|s| !s.trim().is_empty()) {
            return Some(n);
        }
        if raw != canon {
            if let Some(n) = self.saved_contacts.get(raw).filter(|s| !s.trim().is_empty()) {
                return Some(n);
            }
        }
        if let Some(alt) = br_ninth_digit_variant(canon) {
            if let Some(n) = self.saved_contacts.get(&alt).filter(|s| !s.trim().is_empty()) {
                return Some(n);
            }
        }
        None
    }

    fn has_saved_contact(&self, jid: &str) -> bool {
        let canon = self.canonical_jid(jid);
        let raw = normalize_jid(jid);
        self.lookup_saved_contact(&canon, &raw).is_some()
    }

    pub fn set_avatar(&mut self, jid: &str, url: &str) {
        let canon = self.canonical_jid(jid);
        let raw = normalize_jid(jid);
        if url.is_empty() {
            self.avatars.remove(&canon);
            self.avatars.remove(&raw);
            if let Some(c) = self.chats.get_mut(&canon) {
                c.avatar.clear();
            }
        } else {
            self.avatars.insert(canon.clone(), url.to_string());
            if raw != canon {
                self.avatars.insert(raw, url.to_string());
            }
            if let Some(c) = self.chats.get_mut(&canon) {
                c.avatar = url.to_string();
            }
        }
    }

    pub fn avatar_for(&self, jid: &str) -> String {
        let canon = self.canonical_jid(jid);
        let raw = normalize_jid(jid);
        self.avatars
            .get(&canon)
            .or_else(|| self.avatars.get(&raw))
            .or_else(|| self.chats.get(&canon).map(|c| &c.avatar).filter(|s| !s.is_empty()))
            .cloned()
            .unwrap_or_default()
    }

    /// Resolve o melhor nome legível possível:
    /// 1) Agenda salva (`saved_contacts`, com fallback de 9º dígito BR e LID↔PN)
    /// 2) Push name (`contacts`)
    /// 3) `fallback_push` (desde que não seja um ID/número cru)
    /// 4) Nome do chat (se não for ID cru)
    /// 5) Telefone formatado (apenas para `@s.whatsapp.net`) ou "Usuário · XXXX" para LID sem resolução.
    pub fn resolve_name(&self, jid: &str, fallback_push: &str) -> String {
        let canon = self.canonical_jid(jid);
        let raw = normalize_jid(jid);

        if let Some(n) = self.lookup_saved_contact(&canon, &raw) {
            return n.clone();
        }
        if let Some(n) = self.contacts.get(&canon).or_else(|| self.contacts.get(&raw)) {
            if !n.trim().is_empty() && !looks_like_raw_id(n) {
                return n.clone();
            }
        }
        if let Some(alt) = br_ninth_digit_variant(&canon) {
            if let Some(n) = self.contacts.get(&alt) {
                if !n.trim().is_empty() && !looks_like_raw_id(n) {
                    return n.clone();
                }
            }
        }
        let fb = fallback_push.trim();
        if !fb.is_empty() && !looks_like_raw_id(fb) {
            return fb.to_string();
        }
        if let Some(c) = self.chats.get(&canon) {
            if !c.is_group && !c.name.trim().is_empty() && !looks_like_raw_id(&c.name) {
                return c.name.clone();
            }
        }
        format_jid_fallback(&canon)
    }

    pub fn ensure_chat(&mut self, jid: &str, name_hint: Option<&str>, is_group: bool) -> &mut WaChat {
        let key = self.canonical_jid(jid);
        let existing_name = if is_group || key.ends_with("@g.us") {
            None
        } else {
            self.lookup_saved_contact(&key, &key)
                .or_else(|| self.contacts.get(&key))
                .cloned()
        };
        let existing_av = self.avatars.get(&key).cloned().unwrap_or_default();
        let entry = self.chats.entry(key.clone()).or_insert_with(|| WaChat {
            jid: key.clone(),
            name: existing_name.unwrap_or_default(),
            is_group: is_group || key.ends_with("@g.us"),
            unread: 0,
            last_ts: 0,
            last_preview: String::new(),
            last_from_me: false,
            last_status: 0,
            pinned: false,
            pin_ts: 0,
            muted: false,
            archived: false,
            avatar: existing_av,
            description: String::new(),
            participants: Vec::new(),
            pinned_messages: Vec::new(),
        });
        if is_group {
            entry.is_group = true;
        }
        if let Some(n) = name_hint {
            let trimmed = n.trim();
            if !trimmed.is_empty() && !looks_like_raw_id(trimmed) && (entry.name.is_empty() || entry.is_group) {
                entry.name = trimmed.to_string();
            }
        }
        entry
    }

    pub fn upsert_message(&mut self, mut msg: WaMessage, bump_unread: bool) -> bool {
        let chat_key = self.canonical_jid(&msg.chat);
        if should_ignore_jid(&chat_key) {
            return false;
        }
        msg.chat = chat_key.clone();
        msg.sender = self.canonical_jid(&msg.sender);
        let is_group = chat_key.ends_with("@g.us");

        // Aplica estrela pendente do starred_index (caso StarUpdate chegou antes do HistorySync)
        if !msg.starred {
            if let Some(sids) = self.starred_index.get(&chat_key) {
                if sids.iter().any(|id| id == &msg.id) {
                    msg.starred = true;
                }
            }
        } else {
            let sids = self.starred_index.entry(chat_key.clone()).or_default();
            if !sids.contains(&msg.id) {
                sids.push(msg.id.clone());
            }
        }

        // Registra figurinhas recebidas/enviadas no acervo de figurinhas recentes
        if msg.kind == "sticker" {
            if let Some(md) = &msg.media {
                if !md.file_sha256_b64.is_empty() && !md.direct_path.is_empty() {
                    self.upsert_sticker_from_media(md, msg.ts, false);
                }
            }
        }

        if !msg.from_me && !msg.sender_name.is_empty() && !looks_like_raw_id(&msg.sender_name) {
            self.contacts
                .entry(msg.sender.clone())
                .or_insert_with(|| msg.sender_name.clone());
        } else if looks_like_raw_id(&msg.sender_name) {
            msg.sender_name.clear();
        }

        let list = self.messages.entry(chat_key.clone()).or_default();
        let is_new = if let Some(existing) = list.iter_mut().find(|m| m.id == msg.id) {
            existing.status = existing.status.max(msg.status);
            if !msg.text.is_empty() { existing.text = msg.text.clone(); }
            if msg.deleted { existing.deleted = true; }
            if msg.edited { existing.edited = true; }
            if msg.starred { existing.starred = true; }
            if existing.poll.is_none() && msg.poll.is_some() { existing.poll = msg.poll.clone(); }
            if existing.event.is_none() && msg.event.is_some() { existing.event = msg.event.clone(); }
            if existing.contact.is_none() && msg.contact.is_some() { existing.contact = msg.contact.clone(); }
            if existing.pix.is_none() && msg.pix.is_some() { existing.pix = msg.pix.clone(); }
            false
        } else {
            list.push(msg.clone());
            list.sort_by_key(|m| m.ts);
            if list.len() > MAX_MSGS_PER_CHAT {
                let drop_n = list.len() - MAX_MSGS_PER_CHAT;
                list.drain(0..drop_n);
            }
            true
        };

        let name_hint = if !is_group && !msg.from_me && !msg.sender_name.is_empty() {
            Some(msg.sender_name.as_str())
        } else {
            None
        };
        let preview = preview_for_message(&msg);
        let chat = self.ensure_chat(&chat_key, name_hint, is_group);
        if msg.ts >= chat.last_ts {
            chat.last_ts = msg.ts;
            chat.last_preview = preview;
            chat.last_from_me = msg.from_me;
            chat.last_status = msg.status;
        }
        if is_new && bump_unread && !msg.from_me {
            chat.unread = chat.unread.saturating_add(1);
        }

        self.trim_chats();
        is_new
    }

    pub fn upsert_sticker_from_media(&mut self, md: &WaMediaMeta, ts: u64, force_fav: bool) {
        let hash = if !md.file_sha256_b64.is_empty() {
            md.file_sha256_b64.clone()
        } else {
            return;
        };
        let entry = self.stickers.entry(hash.clone()).or_insert_with(|| WaStickerItem {
            hash: hash.clone(),
            mime: if md.mime.is_empty() { "image/webp".into() } else { md.mime.clone() },
            direct_path: md.direct_path.clone(),
            media_key_b64: md.media_key_b64.clone(),
            file_sha256_b64: md.file_sha256_b64.clone(),
            file_enc_sha256_b64: md.file_enc_sha256_b64.clone(),
            size: md.size,
            local_file: md.local_file.clone(),
            favorite: force_fav,
            ts,
        });
        if ts > entry.ts { entry.ts = ts; }
        if force_fav { entry.favorite = true; }
        if entry.direct_path.is_empty() && !md.direct_path.is_empty() {
            entry.direct_path = md.direct_path.clone();
        }
        if entry.media_key_b64.is_empty() && !md.media_key_b64.is_empty() {
            entry.media_key_b64 = md.media_key_b64.clone();
        }
        if entry.file_enc_sha256_b64.is_empty() && !md.file_enc_sha256_b64.is_empty() {
            entry.file_enc_sha256_b64 = md.file_enc_sha256_b64.clone();
        }
        if entry.local_file.is_empty() && !md.local_file.is_empty() {
            entry.local_file = md.local_file.clone();
        }
        self.trim_stickers();
    }

    pub fn trim_stickers(&mut self) {
        if self.stickers.len() <= MAX_STICKERS {
            return;
        }
        let mut keys: Vec<(String, bool, u64)> = self
            .stickers
            .values()
            .map(|s| (s.hash.clone(), s.favorite, s.ts))
            .collect();
        keys.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));
        for (h, _, _) in keys.into_iter().skip(MAX_STICKERS) {
            self.stickers.remove(&h);
        }
    }

    pub fn apply_reaction(&mut self, chat_jid: &str, target_id: &str, sender: &str, emoji: &str, ts: u64) -> Option<WaMessage> {
        let key = self.canonical_jid(chat_jid);
        let sender_key = self.canonical_jid(sender);
        let sender_raw = normalize_jid(sender);
        let is_me = self.is_me_jid(&sender_key);
        let me_jid = self.me_jid.clone();
        let me_lid = self.me_lid.clone();
        let list = self.messages.get_mut(&key)?;
        let msg = list.iter_mut().find(|m| m.id == target_id)?;
        // Deduplica por JID canônico, raw ou identidade própria (evita contagem dupla @lid + @s.whatsapp.net!)
        msg.reactions.retain(|r| {
            let rn = normalize_jid(&r.sender);
            if rn == sender_key || rn == sender_raw { return false; }
            if is_me && ((!me_jid.is_empty() && rn == me_jid) || (!me_lid.is_empty() && rn == me_lid)) {
                return false;
            }
            true
        });
        if !emoji.trim().is_empty() {
            let final_ts = if ts > 0 { ts } else { now_secs_local() };
            msg.reactions.push(WaReaction { sender: sender_key, emoji: emoji.to_string(), ts: final_ts });
        }
        Some(msg.clone())
    }

    pub fn apply_revoke(&mut self, chat_jid: &str, target_id: &str) -> Option<WaMessage> {
        let key = self.canonical_jid(chat_jid);
        let list = self.messages.get_mut(&key)?;
        let msg = list.iter_mut().find(|m| m.id == target_id)?;
        msg.deleted = true;
        msg.text.clear();
        msg.media = None;
        let out = msg.clone();
        if let Some(chat) = self.chats.get_mut(&key) {
            chat.pinned_messages.retain(|pm| pm.msg_id != target_id);
            if let Some(last) = self.messages.get(&key).and_then(|v| v.last()) {
                chat.last_preview = preview_for_message(last);
            }
        }
        Some(out)
    }

    pub fn apply_edit(&mut self, chat_jid: &str, target_id: &str, new_text: &str) -> Option<WaMessage> {
        let key = self.canonical_jid(chat_jid);
        let list = self.messages.get_mut(&key)?;
        let msg = list.iter_mut().find(|m| m.id == target_id)?;
        msg.text = new_text.to_string();
        msg.edited = true;
        let out = msg.clone();
        if let Some(chat) = self.chats.get_mut(&key) {
            if let Some(last) = self.messages.get(&key).and_then(|v| v.last()) {
                chat.last_preview = preview_for_message(last);
            }
        }
        Some(out)
    }

    pub fn apply_pin_in_chat(
        &mut self,
        chat_jid: &str,
        msg_id: &str,
        pinned: bool,
        pinned_by: &str,
        pinned_ts: u64,
        duration_secs: u64,
    ) -> bool {
        let key = self.canonical_jid(chat_jid);
        let by = self.canonical_jid(pinned_by);
        let is_group = key.ends_with("@g.us");
        let chat = self.ensure_chat(&key, None, is_group);
        chat.pinned_messages.retain(|pm| pm.msg_id != msg_id);
        if pinned {
            let expires_ts = if duration_secs > 0 { pinned_ts.saturating_add(duration_secs) } else { 0 };
            chat.pinned_messages.insert(0, WaPinnedMsg {
                msg_id: msg_id.to_string(),
                pinned_by: by,
                pinned_ts,
                expires_ts,
            });
            chat.pinned_messages.truncate(5);
        }
        true
    }

    /// Registra recibo por participante e calcula o status correto (especialmente em grupos!).
    /// `kind`: 1 = delivered, 2 = read, 3 = played.
    /// Retorna `(msg_id, new_status, read_count, delivered_count)` para cada mensagem atualizada.
    pub fn apply_receipt_detailed(
        &mut self,
        chat_jid: &str,
        actor_jid: &str,
        ids: &[String],
        kind: u8,
        ts: u64,
    ) -> Vec<(String, u8, usize, usize)> {
        let key = self.canonical_jid(chat_jid);
        let actor = self.canonical_jid(actor_jid);
        if self.is_me_jid(&actor) {
            // Nunca marcar nossas próprias mensagens como lidas por nós mesmos!
            return Vec::new();
        }
        let is_group = key.ends_with("@g.us");
        let other_members_count = self
            .chats
            .get(&key)
            .map(|c| {
                c.participants
                    .iter()
                    .filter(|p| !self.is_me_jid(&p.jid))
                    .count()
            })
            .unwrap_or(0);

        let mut updated = Vec::new();
        let last_msg_id = self.messages.get(&key).and_then(|l| l.last()).map(|m| m.id.clone());
        let mut new_last_status = None;

        if let Some(list) = self.messages.get_mut(&key) {
            for m in list.iter_mut() {
                if !ids.iter().any(|id| id == &m.id) || !m.from_me {
                    continue;
                }
                // Atualiza recibo individual do ator
                if !actor.is_empty() && !actor.ends_with("@g.us") {
                    if let Some(rec) = m.receipts.iter_mut().find(|r| r.jid == actor) {
                        if kind >= 1 && rec.delivered_ts == 0 { rec.delivered_ts = ts; }
                        if kind >= 2 && rec.read_ts == 0 { rec.read_ts = ts; }
                        if kind >= 3 && rec.played_ts == 0 { rec.played_ts = ts; }
                    } else {
                        m.receipts.push(WaMsgReceipt {
                            jid: actor.clone(),
                            delivered_ts: ts,
                            read_ts: if kind >= 2 { ts } else { 0 },
                            played_ts: if kind >= 3 { ts } else { 0 },
                        });
                    }
                }

                let read_count = m.receipts.iter().filter(|r| r.read_ts > 0 || r.played_ts > 0).count();
                let delivered_count = m.receipts.iter().filter(|r| r.delivered_ts > 0 || r.read_ts > 0 || r.played_ts > 0).count();

                let computed_status = if is_group {
                    // Em grupos: azul (3) SOMENTE quando TODOS os outros participantes leram!
                    if other_members_count > 0 && read_count >= other_members_count {
                        3
                    } else if delivered_count > 0 || kind >= 1 {
                        2
                    } else {
                        m.status.max(1)
                    }
                } else {
                    match kind {
                        2 | 3 => 3,
                        1 => 2,
                        _ => m.status,
                    }
                };

                m.status = m.status.max(computed_status);
                if last_msg_id.as_deref() == Some(m.id.as_str()) {
                    new_last_status = Some(m.status);
                }
                updated.push((m.id.clone(), m.status, read_count, delivered_count));
            }
        }
        if let (Some(st), Some(chat)) = (new_last_status, self.chats.get_mut(&key)) {
            chat.last_status = chat.last_status.max(st);
        }
        updated
    }

    pub fn message_info_json(&self, chat_jid: &str, msg_id: &str) -> Option<Value> {
        let key = self.canonical_jid(chat_jid);
        let msg = self.find_message(&key, msg_id)?;
        let chat = self.chats.get(&key);
        let is_group = chat.map(|c| c.is_group).unwrap_or_else(|| key.ends_with("@g.us"));

        let mut read_by = Vec::new();
        let mut played_by = Vec::new();
        let mut delivered_to = Vec::new();
        let mut seen_jids = HashSet::new();

        for r in &msg.receipts {
            let jc = self.canonical_jid(&r.jid);
            seen_jids.insert(jc.clone());
            let name = self.resolve_name(&jc, "");
            let avatar = self.avatar_for(&jc);
            if r.played_ts > 0 {
                played_by.push(json!({ "jid": jc, "name": name, "avatar": avatar, "ts": r.played_ts }));
            }
            if r.read_ts > 0 {
                read_by.push(json!({ "jid": jc, "name": name, "avatar": avatar, "ts": r.read_ts }));
            } else if r.delivered_ts > 0 {
                delivered_to.push(json!({ "jid": jc, "name": name, "avatar": avatar, "ts": r.delivered_ts }));
            }
        }

        // Para 1:1 sem recibo granular salvo (ex.: HistorySync antigo), infere pelo status
        if !is_group && msg.receipts.is_empty() && msg.from_me {
            let name = self.resolve_name(&key, "");
            let avatar = self.avatar_for(&key);
            if msg.status >= 3 {
                read_by.push(json!({ "jid": key, "name": name, "avatar": avatar, "ts": 0 }));
            } else if msg.status >= 2 {
                delivered_to.push(json!({ "jid": key, "name": name, "avatar": avatar, "ts": 0 }));
            }
        }

        let mut remaining = 0usize;
        if is_group {
            if let Some(c) = chat {
                let total_others = c.participants.iter().filter(|p| !self.is_me_jid(&p.jid)).count();
                remaining = total_others.saturating_sub(read_by.len());
            }
        }

        Some(json!({
            "jid": key,
            "msgId": msg.id,
            "isGroup": is_group,
            "status": msg.status,
            "ts": msg.ts,
            "text": preview_for_message(&msg),
            "readBy": read_by,
            "playedBy": played_by,
            "deliveredTo": delivered_to,
            "remaining": remaining,
        }))
    }

    pub fn apply_poll_vote(&mut self, chat_jid: &str, poll_msg_id: &str, voter_jid: &str, selected: Vec<String>) -> Option<WaMessage> {
        let key = self.canonical_jid(chat_jid);
        let voter = self.canonical_jid(voter_jid);
        let list = self.messages.get_mut(&key)?;
        let msg = list.iter_mut().find(|m| m.id == poll_msg_id)?;
        let poll = msg.poll.as_mut()?;
        if selected.is_empty() {
            poll.votes.remove(&voter);
        } else {
            poll.votes.insert(voter, selected);
        }
        Some(msg.clone())
    }

    pub fn apply_event_rsvp(&mut self, chat_jid: &str, event_msg_id: &str, responder_jid: &str, rsvp: &str) -> Option<WaMessage> {
        let key = self.canonical_jid(chat_jid);
        let resp = self.canonical_jid(responder_jid);
        let list = self.messages.get_mut(&key)?;
        let msg = list.iter_mut().find(|m| m.id == event_msg_id)?;
        let ev = msg.event.as_mut()?;
        ev.rsvps.insert(resp, rsvp.to_string());
        Some(msg.clone())
    }

    pub fn mark_view_once_opened(&mut self, chat_jid: &str, msg_id: &str) -> Option<WaMessage> {
        let key = self.canonical_jid(chat_jid);
        let list = self.messages.get_mut(&key)?;
        let msg = list.iter_mut().find(|m| m.id == msg_id)?;
        if let Some(md) = msg.media.as_mut() {
            md.view_once_opened = true;
        }
        Some(msg.clone())
    }

    pub fn sorted_chats_json(&self) -> Vec<Value> {
        let mut list: Vec<&WaChat> = self
            .chats
            .values()
            .filter(|c| !should_ignore_jid(&c.jid))
            .collect();
        list.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.pin_ts.cmp(&a.pin_ts))
                .then_with(|| b.last_ts.cmp(&a.last_ts))
        });
        list.into_iter().map(|c| c.to_ui_json_with(self)).collect()
    }

    pub fn messages_json(&self, jid: &str, limit: usize) -> Vec<Value> {
        let key = self.canonical_jid(jid);
        let Some(list) = self.messages.get(&key) else {
            return Vec::new();
        };
        let start = list.len().saturating_sub(limit);
        list[start..].iter().map(|m| m.to_ui_json_with(self)).collect()
    }

    pub fn starred_messages_json(&self, only_chat: Option<&str>) -> Vec<Value> {
        let mut items: Vec<&WaMessage> = Vec::new();
        if let Some(raw) = only_chat {
            let key = self.canonical_jid(raw);
            if let Some(list) = self.messages.get(&key) {
                items.extend(list.iter().filter(|m| m.starred && !m.deleted));
            }
        } else {
            for (cjid, list) in &self.messages {
                if should_ignore_jid(cjid) { continue; }
                items.extend(list.iter().filter(|m| m.starred && !m.deleted));
            }
        }
        items.sort_by(|a, b| b.ts.cmp(&a.ts));
        items
            .into_iter()
            .take(150)
            .map(|m| {
                let mut v = m.to_ui_json_with(self);
                let cname = self
                    .chats
                    .get(&m.chat)
                    .map(|c| {
                        if c.is_group {
                            if c.name.is_empty() { format_jid_fallback(&c.jid) } else { c.name.clone() }
                        } else {
                            self.resolve_name(&c.jid, &c.name)
                        }
                    })
                    .unwrap_or_else(|| self.resolve_name(&m.chat, ""));
                if let Some(obj) = v.as_object_mut() {
                    obj.insert("chatName".into(), Value::String(cname));
                    obj.insert("chatAvatar".into(), Value::String(self.avatar_for(&m.chat)));
                    obj.insert("isGroup".into(), Value::Bool(m.chat.ends_with("@g.us")));
                }
                v
            })
            .collect()
    }

    pub fn contacts_list_json(&self) -> Vec<Value> {
        let mut seen = HashSet::new();
        let mut out: Vec<(bool, String, String, String, String)> = Vec::new(); // (is_saved, name, jid, phone, avatar)

        for (jid, name) in &self.saved_contacts {
            let canon = self.canonical_jid(jid);
            if !canon.ends_with("@s.whatsapp.net") || self.is_me_jid(&canon) || !seen.insert(canon.clone()) {
                continue;
            }
            out.push((true, name.clone(), canon.clone(), format_jid_fallback(&canon), self.avatar_for(&canon)));
        }
        for c in self.chats.values() {
            if c.is_group || !c.jid.ends_with("@s.whatsapp.net") || self.is_me_jid(&c.jid) || !seen.insert(c.jid.clone()) {
                continue;
            }
            let name = self.resolve_name(&c.jid, &c.name);
            out.push((false, name, c.jid.clone(), format_jid_fallback(&c.jid), self.avatar_for(&c.jid)));
        }
        for (jid, name) in &self.contacts {
            let canon = self.canonical_jid(jid);
            if !canon.ends_with("@s.whatsapp.net") || self.is_me_jid(&canon) || !seen.insert(canon.clone()) {
                continue;
            }
            out.push((false, name.clone(), canon.clone(), format_jid_fallback(&canon), self.avatar_for(&canon)));
        }

        out.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase())));
        out.into_iter()
            .take(400)
            .map(|(saved, name, jid, phone, avatar)| {
                json!({
                    "jid": jid,
                    "name": name,
                    "phone": phone,
                    "avatar": avatar,
                    "saved": saved,
                })
            })
            .collect()
    }

    pub fn chat_json(&self, jid: &str) -> Option<Value> {
        let key = self.canonical_jid(jid);
        self.chats.get(&key).map(|c| c.to_ui_json_with(self))
    }

    pub fn resolve_mention_digits(&self, digits: &str) -> Option<(String, String, bool)> {
        if digits.len() < 8 {
            return None;
        }
        let me_pn_digits = self.me_jid.split('@').next().unwrap_or("");
        let me_lid_digits = self.me_lid.split('@').next().unwrap_or("");
        if (!me_pn_digits.is_empty() && digits == me_pn_digits)
            || (!me_lid_digits.is_empty() && digits == me_lid_digits)
        {
            let name = if self.me_name.is_empty() { "Você".into() } else { self.me_name.clone() };
            return Some((name, self.me_jid.clone(), true));
        }

        let lid_jid = format!("{digits}@lid");
        let pn_jid = format!("{digits}@s.whatsapp.net");

        if let Some(mapped_pn) = self.lid_to_pn.get(&lid_jid) {
            let is_me = self.is_me_jid(mapped_pn);
            if is_me {
                let name = if self.me_name.is_empty() { "Você".into() } else { self.me_name.clone() };
                return Some((name, mapped_pn.clone(), true));
            }
            return Some((self.resolve_name(mapped_pn, ""), mapped_pn.clone(), false));
        }
        if self.has_saved_contact(&pn_jid) || self.contacts.contains_key(&pn_jid) || self.chats.contains_key(&pn_jid) {
            return Some((self.resolve_name(&pn_jid, ""), pn_jid, false));
        }
        if self.saved_contacts.contains_key(&lid_jid) || self.contacts.contains_key(&lid_jid) {
            return Some((self.resolve_name(&lid_jid, ""), lid_jid, false));
        }
        None
    }

    pub fn resolve_mentions_for_text(&self, text: &str, declared: &[String]) -> serde_json::Map<String, Value> {
        let mut map = serde_json::Map::new();
        for jid in declared {
            let norm = normalize_jid(jid);
            let digits = norm.split('@').next().unwrap_or("");
            if digits.is_empty() { continue; }
            if let Some((name, canon, is_me)) = self.resolve_mention_digits(digits) {
                map.insert(digits.to_string(), json!({ "name": name, "jid": canon, "isMe": is_me }));
            } else {
                let canon = self.canonical_jid(&norm);
                map.insert(digits.to_string(), json!({ "name": self.resolve_name(&canon, ""), "jid": canon, "isMe": false }));
            }
        }
        for digits in extract_at_digits(text) {
            if map.contains_key(&digits) { continue; }
            if let Some((name, canon, is_me)) = self.resolve_mention_digits(&digits) {
                map.insert(digits, json!({ "name": name, "jid": canon, "isMe": is_me }));
            }
        }
        map
    }

    pub fn resolve_mentions_in_preview(&self, preview: &str) -> String {
        if !preview.contains('@') {
            return preview.to_string();
        }
        let mut out = preview.to_string();
        for digits in extract_at_digits(preview) {
            if let Some((name, _, _)) = self.resolve_mention_digits(&digits) {
                out = out.replace(&format!("@{digits}"), &format!("@{name}"));
            }
        }
        out
    }

    pub fn unresolved_mention_lids_in_chat(&self, jid: &str, max: usize) -> Vec<String> {
        let key = self.canonical_jid(jid);
        let Some(list) = self.messages.get(&key) else { return Vec::new() };
        let mut out = Vec::new();
        for m in list.iter().rev().take(60) {
            for mj in &m.mentions {
                let norm = normalize_jid(mj);
                if norm.ends_with("@lid") && !self.lid_to_pn.contains_key(&norm) && !out.contains(&norm) {
                    out.push(norm);
                    if out.len() >= max { return out; }
                }
            }
            for digits in extract_at_digits(&m.text) {
                if self.resolve_mention_digits(&digits).is_none() && digits.len() >= 13 {
                    let cand = format!("{digits}@lid");
                    if !out.contains(&cand) {
                        out.push(cand);
                        if out.len() >= max { return out; }
                    }
                }
            }
        }
        out
    }

    pub fn recent_senders_in_chat(&self, jid: &str, max: usize) -> Vec<String> {
        let key = self.canonical_jid(jid);
        let Some(list) = self.messages.get(&key) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for m in list.iter().rev() {
            if m.from_me || m.sender.is_empty() {
                continue;
            }
            let c = self.canonical_jid(&m.sender);
            if !out.contains(&c) {
                out.push(c);
                if out.len() >= max {
                    break;
                }
            }
        }
        out
    }

    pub fn find_message(&self, jid: &str, msg_id: &str) -> Option<WaMessage> {
        let key = self.canonical_jid(jid);
        self.messages.get(&key)?.iter().find(|m| m.id == msg_id).cloned()
    }

    pub fn set_media_local_file(&mut self, jid: &str, msg_id: &str, path: &PathBuf) {
        let key = self.canonical_jid(jid);
        let path_str = path.to_string_lossy().to_string();
        let mut stk_hash = None;
        if let Some(list) = self.messages.get_mut(&key) {
            if let Some(m) = list.iter_mut().find(|m| m.id == msg_id) {
                if let Some(meta) = m.media.as_mut() {
                    meta.local_file = path_str.clone();
                    if meta.kind == "sticker" && !meta.file_sha256_b64.is_empty() {
                        stk_hash = Some(meta.file_sha256_b64.clone());
                    }
                }
            }
        }
        if let Some(h) = stk_hash {
            if let Some(s) = self.stickers.get_mut(&h) {
                s.local_file = path_str;
            }
        }
    }

    pub fn update_media_direct_path(&mut self, jid: &str, msg_id: &str, new_path: &str) {
        let key = self.canonical_jid(jid);
        if let Some(list) = self.messages.get_mut(&key) {
            if let Some(m) = list.iter_mut().find(|m| m.id == msg_id) {
                if let Some(meta) = m.media.as_mut() {
                    meta.direct_path = new_path.to_string();
                }
            }
        }
    }

    pub fn set_starred(&mut self, jid: &str, msg_id: &str, starred: bool) -> Option<WaMessage> {
        let key = self.canonical_jid(jid);
        let idx_list = self.starred_index.entry(key.clone()).or_default();
        if starred {
            if !idx_list.iter().any(|x| x == msg_id) {
                idx_list.push(msg_id.to_string());
            }
        } else {
            idx_list.retain(|x| x != msg_id);
        }
        let list = self.messages.get_mut(&key)?;
        let m = list.iter_mut().find(|m| m.id == msg_id)?;
        m.starred = starred;
        Some(m.clone())
    }

    fn trim_chats(&mut self) {
        if self.chats.len() <= MAX_CHATS {
            return;
        }
        let mut keys: Vec<(String, bool, u64)> = self
            .chats
            .values()
            .map(|c| (c.jid.clone(), c.pinned, c.last_ts))
            .collect();
        keys.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.2.cmp(&a.2)));
        for (jid, _, _) in keys.into_iter().skip(MAX_CHATS) {
            self.chats.remove(&jid);
            self.messages.remove(&jid);
            self.starred_index.remove(&jid);
        }
    }
}

pub fn extract_at_digits(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'@' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            let len = end - start;
            if (8..=18).contains(&len) {
                let d = text[start..end].to_string();
                if !out.contains(&d) {
                    out.push(d);
                }
            }
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

pub fn looks_like_raw_id(s: &str) -> bool {
    let t = s.trim().trim_start_matches('+');
    t.len() >= 8 && t.chars().all(|c| c.is_ascii_digit() || c == ' ' || c == '-')
}

pub fn normalize_jid(raw: &str) -> String {
    let raw = raw.trim();
    if let Some((user, domain)) = raw.split_once('@') {
        let bare_user = user.split(':').next().unwrap_or(user);
        format!("{bare_user}@{domain}")
    } else {
        raw.to_string()
    }
}

pub fn should_ignore_jid(jid: &str) -> bool {
    jid.is_empty()
        || jid == "status@broadcast"
        || jid.ends_with("@broadcast")
        || jid.ends_with("@newsletter")
}

pub fn format_jid_fallback(jid: &str) -> String {
    let (user, domain) = jid.split_once('@').unwrap_or((jid, ""));
    let bare = user.split(':').next().unwrap_or(user);
    if domain == "lid" {
        let tail = if bare.len() > 4 { &bare[bare.len() - 4..] } else { bare };
        return format!("Usuário · {tail}");
    }
    if bare.chars().all(|c| c.is_ascii_digit()) {
        if bare.starts_with("55") && bare.len() == 13 {
            return format!("+55 {} {}-{}", &bare[2..4], &bare[4..9], &bare[9..13]);
        }
        if bare.starts_with("55") && bare.len() == 12 {
            return format!("+55 {} {}-{}", &bare[2..4], &bare[4..8], &bare[8..12]);
        }
        if bare.len() >= 8 {
            return format!("+{bare}");
        }
    }
    bare.to_string()
}

pub fn preview_for_message(msg: &WaMessage) -> String {
    if msg.deleted {
        return "Mensagem apagada".into();
    }
    if let Some(md) = &msg.media {
        if md.view_once {
            return match md.kind.as_str() {
                "video" => "① Vídeo (visualização única)".into(),
                "audio" => "① Áudio (visualização única)".into(),
                _ => "① Foto (visualização única)".into(),
            };
        }
    }
    match msg.kind.as_str() {
        "poll" => {
            if let Some(p) = &msg.poll {
                return format!("📊 Enquete: {}", p.name);
            }
        }
        "event" => {
            if let Some(e) = &msg.event {
                return format!("📅 Evento: {}", e.name);
            }
        }
        "contact" => {
            if let Some(c) = &msg.contact {
                return format!("👤 Contato: {}", c.display_name);
            }
        }
        "pix" => {
            if let Some(p) = &msg.pix {
                return format!("💠 Pix · {}", if !p.merchant_name.is_empty() { &p.merchant_name } else { &p.key });
            }
        }
        _ => {}
    }
    let prefix = match msg.kind.as_str() {
        "image" => "📷 ",
        "audio" => "🎤 ",
        "video" => "🎬 ",
        "document" => "📄 ",
        "sticker" => "✨ ",
        _ => "",
    };
    if !msg.text.trim().is_empty() {
        let single = msg.text.replace('\n', " ");
        let mut out = format!("{prefix}{single}");
        if out.chars().count() > 72 {
            out = out.chars().take(72).collect::<String>() + "…";
        }
        out
    } else {
        match msg.kind.as_str() {
            "image" => "📷 Foto".into(),
            "audio" => "🎤 Áudio".into(),
            "video" => "🎬 Vídeo".into(),
            "document" => msg
                .media
                .as_ref()
                .filter(|m| !m.filename.is_empty())
                .map(|m| format!("📄 {}", m.filename))
                .unwrap_or_else(|| "📄 Documento".into()),
            "sticker" => "✨ Figurinha".into(),
            _ => "Mensagem".into(),
        }
    }
}

pub enum ParsedWaPayload {
    Message(WaMessage),
    Reaction { target_id: String, emoji: String },
    Revoke { target_id: String },
    Edit { target_id: String, new_text: String },
    PinInChat { target_id: String, pinned: bool, ts: u64, duration_secs: u64 },
    PollVoteEnc { poll_msg_id: String, enc_payload: Vec<u8>, enc_iv: Vec<u8> },
    EventRsvpEnc { event_msg_id: String, enc_payload: Vec<u8>, enc_iv: Vec<u8> },
    Ignore,
}

fn b64_opt(bytes: Option<&[u8]>) -> String {
    bytes
        .filter(|b| !b.is_empty())
        .map(|b| base64::engine::general_purpose::STANDARD.encode(b))
        .unwrap_or_default()
}

fn is_view_once_wrapper(raw: &wa::Message) -> bool {
    if raw.view_once_message.as_option().is_some()
        || raw.view_once_message_v2.as_option().is_some()
        || raw.view_once_message_v2_extension.as_option().is_some()
    {
        return true;
    }
    if let Some(ep) = raw.ephemeral_message.as_option().and_then(|e| e.message.as_option()) {
        if is_view_once_wrapper(ep) {
            return true;
        }
    }
    if let Some(ds) = raw.device_sent_message.as_option().and_then(|d| d.message.as_option()) {
        if is_view_once_wrapper(ds) {
            return true;
        }
    }
    false
}

fn extract_vcard_phone(vcard: &str) -> String {
    for line in vcard.lines() {
        let up = line.to_uppercase();
        if up.starts_with("TEL") {
            if let Some((_, val)) = line.split_once(':') {
                let clean = val.trim().to_string();
                if !clean.is_empty() {
                    return clean;
                }
            }
        }
    }
    String::new()
}

fn try_extract_pix_from_interactive(im: &wa::message::InteractiveMessage) -> Option<WaPixData> {
    let Some(wa::message::interactive_message::InteractiveMessage::NativeFlowMessage(nfm)) =
        im.interactive_message.as_ref()
    else {
        return None;
    };
    for btn in &nfm.buttons {
        let name = btn.name.as_deref().unwrap_or("");
        if name == "payment_info" || name == "pix" {
            if let Some(params_str) = btn.button_params_json.as_deref() {
                if let Ok(v) = serde_json::from_str::<Value>(params_str) {
                    let ps = v.get("payment_settings")
                        .and_then(|x| x.as_array())
                        .and_then(|a| a.first())
                        .and_then(|x| x.get("pix_static_code"));
                    if let Some(pix) = ps {
                        let key = pix["key"].as_str().unwrap_or("").to_string();
                        if !key.is_empty() {
                            return Some(WaPixData {
                                key,
                                key_type: pix["key_type"].as_str().unwrap_or("").to_string(),
                                merchant_name: pix["merchant_name"].as_str().unwrap_or("").to_string(),
                                amount: v["total_amount"]["value"].as_u64().map(|n| format!("R$ {:.2}", n as f64 / 100.0)).unwrap_or_default(),
                                reference: v["reference_id"].as_str().unwrap_or("").to_string(),
                            });
                        }
                    }
                    let key = v["key"].as_str().unwrap_or("").to_string();
                    if !key.is_empty() {
                        return Some(WaPixData {
                            key,
                            key_type: v["key_type"].as_str().unwrap_or("").to_string(),
                            merchant_name: v["merchant_name"].as_str().unwrap_or("").to_string(),
                            amount: String::new(),
                            reference: String::new(),
                        });
                    }
                }
            }
        }
    }
    None
}

fn try_extract_pix_from_text(text: &str) -> Option<WaPixData> {
    if !text.starts_with("💠 Pix") && !text.starts_with("Pix:") {
        return None;
    }
    let mut key = String::new();
    let mut key_type = String::new();
    let mut merchant_name = String::new();
    let mut amount = String::new();
    for line in text.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("Chave:").or_else(|| l.strip_prefix("Chave Pix:")) {
            key = rest.trim().to_string();
        } else if let Some(rest) = l.strip_prefix("Tipo:") {
            key_type = rest.trim().to_string();
        } else if let Some(rest) = l.strip_prefix("Favorecido:").or_else(|| l.strip_prefix("Nome:")) {
            merchant_name = rest.trim().to_string();
        } else if let Some(rest) = l.strip_prefix("Valor:") {
            amount = rest.trim().to_string();
        }
    }
    if key.is_empty() {
        return None;
    }
    Some(WaPixData { key, key_type, merchant_name, amount, reference: String::new() })
}

fn extract_quote(msg: &wa::Message) -> Option<WaQuote> {
    let ctx = msg.context_info()?;
    let id = ctx.stanza_id.clone().filter(|s| !s.is_empty())?;
    let sender = ctx.participant.clone().unwrap_or_default();
    let text = ctx
        .quoted_message
        .as_option()
        .and_then(|qm| {
            qm.text_content()
                .or_else(|| qm.get_caption())
                .map(|s| s.to_string())
                .or_else(|| {
                    let b = qm.get_base_message();
                    if b.image_message.as_option().is_some() { Some("📷 Foto".into()) }
                    else if b.audio_message.as_option().is_some() { Some("🎤 Áudio".into()) }
                    else if b.video_message.as_option().is_some() { Some("🎬 Vídeo".into()) }
                    else if b.document_message.as_option().is_some() { Some("📄 Documento".into()) }
                    else if b.sticker_message.as_option().is_some() { Some("✨ Figurinha".into()) }
                    else if let Some(p) = b.poll_creation_message.as_option().or_else(|| b.poll_creation_message_v2.as_option()).or_else(|| b.poll_creation_message_v3.as_option()) {
                        Some(format!("📊 {}", p.name.as_deref().unwrap_or("Enquete")))
                    } else if let Some(e) = b.event_message.as_option() {
                        Some(format!("📅 {}", e.name.as_deref().unwrap_or("Evento")))
                    } else if let Some(c) = b.contact_message.as_option() {
                        Some(format!("👤 {}", c.display_name.as_deref().unwrap_or("Contato")))
                    } else { None }
                })
        })
        .unwrap_or_else(|| "Mensagem".into());
    Some(WaQuote { id, sender, text })
}

pub fn parse_wa_message(
    raw: &wa::Message,
    id: String,
    chat: String,
    sender: String,
    sender_name: String,
    from_me: bool,
    ts: u64,
) -> ParsedWaPayload {
    let wrapped_view_once = is_view_once_wrapper(raw);
    let base = raw.get_base_message();

    if let Some(rx) = base.reaction_message.as_option() {
        if let Some(target_id) = rx.key.as_option().and_then(|k| k.id.clone()) {
            return ParsedWaPayload::Reaction { target_id, emoji: rx.text.clone().unwrap_or_default() };
        }
        return ParsedWaPayload::Ignore;
    }

    if let Some(pin) = base.pin_in_chat_message.as_option() {
        if let Some(target_id) = pin.key.as_option().and_then(|k| k.id.clone()) {
            use wa::message::pin_in_chat_message::Type as PinType;
            let pinned = matches!(pin.r#type, Some(PinType::PIN_FOR_ALL));
            let pin_ts = pin
                .sender_timestamp_ms
                .map(|ms| (ms.max(0) / 1000) as u64)
                .filter(|t| *t > 0)
                .unwrap_or(ts);
            let dur = raw
                .message_context_info
                .as_option()
                .and_then(|mci| mci.message_add_on_duration_in_secs)
                .map(|d| d as u64)
                .unwrap_or(if pinned { 7 * 86400 } else { 0 });
            return ParsedWaPayload::PinInChat { target_id, pinned, ts: pin_ts, duration_secs: dur };
        }
        return ParsedWaPayload::Ignore;
    }

    if let Some(pu) = base.poll_update_message.as_option() {
        if let (Some(poll_msg_id), Some(vote)) = (
            pu.poll_creation_message_key.as_option().and_then(|k| k.id.clone()),
            pu.vote.as_option(),
        ) {
            if let (Some(ep), Some(iv)) = (vote.enc_payload.clone(), vote.enc_iv.clone()) {
                return ParsedWaPayload::PollVoteEnc { poll_msg_id, enc_payload: ep, enc_iv: iv };
            }
        }
        return ParsedWaPayload::Ignore;
    }

    if let Some(er) = base.enc_event_response_message.as_option() {
        if let (Some(ev_id), Some(ep), Some(iv)) = (
            er.event_creation_message_key.as_option().and_then(|k| k.id.clone()),
            er.enc_payload.clone(),
            er.enc_iv.clone(),
        ) {
            return ParsedWaPayload::EventRsvpEnc { event_msg_id: ev_id, enc_payload: ep, enc_iv: iv };
        }
        return ParsedWaPayload::Ignore;
    }

    if let Some(proto) = base.protocol_message.as_option() {
        if let Some(t) = proto.r#type {
            use wa::message::protocol_message::Type;
            match t {
                Type::REVOKE => {
                    if let Some(target_id) = proto.key.as_option().and_then(|k| k.id.clone()) {
                        return ParsedWaPayload::Revoke { target_id };
                    }
                }
                Type::MESSAGE_EDIT => {
                    if let (Some(target_id), Some(edited)) = (
                        proto.key.as_option().and_then(|k| k.id.clone()),
                        proto.edited_message.as_option(),
                    ) {
                        let new_text = edited.text_content().or_else(|| edited.get_caption()).unwrap_or_default().to_string();
                        return ParsedWaPayload::Edit { target_id, new_text };
                    }
                }
                _ => {}
            }
        }
        return ParsedWaPayload::Ignore;
    }

    let quote = extract_quote(raw);
    let ctx_info = raw.context_info();
    let mentions = ctx_info.map(|c| c.mentioned_jid.clone()).unwrap_or_default();
    let forwarded = ctx_info.and_then(|c| c.is_forwarded).unwrap_or(false)
        || ctx_info.and_then(|c| c.forwarding_score).unwrap_or(0) > 0;
    let msg_secret_b64 = raw
        .message_context_info
        .as_option()
        .and_then(|mci| mci.message_secret.as_deref())
        .map(|b| base64::engine::general_purpose::STANDARD.encode(b))
        .unwrap_or_default();

    let mut kind = "text".to_string();
    let mut text = raw.text_content().map(|s| s.to_string()).unwrap_or_default();
    let mut media: Option<WaMediaMeta> = None;
    let mut poll: Option<WaPollData> = None;
    let mut event: Option<WaEventData> = None;
    let mut contact: Option<WaContactCard> = None;
    let mut pix: Option<WaPixData> = None;

    if let Some(img) = base.image_message.as_option() {
        kind = "image".into();
        text = img.caption.clone().unwrap_or_default();
        let vo = wrapped_view_once || img.view_once.unwrap_or(false);
        media = Some(WaMediaMeta {
            kind: "image".into(),
            mime: img.mimetype.clone().unwrap_or_else(|| "image/jpeg".into()),
            filename: String::new(),
            size: img.file_length.unwrap_or(0),
            duration: 0,
            ptt: false,
            waveform: Vec::new(),
            thumb_b64: b64_opt(img.jpeg_thumbnail.as_deref()),
            direct_path: img.direct_path.clone().unwrap_or_default(),
            media_key_b64: b64_opt(img.media_key.as_deref()),
            file_sha256_b64: b64_opt(img.file_sha256.as_deref()),
            file_enc_sha256_b64: b64_opt(img.file_enc_sha256.as_deref()),
            local_file: String::new(),
            view_once: vo,
            view_once_opened: false,
        });
    } else if let Some(aud) = base.audio_message.as_option() {
        kind = "audio".into();
        let vo = wrapped_view_once || aud.view_once.unwrap_or(false);
        media = Some(WaMediaMeta {
            kind: "audio".into(),
            mime: aud.mimetype.clone().unwrap_or_else(|| "audio/ogg; codecs=opus".into()),
            filename: String::new(),
            size: aud.file_length.unwrap_or(0),
            duration: aud.seconds.unwrap_or(0),
            ptt: aud.ptt.unwrap_or(false),
            waveform: aud.waveform.clone().unwrap_or_default(),
            thumb_b64: String::new(),
            direct_path: aud.direct_path.clone().unwrap_or_default(),
            media_key_b64: b64_opt(aud.media_key.as_deref()),
            file_sha256_b64: b64_opt(aud.file_sha256.as_deref()),
            file_enc_sha256_b64: b64_opt(aud.file_enc_sha256.as_deref()),
            local_file: String::new(),
            view_once: vo,
            view_once_opened: false,
        });
    } else if let Some(vid) = base.video_message.as_option().or_else(|| base.ptv_message.as_option()) {
        kind = "video".into();
        text = vid.caption.clone().unwrap_or_default();
        let vo = wrapped_view_once || vid.view_once.unwrap_or(false);
        media = Some(WaMediaMeta {
            kind: "video".into(),
            mime: vid.mimetype.clone().unwrap_or_else(|| "video/mp4".into()),
            filename: String::new(),
            size: vid.file_length.unwrap_or(0),
            duration: vid.seconds.unwrap_or(0),
            ptt: false,
            waveform: Vec::new(),
            thumb_b64: b64_opt(vid.jpeg_thumbnail.as_deref()),
            direct_path: vid.direct_path.clone().unwrap_or_default(),
            media_key_b64: b64_opt(vid.media_key.as_deref()),
            file_sha256_b64: b64_opt(vid.file_sha256.as_deref()),
            file_enc_sha256_b64: b64_opt(vid.file_enc_sha256.as_deref()),
            local_file: String::new(),
            view_once: vo,
            view_once_opened: false,
        });
    } else if let Some(doc) = base.document_message.as_option() {
        kind = "document".into();
        text = doc.caption.clone().unwrap_or_default();
        media = Some(WaMediaMeta {
            kind: "document".into(),
            mime: doc.mimetype.clone().unwrap_or_else(|| "application/octet-stream".into()),
            filename: doc.file_name.clone().or_else(|| doc.title.clone()).unwrap_or_else(|| "documento".into()),
            size: doc.file_length.unwrap_or(0),
            duration: 0,
            ptt: false,
            waveform: Vec::new(),
            thumb_b64: b64_opt(doc.jpeg_thumbnail.as_deref()),
            direct_path: doc.direct_path.clone().unwrap_or_default(),
            media_key_b64: b64_opt(doc.media_key.as_deref()),
            file_sha256_b64: b64_opt(doc.file_sha256.as_deref()),
            file_enc_sha256_b64: b64_opt(doc.file_enc_sha256.as_deref()),
            local_file: String::new(),
            view_once: false,
            view_once_opened: false,
        });
    } else if let Some(stk) = base.sticker_message.as_option() {
        kind = "sticker".into();
        media = Some(WaMediaMeta {
            kind: "sticker".into(),
            mime: stk.mimetype.clone().unwrap_or_else(|| "image/webp".into()),
            filename: String::new(),
            size: stk.file_length.unwrap_or(0),
            duration: 0,
            ptt: false,
            waveform: Vec::new(),
            thumb_b64: String::new(),
            direct_path: stk.direct_path.clone().unwrap_or_default(),
            media_key_b64: b64_opt(stk.media_key.as_deref()),
            file_sha256_b64: b64_opt(stk.file_sha256.as_deref()),
            file_enc_sha256_b64: b64_opt(stk.file_enc_sha256.as_deref()),
            local_file: String::new(),
            view_once: false,
            view_once_opened: false,
        });
    } else if let Some(p) = base
        .poll_creation_message
        .as_option()
        .or_else(|| base.poll_creation_message_v2.as_option())
        .or_else(|| base.poll_creation_message_v3.as_option())
    {
        kind = "poll".into();
        let pname = p.name.clone().unwrap_or_default();
        let options: Vec<String> = p.options.iter().filter_map(|o| o.option_name.clone()).collect();
        let sec = if !msg_secret_b64.is_empty() {
            msg_secret_b64
        } else {
            b64_opt(p.enc_key.as_deref())
        };
        text = pname.clone();
        poll = Some(WaPollData {
            name: pname,
            options,
            selectable_count: p.selectable_options_count.unwrap_or(0),
            secret_b64: sec,
            votes: HashMap::new(),
        });
    } else if let Some(ev) = base.event_message.as_option() {
        kind = "event".into();
        let ename = ev.name.clone().unwrap_or_else(|| "Evento".into());
        let loc = ev
            .location
            .as_option()
            .and_then(|l| l.name.clone().or_else(|| l.address.clone()))
            .unwrap_or_default();
        text = ename.clone();
        event = Some(WaEventData {
            name: ename,
            description: ev.description.clone().unwrap_or_default(),
            start_time: ev.start_time.unwrap_or(0),
            end_time: ev.end_time.unwrap_or(0),
            location: loc,
            join_link: ev.join_link.clone().unwrap_or_default(),
            canceled: ev.is_canceled.unwrap_or(false),
            secret_b64: msg_secret_b64,
            rsvps: HashMap::new(),
        });
    } else if let Some(c) = base.contact_message.as_option() {
        kind = "contact".into();
        let dn = c.display_name.clone().unwrap_or_else(|| "Contato".into());
        let vc = c.vcard.clone().unwrap_or_default();
        let phone = extract_vcard_phone(&vc);
        text = dn.clone();
        contact = Some(WaContactCard { display_name: dn, phone, vcard: vc });
    } else if let Some(ca) = base.contacts_array_message.as_option() {
        kind = "contact".into();
        if let Some(first) = ca.contacts.first() {
            let dn = ca.display_name.clone().or_else(|| first.display_name.clone()).unwrap_or_else(|| "Contatos".into());
            let vc = first.vcard.clone().unwrap_or_default();
            let phone = extract_vcard_phone(&vc);
            text = dn.clone();
            contact = Some(WaContactCard { display_name: dn, phone, vcard: vc });
        }
    } else if let Some(im) = base.interactive_message.as_option() {
        if let Some(px) = try_extract_pix_from_interactive(im) {
            kind = "pix".into();
            text = format!("Pix: {}", px.key);
            pix = Some(px);
        } else if let Some(body) = im.body.as_option().and_then(|b| b.text.clone()) {
            text = body;
        } else {
            return ParsedWaPayload::Ignore;
        }
    } else if !text.is_empty() {
        if let Some(px) = try_extract_pix_from_text(&text) {
            kind = "pix".into();
            pix = Some(px);
        }
    } else if let Some(loc) = base.location_message.as_option() {
        kind = "location".into();
        let lat = loc.degrees_latitude.unwrap_or(0.0);
        let lon = loc.degrees_longitude.unwrap_or(0.0);
        let label = loc.name.as_deref().or(loc.address.as_deref()).unwrap_or("");
        text = if label.is_empty() {
            format!("📍 Localização ({lat:.5}, {lon:.5})")
        } else {
            format!("📍 {label} ({lat:.5}, {lon:.5})")
        };
    } else {
        return ParsedWaPayload::Ignore;
    }

    ParsedWaPayload::Message(WaMessage {
        id,
        chat,
        sender,
        sender_name,
        from_me,
        ts,
        text,
        kind,
        status: if from_me { 1 } else { 0 },
        deleted: false,
        edited: false,
        starred: false,
        forwarded,
        mentions,
        quote,
        media,
        reactions: Vec::new(),
        receipts: Vec::new(),
        poll,
        event,
        contact,
        pix,
    })
}

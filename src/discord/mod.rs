//! Cliente Discord nativo em Rust embutido no Solas.
//!
//! - Cofre de credenciais criptografado via Windows DPAPI (`CryptProtectData`): o token
//!   nunca toca o disco em texto puro nem volta para o JavaScript.
//! - Gateway WebSocket persistente com zlib-stream em thread dedicada.
//! - Cache compacto em memória + chamadas REST em threads curtas (nunca bloqueia a UI).

mod gateway;
mod protocol;
mod rest;
mod voice;

use base64::Engine as _;
use gateway::{GwCmd, GwOut};
use protocol::{
    compact_channel, compact_guild_setting, compact_message, compact_presence, compact_user, make_nonce,
    AuthCreds, DiscordState, OP_LAZY_GUILD, OP_PRESENCE_UPDATE, OP_VOICE_STATE_UPDATE,
};
use rest::{LoginOutcome, UploadFile};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use voice::VoiceManager;

/// Evento enviado do motor Discord para o laço principal do Solas (e daí para a UI).
pub type EventCallback = Arc<dyn Fn(Value) + Send + Sync>;

struct ActiveSession {
    creds: AuthCreds,
    stop: Arc<AtomicBool>,
    gw_tx: Sender<GwCmd>,
}

pub struct DiscordClient {
    auth_path: PathBuf,
    downloads_dir: PathBuf,
    agent: Arc<ureq::Agent>,
    state: Arc<Mutex<DiscordState>>,
    session: Arc<Mutex<Option<ActiveSession>>>,
    last_typing: Arc<Mutex<HashMap<String, Instant>>>,
    profile_effects: Arc<Mutex<Option<HashMap<String, Vec<Value>>>>>,
    voice: Arc<VoiceManager>,
    emit: EventCallback,
}

impl DiscordClient {
    pub fn new(data_dir: &Path, downloads_dir: PathBuf, emit: impl Fn(Value) + Send + Sync + 'static) -> Self {
        let emit_arc: EventCallback = Arc::new(emit);
        let voice_emit = {
            let e = emit_arc.clone();
            Arc::new(move |ev: &str, d: Value| (e)(json!({ "t": "dc", "ev": ev, "d": d })))
        };
        Self {
            auth_path: data_dir.join("discord_auth.bin"),
            downloads_dir,
            agent: Arc::new(rest::make_agent()),
            state: Arc::new(Mutex::new(DiscordState::default())),
            session: Arc::new(Mutex::new(None)),
            last_typing: Arc::new(Mutex::new(HashMap::new())),
            profile_effects: Arc::new(Mutex::new(None)),
            voice: Arc::new(VoiceManager::new(voice_emit)),
            emit: emit_arc,
        }
    }

    pub fn has_saved_session(&self) -> bool {
        self.auth_path.exists()
    }

    pub fn shutdown(&self) {
        self.voice.stop_mic_test();
        self.voice.stop_active(false);
        self.stop_gateway();
    }

    pub fn set_global_hold_keys(&self, ptt_vk: u32, ptm_vk: u32) {
        self.voice.set_global_hold_keys(ptt_vk, ptm_vk);
    }

    /// Executa um atalho global de voz do Discord (funciona mesmo em jogos ou com o Solas na bandeja).
    pub fn trigger_voice_hotkey(&self, action: &str) {
        match action {
            "toggle_mute" => {
                let (cur_m, _) = self.voice.get_mute_deaf();
                let (self_mute, self_deaf) = self.voice.set_mute_deaf(Some(!cur_m), None);
                if let Some((gid, cid)) = self.voice.current_channel() {
                    self.send_gw(json!({
                        "op": OP_VOICE_STATE_UPDATE,
                        "d": {
                            "guild_id": gid,
                            "channel_id": cid,
                            "self_mute": self_mute,
                            "self_deaf": self_deaf,
                            "self_video": false,
                        }
                    }));
                }
                self.emit_dc("voiceMuteDeaf", json!({ "self_mute": self_mute, "self_deaf": self_deaf }));
                self.emit_dc("playSound", json!({ "name": if self_mute { "mute" } else { "unmute" } }));
            }
            "toggle_deaf" => {
                let (_, cur_d) = self.voice.get_mute_deaf();
                let (self_mute, self_deaf) = self.voice.set_mute_deaf(None, Some(!cur_d));
                if let Some((gid, cid)) = self.voice.current_channel() {
                    self.send_gw(json!({
                        "op": OP_VOICE_STATE_UPDATE,
                        "d": {
                            "guild_id": gid,
                            "channel_id": cid,
                            "self_mute": self_mute,
                            "self_deaf": self_deaf,
                            "self_video": false,
                        }
                    }));
                }
                self.emit_dc("voiceMuteDeaf", json!({ "self_mute": self_mute, "self_deaf": self_deaf }));
                self.emit_dc("playSound", json!({ "name": if self_deaf { "deafen" } else { "undeafen" } }));
            }
            "disconnect_voice" => {
                if let Some((prev_gid, _)) = self.voice.current_channel() {
                    self.voice.leave();
                    self.send_gw(json!({
                        "op": OP_VOICE_STATE_UPDATE,
                        "d": {
                            "guild_id": prev_gid,
                            "channel_id": Value::Null,
                            "self_mute": false,
                            "self_deaf": false,
                            "self_video": false,
                        }
                    }));
                    self.emit_dc("playSound", json!({ "name": "disconnect" }));
                }
            }
            _ => {}
        }
    }

    fn emit_dc(&self, ev: &str, payload: Value) {
        (self.emit)(json!({ "t": "dc", "ev": ev, "d": payload }));
    }

    fn stop_gateway(&self) {
        if let Ok(mut guard) = self.session.lock() {
            if let Some(s) = guard.take() {
                s.stop.store(true, Ordering::Relaxed);
                let _ = s.gw_tx.send(GwCmd::Shutdown);
            }
        }
    }

    fn current_creds(&self) -> Option<AuthCreds> {
        self.session.lock().ok().and_then(|g| g.as_ref().map(|s| s.creds.clone()))
    }

    fn send_gw(&self, payload: Value) {
        if let Ok(g) = self.session.lock() {
            if let Some(s) = g.as_ref() {
                let _ = s.gw_tx.send(GwCmd::Send(payload));
            }
        }
    }

    fn start_with_creds(&self, creds: AuthCreds, persist: bool) {
        self.stop_gateway();
        if persist {
            let _ = dpapi_save(&self.auth_path, &creds);
        }

        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        {
            let mut g = self.session.lock().unwrap();
            *g = Some(ActiveSession { creds: creds.clone(), stop: stop.clone(), gw_tx: tx });
        }

        let state = self.state.clone();
        let emit = self.emit.clone();
        let auth_path = self.auth_path.clone();
        let session = self.session.clone();
        let voice = self.voice.clone();

        std::thread::Builder::new()
            .name("solas-discord-gw".into())
            .spawn(move || {
                let send_ui = {
                    let emit = emit.clone();
                    move |ev: &str, d: Value| (emit)(json!({ "t": "dc", "ev": ev, "d": d }))
                };
                gateway::run_gateway(creds, stop, rx, move |out| match out {
                    GwOut::Status { state: st, detail } => {
                        if let Ok(mut s) = state.lock() {
                            s.connected = st == "connected";
                        }
                        send_ui("status", json!({ "state": st, "detail": detail }));
                    }
                    GwOut::Ping(ms) => {
                        if let Ok(mut s) = state.lock() {
                            s.gateway_ping_ms = Some(ms);
                        }
                        send_ui("ping", json!({ "ms": ms }));
                    }
                    GwOut::FatalAuth(msg) => {
                        voice.stop_active(true);
                        let _ = std::fs::remove_file(&auth_path);
                        if let Ok(mut g) = session.lock() {
                            *g = None;
                        }
                        if let Ok(mut s) = state.lock() {
                            s.clear();
                        }
                        send_ui("authError", json!({ "message": msg }));
                    }
                    GwOut::Dispatch { event, data } => {
                        handle_dispatch(&state, &voice, &send_ui, &event, &data);
                    }
                });
            })
            .ok();
    }

    /// Processa comandos JSON vindos da UI (`{ t: "discord", a: "...", ... }`).
    pub fn handle(&self, v: &Value) {
        let action = v["a"].as_str().unwrap_or("");
        match action {
            "init" => {
                let auto = v["autoConnect"].as_bool().unwrap_or(true);
                let has_saved = self.has_saved_session();
                let is_connected = self.state.lock().map(|s| s.connected && s.me.is_some()).unwrap_or(false);
                if is_connected {
                    if let Ok(s) = self.state.lock() {
                        self.emit_dc("ready", s.build_snapshot());
                        self.emit_dc("status", json!({ "state": "connected", "detail": "Conectado" }));
                    }
                    return;
                }
                self.emit_dc("boot", json!({ "hasSaved": has_saved }));
                if auto && has_saved && self.current_creds().is_none() {
                    if let Some(creds) = dpapi_load(&self.auth_path) {
                        self.start_with_creds(creds, false);
                    }
                }
            }

            "connectSaved" => {
                if self.current_creds().is_some() {
                    return;
                }
                match dpapi_load(&self.auth_path) {
                    Some(creds) => self.start_with_creds(creds, false),
                    None => self.emit_dc("authError", json!({ "message": "Nenhuma sessão salva encontrada." })),
                }
            }

            "reconnect" => {
                if let Some(creds) = self.current_creds().or_else(|| dpapi_load(&self.auth_path)) {
                    self.start_with_creds(creds, false);
                }
            }

            "loginToken" => {
                let raw = v["token"].as_str().unwrap_or("");
                let is_bot = v["bot"].as_bool().unwrap_or(false);
                let Some(creds) = AuthCreds::parse(raw, is_bot) else {
                    self.emit_dc("loginResult", json!({ "ok": false, "error": "Token muito curto ou inválido." }));
                    return;
                };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                let auth_path = self.auth_path.clone();
                let state = self.state.clone();
                let session = self.session.clone();
                let voice = self.voice.clone();
                std::thread::spawn(move || match rest::validate_token(&agent, &creds) {
                    Ok(user) => {
                        let _ = dpapi_save(&auth_path, &creds);
                        (emit)(json!({ "t": "dc", "ev": "loginResult", "d": { "ok": true, "user": compact_user(&user) } }));
                        launch_gw_bg(creds, auth_path, state, session, voice, emit);
                    }
                    Err(e) => {
                        (emit)(json!({ "t": "dc", "ev": "loginResult", "d": { "ok": false, "error": e } }));
                    }
                });
            }

            "loginEmail" => {
                let email = v["email"].as_str().unwrap_or("").to_string();
                let password = v["password"].as_str().unwrap_or("").to_string();
                if email.trim().is_empty() || password.is_empty() {
                    self.emit_dc("loginResult", json!({ "ok": false, "error": "Preencha e-mail e senha." }));
                    return;
                }
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                let auth_path = self.auth_path.clone();
                let state = self.state.clone();
                let session = self.session.clone();
                let voice = self.voice.clone();
                std::thread::spawn(move || match rest::auth_login(&agent, &email, &password) {
                    LoginOutcome::Token(tok) => {
                        let creds = AuthCreds { token: tok, is_bot: false };
                        let _ = dpapi_save(&auth_path, &creds);
                        (emit)(json!({ "t": "dc", "ev": "loginResult", "d": { "ok": true } }));
                        launch_gw_bg(creds, auth_path, state, session, voice, emit);
                    }
                    LoginOutcome::MfaRequired { ticket } => {
                        (emit)(json!({ "t": "dc", "ev": "loginResult", "d": { "ok": false, "mfa": true, "ticket": ticket } }));
                    }
                    LoginOutcome::CaptchaRequired => {
                        (emit)(json!({ "t": "dc", "ev": "loginResult", "d": { "ok": false, "captcha": true, "error": "O Discord exigiu verificação de segurança (CAPTCHA) para login por senha. Use a aba Token ao lado." } }));
                    }
                    LoginOutcome::Error(e) => {
                        (emit)(json!({ "t": "dc", "ev": "loginResult", "d": { "ok": false, "error": e } }));
                    }
                });
            }

            "loginMfa" => {
                let ticket = v["ticket"].as_str().unwrap_or("").to_string();
                let code = v["code"].as_str().unwrap_or("").to_string();
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                let auth_path = self.auth_path.clone();
                let state = self.state.clone();
                let session = self.session.clone();
                let voice = self.voice.clone();
                std::thread::spawn(move || match rest::auth_mfa_totp(&agent, &ticket, &code) {
                    Ok(tok) => {
                        let creds = AuthCreds { token: tok, is_bot: false };
                        let _ = dpapi_save(&auth_path, &creds);
                        (emit)(json!({ "t": "dc", "ev": "loginResult", "d": { "ok": true } }));
                        launch_gw_bg(creds, auth_path, state, session, voice, emit);
                    }
                    Err(e) => {
                        (emit)(json!({ "t": "dc", "ev": "loginResult", "d": { "ok": false, "mfa": true, "ticket": ticket, "error": e } }));
                    }
                });
            }

            "logout" => {
                self.voice.stop_mic_test();
                self.voice.stop_active(true);
                self.stop_gateway();
                let _ = std::fs::remove_file(&self.auth_path);
                if let Ok(mut s) = self.state.lock() {
                    s.clear();
                }
                self.emit_dc("loggedOut", json!({}));
            }

            "fetchMessages" => {
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                let before = v["before"].as_str().map(String::from);
                let force = v["force"].as_bool().unwrap_or(false);
                if cid.is_empty() {
                    return;
                }
                // Entrega cache imediato (0 ms) se já tivermos mensagens e não for paginação
                if before.is_none() && !force {
                    if let Ok(s) = self.state.lock() {
                        if let Some(cached) = s.messages.get(&cid) {
                            if !cached.is_empty() {
                                self.emit_dc(
                                    "messages",
                                    json!({ "channel_id": cid, "messages": cached, "prepend": false, "cached": true, "hasMore": cached.len() >= 45 }),
                                );
                            }
                        }
                    }
                }
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let state = self.state.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || {
                    match rest::fetch_messages(&agent, &creds, &cid, before.as_deref(), 50) {
                        Ok(raw) => {
                            let has_more = raw.len() >= 50;
                            let mut compacted: Vec<Value> = raw.iter().map(compact_message).collect();
                            compacted.reverse(); // ordem cronológica (mais antigas -> mais novas)
                            if let Ok(mut s) = state.lock() {
                                s.cache_messages(&cid, &compacted, before.is_some());
                            }
                            (emit)(json!({
                                "t": "dc",
                                "ev": "messages",
                                "d": {
                                    "channel_id": cid,
                                    "messages": compacted,
                                    "prepend": before.is_some(),
                                    "cached": false,
                                    "hasMore": has_more,
                                }
                            }));
                        }
                        Err(e) => {
                            (emit)(json!({ "t": "dc", "ev": "error", "d": { "channel_id": cid, "message": e } }));
                        }
                    }
                });
            }

            "sendMessage" => {
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                let content = v["content"].as_str().unwrap_or("").to_string();
                let reply_id = v["replyTo"].as_str().map(String::from);
                let reply_ping = v["replyPing"].as_bool().unwrap_or(true);
                let nonce = v["nonce"].as_str().map(String::from).unwrap_or_else(make_nonce);
                let files: Vec<UploadFile> = v["files"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|f| {
                                let name = f["name"].as_str()?.to_string();
                                let mime = f["mime"].as_str().unwrap_or("application/octet-stream").to_string();
                                let b64 = f["data"].as_str()?;
                                let bytes = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
                                Some(UploadFile { name, mime, bytes })
                            })
                            .collect()
                    })
                    .unwrap_or_default();

                if cid.is_empty() || (content.trim().is_empty() && files.is_empty()) {
                    return;
                }
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || {
                    let r_ref = reply_id.as_deref().map(|id| (id, reply_ping));
                    match rest::send_message(&agent, &creds, &cid, &content, r_ref, &nonce, &files) {
                        Ok(msg) => {
                            (emit)(json!({
                                "t": "dc",
                                "ev": "messageSent",
                                "d": { "nonce": nonce, "message": compact_message(&msg) }
                            }));
                        }
                        Err(e) => {
                            (emit)(json!({
                                "t": "dc",
                                "ev": "messageFailed",
                                "d": { "channel_id": cid, "nonce": nonce, "error": e }
                            }));
                        }
                    }
                });
            }

            "editMessage" => {
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                let mid = v["messageId"].as_str().unwrap_or("").to_string();
                let content = v["content"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || {
                    if let Err(e) = rest::edit_message(&agent, &creds, &cid, &mid, &content) {
                        (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } }));
                    }
                });
            }

            "deleteMessage" => {
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                let mid = v["messageId"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || {
                    if let Err(e) = rest::delete_message(&agent, &creds, &cid, &mid) {
                        (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } }));
                    }
                });
            }

            "typing" => {
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                if cid.is_empty() {
                    return;
                }
                let should_send = {
                    let mut m = self.last_typing.lock().unwrap();
                    let now = Instant::now();
                    if m.get(&cid).is_some_and(|t| now.duration_since(*t) < Duration::from_secs(7)) {
                        false
                    } else {
                        m.insert(cid.clone(), now);
                        true
                    }
                };
                if !should_send {
                    return;
                }
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                std::thread::spawn(move || rest::trigger_typing(&agent, &creds, &cid));
            }

            "ack" => {
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                let mid = v["messageId"].as_str().unwrap_or("").to_string();
                if cid.is_empty() || mid.is_empty() {
                    return;
                }
                if let Ok(mut s) = self.state.lock() {
                    s.read_states.insert(
                        cid.clone(),
                        protocol::ReadState { last_message_id: mid.clone(), mention_count: 0 },
                    );
                }
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                std::thread::spawn(move || rest::ack_message(&agent, &creds, &cid, &mid));
            }

            "react" => {
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                let mid = v["messageId"].as_str().unwrap_or("").to_string();
                let emoji = v["emoji"].as_str().unwrap_or("").to_string();
                let add = v["add"].as_bool().unwrap_or(true);
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || {
                    if let Err(e) = rest::toggle_reaction(&agent, &creds, &cid, &mid, &emoji, add) {
                        (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } }));
                    }
                });
            }

            "subscribeGuild" => {
                let gid = v["guildId"].as_str().unwrap_or("");
                let cid = v["channelId"].as_str().unwrap_or("");
                if gid.is_empty() || cid.is_empty() {
                    return;
                }
                // OP 14 Lazy Guild: ativa typing, threads, presenças e lista de membros em tempo real!
                self.send_gw(json!({
                    "op": OP_LAZY_GUILD,
                    "d": {
                        "guild_id": gid,
                        "typing": true,
                        "threads": true,
                        "activities": true,
                        "members": [],
                        "channels": {
                            cid: [[0, 99]]
                        }
                    }
                }));
            }

            "fetchPins" => {
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::fetch_pins(&agent, &creds, &cid) {
                    Ok(arr) => {
                        let pins: Vec<Value> = arr.iter().map(compact_message).collect();
                        (emit)(json!({ "t": "dc", "ev": "pins", "d": { "channel_id": cid, "messages": pins } }));
                    }
                    Err(e) => {
                        (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } }));
                    }
                });
            }

            "setPin" => {
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                let mid = v["messageId"].as_str().unwrap_or("").to_string();
                let pin = v["pin"].as_bool().unwrap_or(true);
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || {
                    if let Err(e) = rest::set_pin(&agent, &creds, &cid, &mid, pin) {
                        (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } }));
                    }
                });
            }

            "search" => {
                let gid = v["guildId"].as_str().map(String::from);
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                let query = v["query"].as_str().unwrap_or("").to_string();
                if query.trim().is_empty() {
                    return;
                }
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || {
                    match rest::search_messages(&agent, &creds, gid.as_deref(), &cid, &query) {
                        Ok(res) => {
                            let total = res["total_results"].as_u64().unwrap_or(0);
                            let mut hits = Vec::new();
                            if let Some(groups) = res["messages"].as_array() {
                                for grp in groups {
                                    if let Some(arr) = grp.as_array() {
                                        if let Some(m) = arr.iter().find(|x| x["hit"].as_bool().unwrap_or(false)).or_else(|| arr.first()) {
                                            hits.push(compact_message(m));
                                        }
                                    }
                                }
                            }
                            (emit)(json!({ "t": "dc", "ev": "searchResults", "d": { "query": query, "total": total, "messages": hits } }));
                        }
                        Err(e) => {
                            (emit)(json!({ "t": "dc", "ev": "searchResults", "d": { "query": query, "total": 0, "messages": [], "error": e } }));
                        }
                    }
                });
            }

            "openDm" => {
                let uid = v["userId"].as_str().unwrap_or("").to_string();
                if uid.is_empty() {
                    return;
                }
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let state = self.state.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::open_dm(&agent, &creds, &uid) {
                    Ok(ch) => {
                        if let Some(recs) = ch["recipients"].as_array() {
                            if let Ok(mut s) = state.lock() {
                                for u in recs {
                                    s.upsert_user(u);
                                }
                            }
                        }
                        let cc = compact_channel(&ch);
                        if let Ok(mut s) = state.lock() {
                            if let Some(id) = cc["id"].as_str() {
                                s.private_channels.insert(id.to_string(), cc.clone());
                            }
                        }
                        (emit)(json!({ "t": "dc", "ev": "dmOpened", "d": { "channel": cc } }));
                    }
                    Err(e) => {
                        (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } }));
                    }
                });
            }

            "fetchProfile" => {
                let uid = v["userId"].as_str().unwrap_or("").to_string();
                let gid = v["guildId"].as_str().map(String::from);
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                let effects_cache = self.profile_effects.clone();
                std::thread::spawn(move || match rest::fetch_user_profile(&agent, &creds, &uid, gid.as_deref()) {
                    Ok(p) => {
                        let user = compact_user(&p["user"]);
                        let up = &p["user_profile"];
                        let gmp = &p["guild_member_profile"];
                        let gm = &p["guild_member"];
                        let bio = gmp["bio"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .or_else(|| up["bio"].as_str())
                            .or_else(|| p["user"]["bio"].as_str())
                            .unwrap_or("");
                        let pronouns = gmp["pronouns"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .or_else(|| up["pronouns"].as_str())
                            .unwrap_or("");
                        let guild_banner = gm["banner"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .or_else(|| gmp["banner"].as_str().filter(|s| !s.is_empty()));
                        let banner = guild_banner
                            .or_else(|| up["banner"].as_str().filter(|s| !s.is_empty()))
                            .or_else(|| p["user"]["banner"].as_str().filter(|s| !s.is_empty()));
                        let banner_is_guild = guild_banner.is_some();
                        let accent = gmp["accent_color"]
                            .as_u64()
                            .or_else(|| up["accent_color"].as_u64())
                            .or_else(|| p["user"]["accent_color"].as_u64());
                        let theme_colors = gmp["theme_colors"]
                            .as_array()
                            .filter(|a| a.len() >= 2)
                            .or_else(|| up["theme_colors"].as_array().filter(|a| a.len() >= 2))
                            .cloned();
                        let profile_effect = gmp["profile_effect"]["id"]
                            .as_str()
                            .or_else(|| up["profile_effect"]["id"].as_str());
                        // Resolve camadas visuais reais do Efeito de Perfil (catálogo em cache)
                        let effect_layers: Vec<Value> = if let Some(eff_id) = profile_effect {
                            let need_fetch = effects_cache.lock().unwrap().is_none();
                            if need_fetch {
                                if let Ok(cat) = rest::fetch_profile_effects(&agent, &creds) {
                                    *effects_cache.lock().unwrap() = Some(cat);
                                } else {
                                    *effects_cache.lock().unwrap() = Some(HashMap::new());
                                }
                            }
                            effects_cache
                                .lock()
                                .unwrap()
                                .as_ref()
                                .and_then(|m| m.get(eff_id))
                                .cloned()
                                .unwrap_or_default()
                        } else {
                            Vec::new()
                        };
                        let mut badges: Vec<Value> = p["badges"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .map(|b| {
                                        json!({
                                            "id": b["id"].as_str(),
                                            "description": b["description"].as_str().unwrap_or(""),
                                            "icon": b["icon"].as_str(),
                                        })
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        if let Some(gb) = p["guild_badges"].as_array() {
                            for b in gb {
                                badges.push(json!({
                                    "id": b["id"].as_str(),
                                    "description": b["description"].as_str().unwrap_or(""),
                                    "icon": b["icon"].as_str(),
                                }));
                            }
                        }
                        let connected: Vec<Value> = p["connected_accounts"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .take(8)
                                    .map(|c| {
                                        json!({
                                            "type": c["type"].as_str().unwrap_or(""),
                                            "name": c["name"].as_str().unwrap_or(""),
                                            "verified": c["verified"].as_bool().unwrap_or(false),
                                        })
                                    })
                                    .collect()
                            })
                            .unwrap_or_default();
                        let mutual_guilds: Vec<Value> = p["mutual_guilds"]
                            .as_array()
                            .map(|a| a.iter().take(24).cloned().collect())
                            .unwrap_or_default();
                        let mutual_friends_count = p["mutual_friends_count"].as_u64().unwrap_or(0);
                        let guild_member = p.get("guild_member").filter(|m| m.is_object()).map(|m| {
                            json!({
                                "nick": m["nick"].as_str(),
                                "avatar": m["avatar"].as_str(),
                                "banner": m["banner"].as_str(),
                                "joined_at": m["joined_at"].as_str(),
                                "roles": m["roles"].as_array().cloned().unwrap_or_default(),
                                "communication_disabled_until": m["communication_disabled_until"].as_str(),
                            })
                        });
                        (emit)(json!({
                            "t": "dc",
                            "ev": "profile",
                            "d": {
                                "user": user,
                                "guild_id": gid,
                                "bio": bio,
                                "pronouns": pronouns,
                                "banner": banner,
                                "banner_is_guild": banner_is_guild,
                                "accent_color": accent,
                                "theme_colors": theme_colors,
                                "profile_effect": profile_effect,
                                "profile_effect_layers": effect_layers,
                                "badges": badges,
                                "connected_accounts": connected,
                                "premium_since": p["premium_since"].as_str(),
                                "premium_guild_since": p["premium_guild_since"].as_str(),
                                "mutual_guilds": mutual_guilds,
                                "mutual_friends_count": mutual_friends_count,
                                "guild_member": guild_member,
                            }
                        }));
                    }
                    Err(_) => {}
                });
            }

            "setStatus" => {
                let status = v["status"].as_str().map(String::from);
                let custom = v.get("customStatus").map(|x| x.as_str().map(String::from));
                let st_for_gw = status.clone().unwrap_or_else(|| {
                    self.state.lock().map(|s| s.my_status.clone()).unwrap_or_else(|_| "online".into())
                });
                if let Some(ref st) = status {
                    if let Ok(mut s) = self.state.lock() {
                        s.my_status = st.clone();
                    }
                }
                let activities = match &custom {
                    Some(Some(txt)) if !txt.trim().is_empty() => json!([{
                        "name": "Custom Status",
                        "type": 4,
                        "state": txt.trim(),
                    }]),
                    _ => json!([]),
                };
                self.send_gw(json!({
                    "op": OP_PRESENCE_UPDATE,
                    "d": {
                        "status": st_for_gw,
                        "since": 0,
                        "activities": activities,
                        "afk": st_for_gw == "idle",
                    }
                }));
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                std::thread::spawn(move || {
                    let ct_ref = custom.as_ref().map(|opt| opt.as_deref());
                    let _ = rest::update_settings(&agent, &creds, status.as_deref(), ct_ref);
                });
            }

            "previewInvite" => {
                let code = v["code"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::fetch_invite(&agent, &creds, &code) {
                    Ok(inv) => {
                        (emit)(json!({
                            "t": "dc",
                            "ev": "invitePreview",
                            "d": {
                                "ok": true,
                                "code": inv["code"].as_str().unwrap_or(&code),
                                "guild": {
                                    "id": inv["guild"]["id"].as_str(),
                                    "name": inv["guild"]["name"].as_str(),
                                    "icon": inv["guild"]["icon"].as_str(),
                                    "description": inv["guild"]["description"].as_str(),
                                },
                                "members": inv["approximate_member_count"].as_u64(),
                                "online": inv["approximate_presence_count"].as_u64(),
                            }
                        }));
                    }
                    Err(e) => {
                        (emit)(json!({ "t": "dc", "ev": "invitePreview", "d": { "ok": false, "error": e } }));
                    }
                });
            }

            "joinInvite" => {
                let code = v["code"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::accept_invite(&agent, &creds, &code) {
                    Ok(inv) => {
                        (emit)(json!({ "t": "dc", "ev": "inviteJoined", "d": { "ok": true, "guild_id": inv["guild"]["id"].as_str() } }));
                    }
                    Err(e) => {
                        (emit)(json!({ "t": "dc", "ev": "inviteJoined", "d": { "ok": false, "error": e } }));
                    }
                });
            }

            "downloadAttachment" => {
                let url = v["url"].as_str().unwrap_or("").to_string();
                let filename = v["filename"].as_str().unwrap_or("anexo").to_string();
                if url.is_empty() {
                    return;
                }
                let safe: String = filename
                    .chars()
                    .map(|c| if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
                    .collect();
                let mut dest = self.downloads_dir.join(&safe);
                if dest.exists() {
                    let stem = dest.file_stem().and_then(|s| s.to_str()).unwrap_or("arquivo").to_string();
                    let ext = dest.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
                    for i in 1..1000 {
                        let cand = self.downloads_dir.join(format!("{stem} ({i}){ext}"));
                        if !cand.exists() {
                            dest = cand;
                            break;
                        }
                    }
                }
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::download_file(&agent, &url, &dest) {
                    Ok(()) => {
                        (emit)(json!({ "t": "dc", "ev": "downloaded", "d": { "ok": true, "path": dest.to_string_lossy(), "name": safe } }));
                    }
                    Err(e) => {
                        (emit)(json!({ "t": "dc", "ev": "downloaded", "d": { "ok": false, "error": e } }));
                    }
                });
            }

            "stats" => {
                if let Ok(s) = self.state.lock() {
                    let msg_count: usize = s.messages.values().map(|v| v.len()).sum();
                    self.emit_dc(
                        "stats",
                        json!({
                            "connected": s.connected,
                            "ping": s.gateway_ping_ms,
                            "guilds": s.guilds.len(),
                            "dms": s.private_channels.len(),
                            "users": s.users.len(),
                            "cachedMessages": msg_count,
                        }),
                    );
                }
            }

            "clearCache" => {
                if let Ok(mut s) = self.state.lock() {
                    s.messages.clear();
                    s.message_lru.clear();
                }
                self.emit_dc("notice", json!({ "message": "Cache de mensagens limpo em RAM." }));
            }

            // ── Social, Relacionamentos e Notas ──
            "fetchMutualFriends" => {
                let uid = v["userId"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::fetch_mutual_friends(&agent, &creds, &uid) {
                    Ok(arr) => {
                        let users: Vec<Value> = arr.iter().map(compact_user).collect();
                        (emit)(json!({ "t": "dc", "ev": "mutualFriends", "d": { "user_id": uid, "users": users } }));
                    }
                    Err(_) => {
                        (emit)(json!({ "t": "dc", "ev": "mutualFriends", "d": { "user_id": uid, "users": [] } }));
                    }
                });
            }

            "setNote" => {
                let uid = v["userId"].as_str().unwrap_or("").to_string();
                let note = v["note"].as_str().unwrap_or("").to_string();
                if uid.is_empty() { return; }
                if let Ok(mut s) = self.state.lock() {
                    if note.is_empty() { s.notes.remove(&uid); } else { s.notes.insert(uid.clone(), note.clone()); }
                }
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                std::thread::spawn(move || { let _ = rest::set_user_note(&agent, &creds, &uid, &note); });
            }

            "addFriend" => {
                let username = v["username"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::add_friend(&agent, &creds, &username) {
                    Ok(_) => (emit)(json!({ "t": "dc", "ev": "notice", "d": { "message": format!("Pedido de amizade enviado para {username}!") } })),
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "acceptFriend" => {
                let uid = v["userId"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::accept_friend(&agent, &creds, &uid) {
                    Ok(_) => (emit)(json!({ "t": "dc", "ev": "notice", "d": { "message": "Amigo adicionado!" } })),
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "removeRelationship" => {
                let uid = v["userId"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::remove_relationship(&agent, &creds, &uid) {
                    Ok(_) => (emit)(json!({ "t": "dc", "ev": "notice", "d": { "message": "Relacionamento atualizado." } })),
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "blockUser" => {
                let uid = v["userId"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::block_user(&agent, &creds, &uid) {
                    Ok(_) => (emit)(json!({ "t": "dc", "ev": "notice", "d": { "message": "Usuário bloqueado." } })),
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            // ── Conta e Perfil Próprio ──
            "updateMyAccount" => {
                let gname = v["globalName"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let state = self.state.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::update_my_account(&agent, &creds, &gname) {
                    Ok(u) => {
                        let cu = compact_user(&u);
                        if let Ok(mut s) = state.lock() {
                            if let Some(me) = s.me.as_mut() {
                                me["global_name"] = cu["global_name"].clone();
                            }
                        }
                        (emit)(json!({ "t": "dc", "ev": "meUpdated", "d": { "user": cu, "notice": "Nome exibido atualizado!" } }));
                    }
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "updateMyProfile" => {
                let bio = v.get("bio").and_then(|x| x.as_str()).map(String::from);
                let pronouns = v.get("pronouns").and_then(|x| x.as_str()).map(String::from);
                let accent = v.get("accentColor").map(|x| x.as_u64());
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let state = self.state.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || {
                    match rest::update_my_profile(&agent, &creds, bio.as_deref(), pronouns.as_deref(), accent) {
                        Ok(_) => {
                            if let Ok(mut s) = state.lock() {
                                if let Some(me) = s.me.as_mut() {
                                    if let Some(ref b) = bio { me["bio"] = json!(b); }
                                    if let Some(ref p) = pronouns { me["pronouns"] = json!(p); }
                                    if let Some(a) = accent { me["accent_color"] = match a { Some(n) => json!(n), None => Value::Null }; }
                                }
                            }
                            (emit)(json!({
                                "t": "dc", "ev": "meUpdated",
                                "d": { "bio": bio, "pronouns": pronouns, "accent_color": accent.flatten(), "notice": "Perfil salvo no Discord!" }
                            }));
                        }
                        Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                    }
                });
            }

            "updateMyGuildNick" => {
                let gid = v["guildId"].as_str().unwrap_or("").to_string();
                let nick = v["nick"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let state = self.state.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::update_my_guild_nick(&agent, &creds, &gid, &nick) {
                    Ok(_) => {
                        if let Ok(mut s) = state.lock() {
                            if nick.trim().is_empty() { s.my_guild_nicks.remove(&gid); }
                            else { s.my_guild_nicks.insert(gid.clone(), nick.trim().to_string()); }
                        }
                        (emit)(json!({ "t": "dc", "ev": "myNickUpdated", "d": { "guild_id": gid, "nick": nick.trim() } }));
                    }
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            // ── Moderação & Gerenciamento de Membros ──
            "kickMember" => {
                let gid = v["guildId"].as_str().unwrap_or("").to_string();
                let uid = v["userId"].as_str().unwrap_or("").to_string();
                let reason = v["reason"].as_str().map(String::from);
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::kick_member(&agent, &creds, &gid, &uid, reason.as_deref()) {
                    Ok(_) => (emit)(json!({ "t": "dc", "ev": "notice", "d": { "message": "Membro expulso do servidor." } })),
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "banMember" => {
                let gid = v["guildId"].as_str().unwrap_or("").to_string();
                let uid = v["userId"].as_str().unwrap_or("").to_string();
                let del = v["deleteSeconds"].as_u64().unwrap_or(0);
                let reason = v["reason"].as_str().map(String::from);
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::ban_member(&agent, &creds, &gid, &uid, del, reason.as_deref()) {
                    Ok(_) => (emit)(json!({ "t": "dc", "ev": "notice", "d": { "message": "Usuário banido do servidor." } })),
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "unbanMember" => {
                let gid = v["guildId"].as_str().unwrap_or("").to_string();
                let uid = v["userId"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::unban_member(&agent, &creds, &gid, &uid) {
                    Ok(_) => (emit)(json!({ "t": "dc", "ev": "unbanned", "d": { "guild_id": gid, "user_id": uid } })),
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "fetchBans" => {
                let gid = v["guildId"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::fetch_bans(&agent, &creds, &gid) {
                    Ok(arr) => {
                        let list: Vec<Value> = arr.iter().map(|b| json!({
                            "reason": b["reason"].as_str(),
                            "user": compact_user(&b["user"]),
                        })).collect();
                        (emit)(json!({ "t": "dc", "ev": "bans", "d": { "guild_id": gid, "bans": list } }));
                    }
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "timeoutMember" => {
                let gid = v["guildId"].as_str().unwrap_or("").to_string();
                let uid = v["userId"].as_str().unwrap_or("").to_string();
                let until = v["until"].as_str().map(String::from);
                let reason = v["reason"].as_str().map(String::from);
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::timeout_member(&agent, &creds, &gid, &uid, until.as_deref(), reason.as_deref()) {
                    Ok(_) => {
                        let msg = if until.is_some() { "Membro colocado de castigo (timeout)." } else { "Castigo removido." };
                        (emit)(json!({ "t": "dc", "ev": "notice", "d": { "message": msg } }));
                    }
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "setMemberNick" => {
                let gid = v["guildId"].as_str().unwrap_or("").to_string();
                let uid = v["userId"].as_str().unwrap_or("").to_string();
                let nick = v["nick"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::set_member_nick(&agent, &creds, &gid, &uid, &nick) {
                    Ok(_) => (emit)(json!({ "t": "dc", "ev": "notice", "d": { "message": "Apelido atualizado." } })),
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "setMemberRoles" => {
                let gid = v["guildId"].as_str().unwrap_or("").to_string();
                let uid = v["userId"].as_str().unwrap_or("").to_string();
                let roles: Vec<String> = v["roles"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::set_member_roles(&agent, &creds, &gid, &uid, &roles) {
                    Ok(_) => (emit)(json!({ "t": "dc", "ev": "notice", "d": { "message": "Cargos atualizados!" } })),
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "modifyVoiceMember" => {
                let gid = v["guildId"].as_str().unwrap_or("").to_string();
                let uid = v["userId"].as_str().unwrap_or("").to_string();
                let mute = v.get("mute").and_then(|x| x.as_bool());
                let deaf = v.get("deaf").and_then(|x| x.as_bool());
                let target_ch = v.get("channelId").and_then(|x| x.as_str()).map(String::from);
                let disc = v["disconnect"].as_bool().unwrap_or(false);
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::modify_voice_member(
                    &agent,
                    &creds,
                    &gid,
                    &uid,
                    mute,
                    deaf,
                    target_ch.as_deref(),
                    disc,
                ) {
                    Ok(_) => {
                        let msg = if disc {
                            "Participante desconectado da chamada."
                        } else if target_ch.is_some() {
                            "Participante movido de canal de voz."
                        } else {
                            "Estado de voz atualizado."
                        };
                        (emit)(json!({ "t": "dc", "ev": "notice", "d": { "message": msg } }));
                    }
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            // ── Servidores, Canais, Convites, Tópicos e Caixa de Entrada ──
            "createInvite" => {
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                let max_age = v["maxAge"].as_u64().unwrap_or(86400);
                let max_uses = v["maxUses"].as_u64().unwrap_or(0);
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::create_invite(&agent, &creds, &cid, max_age, max_uses) {
                    Ok(inv) => {
                        let code = inv["code"].as_str().unwrap_or("");
                        (emit)(json!({ "t": "dc", "ev": "inviteCreated", "d": { "code": code, "url": format!("https://discord.gg/{code}") } }));
                    }
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "updateGuildSettings" => {
                let gid = v["guildId"].as_str().unwrap_or("null").to_string();
                let patch = v["patch"].clone();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let state = self.state.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::update_guild_settings(&agent, &creds, &gid, &patch) {
                    Ok(res) => {
                        let (k, cv) = compact_guild_setting(&res);
                        if let Ok(mut s) = state.lock() {
                            s.guild_settings.insert(k.clone(), cv.clone());
                        }
                        (emit)(json!({ "t": "dc", "ev": "guildSettings", "d": { "guild_id": k, "settings": cv } }));
                    }
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "leaveGuild" => {
                let gid = v["guildId"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::leave_guild(&agent, &creds, &gid) {
                    Ok(_) => (emit)(json!({ "t": "dc", "ev": "notice", "d": { "message": "Você saiu do servidor." } })),
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "createChannel" => {
                let gid = v["guildId"].as_str().unwrap_or("").to_string();
                let name = v["name"].as_str().unwrap_or("").to_string();
                let kind = v["kind"].as_u64().unwrap_or(0);
                let parent_id = v["parentId"].as_str().map(String::from);
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::create_channel(&agent, &creds, &gid, &name, kind, parent_id.as_deref()) {
                    Ok(_) => (emit)(json!({ "t": "dc", "ev": "notice", "d": { "message": format!("Canal #{name} criado!") } })),
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "editChannel" => {
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                let patch = v["patch"].clone();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::edit_channel(&agent, &creds, &cid, &patch) {
                    Ok(_) => (emit)(json!({ "t": "dc", "ev": "notice", "d": { "message": "Canal atualizado!" } })),
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "deleteChannel" => {
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::delete_channel(&agent, &creds, &cid) {
                    Ok(_) => (emit)(json!({ "t": "dc", "ev": "notice", "d": { "message": "Canal excluído." } })),
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "createThread" => {
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                let mid = v["messageId"].as_str().unwrap_or("").to_string();
                let name = v["name"].as_str().unwrap_or("Tópico").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::create_thread(&agent, &creds, &cid, &mid, &name) {
                    Ok(th) => {
                        (emit)(json!({ "t": "dc", "ev": "threadCreated", "d": { "thread": compact_channel(&th) } }));
                    }
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "fetchMentions" => {
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::fetch_mentions(&agent, &creds, 25) {
                    Ok(arr) => {
                        let list: Vec<Value> = arr.iter().map(compact_message).collect();
                        (emit)(json!({ "t": "dc", "ev": "mentions", "d": { "messages": list } }));
                    }
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "closeDm" => {
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let state = self.state.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::close_dm(&agent, &creds, &cid) {
                    Ok(_) => {
                        if let Ok(mut s) = state.lock() {
                            s.private_channels.remove(&cid);
                        }
                        (emit)(json!({ "t": "dc", "ev": "channelDelete", "d": { "channel_id": cid } }));
                    }
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "bulkAck" => {
                let items = v["items"].as_array().cloned().unwrap_or_default();
                if items.is_empty() { return; }
                if let Ok(mut s) = self.state.lock() {
                    for it in &items {
                        if let (Some(cid), Some(mid)) = (it["channel_id"].as_str(), it["message_id"].as_str()) {
                            s.read_states.insert(
                                cid.to_string(),
                                protocol::ReadState { last_message_id: mid.to_string(), mention_count: 0 },
                            );
                        }
                    }
                }
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                std::thread::spawn(move || { let _ = rest::bulk_ack(&agent, &creds, &items); });
            }

            // ── Voz Nativa em Rust (Voice Gateway v8 + DAVE E2EE + WASAPI + Opus) ──
            "joinVoice" => {
                let gid = v["guildId"].as_str().filter(|s| !s.is_empty()).map(String::from);
                let cid = v["channelId"].as_str().unwrap_or("").to_string();
                let ring = v["ring"].as_bool().unwrap_or(false);
                if cid.is_empty() { return; }
                let (self_mute, self_deaf) = self.voice.get_mute_deaf();
                self.voice.begin_join(gid.clone(), cid.clone());
                self.send_gw(json!({
                    "op": OP_VOICE_STATE_UPDATE,
                    "d": {
                        "guild_id": gid,
                        "channel_id": cid,
                        "self_mute": self_mute,
                        "self_deaf": self_deaf,
                        "self_video": false,
                    }
                }));
                if ring && gid.is_none() {
                    if let Some(creds) = self.current_creds() {
                        let agent = self.agent.clone();
                        std::thread::spawn(move || rest::ring_dm_call(&agent, &creds, &cid));
                    }
                }
            }

            "leaveVoice" => {
                let prev_gid = self.voice.current_channel().and_then(|(g, _)| g);
                self.voice.leave();
                self.send_gw(json!({
                    "op": OP_VOICE_STATE_UPDATE,
                    "d": {
                        "guild_id": prev_gid,
                        "channel_id": Value::Null,
                        "self_mute": false,
                        "self_deaf": false,
                        "self_video": false,
                    }
                }));
            }

            "setVoiceMuteDeaf" => {
                let m = v.get("mute").and_then(|x| x.as_bool());
                let d = v.get("deaf").and_then(|x| x.as_bool());
                let (self_mute, self_deaf) = self.voice.set_mute_deaf(m, d);
                if let Some((gid, cid)) = self.voice.current_channel() {
                    self.send_gw(json!({
                        "op": OP_VOICE_STATE_UPDATE,
                        "d": {
                            "guild_id": gid,
                            "channel_id": cid,
                            "self_mute": self_mute,
                            "self_deaf": self_deaf,
                            "self_video": false,
                        }
                    }));
                }
                self.emit_dc("voiceMuteDeaf", json!({ "self_mute": self_mute, "self_deaf": self_deaf }));
            }

            "listAudioDevices" => {
                let info = self.voice.list_devices();
                self.emit_dc("audioDevices", info);
            }

            "updateVoiceSettings" => {
                self.voice.update_settings(v);
            }

            "setPtt" => {
                self.voice.set_ptt_active(v["active"].as_bool().unwrap_or(false));
            }

            "setUserAudio" => {
                let uid = v["userId"].as_str().unwrap_or("");
                let vol = v.get("volume").and_then(|x| x.as_f64()).map(|x| x as f32);
                let muted = v.get("muted").and_then(|x| x.as_bool());
                if !uid.is_empty() {
                    self.voice.set_user_audio(uid, vol, muted);
                }
            }

            "micTest" => {
                if v["on"].as_bool().unwrap_or(false) {
                    self.voice.start_mic_test();
                } else {
                    self.voice.stop_mic_test();
                }
            }

            // ── GIFs (Tenor via Discord), Nova DM/Grupo & Prévias de Convite Inline ──
            "searchGifs" => {
                let query = v["query"].as_str().unwrap_or("").to_string();
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::search_gifs(&agent, &creds, &query) {
                    Ok(gifs) => (emit)(json!({ "t": "dc", "ev": "gifResults", "d": { "query": query, "gifs": gifs } })),
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "gifResults", "d": { "query": query, "gifs": [], "error": e } })),
                });
            }

            "createGroupDm" => {
                let ids: Vec<String> = v["userIds"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                if ids.is_empty() { return; }
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let state = self.state.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::create_group_dm(&agent, &creds, &ids) {
                    Ok(ch) => {
                        if let Some(recs) = ch["recipients"].as_array() {
                            if let Ok(mut s) = state.lock() {
                                for u in recs { s.upsert_user(u); }
                            }
                        }
                        let cc = compact_channel(&ch);
                        if let Ok(mut s) = state.lock() {
                            if let Some(id) = cc["id"].as_str() {
                                s.private_channels.insert(id.to_string(), cc.clone());
                            }
                        }
                        (emit)(json!({ "t": "dc", "ev": "dmOpened", "d": { "channel": cc } }));
                    }
                    Err(e) => (emit)(json!({ "t": "dc", "ev": "error", "d": { "message": e } })),
                });
            }

            "previewInlineInvite" => {
                let code = v["code"].as_str().unwrap_or("").to_string();
                if code.is_empty() { return; }
                let Some(creds) = self.current_creds() else { return };
                let agent = self.agent.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || match rest::fetch_invite(&agent, &creds, &code) {
                    Ok(inv) => {
                        (emit)(json!({
                            "t": "dc",
                            "ev": "inlineInvite",
                            "d": {
                                "ok": true,
                                "code": code,
                                "guild": {
                                    "id": inv["guild"]["id"].as_str(),
                                    "name": inv["guild"]["name"].as_str(),
                                    "icon": inv["guild"]["icon"].as_str(),
                                },
                                "members": inv["approximate_member_count"].as_u64(),
                                "online": inv["approximate_presence_count"].as_u64(),
                            }
                        }));
                    }
                    Err(_) => {
                        (emit)(json!({ "t": "dc", "ev": "inlineInvite", "d": { "ok": false, "code": code } }));
                    }
                });
            }

            _ => {}
        }
    }
}

fn launch_gw_bg(
    creds: AuthCreds,
    auth_path: PathBuf,
    state: Arc<Mutex<DiscordState>>,
    session: Arc<Mutex<Option<ActiveSession>>>,
    voice: Arc<VoiceManager>,
    emit: EventCallback,
) {
    if let Ok(mut g) = session.lock() {
        if let Some(old) = g.take() {
            old.stop.store(true, Ordering::Relaxed);
            let _ = old.gw_tx.send(GwCmd::Shutdown);
        }
    }
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    if let Ok(mut g) = session.lock() {
        *g = Some(ActiveSession { creds: creds.clone(), stop: stop.clone(), gw_tx: tx });
    }
    let send_ui = {
        let emit = emit.clone();
        move |ev: &str, d: Value| (emit)(json!({ "t": "dc", "ev": ev, "d": d }))
    };
    gateway::run_gateway(creds, stop, rx, move |out| match out {
        GwOut::Status { state: st, detail } => {
            if let Ok(mut s) = state.lock() {
                s.connected = st == "connected";
            }
            send_ui("status", json!({ "state": st, "detail": detail }));
        }
        GwOut::Ping(ms) => {
            if let Ok(mut s) = state.lock() {
                s.gateway_ping_ms = Some(ms);
            }
            send_ui("ping", json!({ "ms": ms }));
        }
        GwOut::FatalAuth(msg) => {
            voice.stop_active(true);
            let _ = std::fs::remove_file(&auth_path);
            if let Ok(mut g) = session.lock() {
                *g = None;
            }
            if let Ok(mut s) = state.lock() {
                s.clear();
            }
            send_ui("authError", json!({ "message": msg }));
        }
        GwOut::Dispatch { event, data } => {
            handle_dispatch(&state, &voice, &send_ui, &event, &data);
        }
    });
}

// ───────────────────────── Processamento de eventos do Gateway ─────────────────────────

fn handle_dispatch(
    state: &Arc<Mutex<DiscordState>>,
    voice: &Arc<VoiceManager>,
    send_ui: &impl Fn(&str, Value),
    event: &str,
    d: &Value,
) {
    match event {
        "READY" => {
            let snap = {
                let mut s = state.lock().unwrap();
                s.apply_ready(d)
            };
            send_ui("ready", snap);
        }
        "READY_SUPPLEMENTAL" => {
            let delta = {
                let mut s = state.lock().unwrap();
                s.apply_ready_supplemental(d)
            };
            send_ui("supplemental", delta);
        }
        "MESSAGE_CREATE" => {
            let cm = compact_message(d);
            {
                let mut s = state.lock().unwrap();
                s.push_live_message(&cm);
            }
            send_ui("messageCreate", cm);
        }
        "MESSAGE_UPDATE" => {
            {
                let mut s = state.lock().unwrap();
                s.update_cached_message(d);
            }
            let mut patch = json!({
                "id": d["id"].as_str().unwrap_or(""),
                "channel_id": d["channel_id"].as_str().unwrap_or(""),
            });
            if let Some(c) = d.get("content").and_then(|v| v.as_str()) {
                patch["content"] = json!(c);
            }
            if let Some(et) = d.get("edited_timestamp") {
                patch["edited_timestamp"] = et.clone();
            }
            if let Some(embeds) = d.get("embeds").filter(|v| v.is_array()) {
                let tmp = compact_message(&json!({ "embeds": embeds, "author": {} }));
                patch["embeds"] = tmp["embeds"].clone();
            }
            if let Some(p) = d.get("pinned").and_then(|v| v.as_bool()) {
                patch["pinned"] = json!(p);
            }
            send_ui("messageUpdate", patch);
        }
        "MESSAGE_DELETE" => {
            let cid = d["channel_id"].as_str().unwrap_or("");
            let mid = d["id"].as_str().unwrap_or("");
            if !cid.is_empty() && !mid.is_empty() {
                let mut s = state.lock().unwrap();
                s.delete_cached_message(cid, mid);
                send_ui("messageDelete", json!({ "channel_id": cid, "id": mid }));
            }
        }
        "MESSAGE_DELETE_BULK" => {
            let cid = d["channel_id"].as_str().unwrap_or("");
            let ids = d["ids"].as_array().cloned().unwrap_or_default();
            if !cid.is_empty() {
                let mut s = state.lock().unwrap();
                for id in &ids {
                    if let Some(mid) = id.as_str() {
                        s.delete_cached_message(cid, mid);
                    }
                }
                send_ui("messageDeleteBulk", json!({ "channel_id": cid, "ids": ids }));
            }
        }
        "MESSAGE_REACTION_ADD" | "MESSAGE_REACTION_REMOVE" => {
            let add = event == "MESSAGE_REACTION_ADD";
            let cid = d["channel_id"].as_str().unwrap_or("");
            let mid = d["message_id"].as_str().unwrap_or("");
            let uid = d["user_id"].as_str().unwrap_or("");
            let emoji = json!({
                "id": d["emoji"]["id"].as_str(),
                "name": d["emoji"]["name"].as_str().unwrap_or(""),
                "animated": d["emoji"]["animated"].as_bool().unwrap_or(false),
            });
            if let Ok(mut s) = state.lock() {
                s.apply_cached_reaction(cid, mid, uid, &emoji, add);
            }
            send_ui(
                "reaction",
                json!({
                    "add": add,
                    "channel_id": cid,
                    "message_id": mid,
                    "user_id": uid,
                    "emoji": emoji,
                }),
            );
        }
        "TYPING_START" => {
            let uid = d["user_id"].as_str().unwrap_or("");
            let cid = d["channel_id"].as_str().unwrap_or("");
            if !uid.is_empty() && !cid.is_empty() {
                if d["member"]["user"].is_object() {
                    let mut s = state.lock().unwrap();
                    s.upsert_user(&d["member"]["user"]);
                }
                send_ui(
                    "typing",
                    json!({
                        "channel_id": cid,
                        "user_id": uid,
                        "user": d.get("member").and_then(|m| m.get("user")).filter(|u| u.is_object()).map(compact_user),
                    }),
                );
            }
        }
        "MESSAGE_ACK" => {
            let cid = d["channel_id"].as_str().unwrap_or("");
            let mid = d["message_id"].as_str().unwrap_or("");
            if !cid.is_empty() {
                if let Ok(mut s) = state.lock() {
                    s.read_states.insert(
                        cid.to_string(),
                        protocol::ReadState { last_message_id: mid.to_string(), mention_count: 0 },
                    );
                }
                send_ui("ack", json!({ "channel_id": cid, "message_id": mid }));
            }
        }
        "PRESENCE_UPDATE" => {
            let uid = d["user"]["id"].as_str().or_else(|| d["user_id"].as_str()).unwrap_or("");
            if !uid.is_empty() {
                let cp = compact_presence(d);
                if let Ok(mut s) = state.lock() {
                    if d["user"].is_object() && d["user"]["username"].is_string() {
                        s.upsert_user(&d["user"]);
                    }
                    s.presences.insert(uid.to_string(), cp.clone());
                }
                send_ui("presence", json!({ "user_id": uid, "presence": cp }));
            }
        }
        "GUILD_MEMBER_LIST_UPDATE" => {
            let out = {
                let mut s = state.lock().unwrap();
                s.apply_member_list_update(d)
            };
            if let Some(payload) = out {
                send_ui("memberList", payload);
            }
        }
        "CHANNEL_CREATE" | "CHANNEL_UPDATE" => {
            if let Some(recs) = d["recipients"].as_array() {
                let mut s = state.lock().unwrap();
                for u in recs {
                    s.upsert_user(u);
                }
            }
            let cc = compact_channel(d);
            let ch_type = cc["type"].as_u64().unwrap_or(0);
            let cid = cc["id"].as_str().unwrap_or("").to_string();
            if ch_type == 1 || ch_type == 3 {
                let mut s = state.lock().unwrap();
                s.private_channels.insert(cid, cc.clone());
                send_ui("dmUpsert", cc);
            } else if let Some(gid) = d["guild_id"].as_str() {
                let mut s = state.lock().unwrap();
                s.channel_to_guild.insert(cid.clone(), gid.to_string());
                if let Some(g) = s.guilds.get_mut(gid) {
                    if let Some(arr) = g["channels"].as_array_mut() {
                        if let Some(slot) = arr.iter_mut().find(|c| c["id"].as_str() == Some(&cid)) {
                            *slot = cc.clone();
                        } else {
                            arr.push(cc.clone());
                        }
                    }
                }
                send_ui("channelUpsert", json!({ "guild_id": gid, "channel": cc }));
            }
        }
        "CHANNEL_DELETE" => {
            let cid = d["id"].as_str().unwrap_or("");
            let gid = d["guild_id"].as_str();
            if !cid.is_empty() {
                let mut s = state.lock().unwrap();
                s.private_channels.remove(cid);
                if let Some(g) = gid.and_then(|id| s.guilds.get_mut(id)) {
                    if let Some(arr) = g["channels"].as_array_mut() {
                        arr.retain(|c| c["id"].as_str() != Some(cid));
                    }
                }
                send_ui("channelDelete", json!({ "guild_id": gid, "channel_id": cid }));
            }
        }
        "GUILD_CREATE" => {
            let cg = {
                let mut s = state.lock().unwrap();
                let cg = s.compact_guild(d);
                if let Some(gid) = cg["id"].as_str() {
                    if !s.guild_order.iter().any(|x| x == gid) {
                        s.guild_order.push(gid.to_string());
                    }
                    s.guilds.insert(gid.to_string(), cg.clone());
                }
                cg
            };
            send_ui("guildUpsert", cg);
        }
        "GUILD_DELETE" => {
            let gid = d["id"].as_str().unwrap_or("");
            if !gid.is_empty() && !d["unavailable"].as_bool().unwrap_or(false) {
                let mut s = state.lock().unwrap();
                s.guilds.remove(gid);
                s.guild_order.retain(|x| x != gid);
                send_ui("guildDelete", json!({ "guild_id": gid }));
            }
        }
        "VOICE_STATE_UPDATE" => {
            let gid = d["guild_id"].as_str().unwrap_or("");
            let uid = d["user_id"].as_str().unwrap_or("");
            let my_id = state
                .lock()
                .ok()
                .and_then(|s| s.me.as_ref().and_then(|m| m["id"].as_str().map(String::from)))
                .unwrap_or_default();
            if !uid.is_empty() && uid == my_id {
                voice.on_my_voice_state(d["channel_id"].as_str(), d["session_id"].as_str());
            }
            let bucket = if !gid.is_empty() { gid.to_string() } else { "dm".to_string() };
            if !uid.is_empty() {
                let mut s = state.lock().unwrap();
                if d["member"]["user"].is_object() {
                    s.upsert_user(&d["member"]["user"]);
                }
                let entry = s.voice_states.entry(bucket.clone()).or_default();
                if d["channel_id"].is_string() {
                    entry.insert(
                        uid.to_string(),
                        json!({
                            "user_id": uid,
                            "channel_id": d["channel_id"].as_str(),
                            "mute": d["mute"].as_bool().unwrap_or(false),
                            "deaf": d["deaf"].as_bool().unwrap_or(false),
                            "self_mute": d["self_mute"].as_bool().unwrap_or(false),
                            "self_deaf": d["self_deaf"].as_bool().unwrap_or(false),
                            "self_stream": d["self_stream"].as_bool().unwrap_or(false),
                            "self_video": d["self_video"].as_bool().unwrap_or(false),
                        }),
                    );
                } else {
                    entry.remove(uid);
                }
                let list: Vec<Value> = entry.values().cloned().collect();
                let u = d.get("member").and_then(|m| m.get("user")).filter(|u| u.is_object()).map(compact_user);
                send_ui("voiceUpdate", json!({ "guild_id": bucket, "states": list, "user": u }));
            }
        }
        "VOICE_SERVER_UPDATE" => {
            let my_id = state
                .lock()
                .ok()
                .and_then(|s| s.me.as_ref().and_then(|m| m["id"].as_str().map(String::from)))
                .unwrap_or_default();
            voice.on_voice_server_update(
                &my_id,
                d["guild_id"].as_str(),
                d["channel_id"].as_str(),
                d["token"].as_str().unwrap_or(""),
                d["endpoint"].as_str(),
            );
        }
        "RELATIONSHIP_ADD" => {
            let uid = d["user_id"].as_str().or_else(|| d["user"]["id"].as_str()).or_else(|| d["id"].as_str()).unwrap_or("");
            if !uid.is_empty() {
                let mut s = state.lock().unwrap();
                if d["user"].is_object() {
                    s.upsert_user(&d["user"]);
                }
                let rel = json!({ "id": uid, "type": d["type"].as_u64().unwrap_or(0), "nickname": d["nickname"].as_str() });
                s.relationships.insert(uid.to_string(), rel.clone());
                send_ui("relationshipUpsert", json!({ "rel": rel, "user": s.users.get(uid) }));
            }
        }
        "RELATIONSHIP_REMOVE" => {
            let uid = d["id"].as_str().unwrap_or("");
            if !uid.is_empty() {
                let mut s = state.lock().unwrap();
                s.relationships.remove(uid);
                send_ui("relationshipDelete", json!({ "id": uid }));
            }
        }
        "USER_SETTINGS_UPDATE" => {
            if let Some(st) = d["status"].as_str() {
                if let Ok(mut s) = state.lock() {
                    s.my_status = st.to_string();
                }
                send_ui("myStatus", json!({ "status": st }));
            }
        }
        "USER_SETTINGS_PROTO_UPDATE" => {
            let kind = d["settings"]["type"].as_u64().unwrap_or(0);
            if kind == 1 {
                if let Some(b64) = d["settings"]["proto"].as_str() {
                    let upd = {
                        let mut s = state.lock().unwrap();
                        s.apply_user_settings_proto(b64)
                    };
                    send_ui("settingsProto", upd);
                }
            }
        }
        "USER_GUILD_SETTINGS_UPDATE" => {
            let (gid, cv) = compact_guild_setting(d);
            if let Ok(mut s) = state.lock() {
                s.guild_settings.insert(gid.clone(), cv.clone());
            }
            send_ui("guildSettings", json!({ "guild_id": gid, "settings": cv }));
        }
        "USER_NOTE_UPDATE" => {
            let uid = d["id"].as_str().unwrap_or("");
            let note = d["note"].as_str().unwrap_or("");
            if !uid.is_empty() {
                if let Ok(mut s) = state.lock() {
                    if note.is_empty() { s.notes.remove(uid); } else { s.notes.insert(uid.to_string(), note.to_string()); }
                }
                send_ui("noteUpdate", json!({ "user_id": uid, "note": note }));
            }
        }
        "THREAD_CREATE" | "THREAD_UPDATE" => {
            let cc = compact_channel(d);
            if let (Some(gid), Some(cid)) = (d["guild_id"].as_str(), cc["id"].as_str()) {
                let mut s = state.lock().unwrap();
                s.channel_to_guild.insert(cid.to_string(), gid.to_string());
                if let Some(g) = s.guilds.get_mut(gid) {
                    if let Some(arr) = g["threads"].as_array_mut() {
                        if let Some(slot) = arr.iter_mut().find(|c| c["id"].as_str() == Some(cid)) {
                            *slot = cc.clone();
                        } else {
                            arr.push(cc.clone());
                        }
                    }
                }
                send_ui("threadUpsert", json!({ "guild_id": gid, "thread": cc }));
            }
        }
        "THREAD_DELETE" => {
            if let (Some(gid), Some(cid)) = (d["guild_id"].as_str(), d["id"].as_str()) {
                let mut s = state.lock().unwrap();
                if let Some(g) = s.guilds.get_mut(gid) {
                    if let Some(arr) = g["threads"].as_array_mut() {
                        arr.retain(|c| c["id"].as_str() != Some(cid));
                    }
                }
                send_ui("threadDelete", json!({ "guild_id": gid, "channel_id": cid }));
            }
        }
        "GUILD_MEMBER_UPDATE" => {
            let gid = d["guild_id"].as_str().unwrap_or("");
            let uid = d["user"]["id"].as_str().unwrap_or("");
            if !gid.is_empty() && !uid.is_empty() {
                if let Ok(mut s) = state.lock() {
                    s.upsert_user(&d["user"]);
                }
                send_ui("memberUpdate", json!({
                    "guild_id": gid,
                    "user_id": uid,
                    "nick": d["nick"].as_str(),
                    "roles": d["roles"].as_array().cloned().unwrap_or_default(),
                }));
            }
        }
        _ => {}
    }
}

// ───────────────────────── Cofre DPAPI do Windows ─────────────────────────

fn dpapi_save(path: &Path, creds: &AuthCreds) -> Result<(), ()> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

    let plain = json!({ "token": creds.token, "is_bot": creds.is_bot }).to_string();
    let mut bytes = plain.into_bytes();
    let input = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptProtectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output).is_ok()
    };
    // Limpa cópia em texto puro da memória
    for b in &mut bytes {
        *b = 0;
    }
    if !ok || output.pbData.is_null() {
        return Err(());
    }
    let enc = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe {
        let _ = LocalFree(Some(HLOCAL(output.pbData as _)));
    }
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, &enc).is_ok() {
        let _ = std::fs::rename(&tmp, path);
        Ok(())
    } else {
        Err(())
    }
}

fn dpapi_load(path: &Path) -> Option<AuthCreds> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};

    let mut enc = std::fs::read(path).ok()?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: enc.len() as u32,
        pbData: enc.as_mut_ptr(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptUnprotectData(&input, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut output).is_ok()
    };
    if !ok || output.pbData.is_null() {
        return None;
    }
    let plain = unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe {
        let _ = LocalFree(Some(HLOCAL(output.pbData as _)));
    }
    let v: Value = serde_json::from_slice(&plain).ok()?;
    let token = v["token"].as_str()?.to_string();
    let is_bot = v["is_bot"].as_bool().unwrap_or(false);
    if token.len() < 20 {
        return None;
    }
    Some(AuthCreds { token, is_bot })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_parsing_variants() {
        let c1 = AuthCreds::parse("  \"MTAxMjM0NTY3ODkwMTIzNDU2.abcdef.ghijklmnop\" ", false).unwrap();
        assert!(!c1.is_bot);
        assert_eq!(c1.auth_header(), "MTAxMjM0NTY3ODkwMTIzNDU2.abcdef.ghijklmnop");

        let c2 = AuthCreds::parse("Bot MTAxMjM0NTY3ODkwMTIzNDU2.abcdef.ghijklmnop", false).unwrap();
        assert!(c2.is_bot);
        assert!(c2.auth_header().starts_with("Bot "));

        assert!(AuthCreds::parse("short", false).is_none());
    }

    #[test]
    fn dpapi_encrypt_roundtrip_and_no_plaintext() {
        let dir = std::env::temp_dir().join("solas_dc_test");
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("auth_test.bin");
        let secret = "SECRET_TEST_TOKEN_1234567890_ABCDEF";
        let creds = AuthCreds { token: secret.into(), is_bot: false };
        dpapi_save(&path, &creds).expect("dpapi save");
        let raw_on_disk = std::fs::read(&path).unwrap();
        assert!(!String::from_utf8_lossy(&raw_on_disk).contains(secret));
        let loaded = dpapi_load(&path).expect("dpapi load");
        assert_eq!(loaded.token, secret);
        assert!(!loaded.is_bot);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn ready_normalization_and_member_list() {
        let mut st = DiscordState::default();
        let ready = json!({
            "user": { "id": "1", "username": "solas", "global_name": "Solas User" },
            "users": [
                { "id": "2", "username": "amigo", "global_name": "Amigo" }
            ],
            "guilds": [{
                "id": "100",
                "properties": { "name": "Rust BR", "owner_id": "1" },
                "channels": [{ "id": "200", "type": 0, "name": "geral", "last_message_id": "555" }],
                "roles": [{ "id": "300", "name": "Admin", "color": 5793266, "position": 5 }]
            }],
            "private_channels": [{ "id": "900", "type": 1, "recipient_ids": ["2"], "last_message_id": "777" }],
            "read_states": { "entries": [{ "id": "200", "last_message_id": "500", "mention_count": 2 }] },
            "merged_presences": { "friends": [{ "user_id": "2", "status": "online", "activities": [] }] }
        });
        let snap = st.apply_ready(&ready);
        assert_eq!(snap["guilds"][0]["name"], "Rust BR");
        assert_eq!(snap["dms"][0]["id"], "900");
        assert_eq!(snap["read_states"]["200"]["mention_count"], 2);
        assert_eq!(snap["presences"]["2"]["status"], "online");

        let ml = st.apply_member_list_update(&json!({
            "guild_id": "100",
            "groups": [{ "id": "online", "count": 1 }],
            "ops": [{
                "op": "SYNC",
                "range": [0, 1],
                "items": [
                    { "group": { "id": "online", "count": 1 } },
                    { "member": { "user": { "id": "2", "username": "amigo" }, "roles": ["300"], "presence": { "status": "dnd", "activities": [] } } }
                ]
            }]
        })).unwrap();
        assert_eq!(ml["items"].as_array().unwrap().len(), 2);
        assert_eq!(st.presences["2"]["status"], "dnd");
    }

    #[test]
    fn invite_and_emoji_encoding() {
        assert_eq!(rest::clean_invite_code("https://discord.gg/rust-lang?event=1"), "rust-lang");
        assert_eq!(rest::clean_invite_code("discord.com/invite/solas/"), "solas");
        assert_eq!(rest::percent_encode_component("👍"), "%F0%9F%91%8D");
        assert_eq!(rest::percent_encode_component("rust:12345"), "rust:12345");
    }

    #[test]
    fn decode_protobuf_guild_folders_order_and_perms() {
        fn push_varint(buf: &mut Vec<u8>, mut v: u64) {
            loop {
                let mut b = (v & 0x7F) as u8;
                v >>= 7;
                if v != 0 {
                    b |= 0x80;
                }
                buf.push(b);
                if v == 0 {
                    break;
                }
            }
        }
        fn push_len(buf: &mut Vec<u8>, field: u32, payload: &[u8]) {
            push_varint(buf, ((field as u64) << 3) | 2);
            push_varint(buf, payload.len() as u64);
            buf.extend_from_slice(payload);
        }

        // Pasta 1: id=42, name="Amigos", color=0x5865F2, guild_ids=[300, 100]
        let mut f1 = Vec::new();
        let mut packed1 = Vec::new();
        packed1.extend_from_slice(&300u64.to_le_bytes());
        packed1.extend_from_slice(&100u64.to_le_bytes());
        push_len(&mut f1, 1, &packed1);
        let mut id_wrap = Vec::new();
        push_varint(&mut id_wrap, (1 << 3) | 0);
        push_varint(&mut id_wrap, 42);
        push_len(&mut f1, 2, &id_wrap);
        let mut name_wrap = Vec::new();
        push_len(&mut name_wrap, 1, b"Amigos");
        push_len(&mut f1, 3, &name_wrap);
        let mut col_wrap = Vec::new();
        push_varint(&mut col_wrap, (1 << 3) | 0);
        push_varint(&mut col_wrap, 0x5865F2);
        push_len(&mut f1, 4, &col_wrap);

        // Entrada 2 (servidor avulso fora de pasta): guild_ids=[200]
        let mut f2 = Vec::new();
        push_len(&mut f2, 1, &200u64.to_le_bytes());

        // GuildFolders (field 14)
        let mut gf = Vec::new();
        push_len(&mut gf, 1, &f1);
        push_len(&mut gf, 1, &f2);

        // StatusSettings (field 11): status="dnd"
        let mut st_wrap = Vec::new();
        push_len(&mut st_wrap, 1, b"dnd");
        let mut st_msg = Vec::new();
        push_len(&mut st_msg, 1, &st_wrap);

        let mut root = Vec::new();
        push_len(&mut root, 11, &st_msg);
        push_len(&mut root, 14, &gf);
        let b64 = base64::engine::general_purpose::STANDARD.encode(&root);

        let mut st = DiscordState::default();
        let ready = json!({
            "user": { "id": "1", "username": "me" },
            "user_settings_proto": b64,
            "guilds": [
                {
                    "id": "100",
                    "name": "Srv 100",
                    "owner_id": "999",
                    "roles": [{ "id": "100", "name": "@everyone", "permissions": "1024" }],
                    "members": [{ "user": { "id": "1", "username": "me" }, "roles": [] }],
                    "channels": [
                        { "id": "c1", "type": 0, "name": "geral", "permission_overwrites": [] },
                        { "id": "c2", "type": 0, "name": "staff", "permission_overwrites": [{ "id": "100", "type": 0, "allow": "0", "deny": "1024" }] }
                    ]
                },
                { "id": "200", "name": "Srv 200", "channels": [] },
                { "id": "300", "name": "Srv 300", "channels": [] }
            ]
        });
        let snap = st.apply_ready(&ready);
        assert_eq!(snap["my_status"], "dnd");
        assert_eq!(snap["guild_folders"].as_array().unwrap().len(), 2);
        assert_eq!(snap["guild_folders"][0]["name"], "Amigos");
        assert_eq!(snap["guild_folders"][0]["color"], 0x5865F2);
        // Ordem exata vinda do Protobuf: 300, 100, 200
        let ids: Vec<&str> = snap["guilds"].as_array().unwrap().iter().map(|g| g["id"].as_str().unwrap()).collect();
        assert_eq!(ids, vec!["300", "100", "200"]);
        // Permissões do canal staff (negado) vs geral (visível)
        let g100 = snap["guilds"].as_array().unwrap().iter().find(|g| g["id"] == "100").unwrap();
        assert_eq!(g100["channels"][0]["can_view"], true);
        assert_eq!(g100["channels"][1]["can_view"], false);
    }
}

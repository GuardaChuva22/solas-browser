//! Cache local compacto de conversas, mensagens, contatos, mapeamento LID↔PN e avatares do WhatsApp.
//!
//! - Resolução dinâmica de nomes e avatares na leitura (`messages_json` / `resolve_name` / `avatar_for`):
//!   mesmo mensagens antigas recebidas antes do sync de contatos ou metadados de grupo passam a
//!   mostrar o nome real e a foto real assim que o vínculo LID↔PN ou contato chega.

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use whatsapp_rust::download::MediaType;
use whatsapp_rust::prelude::MessageExt;
use whatsapp_rust::waproto::whatsapp as wa;

const MAX_CHATS: usize = 300;
const MAX_MSGS_PER_CHAT: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaReaction {
    pub sender: String,
    pub emoji: String,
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
            "thumb": if self.thumb_b64.is_empty() { Value::Null } else { Value::String(format!("data:image/jpeg;base64,{}", self.thumb_b64)) },
            "canDownload": !self.direct_path.is_empty() && !self.media_key_b64.is_empty(),
            "downloaded": !self.local_file.is_empty(),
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
    pub kind: String,
    #[serde(default)]
    pub status: u8,
    #[serde(default)]
    pub deleted: bool,
    #[serde(default)]
    pub edited: bool,
    #[serde(default)]
    pub starred: bool,
    #[serde(default)]
    pub mentions: Vec<String>,
    #[serde(default)]
    pub quote: Option<WaQuote>,
    #[serde(default)]
    pub media: Option<WaMediaMeta>,
    #[serde(default)]
    pub reactions: Vec<WaReaction>,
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
            let q_sender = store.canonical_jid(&q.sender);
            let q_name = if q_sender.is_empty() {
                String::new()
            } else if q_sender == store.me_jid {
                "Você".into()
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
            "quote": quote_val,
            "media": self.media.as_ref().map(|m| m.to_ui_json()),
            "reactions": self.reactions.iter().map(|r| json!({ "sender": r.sender, "emoji": r.emoji })).collect::<Vec<_>>(),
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
        json!({
            "jid": self.jid,
            "name": name,
            "isGroup": self.is_group,
            "unread": self.unread,
            "lastTs": self.last_ts,
            "lastPreview": preview,
            "lastFromMe": self.last_from_me,
            "pinned": self.pinned,
            "pinTs": self.pin_ts,
            "muted": self.muted,
            "archived": self.archived,
            "avatar": avatar,
            "description": self.description,
            "participantCount": self.participants.len(),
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
    /// Avatares por JID canônico (compartilhados entre DMs e membros de grupo!).
    #[serde(default)]
    pub avatars: HashMap<String, String>,
    /// Mapeamento LID -> PN (`12345@lid` -> `5511999998888@s.whatsapp.net`).
    #[serde(default)]
    pub lid_to_pn: HashMap<String, String>,
    #[serde(default)]
    pub chats: HashMap<String, WaChat>,
    #[serde(default)]
    pub messages: HashMap<String, Vec<WaMessage>>,
}

impl WaStore {
    pub fn load(path: &Path) -> Self {
        let Ok(bytes) = std::fs::read(path) else {
            return Self::default();
        };
        let mut s: Self = serde_json::from_slice(&bytes).unwrap_or_default();
        // Migra avatares já existentes em chats para o mapa global `avatars`
        for c in s.chats.values() {
            if !c.avatar.is_empty() {
                s.avatars.entry(c.jid.clone()).or_insert_with(|| c.avatar.clone());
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

        // Propaga nomes e avatares entre LID e PN
        if let Some(n) = self.saved_contacts.get(&lid).cloned() {
            self.saved_contacts.entry(pn.clone()).or_insert(n);
        } else if let Some(n) = self.saved_contacts.get(&pn).cloned() {
            self.saved_contacts.entry(lid.clone()).or_insert(n);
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

        // Mescla conversa duplicada sob @lid para o @s.whatsapp.net canônico
        if let Some(lid_chat) = self.chats.remove(&lid) {
            let hint = (!lid_chat.name.is_empty() && !looks_like_raw_id(&lid_chat.name)).then_some(lid_chat.name.as_str());
            let target = self.ensure_chat(&pn, hint, false);
            target.pinned |= lid_chat.pinned;
            target.pin_ts = target.pin_ts.max(lid_chat.pin_ts);
            target.muted |= lid_chat.muted;
            target.archived |= lid_chat.archived;
            target.unread = target.unread.max(lid_chat.unread);
            if target.avatar.is_empty() && !lid_chat.avatar.is_empty() {
                target.avatar = lid_chat.avatar;
            }
            if lid_chat.last_ts > target.last_ts {
                target.last_ts = lid_chat.last_ts;
                target.last_preview = lid_chat.last_preview;
                target.last_from_me = lid_chat.last_from_me;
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
        }
    }

    /// Mescla qualquer chat `@lid` duplicado que já possua vínculo conhecido em `lid_to_pn`
    /// ou que compartilhe ID de mensagem / `(last_ts, last_preview)` idênticos com um chat `@s.whatsapp.net`.
    pub fn deduplicate_lid_chats(&mut self) -> Vec<(String, String)> {
        let mut pairs: Vec<(String, String)> = Vec::new();

        // 1. Chats @lid cujo PN já está no mapa lid_to_pn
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

        // 2. Chats @lid que compartilham o mesmo message ID ou (last_ts, last_preview) de um chat PN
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
            let lid_msg_ids: std::collections::HashSet<&str> = self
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
        if let Some(c) = self.chats.get_mut(&canon) {
            if !c.is_group {
                c.name = n.to_string();
            }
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
        if let Some(c) = self.chats.get_mut(&canon) {
            if !c.is_group && !self.saved_contacts.contains_key(&canon) {
                c.name = n.to_string();
            }
        }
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
    /// 1) Agenda salva (`saved_contacts`)
    /// 2) Push name (`contacts`)
    /// 3) `fallback_push` (desde que não seja um ID/número cru)
    /// 4) Nome do chat (se não for ID cru)
    /// 5) Telefone formatado (apenas para `@s.whatsapp.net`) ou "Membro" amigável para LID sem resolução.
    pub fn resolve_name(&self, jid: &str, fallback_push: &str) -> String {
        let canon = self.canonical_jid(jid);
        let raw = normalize_jid(jid);

        if let Some(n) = self.saved_contacts.get(&canon).or_else(|| self.saved_contacts.get(&raw)) {
            if !n.trim().is_empty() {
                return n.clone();
            }
        }
        if let Some(n) = self.contacts.get(&canon).or_else(|| self.contacts.get(&raw)) {
            if !n.trim().is_empty() && !looks_like_raw_id(n) {
                return n.clone();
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
            self.saved_contacts
                .get(&key)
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
            pinned: false,
            pin_ts: 0,
            muted: false,
            archived: false,
            avatar: existing_av,
            description: String::new(),
            participants: Vec::new(),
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
        }
        if is_new && bump_unread && !msg.from_me {
            chat.unread = chat.unread.saturating_add(1);
        }

        self.trim_chats();
        is_new
    }

    pub fn apply_reaction(&mut self, chat_jid: &str, target_id: &str, sender: &str, emoji: &str) -> Option<WaMessage> {
        let key = self.canonical_jid(chat_jid);
        let sender_key = self.canonical_jid(sender);
        let list = self.messages.get_mut(&key)?;
        let msg = list.iter_mut().find(|m| m.id == target_id)?;
        msg.reactions.retain(|r| normalize_jid(&r.sender) != sender_key);
        if !emoji.trim().is_empty() {
            msg.reactions.push(WaReaction { sender: sender_key, emoji: emoji.to_string() });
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

    pub fn apply_receipt(&mut self, chat_jid: &str, ids: &[String], status: u8) -> Vec<String> {
        let key = self.canonical_jid(chat_jid);
        let mut updated = Vec::new();
        if let Some(list) = self.messages.get_mut(&key) {
            for m in list.iter_mut() {
                if ids.iter().any(|id| id == &m.id) && status > m.status {
                    m.status = status;
                    updated.push(m.id.clone());
                }
            }
        }
        updated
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

        // 1. Tenta como LID mapeado -> PN
        if let Some(mapped_pn) = self.lid_to_pn.get(&lid_jid) {
            let is_me = !self.me_jid.is_empty() && mapped_pn == &self.me_jid;
            if is_me {
                let name = if self.me_name.is_empty() { "Você".into() } else { self.me_name.clone() };
                return Some((name, mapped_pn.clone(), true));
            }
            return Some((self.resolve_name(mapped_pn, ""), mapped_pn.clone(), false));
        }
        // 2. Tenta direto como contato salvo ou push name em LID ou PN
        if self.saved_contacts.contains_key(&pn_jid) || self.contacts.contains_key(&pn_jid) || self.chats.contains_key(&pn_jid) {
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
        // Também detecta @123456789012 diretamente no texto (cobre mensagens já em cache!)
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
        if let Some(list) = self.messages.get_mut(&key) {
            if let Some(m) = list.iter_mut().find(|m| m.id == msg_id) {
                if let Some(meta) = m.media.as_mut() {
                    meta.local_file = path.to_string_lossy().to_string();
                }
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
        // Formata números brasileiros (+55 DD 9XXXX-XXXX) de forma legível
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
    Ignore,
}

fn b64_opt(bytes: Option<&[u8]>) -> String {
    bytes
        .filter(|b| !b.is_empty())
        .map(|b| base64::engine::general_purpose::STANDARD.encode(b))
        .unwrap_or_default()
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
                    else { None }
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
    let base = raw.get_base_message();

    if let Some(rx) = base.reaction_message.as_option() {
        if let Some(target_id) = rx.key.as_option().and_then(|k| k.id.clone()) {
            return ParsedWaPayload::Reaction { target_id, emoji: rx.text.clone().unwrap_or_default() };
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
    let mentions = raw
        .context_info()
        .map(|c| c.mentioned_jid.clone())
        .unwrap_or_default();
    let mut kind = "text".to_string();
    let mut text = raw.text_content().map(|s| s.to_string()).unwrap_or_default();
    let mut media: Option<WaMediaMeta> = None;

    if let Some(img) = base.image_message.as_option() {
        kind = "image".into();
        text = img.caption.clone().unwrap_or_default();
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
        });
    } else if let Some(aud) = base.audio_message.as_option() {
        kind = "audio".into();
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
        });
    } else if let Some(vid) = base.video_message.as_option() {
        kind = "video".into();
        text = vid.caption.clone().unwrap_or_default();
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
        });
    } else if text.is_empty() {
        if let Some(loc) = base.location_message.as_option() {
            let lat = loc.degrees_latitude.unwrap_or(0.0);
            let lon = loc.degrees_longitude.unwrap_or(0.0);
            text = format!("📍 Localização ({lat:.5}, {lon:.5})");
        } else if let Some(c) = base.contact_message.as_option() {
            text = format!("👤 Contato: {}", c.display_name.as_deref().unwrap_or("Contato"));
        } else if let Some(p) = base
            .poll_creation_message
            .as_option()
            .or_else(|| base.poll_creation_message_v2.as_option())
            .or_else(|| base.poll_creation_message_v3.as_option())
        {
            text = format!("📊 Enquete: {}", p.name.as_deref().unwrap_or(""));
        } else {
            return ParsedWaPayload::Ignore;
        }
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
        mentions,
        quote,
        media,
        reactions: Vec::new(),
    })
}

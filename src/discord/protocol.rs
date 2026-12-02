//! Protocolo Discord (constantes, cabeçalhos, normalização e cache compacto em RAM).

use base64::Engine as _;
use once_cell::sync::Lazy;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, VecDeque};

pub const API_BASE: &str = "https://discord.com/api/v9";
pub const GATEWAY_URL: &str = "wss://gateway.discord.gg/?encoding=json&v=9&compress=zlib-stream";
pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
pub const BROWSER_VERSION: &str = "131.0.0.0";
pub const CLIENT_BUILD_NUMBER: u64 = 362519;

// Gateway Opcodes
pub const OP_DISPATCH: u64 = 0;
pub const OP_HEARTBEAT: u64 = 1;
pub const OP_IDENTIFY: u64 = 2;
pub const OP_PRESENCE_UPDATE: u64 = 3;
pub const OP_VOICE_STATE_UPDATE: u64 = 4;
pub const OP_RESUME: u64 = 6;
pub const OP_RECONNECT: u64 = 7;
pub const OP_INVALID_SESSION: u64 = 9;
pub const OP_HELLO: u64 = 10;
pub const OP_HEARTBEAT_ACK: u64 = 11;
pub const OP_LAZY_GUILD: u64 = 14;

/// Capabilities enviadas no Identify de conta de usuário:
/// suporta lazy guilds, dedupe de usuários, threads, read states, sem forçar proto binário exclusivo.
pub const USER_CAPABILITIES: u64 = 16381;

const MAX_CACHED_CHANNELS: usize = 24;
const MAX_MESSAGES_PER_CHANNEL: usize = 250;

pub fn super_properties_value() -> Value {
    json!({
        "os": "Windows",
        "browser": "Chrome",
        "device": "",
        "system_locale": "pt-BR",
        "browser_user_agent": USER_AGENT,
        "browser_version": BROWSER_VERSION,
        "os_version": "10",
        "referrer": "",
        "referring_domain": "",
        "referrer_current": "",
        "referring_domain_current": "",
        "release_channel": "stable",
        "client_build_number": CLIENT_BUILD_NUMBER,
        "client_event_source": Value::Null,
        "has_client_mods": false
    })
}

pub static SUPER_PROPERTIES_B64: Lazy<String> = Lazy::new(|| {
    let raw = super_properties_value().to_string();
    base64::engine::general_purpose::STANDARD.encode(raw.as_bytes())
});

#[derive(Clone, Debug)]
pub struct AuthCreds {
    pub token: String,
    pub is_bot: bool,
}

impl AuthCreds {
    pub fn parse(raw: &str, force_bot: bool) -> Option<Self> {
        let mut s = raw.trim();
        // Remove aspas comuns ao copiar do DevTools / localStorage
        loop {
            let trimmed = s.trim_matches(|c| c == '"' || c == '\'' || c == '`' || c == ' ');
            if trimmed.len() == s.len() {
                break;
            }
            s = trimmed;
        }
        let mut is_bot = force_bot;
        if let Some(rest) = s.strip_prefix("Bot ").or_else(|| s.strip_prefix("bot ")) {
            is_bot = true;
            s = rest.trim();
        } else if let Some(rest) = s.strip_prefix("Bearer ").or_else(|| s.strip_prefix("bearer ")) {
            s = rest.trim();
        }
        if s.len() < 20 {
            return None;
        }
        Some(Self { token: s.to_string(), is_bot })
    }

    pub fn auth_header(&self) -> String {
        if self.is_bot {
            format!("Bot {}", self.token)
        } else {
            self.token.clone()
        }
    }
}

/// Gera um snowflake nonce único para reconciliar envio otimista com MESSAGE_CREATE.
pub fn make_nonce() -> String {
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let discord_epoch = 1_420_070_400_000u64;
    let sf = (ms.saturating_sub(discord_epoch)) << 22;
    sf.to_string()
}

pub fn cmp_snowflake(a: &str, b: &str) -> std::cmp::Ordering {
    let na = a.parse::<u64>().unwrap_or(0);
    let nb = b.parse::<u64>().unwrap_or(0);
    na.cmp(&nb)
}

// ───────────────────────── normalização / compactação ─────────────────────────

pub fn compact_user(u: &Value) -> Value {
    let id = u["id"].as_str().unwrap_or("");
    let username = u["username"].as_str().unwrap_or("Desconhecido");
    let global_name = u["global_name"].as_str();
    let discriminator = u["discriminator"].as_str().unwrap_or("0");
    let avatar = u["avatar"].as_str();
    let bot = u["bot"].as_bool().unwrap_or(false);
    let accent = u["accent_color"].as_u64();
    let banner = u["banner"].as_str();
    let mut obj = json!({
        "id": id,
        "username": username,
        "global_name": global_name,
        "discriminator": discriminator,
        "avatar": avatar,
        "bot": bot,
    });
    if let Some(a) = accent {
        obj["accent_color"] = json!(a);
    }
    if let Some(b) = banner {
        obj["banner"] = json!(b);
    }
    if let Some(bio) = u["bio"].as_str() {
        obj["bio"] = json!(bio);
    }
    if let Some(pr) = u["pronouns"].as_str() {
        if !pr.is_empty() {
            obj["pronouns"] = json!(pr);
        }
    }
    if let Some(pf) = u["public_flags"].as_u64().or_else(|| u["flags"].as_u64()) {
        obj["public_flags"] = json!(pf);
    }
    if let Some(ad) = u.get("avatar_decoration_data").filter(|v| v.is_object()) {
        if let Some(asset) = ad["asset"].as_str() {
            obj["avatar_decoration"] = json!(asset);
        }
    }
    let pg = u.get("primary_guild").or_else(|| u.get("clan")).filter(|v| v.is_object());
    if let Some(pg) = pg {
        if let Some(tag) = pg["tag"].as_str() {
            if !tag.is_empty() {
                obj["clan"] = json!({
                    "tag": tag,
                    "badge": pg["badge"].as_str(),
                    "guild_id": pg["identity_guild_id"].as_str(),
                });
            }
        }
    }
    if let Some(em) = u["email"].as_str() {
        obj["email"] = json!(em);
    }
    if let Some(ph) = u["phone"].as_str() {
        obj["phone"] = json!(ph);
    }
    if let Some(mfa) = u["mfa_enabled"].as_bool() {
        obj["mfa_enabled"] = json!(mfa);
    }
    if let Some(pt) = u["premium_type"].as_u64() {
        obj["premium_type"] = json!(pt);
    }
    obj
}

pub fn compact_presence(p: &Value) -> Value {
    let status = p["status"].as_str().unwrap_or("offline");
    let activities: Vec<Value> = p["activities"]
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(3)
                .map(|a| {
                    let mut item = json!({
                        "type": a["type"].as_u64().unwrap_or(0),
                        "name": a["name"].as_str().unwrap_or(""),
                        "state": a["state"].as_str(),
                        "details": a["details"].as_str(),
                        "application_id": a["application_id"].as_str(),
                        "emoji": a.get("emoji").filter(|e| !e.is_null()).map(|e| json!({
                            "id": e["id"].as_str(),
                            "name": e["name"].as_str(),
                            "animated": e["animated"].as_bool().unwrap_or(false),
                        })),
                    });
                    if let Some(ts) = a.get("timestamps").filter(|v| v.is_object()) {
                        item["timestamps"] = json!({
                            "start": ts["start"].as_u64(),
                            "end": ts["end"].as_u64(),
                        });
                    }
                    if let Some(asst) = a.get("assets").filter(|v| v.is_object()) {
                        item["assets"] = json!({
                            "large_image": asst["large_image"].as_str(),
                            "large_text": asst["large_text"].as_str(),
                            "small_image": asst["small_image"].as_str(),
                            "small_text": asst["small_text"].as_str(),
                        });
                    }
                    item
                })
                .collect()
        })
        .unwrap_or_default();
    json!({
        "status": status,
        "activities": activities,
    })
}

pub fn compact_channel(c: &Value) -> Value {
    let mut obj = json!({
        "id": c["id"].as_str().unwrap_or(""),
        "type": c["type"].as_u64().unwrap_or(0),
        "name": c["name"].as_str(),
        "topic": c["topic"].as_str(),
        "position": c["position"].as_i64().unwrap_or(0),
        "parent_id": c["parent_id"].as_str(),
        "nsfw": c["nsfw"].as_bool().unwrap_or(false),
        "last_message_id": c["last_message_id"].as_str(),
        "rate_limit_per_user": c["rate_limit_per_user"].as_u64().unwrap_or(0),
        "user_limit": c["user_limit"].as_u64().unwrap_or(0),
        "bitrate": c["bitrate"].as_u64().unwrap_or(0),
    });
    if let Some(gid) = c["guild_id"].as_str() {
        obj["guild_id"] = json!(gid);
    }
    if let Some(icon) = c["icon"].as_str() {
        obj["icon"] = json!(icon);
    }
    if let Some(owner) = c["owner_id"].as_str() {
        obj["owner_id"] = json!(owner);
    }
    if let Some(rids) = c["recipient_ids"].as_array() {
        obj["recipient_ids"] = Value::Array(rids.clone());
    } else if let Some(recs) = c["recipients"].as_array() {
        let ids: Vec<Value> = recs
            .iter()
            .filter_map(|u| u["id"].as_str().map(|s| json!(s)))
            .collect();
        obj["recipient_ids"] = Value::Array(ids);
    }
    obj
}

pub fn compact_role(r: &Value) -> Value {
    json!({
        "id": r["id"].as_str().unwrap_or(""),
        "name": r["name"].as_str().unwrap_or(""),
        "color": r["color"].as_u64().unwrap_or(0),
        "position": r["position"].as_i64().unwrap_or(0),
        "hoist": r["hoist"].as_bool().unwrap_or(false),
        "permissions": r["permissions"].as_str().unwrap_or("0"),
    })
}

pub fn compact_emoji(e: &Value) -> Value {
    json!({
        "id": e["id"].as_str(),
        "name": e["name"].as_str().unwrap_or(""),
        "animated": e["animated"].as_bool().unwrap_or(false),
    })
}

pub fn compact_message(m: &Value) -> Value {
    let attachments: Vec<Value> = m["attachments"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| {
                    json!({
                        "id": x["id"].as_str().unwrap_or(""),
                        "filename": x["filename"].as_str().unwrap_or("arquivo"),
                        "size": x["size"].as_u64().unwrap_or(0),
                        "url": x["url"].as_str().unwrap_or(""),
                        "proxy_url": x["proxy_url"].as_str().unwrap_or(""),
                        "content_type": x["content_type"].as_str(),
                        "width": x["width"].as_u64(),
                        "height": x["height"].as_u64(),
                        "duration_secs": x["duration_secs"].as_f64(),
                        "waveform": x["waveform"].as_str(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let embeds: Vec<Value> = m["embeds"]
        .as_array()
        .map(|a| {
            a.iter()
                .take(8)
                .map(|e| {
                    json!({
                        "type": e["type"].as_str(),
                        "title": e["title"].as_str(),
                        "description": e["description"].as_str(),
                        "url": e["url"].as_str(),
                        "color": e["color"].as_u64(),
                        "timestamp": e["timestamp"].as_str(),
                        "author": e.get("author").filter(|v| v.is_object()).map(|v| json!({
                            "name": v["name"].as_str(),
                            "url": v["url"].as_str(),
                            "icon_url": v["proxy_icon_url"].as_str().or_else(|| v["icon_url"].as_str()),
                        })),
                        "provider": e.get("provider").filter(|v| v.is_object()).map(|v| json!({
                            "name": v["name"].as_str(),
                            "url": v["url"].as_str(),
                        })),
                        "thumbnail": e.get("thumbnail").filter(|v| v.is_object()).map(|v| json!({
                            "url": v["proxy_url"].as_str().or_else(|| v["url"].as_str()),
                            "width": v["width"].as_u64(),
                            "height": v["height"].as_u64(),
                        })),
                        "image": e.get("image").filter(|v| v.is_object()).map(|v| json!({
                            "url": v["proxy_url"].as_str().or_else(|| v["url"].as_str()),
                            "width": v["width"].as_u64(),
                            "height": v["height"].as_u64(),
                        })),
                        "video": e.get("video").filter(|v| v.is_object()).map(|v| json!({
                            "url": v["proxy_url"].as_str().or_else(|| v["url"].as_str()),
                            "width": v["width"].as_u64(),
                            "height": v["height"].as_u64(),
                        })),
                        "footer": e.get("footer").filter(|v| v.is_object()).map(|v| json!({
                            "text": v["text"].as_str(),
                            "icon_url": v["proxy_icon_url"].as_str().or_else(|| v["icon_url"].as_str()),
                        })),
                        "fields": e["fields"].as_array().map(|fs| {
                            fs.iter().take(25).map(|f| json!({
                                "name": f["name"].as_str().unwrap_or(""),
                                "value": f["value"].as_str().unwrap_or(""),
                                "inline": f["inline"].as_bool().unwrap_or(false),
                            })).collect::<Vec<_>>()
                        }),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let reactions: Vec<Value> = m["reactions"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|r| {
                    json!({
                        "count": r["count"].as_u64().unwrap_or(1),
                        "me": r["me"].as_bool().unwrap_or(false),
                        "emoji": {
                            "id": r["emoji"]["id"].as_str(),
                            "name": r["emoji"]["name"].as_str().unwrap_or(""),
                            "animated": r["emoji"]["animated"].as_bool().unwrap_or(false),
                        }
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let stickers: Vec<Value> = m["sticker_items"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|s| {
                    json!({
                        "id": s["id"].as_str().unwrap_or(""),
                        "name": s["name"].as_str().unwrap_or(""),
                        "format_type": s["format_type"].as_u64().unwrap_or(1),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let mentions: Vec<Value> = m["mentions"]
        .as_array()
        .map(|a| a.iter().map(compact_user).collect())
        .unwrap_or_default();

    let ref_msg = m.get("referenced_message").filter(|v| v.is_object()).map(|r| {
        json!({
            "id": r["id"].as_str().unwrap_or(""),
            "channel_id": r["channel_id"].as_str().unwrap_or(""),
            "content": r["content"].as_str().unwrap_or(""),
            "author": compact_user(&r["author"]),
            "has_attachments": r["attachments"].as_array().is_some_and(|a| !a.is_empty()),
        })
    });

    let mut obj = json!({
        "id": m["id"].as_str().unwrap_or(""),
        "channel_id": m["channel_id"].as_str().unwrap_or(""),
        "type": m["type"].as_u64().unwrap_or(0),
        "content": m["content"].as_str().unwrap_or(""),
        "timestamp": m["timestamp"].as_str().unwrap_or(""),
        "edited_timestamp": m["edited_timestamp"].as_str(),
        "pinned": m["pinned"].as_bool().unwrap_or(false),
        "mention_everyone": m["mention_everyone"].as_bool().unwrap_or(false),
        "mentions": mentions,
        "mention_roles": m["mention_roles"].as_array().cloned().unwrap_or_default(),
        "author": compact_user(&m["author"]),
        "attachments": attachments,
        "embeds": embeds,
        "reactions": reactions,
        "sticker_items": stickers,
        "flags": m["flags"].as_u64().unwrap_or(0),
    });
    if let Some(gid) = m["guild_id"].as_str() {
        obj["guild_id"] = json!(gid);
    }
    if let Some(nonce) = m["nonce"].as_str() {
        obj["nonce"] = json!(nonce);
    } else if let Some(n) = m["nonce"].as_u64() {
        obj["nonce"] = json!(n.to_string());
    }
    if let Some(mr) = m.get("message_reference").filter(|v| v.is_object()) {
        obj["message_reference"] = json!({
            "message_id": mr["message_id"].as_str(),
            "channel_id": mr["channel_id"].as_str(),
            "guild_id": mr["guild_id"].as_str(),
        });
    }
    if let Some(rm) = ref_msg {
        obj["referenced_message"] = rm;
    }
    if let Some(mem) = m.get("member").filter(|v| v.is_object()) {
        obj["member"] = json!({
            "nick": mem["nick"].as_str(),
            "roles": mem["roles"].as_array().cloned().unwrap_or_default(),
            "avatar": mem["avatar"].as_str(),
        });
    }
    // Mensagens encaminhadas (Discord message_snapshots)
    if let Some(snaps) = m["message_snapshots"].as_array() {
        if !snaps.is_empty() {
            let compacted: Vec<Value> = snaps
                .iter()
                .take(3)
                .filter_map(|s| s.get("message"))
                .map(|sm| {
                    json!({
                        "content": sm["content"].as_str().unwrap_or(""),
                        "timestamp": sm["timestamp"].as_str().unwrap_or(""),
                        "attachments": sm["attachments"].as_array().cloned().unwrap_or_default(),
                        "embeds": sm["embeds"].as_array().cloned().unwrap_or_default(),
                    })
                })
                .collect();
            if !compacted.is_empty() {
                obj["snapshots"] = Value::Array(compacted);
            }
        }
    }
    // Enquetes nativas (Discord Polls)
    if let Some(poll) = m.get("poll").filter(|v| v.is_object()) {
        obj["poll"] = json!({
            "question": poll["question"]["text"].as_str().unwrap_or(""),
            "answers": poll["answers"].as_array().cloned().unwrap_or_default(),
            "expiry": poll["expiry"].as_str(),
            "results": poll["results"],
        });
    }
    if let Some(th) = m.get("thread").filter(|v| v.is_object()) {
        obj["thread"] = json!({
            "id": th["id"].as_str().unwrap_or(""),
            "name": th["name"].as_str().unwrap_or("Tópico"),
            "message_count": th["message_count"].as_u64().unwrap_or(0),
        });
    }
    obj
}

fn compact_voice_state(v: &Value) -> Value {
    json!({
        "user_id": v["user_id"].as_str().unwrap_or(""),
        "channel_id": v["channel_id"].as_str(),
        "mute": v["mute"].as_bool().unwrap_or(false),
        "deaf": v["deaf"].as_bool().unwrap_or(false),
        "self_mute": v["self_mute"].as_bool().unwrap_or(false),
        "self_deaf": v["self_deaf"].as_bool().unwrap_or(false),
        "self_stream": v["self_stream"].as_bool().unwrap_or(false),
        "self_video": v["self_video"].as_bool().unwrap_or(false),
    })
}

// ───────────────────────── Estado em memória (Rust) ─────────────────────────

#[derive(Clone, Debug, Default)]
pub struct ReadState {
    pub last_message_id: String,
    pub mention_count: u64,
}

#[derive(Clone, Debug)]
pub struct PermOverwrite {
    pub id: String,
    pub kind: u64, // 0 = role, 1 = member
    pub allow: u64,
    pub deny: u64,
}

#[derive(Default)]
pub struct MemberListState {
    pub groups: Vec<Value>,
    pub items: Vec<Value>,
}

#[derive(Default)]
pub struct DiscordState {
    pub me: Option<Value>,
    pub my_status: String,
    pub users: HashMap<String, Value>,
    pub presences: HashMap<String, Value>,
    pub guilds: HashMap<String, Value>,
    pub raw_guild_ids: Vec<String>,
    pub guild_order: Vec<String>,
    pub guild_folders: Vec<Value>,
    pub my_guild_roles: HashMap<String, Vec<String>>,
    pub my_guild_nicks: HashMap<String, String>,
    pub channel_overwrites: HashMap<String, Vec<PermOverwrite>>,
    pub guild_settings: HashMap<String, Value>, // guild_id (ou "null" para DMs) -> { muted, message_notifications, suppress_everyone, channel_overrides }
    pub notes: HashMap<String, String>,
    pub private_channels: HashMap<String, Value>,
    pub relationships: HashMap<String, Value>,
    pub read_states: HashMap<String, ReadState>,
    pub voice_states: HashMap<String, HashMap<String, Value>>, // guild_id -> (user_id -> vs)
    pub channel_to_guild: HashMap<String, String>,
    pub member_lists: HashMap<String, MemberListState>,
    pub messages: HashMap<String, Vec<Value>>,
    pub message_lru: VecDeque<String>,
    pub gateway_ping_ms: Option<u64>,
    pub connected: bool,
}

// ───────────────────────── Protobuf Decoder (PreloadedUserSettings) ─────────────────────────
// Decodifica `user_settings_proto` (Base64 Protobuf) sem nenhuma crate extra:
// extrai exatamente a ordem dos servidores, pastas (id, nome, cor, guild_ids) e status/custom_status.

struct PbReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> PbReader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }
    fn eof(&self) -> bool {
        self.pos >= self.buf.len()
    }
    fn read_varint(&mut self) -> Option<u64> {
        let mut res = 0u64;
        let mut shift = 0u32;
        for _ in 0..10 {
            if self.pos >= self.buf.len() {
                return None;
            }
            let b = self.buf[self.pos];
            self.pos += 1;
            res |= ((b & 0x7F) as u64) << shift;
            if b & 0x80 == 0 {
                return Some(res);
            }
            shift += 7;
        }
        None
    }
    fn read_fixed64(&mut self) -> Option<u64> {
        if self.pos + 8 > self.buf.len() {
            return None;
        }
        let arr: [u8; 8] = self.buf[self.pos..self.pos + 8].try_into().ok()?;
        self.pos += 8;
        Some(u64::from_le_bytes(arr))
    }
    fn read_fixed32(&mut self) -> Option<u32> {
        if self.pos + 4 > self.buf.len() {
            return None;
        }
        let arr: [u8; 4] = self.buf[self.pos..self.pos + 4].try_into().ok()?;
        self.pos += 4;
        Some(u32::from_le_bytes(arr))
    }
    fn read_bytes(&mut self) -> Option<&'a [u8]> {
        let len = self.read_varint()? as usize;
        if self.pos.checked_add(len)? > self.buf.len() {
            return None;
        }
        let slice = &self.buf[self.pos..self.pos + len];
        self.pos += len;
        Some(slice)
    }
    fn next_tag(&mut self) -> Option<(u32, u8)> {
        if self.eof() {
            return None;
        }
        let tag = self.read_varint()?;
        Some(((tag >> 3) as u32, (tag & 0x07) as u8))
    }
    fn skip(&mut self, wire: u8) -> bool {
        match wire {
            0 => self.read_varint().is_some(),
            1 => self.read_fixed64().is_some(),
            2 => self.read_bytes().is_some(),
            5 => self.read_fixed32().is_some(),
            _ => false,
        }
    }
}

fn pb_varint_wrapper(bytes: &[u8]) -> Option<u64> {
    let mut r = PbReader::new(bytes);
    while let Some((field, wire)) = r.next_tag() {
        if field == 1 && wire == 0 {
            return r.read_varint();
        }
        if !r.skip(wire) {
            break;
        }
    }
    None
}

fn pb_string_wrapper(bytes: &[u8]) -> Option<String> {
    let mut r = PbReader::new(bytes);
    while let Some((field, wire)) = r.next_tag() {
        if field == 1 && wire == 2 {
            let b = r.read_bytes()?;
            return String::from_utf8(b.to_vec()).ok();
        }
        if !r.skip(wire) {
            break;
        }
    }
    None
}

fn pb_decode_fixed64_list(bytes: &[u8], out: &mut Vec<String>) {
    let mut off = 0;
    while off + 8 <= bytes.len() {
        let arr: [u8; 8] = bytes[off..off + 8].try_into().unwrap();
        out.push(u64::from_le_bytes(arr).to_string());
        off += 8;
    }
}

fn pb_decode_guild_folder(bytes: &[u8]) -> Value {
    let mut r = PbReader::new(bytes);
    let mut guild_ids: Vec<String> = Vec::new();
    let mut id: Option<i64> = None;
    let mut name: Option<String> = None;
    let mut color: Option<u64> = None;

    while let Some((field, wire)) = r.next_tag() {
        match (field, wire) {
            (1, 2) => {
                if let Some(b) = r.read_bytes() {
                    pb_decode_fixed64_list(b, &mut guild_ids);
                }
            }
            (1, 1) => {
                if let Some(v) = r.read_fixed64() {
                    guild_ids.push(v.to_string());
                }
            }
            (1, 0) => {
                if let Some(v) = r.read_varint() {
                    guild_ids.push(v.to_string());
                }
            }
            (2, 2) => {
                if let Some(b) = r.read_bytes() {
                    id = pb_varint_wrapper(b).map(|v| v as i64);
                }
            }
            (2, 0) => {
                id = r.read_varint().map(|v| v as i64);
            }
            (3, 2) => {
                if let Some(b) = r.read_bytes() {
                    name = pb_string_wrapper(b);
                }
            }
            (4, 2) => {
                if let Some(b) = r.read_bytes() {
                    color = pb_varint_wrapper(b);
                }
            }
            (4, 0) => {
                color = r.read_varint();
            }
            _ => {
                if !r.skip(wire) {
                    break;
                }
            }
        }
    }

    json!({
        "id": id,
        "name": name,
        "color": color,
        "guild_ids": guild_ids,
    })
}

fn pb_decode_guild_folders(bytes: &[u8]) -> (Vec<Value>, Vec<String>) {
    let mut r = PbReader::new(bytes);
    let mut folders = Vec::new();
    let mut positions = Vec::new();
    while let Some((field, wire)) = r.next_tag() {
        match (field, wire) {
            (1, 2) => {
                if let Some(b) = r.read_bytes() {
                    let f = pb_decode_guild_folder(b);
                    if f["guild_ids"].as_array().is_some_and(|a| !a.is_empty()) {
                        folders.push(f);
                    }
                }
            }
            (2, 2) => {
                if let Some(b) = r.read_bytes() {
                    pb_decode_fixed64_list(b, &mut positions);
                }
            }
            (2, 1) => {
                if let Some(v) = r.read_fixed64() {
                    positions.push(v.to_string());
                }
            }
            _ => {
                if !r.skip(wire) {
                    break;
                }
            }
        }
    }
    (folders, positions)
}

fn pb_decode_custom_status(bytes: &[u8]) -> Option<Value> {
    let mut r = PbReader::new(bytes);
    let mut text = String::new();
    let mut emoji_id: Option<String> = None;
    let mut emoji_name: Option<String> = None;
    while let Some((field, wire)) = r.next_tag() {
        match (field, wire) {
            (1, 2) => {
                if let Some(b) = r.read_bytes() {
                    if let Ok(s) = std::str::from_utf8(b) {
                        text = s.to_string();
                    }
                }
            }
            (2, 1) => {
                if let Some(v) = r.read_fixed64() {
                    if v != 0 {
                        emoji_id = Some(v.to_string());
                    }
                }
            }
            (3, 2) => {
                if let Some(b) = r.read_bytes() {
                    if let Ok(s) = std::str::from_utf8(b) {
                        if !s.is_empty() {
                            emoji_name = Some(s.to_string());
                        }
                    }
                }
            }
            _ => {
                if !r.skip(wire) {
                    break;
                }
            }
        }
    }
    if text.is_empty() && emoji_name.is_none() {
        return None;
    }
    Some(json!({ "text": text, "emoji_id": emoji_id, "emoji_name": emoji_name }))
}

fn pb_decode_status_settings(bytes: &[u8]) -> (Option<String>, Option<Value>) {
    let mut r = PbReader::new(bytes);
    let mut status = None;
    let mut custom = None;
    while let Some((field, wire)) = r.next_tag() {
        match (field, wire) {
            (1, 2) => {
                if let Some(b) = r.read_bytes() {
                    status = pb_string_wrapper(b);
                }
            }
            (2, 2) => {
                if let Some(b) = r.read_bytes() {
                    custom = pb_decode_custom_status(b);
                }
            }
            _ => {
                if !r.skip(wire) {
                    break;
                }
            }
        }
    }
    (status, custom)
}

#[derive(Default, Debug)]
pub struct DecodedUserSettings {
    pub folders: Vec<Value>,
    pub positions: Vec<String>,
    pub status: Option<String>,
    pub custom_status: Option<Value>,
}

pub fn decode_user_settings_proto(b64: &str) -> DecodedUserSettings {
    let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(b64.trim()) else {
        return DecodedUserSettings::default();
    };
    let mut out = DecodedUserSettings::default();
    let mut r = PbReader::new(&raw);
    while let Some((field, wire)) = r.next_tag() {
        match (field, wire) {
            (11, 2) => {
                if let Some(b) = r.read_bytes() {
                    let (st, cs) = pb_decode_status_settings(b);
                    out.status = st;
                    out.custom_status = cs;
                }
            }
            (14, 2) => {
                if let Some(b) = r.read_bytes() {
                    let (f, p) = pb_decode_guild_folders(b);
                    out.folders = f;
                    out.positions = p;
                }
            }
            _ => {
                if !r.skip(wire) {
                    break;
                }
            }
        }
    }
    out
}

const PERM_ADMIN: u64 = 1 << 3;
const PERM_VIEW_CHANNEL: u64 = 1 << 10;
const PERM_SEND_MESSAGES: u64 = 1 << 11;
const PERM_MANAGE_MESSAGES: u64 = 1 << 13;

pub fn compact_guild_setting(gs: &Value) -> (String, Value) {
    let gid = gs["guild_id"].as_str().unwrap_or("null").to_string();
    let mut ch_ov = Map::new();
    if let Some(arr) = gs["channel_overrides"].as_array() {
        for c in arr {
            if let Some(cid) = c["channel_id"].as_str() {
                ch_ov.insert(
                    cid.to_string(),
                    json!({
                        "muted": c["muted"].as_bool().unwrap_or(false),
                        "message_notifications": c["message_notifications"].as_u64().unwrap_or(3),
                    }),
                );
            }
        }
    }
    (
        gid,
        json!({
            "muted": gs["muted"].as_bool().unwrap_or(false),
            "message_notifications": gs["message_notifications"].as_u64().unwrap_or(1),
            "suppress_everyone": gs["suppress_everyone"].as_bool().unwrap_or(false),
            "suppress_roles": gs["suppress_roles"].as_bool().unwrap_or(false),
            "channel_overrides": ch_ov,
        }),
    )
}

fn parse_perm(v: &Value) -> u64 {
    v.as_str()
        .and_then(|s| s.parse::<u64>().ok())
        .or_else(|| v.as_u64())
        .unwrap_or(0)
}

impl DiscordState {
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn upsert_user(&mut self, raw: &Value) {
        if let Some(id) = raw["id"].as_str() {
            if !id.is_empty() {
                let cu = compact_user(raw);
                self.users.insert(id.to_string(), cu);
            }
        }
    }

    pub fn compact_guild(&mut self, g: &Value) -> Value {
        let props = g.get("properties").filter(|p| p.is_object()).unwrap_or(g);
        let id = g["id"]
            .as_str()
            .or_else(|| props["id"].as_str())
            .unwrap_or("")
            .to_string();
        let name = props["name"]
            .as_str()
            .or_else(|| g["name"].as_str())
            .unwrap_or("Servidor");
        let icon = props["icon"].as_str().or_else(|| g["icon"].as_str());
        let banner = props["banner"].as_str().or_else(|| g["banner"].as_str());
        let owner_id = props["owner_id"].as_str().or_else(|| g["owner_id"].as_str());
        let description = props["description"].as_str().or_else(|| g["description"].as_str());
        let premium_tier = props["premium_tier"].as_u64().or_else(|| g["premium_tier"].as_u64()).unwrap_or(0);
        let member_count = g["member_count"].as_u64().unwrap_or(0);

        let mut channels = Vec::new();
        if let Some(arr) = g["channels"].as_array() {
            for ch in arr {
                let cc = compact_channel(ch);
                if let Some(cid) = cc["id"].as_str() {
                    if !cid.is_empty() {
                        self.channel_to_guild.insert(cid.to_string(), id.clone());
                        if let Some(ows) = ch["permission_overwrites"].as_array() {
                            let parsed: Vec<PermOverwrite> = ows
                                .iter()
                                .filter_map(|o| {
                                    Some(PermOverwrite {
                                        id: o["id"].as_str()?.to_string(),
                                        kind: o["type"].as_u64().unwrap_or(0),
                                        allow: parse_perm(&o["allow"]),
                                        deny: parse_perm(&o["deny"]),
                                    })
                                })
                                .collect();
                            self.channel_overwrites.insert(cid.to_string(), parsed);
                        }
                    }
                }
                channels.push(cc);
            }
        }
        let mut threads = Vec::new();
        if let Some(arr) = g["threads"].as_array() {
            for th in arr {
                let cc = compact_channel(th);
                if let Some(cid) = cc["id"].as_str() {
                    if !cid.is_empty() {
                        self.channel_to_guild.insert(cid.to_string(), id.clone());
                    }
                }
                threads.push(cc);
            }
        }
        let mut roles = Map::new();
        if let Some(arr) = g["roles"].as_array() {
            for r in arr {
                let cr = compact_role(r);
                if let Some(rid) = cr["id"].as_str() {
                    roles.insert(rid.to_string(), cr);
                }
            }
        }
        let emojis: Vec<Value> = g["emojis"]
            .as_array()
            .map(|arr| arr.iter().take(150).map(compact_emoji).collect())
            .unwrap_or_default();

        if let Some(vs_arr) = g["voice_states"].as_array() {
            let entry = self.voice_states.entry(id.clone()).or_default();
            for vs in vs_arr {
                if let Some(uid) = vs["user_id"].as_str() {
                    if vs["channel_id"].is_string() {
                        entry.insert(uid.to_string(), compact_voice_state(vs));
                    }
                }
            }
        }

        if let Some(pres_arr) = g["presences"].as_array() {
            for p in pres_arr {
                if let Some(uid) = p["user"]["id"].as_str().or_else(|| p["user_id"].as_str()) {
                    if p["user"].is_object() && p["user"]["username"].is_string() {
                        self.upsert_user(&p["user"]);
                    }
                    self.presences.insert(uid.to_string(), compact_presence(p));
                }
            }
        }

        let my_id = self.me.as_ref().and_then(|u| u["id"].as_str()).unwrap_or("").to_string();
        if let Some(mems) = g["members"].as_array() {
            for m in mems {
                if m["user"].is_object() {
                    self.upsert_user(&m["user"]);
                }
                let uid = m["user"]["id"].as_str().or_else(|| m["user_id"].as_str()).unwrap_or("");
                if !my_id.is_empty() && uid == my_id {
                    let rids: Vec<String> = m["roles"]
                        .as_array()
                        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                        .unwrap_or_default();
                    self.my_guild_roles.insert(id.clone(), rids);
                    if let Some(nick) = m["nick"].as_str() {
                        self.my_guild_nicks.insert(id.clone(), nick.to_string());
                    }
                }
            }
        }

        let mut guild_val = json!({
            "id": id,
            "name": name,
            "icon": icon,
            "banner": banner,
            "description": description,
            "premium_tier": premium_tier,
            "owner_id": owner_id,
            "member_count": member_count,
            "channels": channels,
            "threads": threads,
            "roles": roles,
            "emojis": emojis,
        });
        self.apply_perms_to_guild_val(&id, &mut guild_val);
        guild_val
    }

    fn apply_perms_to_guild_val(&self, gid: &str, guild: &mut Value) {
        let Some(my_id) = self.me.as_ref().and_then(|u| u["id"].as_str()) else { return };
        let owner = guild["owner_id"].as_str() == Some(my_id);
        let my_roles = self.my_guild_roles.get(gid);
        // Se ainda não temos o objeto `member` deste servidor e não somos dono, deixa tudo visível por segurança.
        if !owner && my_roles.is_none() {
            return;
        }
        let roles_map = guild["roles"].as_object();
        let mut base = roles_map
            .and_then(|m| m.get(gid))
            .map(|r| parse_perm(&r["permissions"]))
            .unwrap_or(0);
        if let Some(rids) = my_roles {
            if let Some(rm) = roles_map {
                for rid in rids {
                    if let Some(r) = rm.get(rid) {
                        base |= parse_perm(&r["permissions"]);
                    }
                }
            }
        }
        let is_admin = owner || (base & PERM_ADMIN) != 0;
        let effective_base = if is_admin { !0u64 } else { base };
        guild["my_perms"] = json!(effective_base.to_string());

        if let Some(chs) = guild["channels"].as_array_mut() {
            for ch in chs {
                if is_admin {
                    ch["can_view"] = json!(true);
                    ch["can_send"] = json!(true);
                    ch["can_manage"] = json!(true);
                    continue;
                }
                let mut perms = base;
                let cid = ch["id"].as_str().unwrap_or("");
                if let Some(ows) = self.channel_overwrites.get(cid) {
                    // 1. Overwrite de @everyone
                    if let Some(ev) = ows.iter().find(|o| o.id == gid) {
                        perms = (perms & !ev.deny) | ev.allow;
                    }
                    // 2. Overwrites combinados dos cargos do usuário
                    if let Some(rids) = my_roles {
                        let (mut allow, mut deny) = (0u64, 0u64);
                        for o in ows {
                            if o.kind == 0 && o.id != gid && rids.iter().any(|r| r == &o.id) {
                                allow |= o.allow;
                                deny |= o.deny;
                            }
                        }
                        perms = (perms & !deny) | allow;
                    }
                    // 3. Overwrite específico do usuário
                    if let Some(me_ow) = ows.iter().find(|o| o.kind == 1 && o.id == my_id) {
                        perms = (perms & !me_ow.deny) | me_ow.allow;
                    }
                }
                let can_view = (perms & PERM_VIEW_CHANNEL) != 0;
                let can_send = can_view && (perms & PERM_SEND_MESSAGES) != 0;
                let can_manage = can_view && (perms & PERM_MANAGE_MESSAGES) != 0;
                ch["can_view"] = json!(can_view);
                ch["can_send"] = json!(can_send);
                ch["can_manage"] = json!(can_manage);
            }
        }
    }

    fn ingest_merged_members(&mut self, d: &Value) -> Vec<String> {
        let mut touched = Vec::new();
        let Some(my_id) = self.me.as_ref().and_then(|u| u["id"].as_str()).map(String::from) else {
            return touched;
        };
        let Some(mm) = d["merged_members"].as_array() else { return touched };
        for (idx, list) in mm.iter().enumerate() {
            let Some(gid) = self.raw_guild_ids.get(idx).cloned() else { continue };
            let Some(arr) = list.as_array() else { continue };
            for m in arr {
                let uid = m["user_id"].as_str().or_else(|| m["user"]["id"].as_str()).unwrap_or("");
                if uid == my_id {
                    let rids: Vec<String> = m["roles"]
                        .as_array()
                        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                        .unwrap_or_default();
                    self.my_guild_roles.insert(gid.clone(), rids);
                    if let Some(nick) = m["nick"].as_str() {
                        self.my_guild_nicks.insert(gid.clone(), nick.to_string());
                    }
                    touched.push(gid.clone());
                }
            }
        }
        touched
    }

    fn reorder_guilds(&mut self, fallback_positions: &[String]) {
        use std::collections::HashSet;
        let mut ordered = Vec::new();
        let mut seen = HashSet::new();

        // Coleta IDs ordenados pelas pastas / posições do usuário
        let mut positioned = Vec::new();
        if !self.guild_folders.is_empty() {
            for f in &self.guild_folders {
                if let Some(arr) = f["guild_ids"].as_array() {
                    for id in arr.iter().filter_map(|x| x.as_str()) {
                        if self.guilds.contains_key(id) && seen.insert(id.to_string()) {
                            positioned.push(id.to_string());
                        }
                    }
                }
            }
        } else if !fallback_positions.is_empty() {
            for id in fallback_positions {
                if self.guilds.contains_key(id) && seen.insert(id.clone()) {
                    positioned.push(id.clone());
                }
            }
        }

        // Servidores recém-entrados (fora de pastas/posições) ficam no topo, exatamente como no Discord
        for id in &self.raw_guild_ids {
            if self.guilds.contains_key(id) && !seen.contains(id) {
                seen.insert(id.clone());
                ordered.push(id.clone());
            }
        }
        ordered.extend(positioned);
        self.guild_order = ordered;
    }

    pub fn apply_user_settings_proto(&mut self, b64: &str) -> Value {
        let dec = decode_user_settings_proto(b64);
        if !dec.folders.is_empty() {
            self.guild_folders = dec.folders;
        }
        self.reorder_guilds(&dec.positions);
        if let Some(st) = dec.status {
            if !st.is_empty() {
                self.my_status = st;
            }
        }
        if let Some(cs) = dec.custom_status {
            if let Some(me) = self.me.as_mut() {
                me["custom_status"] = cs;
            }
        }
        json!({
            "guild_order": self.guild_order,
            "guild_folders": self.guild_folders,
            "my_status": self.my_status,
            "custom_status": self.me.as_ref().and_then(|m| m.get("custom_status")).cloned(),
        })
    }

    pub fn apply_ready(&mut self, d: &Value) -> Value {
        self.clear();
        self.connected = true;
        self.my_status = "online".into();

        if d["user"].is_object() {
            let me = compact_user(&d["user"]);
            self.upsert_user(&d["user"]);
            self.me = Some(me);
        }

        // Tabela global de usuários (usada por DMs e relacionamentos em contas de usuário)
        if let Some(users) = d["users"].as_array() {
            for u in users {
                self.upsert_user(u);
            }
        }

        // User settings: primeiro tenta JSON legado, depois sobrescreve com Protobuf (`user_settings_proto`)
        let mut fallback_positions = Vec::new();
        if let Some(us) = d.get("user_settings").filter(|v| v.is_object()) {
            if let Some(st) = us["status"].as_str() {
                self.my_status = st.to_string();
            }
            if let Some(folders) = us["guild_folders"].as_array() {
                self.guild_folders = folders.clone();
            }
            if let Some(pos) = us["guild_positions"].as_array() {
                fallback_positions = pos.iter().filter_map(|x| x.as_str().map(String::from)).collect();
            }
            if let Some(cs) = us.get("custom_status").filter(|v| v.is_object()) {
                if let Some(me) = self.me.as_mut() {
                    me["custom_status"] = cs.clone();
                }
            }
        }
        if let Some(proto_b64) = d["user_settings_proto"].as_str() {
            let dec = decode_user_settings_proto(proto_b64);
            if !dec.folders.is_empty() {
                self.guild_folders = dec.folders;
            }
            if !dec.positions.is_empty() {
                fallback_positions = dec.positions;
            }
            if let Some(st) = dec.status {
                if !st.is_empty() {
                    self.my_status = st;
                }
            }
            if let Some(cs) = dec.custom_status {
                if let Some(me) = self.me.as_mut() {
                    me["custom_status"] = cs;
                }
            }
        }

        // Sessions (status real atual tem prioridade máxima)
        if let Some(sessions) = d["sessions"].as_array() {
            if let Some(first) = sessions.first() {
                if let Some(st) = first["status"].as_str() {
                    self.my_status = st.to_string();
                }
            }
        }

        // Guilds (preserva índice bruto para cruzar com `merged_members` e depois reordena pelas pastas)
        if let Some(guilds) = d["guilds"].as_array() {
            for g in guilds {
                let cg = self.compact_guild(g);
                if let Some(gid) = cg["id"].as_str() {
                    if !gid.is_empty() {
                        self.raw_guild_ids.push(gid.to_string());
                        self.guilds.insert(gid.to_string(), cg);
                    }
                }
            }
        }
        // Ingestão de `merged_members` caso já venha no READY
        let touched = self.ingest_merged_members(d);
        for gid in touched {
            if let Some(mut gv) = self.guilds.remove(&gid) {
                self.apply_perms_to_guild_val(&gid, &mut gv);
                self.guilds.insert(gid, gv);
            }
        }
        self.reorder_guilds(&fallback_positions);

        // Private channels (DMs e Grupos)
        if let Some(pcs) = d["private_channels"].as_array() {
            for ch in pcs {
                if let Some(recs) = ch["recipients"].as_array() {
                    for u in recs {
                        self.upsert_user(u);
                    }
                }
                let cc = compact_channel(ch);
                if let Some(cid) = cc["id"].as_str() {
                    if !cid.is_empty() {
                        self.private_channels.insert(cid.to_string(), cc);
                    }
                }
            }
        }

        // Relationships (Amigos, pendentes, bloqueados)
        if let Some(rels) = d["relationships"].as_array() {
            for r in rels {
                if r["user"].is_object() {
                    self.upsert_user(&r["user"]);
                }
                let uid = r["user_id"]
                    .as_str()
                    .or_else(|| r["user"]["id"].as_str())
                    .or_else(|| r["id"].as_str())
                    .unwrap_or("");
                if !uid.is_empty() {
                    self.relationships.insert(
                        uid.to_string(),
                        json!({
                            "id": uid,
                            "type": r["type"].as_u64().unwrap_or(0),
                            "nickname": r["nickname"].as_str(),
                        }),
                    );
                }
            }
        }

        // Read states (suporta formato array e objeto { entries: [...] })
        let rs_arr = d["read_states"]
            .as_array()
            .or_else(|| d["read_states"]["entries"].as_array());
        if let Some(arr) = rs_arr {
            for rs in arr {
                if let Some(cid) = rs["id"].as_str() {
                    self.read_states.insert(
                        cid.to_string(),
                        ReadState {
                            last_message_id: rs["last_message_id"].as_str().unwrap_or("").to_string(),
                            mention_count: rs["mention_count"].as_u64().unwrap_or(0),
                        },
                    );
                }
            }
        }

        // Configurações de notificação / silenciamento por servidor (`user_guild_settings`)
        let ugs_arr = d["user_guild_settings"]
            .as_array()
            .or_else(|| d["user_guild_settings"]["entries"].as_array());
        if let Some(arr) = ugs_arr {
            for gs in arr {
                let (gid, val) = compact_guild_setting(gs);
                self.guild_settings.insert(gid, val);
            }
        }

        // Notas pessoais sobre usuários (`notes`)
        if let Some(notes_obj) = d["notes"].as_object() {
            for (uid, txt) in notes_obj {
                if let Some(s) = txt.as_str() {
                    if !s.is_empty() {
                        self.notes.insert(uid.clone(), s.to_string());
                    }
                }
            }
        }

        // Presenças em READY (tanto `presences` quanto `merged_presences`)
        self.ingest_presences(d);

        self.build_snapshot()
    }

    pub fn apply_ready_supplemental(&mut self, d: &Value) -> Value {
        self.ingest_presences(d);
        let touched = self.ingest_merged_members(d);
        let mut perm_updates = Map::new();
        let mut guild_perms = Map::new();
        for gid in touched {
            if let Some(mut gv) = self.guilds.remove(&gid) {
                self.apply_perms_to_guild_val(&gid, &mut gv);
                if let Some(mp) = gv["my_perms"].as_str() {
                    guild_perms.insert(gid.clone(), json!(mp));
                }
                if let Some(chs) = gv["channels"].as_array() {
                    let map: Map<String, Value> = chs
                        .iter()
                        .filter_map(|c| {
                            Some((
                                c["id"].as_str()?.to_string(),
                                json!({
                                    "can_view": c["can_view"],
                                    "can_send": c["can_send"],
                                    "can_manage": c["can_manage"],
                                }),
                            ))
                        })
                        .collect();
                    perm_updates.insert(gid.clone(), Value::Object(map));
                }
                self.guilds.insert(gid, gv);
            }
        }
        if let Some(guilds) = d["guilds"].as_array() {
            for g in guilds {
                let gid = g["id"].as_str().unwrap_or("");
                if gid.is_empty() {
                    continue;
                }
                if let Some(vs_arr) = g["voice_states"].as_array() {
                    let entry = self.voice_states.entry(gid.to_string()).or_default();
                    entry.clear();
                    for vs in vs_arr {
                        if let Some(uid) = vs["user_id"].as_str() {
                            if vs["channel_id"].is_string() {
                                entry.insert(uid.to_string(), compact_voice_state(vs));
                            }
                        }
                    }
                }
            }
        }
        json!({
            "presences": self.presences,
            "voice_states": self.voice_states_json(),
            "channel_perms": perm_updates,
            "guild_perms": guild_perms,
            "my_guild_nicks": self.my_guild_nicks,
        })
    }

    fn ingest_presences(&mut self, d: &Value) {
        if let Some(arr) = d["presences"].as_array() {
            for p in arr {
                if let Some(uid) = p["user"]["id"].as_str().or_else(|| p["user_id"].as_str()) {
                    if p["user"].is_object() && p["user"]["username"].is_string() {
                        self.upsert_user(&p["user"]);
                    }
                    self.presences.insert(uid.to_string(), compact_presence(p));
                }
            }
        }
        if let Some(mp) = d.get("merged_presences").filter(|v| v.is_object()) {
            if let Some(friends) = mp["friends"].as_array() {
                for p in friends {
                    if let Some(uid) = p["user_id"].as_str().or_else(|| p["user"]["id"].as_str()) {
                        self.presences.insert(uid.to_string(), compact_presence(p));
                    }
                }
            }
            if let Some(gpres) = mp["guilds"].as_array() {
                for list in gpres {
                    if let Some(arr) = list.as_array() {
                        for p in arr {
                            if let Some(uid) = p["user_id"].as_str().or_else(|| p["user"]["id"].as_str()) {
                                self.presences.insert(uid.to_string(), compact_presence(p));
                            }
                        }
                    }
                }
            }
        }
    }

    pub fn voice_states_json(&self) -> Value {
        let mut out = Map::new();
        for (gid, map) in &self.voice_states {
            let list: Vec<Value> = map.values().cloned().collect();
            out.insert(gid.clone(), Value::Array(list));
        }
        Value::Object(out)
    }

    pub fn read_states_json(&self) -> Value {
        let mut out = Map::new();
        for (cid, rs) in &self.read_states {
            out.insert(
                cid.clone(),
                json!({
                    "last_message_id": rs.last_message_id,
                    "mention_count": rs.mention_count,
                }),
            );
        }
        Value::Object(out)
    }

    pub fn build_snapshot(&self) -> Value {
        let guilds_ordered: Vec<Value> = self
            .guild_order
            .iter()
            .filter_map(|id| self.guilds.get(id).cloned())
            .collect();
        let mut dms: Vec<Value> = self.private_channels.values().cloned().collect();
        dms.sort_by(|a, b| {
            let la = a["last_message_id"].as_str().unwrap_or("0");
            let lb = b["last_message_id"].as_str().unwrap_or("0");
            cmp_snowflake(lb, la)
        });
        let rels: Vec<Value> = self.relationships.values().cloned().collect();

        json!({
            "me": self.me,
            "my_status": self.my_status,
            "guilds": guilds_ordered,
            "guild_folders": self.guild_folders,
            "guild_settings": self.guild_settings,
            "my_guild_nicks": self.my_guild_nicks,
            "notes": self.notes,
            "dms": dms,
            "users": self.users,
            "presences": self.presences,
            "relationships": rels,
            "read_states": self.read_states_json(),
            "voice_states": self.voice_states_json(),
            "ping": self.gateway_ping_ms,
        })
    }

    // ── Cache LRU de mensagens ──

    fn touch_lru(&mut self, channel_id: &str) {
        if let Some(pos) = self.message_lru.iter().position(|x| x == channel_id) {
            self.message_lru.remove(pos);
        }
        self.message_lru.push_front(channel_id.to_string());
        while self.message_lru.len() > MAX_CACHED_CHANNELS {
            if let Some(old) = self.message_lru.pop_back() {
                self.messages.remove(&old);
            }
        }
    }

    pub fn cache_messages(&mut self, channel_id: &str, msgs: &[Value], prepend: bool) {
        self.touch_lru(channel_id);
        for m in msgs {
            if m["author"].is_object() {
                self.upsert_user(&m["author"]);
            }
            if let Some(ms) = m["mentions"].as_array() {
                for u in ms {
                    self.upsert_user(u);
                }
            }
        }
        let list = self.messages.entry(channel_id.to_string()).or_default();
        if prepend {
            let mut existing: HashMap<String, usize> = list
                .iter()
                .enumerate()
                .filter_map(|(i, m)| m["id"].as_str().map(|s| (s.to_string(), i)))
                .collect();
            let mut to_add = Vec::new();
            for m in msgs {
                let id = m["id"].as_str().unwrap_or("");
                if !existing.contains_key(id) {
                    existing.insert(id.to_string(), 0);
                    to_add.push(m.clone());
                }
            }
            to_add.extend(list.drain(..));
            *list = to_add;
        } else {
            *list = msgs.to_vec();
        }
        list.sort_by(|a, b| cmp_snowflake(a["id"].as_str().unwrap_or("0"), b["id"].as_str().unwrap_or("0")));
        if list.len() > MAX_MESSAGES_PER_CHANNEL {
            let drain_n = list.len() - MAX_MESSAGES_PER_CHANNEL;
            list.drain(0..drain_n);
        }
    }

    pub fn push_live_message(&mut self, msg: &Value) {
        let cid = msg["channel_id"].as_str().unwrap_or("");
        if cid.is_empty() {
            return;
        }
        if msg["author"].is_object() {
            self.upsert_user(&msg["author"]);
        }
        let mid = msg["id"].as_str().unwrap_or("");
        if let Some(list) = self.messages.get_mut(cid) {
            if !list.iter().any(|x| x["id"].as_str() == Some(mid)) {
                list.push(msg.clone());
                if list.len() > MAX_MESSAGES_PER_CHANNEL {
                    list.remove(0);
                }
            }
        }
        // Atualiza last_message_id no canal (DM ou Guild)
        if let Some(dm) = self.private_channels.get_mut(cid) {
            dm["last_message_id"] = json!(mid);
        } else if let Some(gid) = self.channel_to_guild.get(cid).cloned() {
            if let Some(g) = self.guilds.get_mut(&gid) {
                if let Some(chs) = g["channels"].as_array_mut() {
                    if let Some(ch) = chs.iter_mut().find(|c| c["id"].as_str() == Some(cid)) {
                        ch["last_message_id"] = json!(mid);
                    }
                }
            }
        }
    }

    pub fn update_cached_message(&mut self, raw: &Value) {
        let cid = raw["channel_id"].as_str().unwrap_or("");
        let mid = raw["id"].as_str().unwrap_or("");
        if let Some(list) = self.messages.get_mut(cid) {
            if let Some(m) = list.iter_mut().find(|x| x["id"].as_str() == Some(mid)) {
                if let Some(c) = raw.get("content").and_then(|v| v.as_str()) {
                    m["content"] = json!(c);
                }
                if let Some(et) = raw.get("edited_timestamp") {
                    m["edited_timestamp"] = et.clone();
                }
                if let Some(embeds) = raw.get("embeds") {
                    if embeds.is_array() {
                        let tmp = compact_message(&json!({ "embeds": embeds, "author": {} }));
                        m["embeds"] = tmp["embeds"].clone();
                    }
                }
                if let Some(p) = raw.get("pinned").and_then(|v| v.as_bool()) {
                    m["pinned"] = json!(p);
                }
            }
        }
    }

    pub fn delete_cached_message(&mut self, cid: &str, mid: &str) {
        if let Some(list) = self.messages.get_mut(cid) {
            list.retain(|x| x["id"].as_str() != Some(mid));
        }
    }

    pub fn apply_cached_reaction(&mut self, cid: &str, mid: &str, uid: &str, emoji: &Value, add: bool) {
        let my_id = self.me.as_ref().and_then(|m| m["id"].as_str()).unwrap_or("").to_string();
        let is_me = !my_id.is_empty() && uid == my_id;
        let Some(list) = self.messages.get_mut(cid) else { return };
        let Some(msg) = list.iter_mut().find(|x| x["id"].as_str() == Some(mid)) else { return };
        if !msg["reactions"].is_array() {
            msg["reactions"] = json!([]);
        }
        let arr = msg["reactions"].as_array_mut().unwrap();
        let eid = emoji["id"].as_str();
        let ename = emoji["name"].as_str().unwrap_or("");
        let pos = arr.iter().position(|r| r["emoji"]["id"].as_str() == eid && r["emoji"]["name"].as_str() == Some(ename));
        if add {
            if let Some(i) = pos {
                let c = arr[i]["count"].as_u64().unwrap_or(0) + 1;
                arr[i]["count"] = json!(c);
                if is_me {
                    arr[i]["me"] = json!(true);
                }
            } else {
                arr.push(json!({ "count": 1, "me": is_me, "emoji": emoji }));
            }
        } else if let Some(i) = pos {
            let c = arr[i]["count"].as_u64().unwrap_or(1).saturating_sub(1);
            if c == 0 {
                arr.remove(i);
            } else {
                arr[i]["count"] = json!(c);
                if is_me {
                    arr[i]["me"] = json!(false);
                }
            }
        }
    }

    pub fn apply_member_list_update(&mut self, d: &Value) -> Option<Value> {
        let gid = d["guild_id"].as_str()?;
        let ml = self.member_lists.entry(gid.to_string()).or_default();
        if let Some(groups) = d["groups"].as_array() {
            ml.groups = groups.clone();
        }
        let mut new_users = Vec::new();
        let mut new_presences = Map::new();

        let compact_item = |item: &Value, users: &mut Vec<Value>, pres: &mut Map<String, Value>| -> Value {
            if let Some(grp) = item.get("group").filter(|v| v.is_object()) {
                return json!({
                    "group": {
                        "id": grp["id"].as_str().unwrap_or("online"),
                        "count": grp["count"].as_u64().unwrap_or(0),
                    }
                });
            }
            if let Some(mem) = item.get("member").filter(|v| v.is_object()) {
                let u = compact_user(&mem["user"]);
                let uid = u["id"].as_str().unwrap_or("").to_string();
                users.push(u.clone());
                let p = mem.get("presence").filter(|v| v.is_object()).map(compact_presence);
                if let Some(ref pv) = p {
                    if !uid.is_empty() {
                        pres.insert(uid.clone(), pv.clone());
                    }
                }
                return json!({
                    "member": {
                        "user_id": uid,
                        "nick": mem["nick"].as_str(),
                        "roles": mem["roles"].as_array().cloned().unwrap_or_default(),
                        "avatar": mem["avatar"].as_str(),
                    }
                });
            }
            Value::Null
        };

        if let Some(ops) = d["ops"].as_array() {
            for op in ops {
                let kind = op["op"].as_str().unwrap_or("");
                match kind {
                    "SYNC" => {
                        let start = op["range"][0].as_u64().unwrap_or(0) as usize;
                        let items = op["items"].as_array().cloned().unwrap_or_default();
                        let compacted: Vec<Value> = items
                            .iter()
                            .map(|it| compact_item(it, &mut new_users, &mut new_presences))
                            .collect();
                        if start == 0 {
                            ml.items = compacted;
                        } else {
                            if ml.items.len() < start {
                                ml.items.resize(start, Value::Null);
                            }
                            let end = (start + compacted.len()).min(ml.items.len());
                            ml.items.splice(start..end, compacted);
                        }
                    }
                    "INSERT" => {
                        let idx = op["index"].as_u64().unwrap_or(0) as usize;
                        let it = compact_item(&op["item"], &mut new_users, &mut new_presences);
                        if idx <= ml.items.len() {
                            ml.items.insert(idx, it);
                        } else {
                            ml.items.push(it);
                        }
                    }
                    "UPDATE" => {
                        let idx = op["index"].as_u64().unwrap_or(0) as usize;
                        let it = compact_item(&op["item"], &mut new_users, &mut new_presences);
                        if idx < ml.items.len() {
                            ml.items[idx] = it;
                        }
                    }
                    "DELETE" => {
                        let idx = op["index"].as_u64().unwrap_or(0) as usize;
                        if idx < ml.items.len() {
                            ml.items.remove(idx);
                        }
                    }
                    "INVALIDATE" => {
                        let start = op["range"][0].as_u64().unwrap_or(0) as usize;
                        let end = op["range"][1].as_u64().unwrap_or(0) as usize;
                        if start == 0 && end >= ml.items.len() {
                            ml.items.clear();
                        }
                    }
                    _ => {}
                }
            }
        }

        let groups_out = ml.groups.clone();
        let items_out: Vec<Value> = ml.items.iter().filter(|v| !v.is_null()).take(200).cloned().collect();

        for u in &new_users {
            self.upsert_user(u);
        }
        for (uid, pv) in &new_presences {
            self.presences.insert(uid.clone(), pv.clone());
        }

        Some(json!({
            "guild_id": gid,
            "groups": groups_out,
            "items": items_out,
            "users": new_users,
            "presences": new_presences,
        }))
    }
}

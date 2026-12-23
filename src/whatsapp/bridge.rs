//! Ponte local WhatsApp ⇄ Área de IA.
//!
//! O MCP Hub (`solas.exe --mcp-hub`) roda em outro processo; o cliente WhatsApp vive no processo
//! principal. Esta ponte é um servidor HTTP só em 127.0.0.1, com segredo no caminho, que grava
//! `<data>/ai/whatsapp.json` = {port, secret}. O Hub chama `POST /<segredo>/<ferramenta>` com os
//! argumentos em JSON e recebe texto compacto.
//!
//! Leitura sai do cache local (`WaStore`). Envio NUNCA é direto: a ponte pede confirmação na UI
//! (cartão do kit com destinatário e texto) e só envia se o usuário clicar em Enviar.

use super::store::{format_jid_fallback, normalize_jid, preview_for_message, should_ignore_jid, WaMessage, WaStore};
use super::{ActiveWorker, EventCallback, WaCmd};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

const FILE: &str = "whatsapp.json";
const CONFIRM_SECS: u64 = 120;

pub type Pending = Arc<Mutex<HashMap<String, mpsc::Sender<bool>>>>;

pub struct Ctx {
    pub(super) store: Arc<Mutex<WaStore>>,
    pub(super) worker: Arc<Mutex<Option<ActiveWorker>>>,
    pub(super) emit: EventCallback,
    pub(super) paired_flag: PathBuf,
    pub(super) db_path: PathBuf,
    pub(super) ro_path: PathBuf,
    pub(super) pending: Pending,
}

// ───────────────────────────── "Só leitura" (arquivo em <data>/whatsapp/ai.json) ─────────────────────────────

pub fn read_only(ro_path: &Path) -> bool {
    std::fs::read_to_string(ro_path)
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v["readOnly"].as_bool())
        .unwrap_or(false)
}

pub fn set_read_only(ro_path: &Path, on: bool) {
    let _ = std::fs::write(ro_path, json!({ "readOnly": on }).to_string());
}

/// Lido pelo Hub: `<data>/ai` → `<data>/whatsapp/ai.json`.
pub fn read_only_for_ai_dir(ai_dir: &Path) -> bool {
    ai_dir.parent().map(|d| read_only(&d.join("whatsapp").join("ai.json"))).unwrap_or(false)
}

/// Resposta do cartão de confirmação (op `aiConfirmReply` vinda da UI).
pub fn resolve(pending: &Pending, id: &str, ok: bool) {
    if let Some(tx) = pending.lock().ok().and_then(|mut m| m.remove(id)) {
        let _ = tx.send(ok);
    }
}

// ───────────────────────────── servidor ─────────────────────────────

fn secret() -> String {
    let mut b = [0u8; 18];
    unsafe {
        use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
        let _ = BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    }
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

pub fn start(ai_dir: PathBuf, ctx: Ctx) {
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else { return };
    let Ok(port) = listener.local_addr().map(|a| a.port()) else { return };
    let key = secret();
    let _ = std::fs::create_dir_all(&ai_dir);
    let _ = std::fs::write(ai_dir.join(FILE), json!({ "port": port, "secret": key }).to_string());
    let ctx = Arc::new(ctx);
    let _ = std::thread::Builder::new().name("solas-wa-bridge".into()).spawn(move || {
        for stream in listener.incoming().flatten() {
            let ctx = ctx.clone();
            let key = key.clone();
            std::thread::spawn(move || {
                let _ = serve(stream, &key, &ctx);
            });
        }
    });
}

fn respond(s: &mut TcpStream, status: u16, body: &str) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {} X\r\ncontent-type: text/plain; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        status,
        body.len()
    );
    s.write_all(head.as_bytes())?;
    s.write_all(body.as_bytes())?;
    s.flush()
}

fn serve(mut stream: TcpStream, key: &str, ctx: &Ctx) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(15)))?;
    let mut rd = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    rd.read_line(&mut line)?;
    let target = line.split_whitespace().nth(1).unwrap_or("/").to_string();
    let mut len = 0usize;
    loop {
        let mut h = String::new();
        if rd.read_line(&mut h)? == 0 || h == "\r\n" || h == "\n" {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = vec![0u8; len.min(1 << 20)];
    rd.read_exact(&mut body)?;
    let Some(tool) = target.trim_start_matches('/').strip_prefix(key).and_then(|r| r.strip_prefix('/')) else {
        return respond(&mut stream, 403, "forbidden");
    };
    let args: Value = serde_json::from_slice(&body).unwrap_or_else(|_| json!({}));
    match run(ctx, tool, &args) {
        Ok(out) => respond(&mut stream, 200, &out),
        Err(e) => respond(&mut stream, 400, &e),
    }
}

// ───────────────────────────── cliente (lado do Hub) ─────────────────────────────

fn endpoint(ai_dir: &Path) -> Option<(u16, String)> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(ai_dir.join(FILE)).ok()?).ok()?;
    Some((v["port"].as_u64()? as u16, v["secret"].as_str()?.to_string()))
}

/// Chamada do Hub para a ponte. `Err` = Solas fechado ou erro da ferramenta.
pub fn call(ai_dir: &Path, tool: &str, args: &Value) -> Result<String, String> {
    const CLOSED: &str = "O Solas não está aberto (o WhatsApp do Solas só responde com o navegador aberto).";
    let (port, key) = endpoint(ai_dir).ok_or(CLOSED)?;
    let wait = if tool == "whatsapp_send" { CONFIRM_SECS + 45 } else { 30 };
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_millis(800))
        .timeout_read(Duration::from_secs(wait))
        .build();
    match agent.post(&format!("http://127.0.0.1:{}/{}/{}", port, key, tool)).send_string(&args.to_string()) {
        Ok(r) => r.into_string().map_err(|e| e.to_string()),
        Err(ureq::Error::Status(_, r)) => Err(r.into_string().unwrap_or_else(|_| "Falha no WhatsApp do Solas.".into())),
        Err(_) => Err(CLOSED.into()),
    }
}

/// Estado para Conexões: Ok(conta) se pareado e com o Solas aberto.
pub fn check(ai_dir: &Path) -> Result<String, String> {
    let v: Value = serde_json::from_str(&call(ai_dir, "status", &json!({}))?).map_err(|e| e.to_string())?;
    if v["paired"].as_bool() != Some(true) {
        return Err("Pareie o WhatsApp no Solas primeiro (Ctrl+Shift+W) e tente de novo.".into());
    }
    Ok(v["me"].as_str().unwrap_or("WhatsApp").to_string())
}

/// Ferramentas no formato de `parse_bridge_tools` (mcp.rs).
pub fn tools(read_only: bool) -> Value {
    let mut t = vec![
        json!({ "name": "whatsapp_chats", "title": "Conversas", "readOnly": true,
            "description": "Recent WhatsApp chats (pinned first): name, jid, unread count, last message preview. Filters: unread, groups, query (name).",
            "inputSchema": { "type": "object", "properties": {
                "query": { "type": "string", "description": "Filter by chat name (accent/case-insensitive)" },
                "unread": { "type": "boolean", "description": "Only chats with unread messages" },
                "groups": { "type": "boolean", "description": "true = only groups, false = only 1:1 chats" },
                "muted": { "type": "boolean", "description": "false = skip muted chats" },
                "limit": { "type": "integer", "description": "Max chats (default 25, max 100)" } } } }),
        json!({ "name": "whatsapp_read", "title": "Ler conversa", "readOnly": true,
            "description": "Messages of one chat, oldest→newest: date, sender, text; media shown as [image]/[audio]… Chat by name, phone number or jid. Use ids=true to get message ids for replying.",
            "inputSchema": { "type": "object", "required": ["chat"], "properties": {
                "chat": { "type": "string", "description": "Chat name, phone number or jid" },
                "limit": { "type": "integer", "description": "Last N messages (default 30, max 200)" },
                "ids": { "type": "boolean", "description": "Prefix each line with the message id" } } } }),
        json!({ "name": "whatsapp_search", "title": "Buscar mensagens", "readOnly": true,
            "description": "Full-text search across all locally cached chats (accent/case-insensitive). Newest first.",
            "inputSchema": { "type": "object", "required": ["query"], "properties": {
                "query": { "type": "string" },
                "chat": { "type": "string", "description": "Optional: restrict to one chat (name, number or jid)" },
                "limit": { "type": "integer", "description": "Max results (default 20, max 100)" } } } }),
        json!({ "name": "whatsapp_contacts", "title": "Contatos", "readOnly": true,
            "description": "Find contacts/groups by name or number: name, jid, phone.",
            "inputSchema": { "type": "object", "required": ["query"], "properties": {
                "query": { "type": "string" },
                "limit": { "type": "integer", "description": "Max results (default 15)" } } } }),
    ];
    if !read_only {
        t.push(json!({ "name": "whatsapp_send", "title": "Enviar mensagem", "readOnly": false, "destructive": true,
            "description": "Send a text message as the user. Solas shows the user a confirmation card (recipient + text) and only sends if they click Enviar; returns 'enviado' or that the user declined. Always show the exact text to the user in chat first.",
            "inputSchema": { "type": "object", "required": ["chat", "text"], "properties": {
                "chat": { "type": "string", "description": "Chat name, phone number or jid" },
                "text": { "type": "string" },
                "reply_to": { "type": "string", "description": "Optional message id to quote (from whatsapp_read with ids=true)" } } } }));
    }
    Value::Array(t)
}

// ───────────────────────────── ferramentas ─────────────────────────────

fn run(ctx: &Ctx, tool: &str, a: &Value) -> Result<String, String> {
    let paired = ctx.paired_flag.exists() && ctx.db_path.exists();
    if tool == "status" {
        let me = ctx.store.lock().ok().map(|s| me_label(&s)).unwrap_or_default();
        let online = ctx.worker.lock().map(|w| w.is_some()).unwrap_or(false);
        return Ok(json!({ "paired": paired, "online": online, "readOnly": read_only(&ctx.ro_path), "me": me }).to_string());
    }
    if !paired {
        return Err("O WhatsApp do Solas não está pareado. Peça ao usuário para conectar em WhatsApp (Ctrl+Shift+W).".into());
    }
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
    let n = |k: &str, d: u64, max: u64| a[k].as_u64().unwrap_or(d).clamp(1, max) as usize;
    match tool {
        "whatsapp_chats" => {
            let st = ctx.store.lock().map_err(|_| "cache ocupado")?;
            Ok(chats(&st, &s("query"), a["unread"].as_bool() == Some(true), a["groups"].as_bool(), a["muted"].as_bool(), n("limit", 25, 100)))
        }
        "whatsapp_read" => {
            let st = ctx.store.lock().map_err(|_| "cache ocupado")?;
            let jid = resolve_chat(&st, &s("chat"))?;
            Ok(read(&st, &jid, n("limit", 30, 200), a["ids"].as_bool() == Some(true)))
        }
        "whatsapp_search" => {
            let st = ctx.store.lock().map_err(|_| "cache ocupado")?;
            let q = fold(&s("query"));
            if q.is_empty() {
                return Err("Informe `query`.".into());
            }
            let only = if s("chat").is_empty() { None } else { Some(resolve_chat(&st, &s("chat"))?) };
            Ok(search(&st, &q, only.as_deref(), n("limit", 20, 100)))
        }
        "whatsapp_contacts" => {
            let st = ctx.store.lock().map_err(|_| "cache ocupado")?;
            let q = s("query");
            if q.is_empty() {
                return Err("Informe `query`.".into());
            }
            let found = find_people(&st, &q, n("limit", 15, 50));
            if found.is_empty() {
                return Ok(format!("Nenhum contato com \"{}\".", q));
            }
            Ok(found.iter().map(|(j, name)| format!("{} | {}", name, j)).collect::<Vec<_>>().join("\n"))
        }
        "whatsapp_send" => send(ctx, &s("chat"), &a["text"].as_str().unwrap_or("").to_string(), &s("reply_to")),
        _ => Err(format!("Ferramenta desconhecida: {}", tool)),
    }
}

fn send(ctx: &Ctx, chat: &str, text: &str, reply_to: &str) -> Result<String, String> {
    if read_only(&ctx.ro_path) {
        return Err("O WhatsApp está em \"Só leitura\" nas Conexões do Solas: envio desligado pelo usuário.".into());
    }
    if text.trim().is_empty() {
        return Err("Informe `text`.".into());
    }
    let (jid, name, quote) = {
        let st = ctx.store.lock().map_err(|_| "cache ocupado")?;
        let jid = resolve_chat(&st, chat)?;
        let quote = if reply_to.is_empty() {
            None
        } else {
            Some(st.find_message(&jid, reply_to).ok_or("Mensagem de `reply_to` não encontrada nesta conversa.")?)
        };
        (jid.clone(), chat_name(&st, &jid), quote)
    };
    if ctx.worker.lock().map(|w| w.is_none()).unwrap_or(true) {
        return Err("O WhatsApp do Solas está desconectado agora. Peça ao usuário para abrir o WhatsApp no Solas (Ctrl+Shift+W) e tente de novo.".into());
    }

    // 1) pede confirmação na UI
    let id = secret();
    let (tx, rx) = mpsc::channel();
    if let Ok(mut m) = ctx.pending.lock() {
        m.insert(id.clone(), tx);
    }
    (ctx.emit)(json!({ "t": "wa", "ev": "aiConfirm", "d": {
        "id": id, "jid": jid, "to": name, "phone": phone_of(&jid), "text": text,
        "quote": quote.as_ref().map(|q| preview_for_message(q)),
        "secs": CONFIRM_SECS,
    }}));
    let ok = rx.recv_timeout(Duration::from_secs(CONFIRM_SECS)).unwrap_or(false);
    if let Ok(mut m) = ctx.pending.lock() {
        m.remove(&id);
    }
    (ctx.emit)(json!({ "t": "wa", "ev": "aiConfirmClose", "d": { "id": id } }));
    if !ok {
        return Ok(format!("NÃO enviado: o usuário recusou (ou não respondeu em {} s). Não tente de novo sem ele pedir.", CONFIRM_SECS));
    }

    // 2) envia e espera o resultado do WhatsApp
    let (dtx, drx) = mpsc::channel();
    let cmd = WaCmd::SendText {
        jid: jid.clone(),
        text: text.to_string(),
        reply_id: quote.as_ref().map(|q| q.id.clone()),
        reply_sender: quote.as_ref().map(|q| q.sender.clone()).filter(|x| !x.is_empty()),
        reply_text: quote.as_ref().map(|q| q.text.clone()).filter(|x| !x.is_empty()),
        done: Some(dtx),
    };
    let queued = ctx.worker.lock().ok().and_then(|w| w.as_ref().map(|w| w.tx.send(cmd).is_ok())).unwrap_or(false);
    if !queued {
        return Err("O WhatsApp do Solas desconectou antes do envio.".into());
    }
    match drx.recv_timeout(Duration::from_secs(40)) {
        Ok(Ok(_)) => Ok(format!("enviado para {}", name)),
        Ok(Err(e)) => Err(format!("Falha ao enviar: {}", e)),
        Err(_) => Ok(format!("Na fila para {} (o WhatsApp ainda está conectando; a mensagem sai quando conectar).", name)),
    }
}

// ───────────────────────────── consultas no cache ─────────────────────────────

fn me_label(st: &WaStore) -> String {
    let phone = phone_of(&st.me_jid);
    match (st.me_name.trim().is_empty(), phone.is_empty()) {
        (false, false) => format!("{} ({})", st.me_name.trim(), phone),
        (false, true) => st.me_name.trim().to_string(),
        (true, false) => phone,
        _ => String::new(),
    }
}

fn phone_of(jid: &str) -> String {
    if jid.ends_with("@s.whatsapp.net") {
        format_jid_fallback(&normalize_jid(jid))
    } else {
        String::new()
    }
}

fn chat_name(st: &WaStore, jid: &str) -> String {
    match st.chats.get(jid) {
        Some(c) if c.is_group => {
            if c.name.trim().is_empty() { format_jid_fallback(jid) } else { c.name.clone() }
        }
        Some(c) => st.resolve_name(jid, &c.name),
        None => st.resolve_name(jid, ""),
    }
}

/// Minúsculas e sem acentos, para comparar nomes e textos.
fn fold(s: &str) -> String {
    s.trim()
        .chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c => c,
        })
        .collect()
}

fn digits(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Contatos e grupos cujo nome (ou número) casa com `q`: exatos primeiro, depois os mais recentes.
fn find_people(st: &WaStore, q: &str, limit: usize) -> Vec<(String, String)> {
    let fq = fold(q);
    let dq = digits(q);
    let by_digits = dq.len() >= 6 && dq.len() * 2 >= q.trim().len();
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<(bool, u64, String, String)> = Vec::new();
    let mut consider = |jid: &str, out: &mut Vec<(bool, u64, String, String)>| {
        let jid = st.canonical_jid(jid);
        if should_ignore_jid(&jid) || jid.ends_with("@lid") && !st.chats.contains_key(&jid) || !seen.insert(jid.clone()) {
            return;
        }
        let name = chat_name(st, &jid);
        let fname = fold(&name);
        let hit = if by_digits { digits(&jid.split('@').next().unwrap_or("")).ends_with(&dq) } else { fname.contains(&fq) };
        if hit {
            let ts = st.chats.get(&jid).map(|c| c.last_ts).unwrap_or(0);
            out.push((fname == fq, ts, jid, name));
        }
    };
    for j in st.chats.keys() {
        consider(j, &mut out);
    }
    for j in st.saved_contacts.keys().chain(st.contacts.keys()) {
        consider(j, &mut out);
    }
    out.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    out.into_iter().take(limit).map(|(_, _, j, n)| (j, n)).collect()
}

/// Nome, número ou jid → jid canônico. Erro com sugestões se for ambíguo.
fn resolve_chat(st: &WaStore, q: &str) -> Result<String, String> {
    let q = q.trim();
    if q.is_empty() {
        return Err("Informe `chat` (nome, número ou jid).".into());
    }
    if q.contains('@') {
        return Ok(st.canonical_jid(q));
    }
    let found = find_people(st, q, 8);
    let dq = digits(q);
    let numeric = dq.len() >= 8 && dq.len() * 2 >= q.len();
    if numeric && found.is_empty() {
        // número que ainda não está no cache: DDD + número brasileiro sem DDI ganha o 55
        let full = if dq.len() <= 11 && !dq.starts_with("55") { format!("55{}", dq) } else { dq };
        return Ok(st.canonical_jid(&format!("{}@s.whatsapp.net", full)));
    }
    let fq = fold(q);
    let exact: Vec<&(String, String)> = found.iter().filter(|(_, n)| fold(n) == fq).collect();
    match (exact.len(), found.len()) {
        (1, _) | (_, 1) => Ok(exact.first().copied().unwrap_or(&found[0]).0.clone()),
        (_, 0) => Err(format!("Nenhuma conversa ou contato com \"{}\". Use whatsapp_contacts ou whatsapp_chats.", q)),
        _ => Err(format!(
            "\"{}\" é ambíguo; use o jid de um destes:\n{}",
            q,
            found.iter().map(|(j, n)| format!("{} | {}", n, j)).collect::<Vec<_>>().join("\n")
        )),
    }
}

fn chats(st: &WaStore, q: &str, unread: bool, groups: Option<bool>, muted: Option<bool>, limit: usize) -> String {
    let fq = fold(q);
    let mut list: Vec<_> = st
        .chats
        .values()
        .filter(|c| !should_ignore_jid(&c.jid) && (!c.archived || unread || !fq.is_empty()))
        .filter(|c| !unread || c.unread > 0)
        .filter(|c| groups.map_or(true, |g| c.is_group == g))
        .filter(|c| muted.map_or(true, |m| c.muted == m))
        .map(|c| (c, chat_name(st, &c.jid)))
        .filter(|(_, n)| fq.is_empty() || fold(n).contains(&fq))
        .collect();
    if list.is_empty() {
        return "Nenhuma conversa.".into();
    }
    list.sort_by(|a, b| b.0.pinned.cmp(&a.0.pinned).then(b.0.last_ts.cmp(&a.0.last_ts)));
    let total = list.len();
    let mut out: Vec<String> = list
        .into_iter()
        .take(limit)
        .map(|(c, name)| {
            let mut l = format!("{} | {}", name, c.jid);
            if c.is_group {
                l.push_str(" | grupo");
            }
            if c.unread > 0 {
                l.push_str(&format!(" | {} não lidas", c.unread));
            }
            if c.last_ts > 0 {
                l.push_str(&format!(" | {}", when(c.last_ts)));
            }
            let p = st.resolve_mentions_in_preview(&c.last_preview);
            if !p.trim().is_empty() {
                l.push_str(&format!(" | {}{}", if c.last_from_me { "Você: " } else { "" }, clip(&p, 80)));
            }
            l
        })
        .collect();
    if total > limit {
        out.push(format!("(+{} conversas; use query/limit)", total - limit));
    }
    out.join("\n")
}

fn read(st: &WaStore, jid: &str, limit: usize, ids: bool) -> String {
    let head = format!("{} | {}", chat_name(st, jid), jid);
    let Some(list) = st.messages.get(jid).filter(|l| !l.is_empty()) else {
        return format!("{}\n(nenhuma mensagem no cache local desta conversa)", head);
    };
    let start = list.len().saturating_sub(limit);
    let mut out = vec![head];
    if start > 0 {
        out.push(format!("(mostrando as últimas {} de {})", list.len() - start, list.len()));
    }
    out.extend(list[start..].iter().map(|m| line(st, m, ids, false)));
    out.join("\n")
}

fn search(st: &WaStore, fq: &str, only: Option<&str>, limit: usize) -> String {
    let mut hits: Vec<&WaMessage> = st
        .messages
        .iter()
        .filter(|(j, _)| only.map_or(true, |o| o == j.as_str()) && !should_ignore_jid(j))
        .flat_map(|(_, l)| l.iter())
        .filter(|m| !m.deleted && fold(&m.text).contains(fq))
        .collect();
    if hits.is_empty() {
        return "Nada encontrado no cache local.".into();
    }
    hits.sort_by(|a, b| b.ts.cmp(&a.ts));
    let total = hits.len();
    let mut out: Vec<String> = hits.into_iter().take(limit).map(|m| line(st, m, false, true)).collect();
    if total > limit {
        out.push(format!("(+{} resultados)", total - limit));
    }
    out.join("\n")
}

fn line(st: &WaStore, m: &WaMessage, ids: bool, with_chat: bool) -> String {
    let who = if m.from_me {
        "Você".to_string()
    } else {
        st.resolve_name(&st.canonical_jid(&m.sender), &m.sender_name)
    };
    let mut l = String::new();
    if ids {
        l.push_str(&format!("#{} ", m.id));
    }
    l.push_str(&format!("[{}] ", when(m.ts)));
    if with_chat {
        l.push_str(&format!("({} | {}) ", chat_name(st, &m.chat), m.chat));
    }
    l.push_str(&who);
    l.push_str(": ");
    if let Some(q) = &m.quote {
        if !q.text.is_empty() {
            l.push_str(&format!("[↩ \"{}\"] ", clip(&q.text, 50)));
        }
    }
    if m.deleted {
        l.push_str("[apagada]");
        return l;
    }
    if m.kind != "text" {
        let label = match m.media.as_ref() {
            Some(md) if md.kind == "document" && !md.filename.is_empty() => format!("[documento: {}]", md.filename),
            Some(md) if md.duration > 0 => format!("[{} {}s]", if md.ptt { "áudio de voz" } else { m.kind.as_str() }, md.duration),
            _ => format!("[{}]", m.kind),
        };
        l.push_str(&label);
        if !m.text.trim().is_empty() {
            l.push(' ');
        }
    }
    l.push_str(&clip(&m.text.replace('\n', " ⏎ "), 600));
    if m.edited {
        l.push_str(" (editada)");
    }
    l
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max).collect::<String>() + "…"
    }
}

// ───────────────────────────── datas (hora local, sem crate de tempo) ─────────────────────────────

fn local_offset_secs() -> i64 {
    use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
    let (l, u) = unsafe { (GetLocalTime(), GetSystemTime()) };
    let mins = |t: &windows::Win32::Foundation::SYSTEMTIME| (t.wDay as i64) * 1440 + (t.wHour as i64) * 60 + t.wMinute as i64;
    let mut d = mins(&l) - mins(&u);
    // virada de mês entre local e UTC
    if d > 14 * 60 {
        d -= 1440 * ((d + 720) / 1440);
    } else if d < -14 * 60 {
        d += 1440 * ((-d + 720) / 1440);
    }
    d * 60
}

fn when(ts: u64) -> String {
    let t = ts as i64 + local_offset_secs();
    let days = t.div_euclid(86_400);
    let sod = t.rem_euclid(86_400);
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{:02}/{:02}/{:02} {:02}:{:02}", d, m, y % 100, sod / 3600, (sod % 3600) / 60)
}

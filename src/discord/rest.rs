//! Cliente REST v9 do Discord em Rust puro (ureq + rustls, rate-limit automático, multipart upload).

use super::protocol::{AuthCreds, API_BASE, SUPER_PROPERTIES_B64, USER_AGENT};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::Path;
use std::time::Duration;

pub struct UploadFile {
    pub name: String,
    pub mime: String,
    pub bytes: Vec<u8>,
}

pub enum LoginOutcome {
    Token(String),
    MfaRequired { ticket: String },
    CaptchaRequired,
    Error(String),
}

pub fn make_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(25))
        .timeout_write(Duration::from_secs(30))
        .build()
}

fn build_req(agent: &ureq::Agent, method: &str, path: &str, auth: Option<&AuthCreds>) -> ureq::Request {
    let url = if path.starts_with("http") {
        path.to_string()
    } else {
        format!("{API_BASE}{path}")
    };
    let mut r = agent
        .request(method, &url)
        .set("User-Agent", USER_AGENT)
        .set("X-Super-Properties", &SUPER_PROPERTIES_B64)
        .set("X-Discord-Locale", "pt-BR")
        .set("X-Discord-Timezone", "America/Sao_Paulo")
        .set("Accept-Language", "pt-BR,pt;q=0.9,en-US;q=0.8")
        .set("Origin", "https://discord.com")
        .set("Referer", "https://discord.com/channels/@me");
    if let Some(a) = auth {
        r = r.set("Authorization", &a.auth_header());
    }
    r
}

fn parse_error(status: u16, body: &str) -> String {
    if let Ok(v) = serde_json::from_str::<Value>(body) {
        if let Some(msg) = v["message"].as_str() {
            return match status {
                401 => "Token inválido ou sessão expirada. Faça login novamente.".into(),
                403 => format!("Sem permissão: {msg}"),
                429 => "Muitas requisições — aguarde um instante.".into(),
                _ => msg.to_string(),
            };
        }
    }
    match status {
        401 => "Token inválido ou sessão expirada.".into(),
        403 => "Sem permissão para esta ação.".into(),
        404 => "Recurso não encontrado.".into(),
        429 => "Limite de taxa do Discord atingido.".into(),
        _ => format!("Erro HTTP {status}"),
    }
}

fn send_json(
    agent: &ureq::Agent,
    method: &str,
    path: &str,
    auth: Option<&AuthCreds>,
    body: Option<&Value>,
) -> Result<Value, String> {
    send_json_reason(agent, method, path, auth, body, None)
}

fn send_json_reason(
    agent: &ureq::Agent,
    method: &str,
    path: &str,
    auth: Option<&AuthCreds>,
    body: Option<&Value>,
    reason: Option<&str>,
) -> Result<Value, String> {
    for attempt in 0..2 {
        let mut req = build_req(agent, method, path, auth);
        if let Some(r) = reason {
            let trimmed = r.trim();
            if !trimmed.is_empty() {
                req = req.set("X-Audit-Log-Reason", &percent_encode_component(trimmed));
            }
        }
        let res = match body {
            Some(v) => req.set("Content-Type", "application/json").send_string(&v.to_string()),
            None => req.call(),
        };
        match res {
            Ok(resp) => {
                if resp.status() == 204 {
                    return Ok(Value::Null);
                }
                let text = resp.into_string().unwrap_or_default();
                if text.trim().is_empty() {
                    return Ok(Value::Null);
                }
                return serde_json::from_str(&text).map_err(|_| "Resposta inválida do Discord.".to_string());
            }
            Err(ureq::Error::Status(429, resp)) if attempt == 0 => {
                let text = resp.into_string().unwrap_or_default();
                let wait_s = serde_json::from_str::<Value>(&text)
                    .ok()
                    .and_then(|v| v["retry_after"].as_f64())
                    .unwrap_or(1.2)
                    .clamp(0.2, 5.0);
                std::thread::sleep(Duration::from_secs_f64(wait_s));
                continue;
            }
            Err(ureq::Error::Status(code, resp)) => {
                let text = resp.into_string().unwrap_or_default();
                return Err(parse_error(code, &text));
            }
            Err(ureq::Error::Transport(t)) => {
                return Err(format!("Falha de rede: {}", t.message().unwrap_or("sem conexão")));
            }
        }
    }
    Err("Limite de requisições atingido.".into())
}

pub fn percent_encode_component(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.as_bytes() {
        let keep = matches!(
            *b,
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b':'
        );
        if keep {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

pub fn percent_encode_query(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.as_bytes() {
        let keep = matches!(*b, b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~');
        if keep {
            out.push(*b as char);
        } else if *b == b' ' {
            out.push('+');
        } else {
            out.push_str(&format!("%{:02X}", b));
        }
    }
    out
}

// ───────────────────────── Autenticação ─────────────────────────

pub fn auth_login(agent: &ureq::Agent, email: &str, password: &str) -> LoginOutcome {
    let payload = json!({
        "login": email.trim(),
        "password": password,
        "undelete": false,
        "login_source": Value::Null,
        "gift_code_sku_id": Value::Null,
    });
    let req = build_req(agent, "POST", "/auth/login", None)
        .set("Content-Type", "application/json");
    match req.send_string(&payload.to_string()) {
        Ok(resp) => {
            let text = resp.into_string().unwrap_or_default();
            let v: Value = serde_json::from_str(&text).unwrap_or_default();
            if let Some(tok) = v["token"].as_str() {
                return LoginOutcome::Token(tok.to_string());
            }
            if v["mfa"].as_bool().unwrap_or(false) {
                if let Some(ticket) = v["ticket"].as_str() {
                    return LoginOutcome::MfaRequired { ticket: ticket.to_string() };
                }
            }
            if v.get("captcha_key").is_some() {
                return LoginOutcome::CaptchaRequired;
            }
            LoginOutcome::Error("Não foi possível concluir o login.".into())
        }
        Err(ureq::Error::Status(code, resp)) => {
            let text = resp.into_string().unwrap_or_default();
            let v: Value = serde_json::from_str(&text).unwrap_or_default();
            if v.get("captcha_key").is_some() {
                return LoginOutcome::CaptchaRequired;
            }
            if let Some(e) = v["errors"]["login"]["_errors"][0]["message"]
                .as_str()
                .or_else(|| v["errors"]["password"]["_errors"][0]["message"].as_str())
                .or_else(|| v["message"].as_str())
            {
                return LoginOutcome::Error(e.to_string());
            }
            LoginOutcome::Error(parse_error(code, &text))
        }
        Err(_) => LoginOutcome::Error("Falha de rede ao conectar ao Discord.".into()),
    }
}

pub fn auth_mfa_totp(agent: &ureq::Agent, ticket: &str, code: &str) -> Result<String, String> {
    let payload = json!({
        "code": code.trim(),
        "ticket": ticket,
        "login_source": Value::Null,
        "gift_code_sku_id": Value::Null,
    });
    let v = send_json(agent, "POST", "/auth/mfa/totp", None, Some(&payload))?;
    v["token"]
        .as_str()
        .map(String::from)
        .ok_or_else(|| "Código 2FA inválido.".to_string())
}

pub fn validate_token(agent: &ureq::Agent, creds: &AuthCreds) -> Result<Value, String> {
    send_json(agent, "GET", "/users/@me", Some(creds), None)
}

// ───────────────────────── Mensagens e Canais ─────────────────────────

pub fn fetch_messages(
    agent: &ureq::Agent,
    creds: &AuthCreds,
    channel_id: &str,
    before: Option<&str>,
    limit: u32,
) -> Result<Vec<Value>, String> {
    let mut path = format!("/channels/{channel_id}/messages?limit={}", limit.clamp(1, 100));
    if let Some(b) = before {
        if !b.is_empty() {
            path.push_str(&format!("&before={b}"));
        }
    }
    let v = send_json(agent, "GET", &path, Some(creds), None)?;
    Ok(v.as_array().cloned().unwrap_or_default())
}

pub fn send_message(
    agent: &ureq::Agent,
    creds: &AuthCreds,
    channel_id: &str,
    content: &str,
    reply_to: Option<(&str, bool)>,
    nonce: &str,
    files: &[UploadFile],
) -> Result<Value, String> {
    let mut payload = json!({
        "content": content,
        "nonce": nonce,
        "tts": false,
        "flags": 0,
    });
    if let Some((mid, ping)) = reply_to {
        payload["message_reference"] = json!({
            "channel_id": channel_id,
            "message_id": mid,
        });
        if !ping {
            payload["allowed_mentions"] = json!({
                "parse": ["users", "roles", "everyone"],
                "replied_user": false,
            });
        }
    }

    let path = format!("/channels/{channel_id}/messages");
    if files.is_empty() {
        return send_json(agent, "POST", &path, Some(creds), Some(&payload));
    }

    // Multipart/form-data nativo em Rust (zero dependência extra)
    let boundary = format!("----SolasDiscordBoundary{nonce}");
    let mut attachments_meta = Vec::new();
    for (idx, f) in files.iter().enumerate() {
        attachments_meta.push(json!({ "id": idx, "filename": f.name }));
    }
    payload["attachments"] = Value::Array(attachments_meta);

    let mut body = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
    body.extend_from_slice(b"Content-Disposition: form-data; name=\"payload_json\"\r\n");
    body.extend_from_slice(b"Content-Type: application/json\r\n\r\n");
    body.extend_from_slice(payload.to_string().as_bytes());
    body.extend_from_slice(b"\r\n");

    for (idx, f) in files.iter().enumerate() {
        let safe_name = f.name.replace('"', "_");
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"files[{idx}]\"; filename=\"{safe_name}\"\r\n").as_bytes(),
        );
        body.extend_from_slice(format!("Content-Type: {}\r\n\r\n", f.mime).as_bytes());
        body.extend_from_slice(&f.bytes);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());

    let req = build_req(agent, "POST", &path, Some(creds))
        .set("Content-Type", &format!("multipart/form-data; boundary={boundary}"));
    match req.send_bytes(&body) {
        Ok(resp) => {
            let text = resp.into_string().unwrap_or_default();
            serde_json::from_str(&text).map_err(|_| "Erro ao interpretar mensagem enviada.".into())
        }
        Err(ureq::Error::Status(code, resp)) => {
            let text = resp.into_string().unwrap_or_default();
            Err(parse_error(code, &text))
        }
        Err(_) => Err("Falha de rede ao enviar arquivo.".into()),
    }
}

pub fn edit_message(
    agent: &ureq::Agent,
    creds: &AuthCreds,
    channel_id: &str,
    msg_id: &str,
    content: &str,
) -> Result<Value, String> {
    send_json(
        agent,
        "PATCH",
        &format!("/channels/{channel_id}/messages/{msg_id}"),
        Some(creds),
        Some(&json!({ "content": content })),
    )
}

pub fn delete_message(
    agent: &ureq::Agent,
    creds: &AuthCreds,
    channel_id: &str,
    msg_id: &str,
) -> Result<(), String> {
    let _ = send_json(
        agent,
        "DELETE",
        &format!("/channels/{channel_id}/messages/{msg_id}"),
        Some(creds),
        None,
    )?;
    Ok(())
}

pub fn trigger_typing(agent: &ureq::Agent, creds: &AuthCreds, channel_id: &str) {
    let _ = send_json(agent, "POST", &format!("/channels/{channel_id}/typing"), Some(creds), Some(&json!({})));
}

pub fn ack_message(agent: &ureq::Agent, creds: &AuthCreds, channel_id: &str, msg_id: &str) {
    if creds.is_bot || msg_id.is_empty() {
        return;
    }
    let _ = send_json(
        agent,
        "POST",
        &format!("/channels/{channel_id}/messages/{msg_id}/ack"),
        Some(creds),
        Some(&json!({ "token": Value::Null })),
    );
}

pub fn toggle_reaction(
    agent: &ureq::Agent,
    creds: &AuthCreds,
    channel_id: &str,
    msg_id: &str,
    emoji: &str,
    add: bool,
) -> Result<(), String> {
    let enc = percent_encode_component(emoji);
    let path = format!("/channels/{channel_id}/messages/{msg_id}/reactions/{enc}/@me");
    let method = if add { "PUT" } else { "DELETE" };
    let _ = send_json(agent, method, &path, Some(creds), None)?;
    Ok(())
}

pub fn fetch_pins(agent: &ureq::Agent, creds: &AuthCreds, channel_id: &str) -> Result<Vec<Value>, String> {
    let v = send_json(agent, "GET", &format!("/channels/{channel_id}/pins"), Some(creds), None)?;
    Ok(v.as_array().cloned().unwrap_or_default())
}

pub fn set_pin(
    agent: &ureq::Agent,
    creds: &AuthCreds,
    channel_id: &str,
    msg_id: &str,
    pin: bool,
) -> Result<(), String> {
    let method = if pin { "PUT" } else { "DELETE" };
    let _ = send_json(agent, method, &format!("/channels/{channel_id}/pins/{msg_id}"), Some(creds), None)?;
    Ok(())
}

pub fn search_messages(
    agent: &ureq::Agent,
    creds: &AuthCreds,
    guild_id: Option<&str>,
    channel_id: &str,
    query: &str,
) -> Result<Value, String> {
    let q = percent_encode_query(query.trim());
    let path = match guild_id {
        Some(gid) if !gid.is_empty() => format!("/guilds/{gid}/messages/search?content={q}&include_nsfw=true"),
        _ => format!("/channels/{channel_id}/messages/search?content={q}"),
    };
    send_json(agent, "GET", &path, Some(creds), None)
}

pub fn open_dm(agent: &ureq::Agent, creds: &AuthCreds, recipient_id: &str) -> Result<Value, String> {
    send_json(
        agent,
        "POST",
        "/users/@me/channels",
        Some(creds),
        Some(&json!({ "recipients": [recipient_id] })),
    )
}

pub fn fetch_user_profile(
    agent: &ureq::Agent,
    creds: &AuthCreds,
    user_id: &str,
    guild_id: Option<&str>,
) -> Result<Value, String> {
    let mut attempts: Vec<String> = Vec::new();
    if let Some(gid) = guild_id.filter(|s| !s.is_empty()) {
        attempts.push(format!(
            "/users/{user_id}/profile?with_mutual_guilds=true&with_mutual_friends=false&with_mutual_friends_count=true&guild_id={gid}"
        ));
        attempts.push(format!(
            "/users/{user_id}/profile?with_mutual_guilds=false&with_mutual_friends=false&guild_id={gid}"
        ));
    }
    attempts.push(format!(
        "/users/{user_id}/profile?with_mutual_guilds=true&with_mutual_friends=false&with_mutual_friends_count=true"
    ));
    attempts.push(format!("/users/{user_id}/profile?with_mutual_guilds=false&with_mutual_friends=false"));
    attempts.push(format!("/users/{user_id}/profile"));

    let mut last_err = String::new();
    for path in attempts {
        match send_json(agent, "GET", &path, Some(creds), None) {
            Ok(v) if v.is_object() => return Ok(v),
            Ok(_) => {}
            Err(e) => last_err = e,
        }
    }
    match send_json(agent, "GET", &format!("/users/{user_id}"), Some(creds), None) {
        Ok(u) => Ok(json!({ "user": u })),
        Err(e) => Err(if last_err.is_empty() { e } else { last_err }),
    }
}

pub fn fetch_profile_effects(agent: &ureq::Agent, creds: &AuthCreds) -> Result<HashMap<String, Vec<Value>>, String> {
    let v = send_json(agent, "GET", "/user-profile-effects", Some(creds), None)?;
    let mut map = HashMap::new();
    let arr = v["profile_effect_configs"]
        .as_array()
        .or_else(|| v.as_array());
    if let Some(configs) = arr {
        for cfg in configs {
            if let Some(id) = cfg["id"].as_str() {
                let mut layers = Vec::new();
                if let Some(effs) = cfg["effects"].as_array() {
                    for e in effs {
                        if let Some(src) = e["src"].as_str() {
                            layers.push(json!({
                                "src": src,
                                "loop": e["loop"].as_bool().unwrap_or(true),
                                "z": e["zIndex"].as_i64().unwrap_or(10),
                            }));
                        }
                    }
                }
                if !layers.is_empty() {
                    map.insert(id.to_string(), layers);
                }
            }
        }
    }
    Ok(map)
}

pub fn search_gifs(agent: &ureq::Agent, creds: &AuthCreds, query: &str) -> Result<Vec<Value>, String> {
    let q = query.trim();
    let path = if q.is_empty() {
        "/gifs/trending?media_format=mp4&provider=tenor&locale=pt-BR&limit=24".to_string()
    } else {
        format!(
            "/gifs/search?q={}&media_format=mp4&provider=tenor&locale=pt-BR&limit=24",
            percent_encode_query(q)
        )
    };
    let v = send_json(agent, "GET", &path, Some(creds), None)?;
    let arr = v["gifs"].as_array().or_else(|| v.as_array());
    let mut out = Vec::new();
    if let Some(list) = arr {
        for g in list.iter().take(24) {
            let url = g["url"].as_str().unwrap_or("");
            let preview = g["preview"].as_str().or_else(|| g["src"].as_str()).unwrap_or("");
            let gif_src = g["gif_src"].as_str().or_else(|| g["src"].as_str()).unwrap_or(url);
            if !url.is_empty() || !gif_src.is_empty() {
                out.push(json!({
                    "url": if !url.is_empty() { url } else { gif_src },
                    "preview": if !preview.is_empty() { preview } else { gif_src },
                    "gif_src": gif_src,
                    "width": g["width"].as_u64().unwrap_or(200),
                    "height": g["height"].as_u64().unwrap_or(150),
                }));
            }
        }
    }
    Ok(out)
}

pub fn create_group_dm(agent: &ureq::Agent, creds: &AuthCreds, recipient_ids: &[String]) -> Result<Value, String> {
    send_json(
        agent,
        "POST",
        "/users/@me/channels",
        Some(creds),
        Some(&json!({ "recipients": recipient_ids })),
    )
}

pub fn ring_dm_call(agent: &ureq::Agent, creds: &AuthCreds, channel_id: &str) {
    let _ = send_json(
        agent,
        "POST",
        &format!("/channels/{channel_id}/call/ring"),
        Some(creds),
        Some(&json!({ "recipients": Value::Null })),
    );
}

pub fn update_settings(
    agent: &ureq::Agent,
    creds: &AuthCreds,
    status: Option<&str>,
    custom_text: Option<Option<&str>>,
) -> Result<Value, String> {
    if creds.is_bot {
        return Ok(Value::Null);
    }
    let mut body = serde_json::Map::new();
    if let Some(st) = status {
        body.insert("status".into(), json!(st));
    }
    if let Some(ct) = custom_text {
        match ct {
            Some(t) if !t.trim().is_empty() => {
                body.insert("custom_status".into(), json!({ "text": t.trim() }));
            }
            _ => {
                body.insert("custom_status".into(), Value::Null);
            }
        }
    }
    send_json(agent, "PATCH", "/users/@me/settings", Some(creds), Some(&Value::Object(body)))
}

pub fn fetch_invite(agent: &ureq::Agent, creds: &AuthCreds, code: &str) -> Result<Value, String> {
    let clean = clean_invite_code(code);
    send_json(
        agent,
        "GET",
        &format!("/invites/{clean}?with_counts=true&with_expiration=true"),
        Some(creds),
        None,
    )
}

pub fn accept_invite(agent: &ureq::Agent, creds: &AuthCreds, code: &str) -> Result<Value, String> {
    let clean = clean_invite_code(code);
    send_json(agent, "POST", &format!("/invites/{clean}"), Some(creds), Some(&json!({})))
}

pub fn clean_invite_code(raw: &str) -> String {
    let s = raw.trim();
    let s = s.trim_end_matches('/');
    if let Some((_, tail)) = s.rsplit_once('/') {
        tail.split(['?', '#']).next().unwrap_or(tail).to_string()
    } else {
        s.split(['?', '#']).next().unwrap_or(s).to_string()
    }
}

pub fn download_file(agent: &ureq::Agent, url: &str, dest: &Path) -> Result<(), String> {
    let resp = agent
        .get(url)
        .set("User-Agent", USER_AGENT)
        .call()
        .map_err(|_| "Não foi possível baixar o arquivo.".to_string())?;
    let mut reader = resp.into_reader();
    let mut file = std::fs::File::create(dest).map_err(|_| "Não foi possível salvar em Downloads.".to_string())?;
    std::io::copy(&mut reader, &mut file).map_err(|_| "Erro ao gravar arquivo.".to_string())?;
    Ok(())
}

// ───────────────────────── Social, Relacionamentos e Notas ─────────────────────────

pub fn add_friend(agent: &ureq::Agent, creds: &AuthCreds, raw_user: &str) -> Result<Value, String> {
    let s = raw_user.trim().trim_start_matches('@');
    let body = if let Some((name, disc)) = s.split_once('#') {
        json!({ "username": name.trim(), "discriminator": disc.trim().parse::<u64>().unwrap_or(0) })
    } else {
        json!({ "username": s, "discriminator": Value::Null })
    };
    send_json(agent, "POST", "/users/@me/relationships", Some(creds), Some(&body))
}

pub fn accept_friend(agent: &ureq::Agent, creds: &AuthCreds, user_id: &str) -> Result<Value, String> {
    send_json(agent, "PUT", &format!("/users/@me/relationships/{user_id}"), Some(creds), Some(&json!({})))
}

pub fn block_user(agent: &ureq::Agent, creds: &AuthCreds, user_id: &str) -> Result<Value, String> {
    send_json(agent, "PUT", &format!("/users/@me/relationships/{user_id}"), Some(creds), Some(&json!({ "type": 2 })))
}

pub fn remove_relationship(agent: &ureq::Agent, creds: &AuthCreds, user_id: &str) -> Result<(), String> {
    let _ = send_json(agent, "DELETE", &format!("/users/@me/relationships/{user_id}"), Some(creds), None)?;
    Ok(())
}

pub fn fetch_mutual_friends(agent: &ureq::Agent, creds: &AuthCreds, user_id: &str) -> Result<Vec<Value>, String> {
    let v = send_json(agent, "GET", &format!("/users/{user_id}/relationships"), Some(creds), None)?;
    Ok(v.as_array().cloned().unwrap_or_default())
}

pub fn set_user_note(agent: &ureq::Agent, creds: &AuthCreds, user_id: &str, note: &str) -> Result<(), String> {
    let _ = send_json(agent, "PUT", &format!("/users/@me/notes/{user_id}"), Some(creds), Some(&json!({ "note": note })))?;
    Ok(())
}

// ───────────────────────── Perfil Próprio / Conta ─────────────────────────

pub fn update_my_account(agent: &ureq::Agent, creds: &AuthCreds, global_name: &str) -> Result<Value, String> {
    let v = if global_name.trim().is_empty() { Value::Null } else { json!(global_name.trim()) };
    send_json(agent, "PATCH", "/users/@me", Some(creds), Some(&json!({ "global_name": v })))
}

pub fn update_my_profile(
    agent: &ureq::Agent,
    creds: &AuthCreds,
    bio: Option<&str>,
    pronouns: Option<&str>,
    accent_color: Option<Option<u64>>,
) -> Result<Value, String> {
    let mut body = serde_json::Map::new();
    if let Some(b) = bio {
        body.insert("bio".into(), json!(b));
    }
    if let Some(p) = pronouns {
        body.insert("pronouns".into(), json!(p));
    }
    if let Some(c) = accent_color {
        body.insert("accent_color".into(), match c { Some(n) => json!(n), None => Value::Null });
    }
    send_json(agent, "PATCH", "/users/@me/profile", Some(creds), Some(&Value::Object(body)))
}

pub fn update_my_guild_nick(agent: &ureq::Agent, creds: &AuthCreds, gid: &str, nick: &str) -> Result<Value, String> {
    let v = if nick.trim().is_empty() { Value::Null } else { json!(nick.trim()) };
    send_json(agent, "PATCH", &format!("/guilds/{gid}/members/@me"), Some(creds), Some(&json!({ "nick": v })))
}

// ───────────────────────── Moderação e Membros ─────────────────────────

pub fn kick_member(agent: &ureq::Agent, creds: &AuthCreds, gid: &str, uid: &str, reason: Option<&str>) -> Result<(), String> {
    let _ = send_json_reason(agent, "DELETE", &format!("/guilds/{gid}/members/{uid}"), Some(creds), None, reason)?;
    Ok(())
}

pub fn ban_member(
    agent: &ureq::Agent,
    creds: &AuthCreds,
    gid: &str,
    uid: &str,
    delete_secs: u64,
    reason: Option<&str>,
) -> Result<(), String> {
    let body = json!({ "delete_message_seconds": delete_secs.min(604_800) });
    let _ = send_json_reason(agent, "PUT", &format!("/guilds/{gid}/bans/{uid}"), Some(creds), Some(&body), reason)?;
    Ok(())
}

pub fn unban_member(agent: &ureq::Agent, creds: &AuthCreds, gid: &str, uid: &str) -> Result<(), String> {
    let _ = send_json(agent, "DELETE", &format!("/guilds/{gid}/bans/{uid}"), Some(creds), None)?;
    Ok(())
}

pub fn fetch_bans(agent: &ureq::Agent, creds: &AuthCreds, gid: &str) -> Result<Vec<Value>, String> {
    let v = send_json(agent, "GET", &format!("/guilds/{gid}/bans?limit=100"), Some(creds), None)?;
    Ok(v.as_array().cloned().unwrap_or_default())
}

pub fn timeout_member(
    agent: &ureq::Agent,
    creds: &AuthCreds,
    gid: &str,
    uid: &str,
    until_iso: Option<&str>,
    reason: Option<&str>,
) -> Result<Value, String> {
    let body = json!({ "communication_disabled_until": until_iso });
    send_json_reason(agent, "PATCH", &format!("/guilds/{gid}/members/{uid}"), Some(creds), Some(&body), reason)
}

pub fn set_member_nick(agent: &ureq::Agent, creds: &AuthCreds, gid: &str, uid: &str, nick: &str) -> Result<Value, String> {
    let v = if nick.trim().is_empty() { Value::Null } else { json!(nick.trim()) };
    send_json(agent, "PATCH", &format!("/guilds/{gid}/members/{uid}"), Some(creds), Some(&json!({ "nick": v })))
}

pub fn set_member_roles(agent: &ureq::Agent, creds: &AuthCreds, gid: &str, uid: &str, roles: &[String]) -> Result<Value, String> {
    send_json(agent, "PATCH", &format!("/guilds/{gid}/members/{uid}"), Some(creds), Some(&json!({ "roles": roles })))
}

pub fn modify_voice_member(
    agent: &ureq::Agent,
    creds: &AuthCreds,
    gid: &str,
    uid: &str,
    mute: Option<bool>,
    deaf: Option<bool>,
    channel_id: Option<&str>,
    disconnect: bool,
) -> Result<Value, String> {
    let mut body = serde_json::Map::new();
    if let Some(m) = mute { body.insert("mute".into(), json!(m)); }
    if let Some(d) = deaf { body.insert("deaf".into(), json!(d)); }
    if disconnect {
        body.insert("channel_id".into(), Value::Null);
    } else if let Some(cid) = channel_id.filter(|s| !s.is_empty()) {
        body.insert("channel_id".into(), json!(cid));
    }
    send_json(agent, "PATCH", &format!("/guilds/{gid}/members/{uid}"), Some(creds), Some(&Value::Object(body)))
}

// ───────────────────────── Servidores, Canais, Tópicos e Caixa de Entrada ─────────────────────────

pub fn create_invite(agent: &ureq::Agent, creds: &AuthCreds, cid: &str, max_age: u64, max_uses: u64) -> Result<Value, String> {
    send_json(
        agent,
        "POST",
        &format!("/channels/{cid}/invites"),
        Some(creds),
        Some(&json!({ "max_age": max_age, "max_uses": max_uses, "temporary": false })),
    )
}

pub fn update_guild_settings(agent: &ureq::Agent, creds: &AuthCreds, gid: &str, patch: &Value) -> Result<Value, String> {
    let seg = if gid.is_empty() || gid == "null" { "@me" } else { gid };
    send_json(agent, "PATCH", &format!("/users/@me/guilds/{seg}/settings"), Some(creds), Some(patch))
}

pub fn leave_guild(agent: &ureq::Agent, creds: &AuthCreds, gid: &str) -> Result<(), String> {
    let _ = send_json(agent, "DELETE", &format!("/users/@me/guilds/{gid}"), Some(creds), Some(&json!({ "lurking": false })))?;
    Ok(())
}

pub fn create_channel(
    agent: &ureq::Agent,
    creds: &AuthCreds,
    gid: &str,
    name: &str,
    kind: u64,
    parent_id: Option<&str>,
) -> Result<Value, String> {
    let mut body = json!({ "name": name.trim(), "type": kind });
    if let Some(pid) = parent_id {
        if !pid.is_empty() {
            body["parent_id"] = json!(pid);
        }
    }
    send_json(agent, "POST", &format!("/guilds/{gid}/channels"), Some(creds), Some(&body))
}

pub fn edit_channel(agent: &ureq::Agent, creds: &AuthCreds, cid: &str, patch: &Value) -> Result<Value, String> {
    send_json(agent, "PATCH", &format!("/channels/{cid}"), Some(creds), Some(patch))
}

pub fn delete_channel(agent: &ureq::Agent, creds: &AuthCreds, cid: &str) -> Result<(), String> {
    let _ = send_json(agent, "DELETE", &format!("/channels/{cid}"), Some(creds), None)?;
    Ok(())
}

pub fn create_thread(agent: &ureq::Agent, creds: &AuthCreds, cid: &str, mid: &str, name: &str) -> Result<Value, String> {
    send_json(
        agent,
        "POST",
        &format!("/channels/{cid}/messages/{mid}/threads"),
        Some(creds),
        Some(&json!({ "name": name.trim(), "auto_archive_duration": 1440 })),
    )
}

pub fn fetch_mentions(agent: &ureq::Agent, creds: &AuthCreds, limit: u32) -> Result<Vec<Value>, String> {
    let v = send_json(
        agent,
        "GET",
        &format!("/users/@me/mentions?limit={}&roles=true&everyone=true", limit.clamp(1, 50)),
        Some(creds),
        None,
    )?;
    Ok(v.as_array().cloned().unwrap_or_default())
}

pub fn close_dm(agent: &ureq::Agent, creds: &AuthCreds, cid: &str) -> Result<(), String> {
    let _ = send_json(agent, "DELETE", &format!("/channels/{cid}"), Some(creds), None)?;
    Ok(())
}

pub fn bulk_ack(agent: &ureq::Agent, creds: &AuthCreds, items: &[Value]) -> Result<(), String> {
    if creds.is_bot || items.is_empty() {
        return Ok(());
    }
    let _ = send_json(agent, "POST", "/read-states/ack-bulk", Some(creds), Some(&json!({ "read_states": items })))?;
    Ok(())
}

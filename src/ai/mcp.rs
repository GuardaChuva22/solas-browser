//! Motor nativo de Conexões / MCP do Solas Browser.
//!
//! - Catálogo curado de 60+ conectores oficiais (todos os remotos do AVORA + novos conectores
//!   populares de dev, design, automação, pesquisa e stdio local)
//! - Cliente Streamable HTTP MCP completo (JSON + SSE `text/event-stream`, sessão e paginação)
//! - Cliente Stdio MCP para validação e descoberta de ferramentas de servidores locais (`npx`/`uvx`/bin)
//! - OAuth 2.1 + PKCE (S256) + Dynamic Client Registration (RFC 7591) + servidor loopback local
//! - Proteção de segredos em repouso via Windows DPAPI (`CryptProtectData` / `CryptUnprotectData`)
//! - Injeção nativa nos harnesses Claude Code (`--mcp-config`) e OpenAI Codex (`-c mcp_servers.*`)

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use super::{kill_process_tree, new_id, now_secs, truncate_str, EventCallback, CREATE_NO_WINDOW};

#[path = "github_push.rs"]
mod github_push;

const MCP_PROTOCOL_VERSION: &str = "2025-06-18";

// ───────────────────────────── modelos de dados ─────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpToolInfo {
    pub name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub read_only: bool,
    #[serde(default)]
    pub destructive: bool,
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub input_schema: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpEnvField {
    pub key: String,
    pub label: String,
    #[serde(default)]
    pub placeholder: String,
    #[serde(default)]
    pub secret: bool,
    #[serde(default)]
    pub optional: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McpCatalogEntry {
    pub kind: String,
    pub name: String,
    pub description: String,
    pub category: String,
    /// "http" | "stdio" | "avora"
    pub transport: String,
    /// "none" | "oauth" | "token"
    pub auth: String,
    /// Permite colar chave de API (ou login alternativo) mesmo em apps OAuth/Token
    #[serde(default)]
    pub supports_token_fallback: bool,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub token_header: String,
    #[serde(default)]
    pub token_prefix: String,
    #[serde(default)]
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub arg_prompt: Option<McpEnvField>,
    #[serde(default)]
    pub env_fields: Vec<McpEnvField>,
    #[serde(default)]
    pub help: String,
    #[serde(default)]
    pub help_url: String,
    #[serde(default)]
    pub custom: bool,
    /// App de origem cujas contas este app compartilha (ex.: shopee/aliexpress -> "apify")
    #[serde(default)]
    pub via: String,
    /// Porta fixa de callback OAuth quando o provedor exige redirect_uri exato (0 = livre)
    #[serde(default)]
    pub oauth_port: u16,
    /// Sub-apps incluídos (ex.: Google -> Gmail, Drive, Agenda, Planilhas, Tarefas, Contatos, YouTube)
    #[serde(default)]
    pub apps: Vec<String>,
    /// True quando o conector suporta pooling automático entre múltiplas contas
    #[serde(default)]
    pub pooled: bool,
    /// False quando falta configuração de OAuth Client ID no ambiente local
    #[serde(default = "default_true")]
    pub ready: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedAccount {
    pub id: String,
    #[serde(default)]
    pub account: String,
    #[serde(default = "default_ok")]
    pub status: String,
    #[serde(default)]
    pub last_error: String,
    #[serde(default)]
    pub connected_at: u64,
    #[serde(default)]
    pub last_ok: u64,
    /// JSON serializado de `connect.Cred` criptografado via Windows DPAPI ("dpapi:<b64>")
    #[serde(default)]
    pub enc_cred: String,
    /// Uso do plano da conta (connect.Usage: plan, used, limit, unit, resets_at), quando o conector informa
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub usage: Value,
    #[serde(default)]
    pub usage_at: u64,
}

fn default_ok() -> String {
    "ok".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedConnection {
    pub kind: String,
    #[serde(default)]
    pub custom_entry: Option<McpCatalogEntry>,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// "ok" | "reconnect" | "error" | "disconnected"
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub account: String,
    #[serde(default)]
    pub server_name: String,
    #[serde(default)]
    pub last_error: String,
    #[serde(default)]
    pub connected_at: u64,
    #[serde(default)]
    pub last_ok: u64,
    #[serde(default)]
    pub tools: Vec<McpToolInfo>,
    /// Múltiplas contas para conectores nativos AVORA (Google, Instagram, Apify, ElevenLabs, Tinder, etc.)
    #[serde(default)]
    pub accounts: Vec<SavedAccount>,

    // Credenciais protegidas via DPAPI ("dpapi:<b64>") para MCP HTTP/Stdio
    #[serde(default)]
    pub enc_token: String,
    #[serde(default)]
    pub enc_refresh: String,
    #[serde(default)]
    pub expires_at: u64,
    #[serde(default)]
    pub client_id: String,
    #[serde(default)]
    pub enc_client_secret: String,
    #[serde(default)]
    pub token_endpoint: String,
    #[serde(default)]
    pub resource: String,
    #[serde(default)]
    pub custom_url: String,
    #[serde(default)]
    pub custom_args: Vec<String>,
    #[serde(default)]
    pub enc_env: HashMap<String, String>,
    #[serde(default)]
    pub enc_headers: HashMap<String, String>,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub id: String,
    pub account: String,
    pub status: String,
    pub last_error: String,
    pub connected_at: u64,
    pub last_ok: u64,
    #[serde(skip_serializing_if = "Value::is_null")]
    pub usage: Value,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectorView {
    pub kind: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub transport: String,
    pub auth: String,
    pub supports_token_fallback: bool,
    pub url: String,
    pub command: String,
    pub args: Vec<String>,
    pub arg_prompt: Option<McpEnvField>,
    pub env_fields: Vec<McpEnvField>,
    pub help: String,
    pub help_url: String,
    pub custom: bool,
    pub created_by: String,
    pub via: String,
    pub apps: Vec<String>,
    pub pooled: bool,
    pub ready: bool,
    pub connected: bool,
    pub enabled: bool,
    pub status: String,
    pub account: String,
    pub accounts: Vec<AccountView>,
    pub server_name: String,
    pub last_error: String,
    pub connected_at: u64,
    pub last_ok: u64,
    pub tool_count: usize,
    pub tools: Vec<McpToolInfo>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedLocalMcp {
    pub name: String,
    pub source: String,
    pub transport: String,
    pub url: String,
    pub command: String,
    pub args: Vec<String>,
    pub already_added: bool,
}

// ───────────────────────────── proteção DPAPI (Windows) ─────────────────────────────

pub(super) fn dpapi_protect(plain: &str) -> String {
    if plain.is_empty() {
        return String::new();
    }
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::LocalFree;
        use windows::Win32::Security::Cryptography::{
            CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        };
        let bytes = plain.as_bytes();
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: bytes.len() as u32,
            pbData: bytes.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();
        if CryptProtectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .is_ok()
            && !out_blob.pbData.is_null()
            && out_blob.cbData > 0
        {
            let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
            let encoded = base64::engine::general_purpose::STANDARD.encode(slice);
            let _ = LocalFree(Some(windows::Win32::Foundation::HLOCAL(
                out_blob.pbData as *mut _,
            )));
            return format!("dpapi:{}", encoded);
        }
    }
    plain.to_string()
}

pub(super) fn dpapi_unprotect(stored: &str) -> String {
    if stored.is_empty() {
        return String::new();
    }
    let Some(b64) = stored.strip_prefix("dpapi:") else {
        return stored.to_string();
    };
    let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(b64) else {
        return String::new();
    };
    #[cfg(windows)]
    unsafe {
        use windows::Win32::Foundation::LocalFree;
        use windows::Win32::Security::Cryptography::{
            CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
        };
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: raw.len() as u32,
            pbData: raw.as_ptr() as *mut u8,
        };
        let mut out_blob = CRYPT_INTEGER_BLOB::default();
        if CryptUnprotectData(
            &in_blob,
            None,
            None,
            None,
            None,
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        )
        .is_ok()
            && !out_blob.pbData.is_null()
        {
            let slice = std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize);
            let text = String::from_utf8_lossy(slice).to_string();
            let _ = LocalFree(Some(windows::Win32::Foundation::HLOCAL(
                out_blob.pbData as *mut _,
            )));
            return text;
        }
    }
    String::new()
}

// ───────────────────────────── ponte nativa AVORA (avora-bridge.exe) ─────────────────────────────

static BRIDGE_GZ: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/avora-bridge.gz"));

/// Tamanho da ponte embutida (0 = compilado sem Go).
fn bridge_len() -> u64 { env!("BRIDGE_LEN").parse().unwrap_or(0) }

/// Extrai a ponte embutida para `<LocalAppData>/Solas/tools/bridge-<id>/`, uma vez por versão.
fn embedded_bridge(base_dir: &Path) -> Option<PathBuf> {
    let len = bridge_len();
    if len == 0 { return None; }
    let tools = base_dir.parent()?.parent()?.join("tools");
    let name = concat!("bridge-", env!("BRIDGE_ID"));
    let dst = tools.join(name).join("avora-bridge.exe");
    let ready = || std::fs::metadata(&dst).is_ok_and(|m| m.len() == len);
    if ready() { return Some(dst); }
    std::fs::create_dir_all(dst.parent()?).ok()?;
    let mut raw = Vec::with_capacity(len as usize);
    std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(BRIDGE_GZ), &mut raw).ok()?;
    // Outro processo do Solas pode estar extraindo junto: cada um grava o seu e troca de uma vez.
    let tmp = dst.with_extension(format!("{}.tmp", std::process::id()));
    std::fs::write(&tmp, raw).ok()?;
    if std::fs::rename(&tmp, &dst).is_err() { let _ = std::fs::remove_file(&tmp); }
    for old in std::fs::read_dir(&tools).into_iter().flatten().flatten() {
        let n = old.file_name().to_string_lossy().into_owned();
        if n.starts_with("bridge-") && n != name { let _ = std::fs::remove_dir_all(old.path()); }
    }
    ready().then_some(dst)
}

pub(super) fn find_avora_bridge(base_dir: &Path) -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().map(|e| e.with_file_name("avora-bridge.exe")).filter(|p| p.is_file());
    // A que está ao lado só vale se for desta versão; senão, a embutida.
    if let Some(p) = beside.as_ref().filter(|p| bridge_len() == 0 || std::fs::metadata(p).is_ok_and(|m| m.len() == bridge_len())) {
        return Some(p.clone());
    }
    if let Some(p) = embedded_bridge(base_dir).or(beside) {
        return Some(p);
    }
    // <LocalAppData>/Solas/data/ai -> ../../tools/avora-bridge.exe
    if let Some(root) = base_dir.parent().and_then(|p| p.parent()) {
        let cand = root.join("tools").join("avora-bridge.exe");
        if cand.is_file() {
            return Some(cand);
        }
    }
    if let Some(p) = base_dir.parent() {
        let cand = p.join("tools").join("avora-bridge.exe");
        if cand.is_file() {
            return Some(cand);
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        let cand = cwd.join("target").join("debug").join("avora-bridge.exe");
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

fn load_avora_env(base_dir: &Path) -> HashMap<String, String> {
    let path = base_dir.join("avora_env.json");
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return HashMap::new();
    };
    let Ok(map) = serde_json::from_str::<HashMap<String, String>>(&raw) else {
        return HashMap::new();
    };
    map.into_iter()
        .map(|(k, v)| (k, dpapi_unprotect(&v)))
        .filter(|(_, v)| !v.is_empty())
        .collect()
}

fn run_avora_bridge(base_dir: &Path, subcmd: &str, payload: &Value) -> Result<Value, String> {
    let bin = find_avora_bridge(base_dir).ok_or_else(|| {
        "Motor de conectores nativos (avora-bridge.exe) não encontrado.".to_string()
    })?;
    let mut cmd = Command::new(&bin);
    cmd.arg(subcmd)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Falha ao iniciar avora-bridge: {}", e))?;
    if let Some(mut stdin) = child.stdin.take() {
        let bytes = serde_json::to_vec(payload).unwrap_or_else(|_| b"{}".to_vec());
        let _ = stdin.write_all(&bytes);
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("Falha ao ler resposta do avora-bridge: {}", e))?;
    let raw = String::from_utf8_lossy(&out.stdout);
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("avora-bridge retornou resposta vazia.".into());
    }
    serde_json::from_str::<Value>(trimmed)
        .map_err(|e| format!("JSON inválido do avora-bridge: {}", e))
}

fn parse_bridge_tools(v: &Value) -> Vec<McpToolInfo> {
    let Some(arr) = v.as_array() else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|t| {
            let name = t["name"].as_str()?.trim().to_string();
            if name.is_empty() {
                return None;
            }
            Some(McpToolInfo {
                name,
                title: t["title"].as_str().unwrap_or("").to_string(),
                description: t["description"].as_str().unwrap_or("").to_string(),
                read_only: t["readOnly"].as_bool().unwrap_or(false),
                destructive: t["destructive"].as_bool().unwrap_or(false),
                input_schema: t.get("inputSchema").cloned().unwrap_or(Value::Null),
            })
        })
        .collect()
}

fn avora_catalog_with_tools(base_dir: &Path) -> Vec<(McpCatalogEntry, Vec<McpToolInfo>)> {
    let env_map = load_avora_env(base_dir);
    let resp = match run_avora_bridge(base_dir, "info", &json!({ "env": env_map })) {
        Ok(v) => v,
        Err(e) => {
            // Sem a ponte, Tinder, Google, Instagram e outros somem das Conexões: deixa rastro.
            if let Some(data) = base_dir.parent() { crate::install::log(data, &format!("conectores nativos: {e}")); }
            return Vec::new();
        }
    };
    let Some(arr) = resp["connectors"].as_array() else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity(arr.len());
    for c in arr {
        let Some(kind) = c["kind"].as_str() else {
            continue;
        };
        let auth_raw = c["auth"].as_str().unwrap_or("token");
        let login = c["login"].as_bool().unwrap_or(false);
        let fields: Vec<McpEnvField> = c["fields"]
            .as_array()
            .map(|fs| {
                fs.iter()
                    .filter_map(|f| {
                        let key = f["key"].as_str()?.to_string();
                        let label = f["label"].as_str().unwrap_or(&key).to_string();
                        Some(McpEnvField {
                            key,
                            label,
                            placeholder: String::new(),
                            secret: f["secret"].as_bool().unwrap_or(false),
                            optional: f["optional"].as_bool().unwrap_or(false),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let apps: Vec<String> = c["apps"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        let tools = parse_bridge_tools(&c["tools"]);
        let entry = McpCatalogEntry {
            kind: kind.to_string(),
            name: c["name"].as_str().unwrap_or(kind).to_string(),
            description: c["description"].as_str().unwrap_or("").to_string(),
            category: c["category"].as_str().unwrap_or("Outros").to_string(),
            transport: "avora".into(),
            auth: auth_raw.to_string(),
            supports_token_fallback: login,
            url: String::new(),
            token_header: String::new(),
            token_prefix: String::new(),
            command: String::new(),
            args: Vec::new(),
            arg_prompt: None,
            env_fields: fields,
            help: c["help"].as_str().unwrap_or("").to_string(),
            help_url: c["helpUrl"].as_str().unwrap_or("").to_string(),
            custom: false,
            via: c["via"].as_str().unwrap_or("").to_string(),
            oauth_port: c["oauthPort"].as_u64().unwrap_or(0) as u16,
            apps,
            pooled: c["pooled"].as_bool().unwrap_or(false),
            ready: c["ready"].as_bool().unwrap_or(true),
        };
        out.push((entry, tools));
    }
    out
}

fn format_multi_account_summary(accounts: &[SavedAccount]) -> String {
    if accounts.is_empty() {
        return String::new();
    }
    if accounts.len() == 1 {
        return accounts[0].account.clone();
    }
    let preview: Vec<&str> = accounts
        .iter()
        .take(3)
        .map(|a| a.account.as_str())
        .filter(|s| !s.is_empty())
        .collect();
    if preview.is_empty() {
        format!("{} contas", accounts.len())
    } else if accounts.len() > 3 {
        format!("{} contas · {}, …", accounts.len(), preview.join(", "))
    } else {
        format!("{} contas · {}", accounts.len(), preview.join(", "))
    }
}

// ───────────────────────────── conectores nativos: conexão, chamada e contas ─────────────────────────────

/// Catálogo completo: nativos (avora-bridge) primeiro, depois o catálogo MCP curado.
fn full_catalog(base_dir: &Path) -> (Vec<McpCatalogEntry>, HashMap<String, Vec<McpToolInfo>>) {
    let mut tools_map = HashMap::new();
    let mut kinds = std::collections::HashSet::new();
    let mut catalog = Vec::new();
    for (entry, tools) in avora_catalog_with_tools(base_dir) {
        kinds.insert(entry.kind.clone());
        tools_map.insert(entry.kind.clone(), tools);
        catalog.push(entry);
    }
    for entry in builtin_catalog() {
        if !kinds.contains(&entry.kind) {
            catalog.push(entry);
        }
    }
    (catalog, tools_map)
}

fn native_common(base_dir: &Path) -> (HashMap<String, String>, String) {
    let files = base_dir.join("files");
    let _ = std::fs::create_dir_all(&files);
    let mut env = load_avora_env(base_dir);
    env.insert("SOLAS_WEBFETCH_FILE".into(), base_dir.join("webfetch.json").to_string_lossy().to_string());
    (env, files.to_string_lossy().to_string())
}

fn native_accounts_input(rec: Option<&SavedConnection>) -> Vec<Value> {
    rec.map(|r| {
        r.accounts
            .iter()
            .filter(|a| a.status != "disconnected")
            .map(|a| {
                let cred: Value = serde_json::from_str(&dpapi_unprotect(&a.enc_cred)).unwrap_or_else(|_| json!({}));
                json!({ "id": a.id, "account": a.account, "cred": cred })
            })
            .collect()
    })
    .unwrap_or_default()
}

fn native_new_account(account: &str, cred: &Value) -> SavedAccount {
    let now = now_secs();
    SavedAccount {
        id: base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random_bytes(6)).to_ascii_lowercase(),
        account: account.to_string(),
        status: "ok".into(),
        last_error: String::new(),
        connected_at: now,
        last_ok: now,
        enc_cred: dpapi_protect(&cred.to_string()),
        usage: Value::Null,
        usage_at: 0,
    }
}

/// Adiciona (ou substitui, se for a mesma conta) uma conta num conector nativo.
fn native_upsert_account(
    saved: &mut HashMap<String, SavedConnection>,
    entry: &McpCatalogEntry,
    acc: SavedAccount,
    tools: Vec<McpToolInfo>,
) {
    let now = now_secs();
    let rec = saved.entry(entry.kind.clone()).or_insert_with(|| SavedConnection {
        kind: entry.kind.clone(),
        custom_entry: None,
        enabled: true,
        status: "ok".into(),
        account: String::new(),
        server_name: entry.name.clone(),
        last_error: String::new(),
        connected_at: now,
        last_ok: now,
        tools: Vec::new(),
        accounts: Vec::new(),
        enc_token: String::new(),
        enc_refresh: String::new(),
        expires_at: 0,
        client_id: String::new(),
        enc_client_secret: String::new(),
        token_endpoint: String::new(),
        resource: String::new(),
        custom_url: String::new(),
        custom_args: Vec::new(),
        enc_env: HashMap::new(),
        enc_headers: HashMap::new(),
    });
    if !acc.account.is_empty() {
        rec.accounts.retain(|a| !a.account.eq_ignore_ascii_case(&acc.account));
    }
    rec.accounts.push(acc);
    if !tools.is_empty() {
        rec.tools = tools;
    }
    rec.status = "ok".into();
    rec.last_error.clear();
    rec.last_ok = now;
    rec.account = format_multi_account_summary(&rec.accounts);
}

// A janela e o hub são processos distintos. Apenas um pode renovar o mesmo login por vez.
fn eleven_guard(base: &Path, kind: &str) -> Result<Option<std::fs::File>, String> {
    if kind != "elevenlabs" { return Ok(None); }
    let file = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true)
        .open(base.join("elevenlabs-refresh.lock")).map_err(|e| e.to_string())?;
    file.lock().map_err(|e| e.to_string())?;
    Ok(Some(file))
}

/// Executa uma ferramenta nativa (Tinder, Google, Instagram, Apify…) com pooling entre contas.
fn native_call(
    base_dir: &Path,
    saved: &mut HashMap<String, SavedConnection>,
    entry: &McpCatalogEntry,
    tool: &str,
    args: Value,
) -> Result<String, String> {
    let src_kind = if entry.via.is_empty() { entry.kind.clone() } else { entry.via.clone() };
    let guard = eleven_guard(base_dir, &src_kind)?;
    if guard.is_some() {
        *saved = McpManager::load_saved(base_dir);
        if !saved.get(&src_kind).is_some_and(|r| r.enabled) {
            return Err("ElevenLabs desconectado ou pausado.".into());
        }
    }
    let accounts = native_accounts_input(saved.get(&src_kind));
    if accounts.is_empty() {
        return Err(format!("Nenhuma conta conectada em {}.", entry.name));
    }
    let pluggy = if entry.kind == "pix" { native_accounts_input(saved.get("pluggy")) } else { Vec::new() };
    let (env, files_dir) = native_common(base_dir);
    let resp = run_avora_bridge(
        base_dir,
        "call",
        &json!({
            "kind": entry.kind, "tool": tool, "args": args,
            "accounts": accounts, "pluggyAccounts": pluggy,
            "env": env, "filesDir": files_dir, "tz": "America/Sao_Paulo"
        }),
    )?;
    // Credenciais renovadas pelo conector (refresh OAuth etc.) voltam criptografadas
    if guard.is_some() { *saved = McpManager::load_saved(base_dir); }
    let mut changed = false;
    if let Some(upd) = resp["updatedCreds"].as_array() {
        for u in upd {
            let id = u["id"].as_str().unwrap_or("");
            for k in [src_kind.as_str(), "pluggy"] {
                if let Some(rec) = saved.get_mut(k) {
                    if let Some(a) = rec.accounts.iter_mut().find(|a| a.id == id) {
                        let encrypted = dpapi_protect(&u["cred"].to_string());
                        if !encrypted.is_empty() {
                            a.enc_cred = encrypted;
                            changed = true;
                        }
                    }
                }
            }
        }
    }
    if resp["ok"].as_bool() == Some(true) {
        if let Some(rec) = saved.get_mut(&src_kind) {
            rec.last_ok = now_secs();
            changed = true;
        }
    }
    if changed {
        McpManager::save_locked(base_dir, saved);
    }
    if resp["ok"].as_bool() == Some(true) {
        let used = resp["accountUsed"].as_str().unwrap_or("");
        let body = match &resp["result"] {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        };
        Ok(if used.is_empty() || accounts.len() < 2 { body } else { format!("[conta: {}]\n{}", used, body) })
    } else {
        Err(resp["error"].as_str().unwrap_or("Falha no conector nativo.").to_string())
    }
}

/// Login do Google: um só para todos os apps dele (Gmail, Drive, Agenda…), que aparecem separados.
/// O `google` em si segue aceito em chamadas antigas, mas não é listado como app.
const GOOGLE: &str = "google";

/// Nomes em inglês dos apps Google, para a IA achar o app sem uma segunda tentativa.
fn google_alias(q: &str) -> Option<&'static str> {
    Some(match q.strip_prefix("google").unwrap_or(q).trim_matches([' ', '-', '_']) {
        "calendar" => "agenda",
        "sheets" => "planilhas",
        "tasks" => "tarefas",
        "contacts" => "contatos",
        "photos" => "fotos",
        "ads" => "googleads",
        "business" | "my business" | "business profile" => "meunegocio",
        "tag manager" | "gtm" => "tagmanager",
        _ => return None,
    })
}

/// Dica curta por conector, injetada na lista de apps das instruções do agente.
fn agent_hint(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "deepgram" => "Deepgram Nova-3 speech-to-text: deepgram_transcrever (local audio file, optional speaker separation; idioma defaults to pt-BR, use multi for mixed languages) and deepgram_saldo (remaining credit). Several keys may be connected; calls move to the next one when a key runs out of credit.",
        "elevenlabs" => "Full ElevenLabs connector: TTS (elevenlabs_falar, including eleven_v4 with language_code pt and no voice_settings), multi-voice dialogue (elevenlabs_dialogo), sound effects / SFX (elevenlabs_efeito), music (elevenlabs_musica), voice changer (elevenlabs_mudar_voz), audio isolation (elevenlabs_isolar_voz), transcription Scribe (elevenlabs_transcrever), forced alignment (elevenlabs_alinhar), voice design/cloning/library (elevenlabs_criar_voz, elevenlabs_salvar_voz, elevenlabs_clonar_voz, elevenlabs_biblioteca_vozes, elevenlabs_adicionar_voz), dubbing (elevenlabs_dublar, elevenlabs_dublagem), history/dictionaries, plus direct access to ElevenLabs hosted MCP (elevenlabs_mcp_listar / elevenlabs_mcp_chamar) on OAuth login accounts (use it for Creative/Flows/Images/Video/Agents or if a REST endpoint returns 403 on OAuth). Listing models is optional; never substitute a requested TTS model without approval.",
        "chrome-devtools" => "Only for explicit Chrome debugging requests. General web browsing uses solas_browser in Solas.",
        "github" => "For an authorized push of a local Git repository, use push_local_commit with its absolute directory, branch and full local commit SHA. This preserves binary files (.blend, .png) and history. push_files is for text only.",
        "whatsapp" => "The user's own WhatsApp Web, open in Solas's side drawer (works only while Solas is open). whatsapp_chats, whatsapp_contacts and whatsapp_search never mark anything as read; whatsapp_read OPENS the chat and marks it as read, so use it only for chats the user asked about; chats accept a name, phone number or jid (if ambiguous, pick the jid from the list it returns). Only send when the user asked: first show the exact text and recipient in chat, then call whatsapp_send once; Solas asks the user to confirm on a card and returns whether it was sent or declined. Never resend after a decline. Summarize, don't dump long histories.",
        "ifood" => "Location matters: before any search/home/merchant call, read the user's saved iFood addresses (customer addresses tool) and use the default/most recent one's latitude/longitude (or the address in the user's location / the one they name). Never guess or reuse coordinates from another city. If a merchant isn't found, retry the search with name variants (e.g. burger/burguer, without accents) near that address before concluding it isn't on iFood. Stay on iFood tools; don't fall back to web/Maps unless asked.",
        "googleflow" => "Google Flow runs inside Solas itself (an invisible page signed in with the user's Google AI Pro account); no other browser opens. Use flow_generate (mode image = Nano Banana, free; mode video = Veo/Omni, spends the user's monthly Flow credits: say model, count and duration before generating video, default count 1). Model names change over time: pass them exactly as flow_options lists them (e.g. \"Nano Banana 3\"); if flow_generate reports a settings mismatch it sent nothing, so retry with one of the listed models/aspects. For visual references pass `references` (local image paths or project asset ids). It waits and downloads; if it returns a job id, call flow_collect with it; to fetch media that is already finished in a project (e.g. a past job), use flow_download. Always embed returned images inline in your reply with ![description](local_path) and give the user the local file paths it returns (folder: Solas data dir, ai/files/google-flow; flow_files lists them). If a tool says there is no Google session, tell the user to open https://flow.google.com in a Solas tab, sign in, and click \"Já entrei\" on Google Flow in Conexões. Music is not available here.",
        "tinder" => "Tinder connector with automatic Solas browser session renewal and full support for individual & Double Date / group matches. Use tinder_perfil (full profile, preferences, plan, likes), tinder_matches (filtro: todos|conversas|novos|dupla, busca, pagination, full match & activity dates), tinder_match (full details & participants of one match), tinder_mensagens (chronological messages with real sender names, full dates, rich media & pagination), tinder_sugestoes, tinder_curtidas_recebidas, tinder_curtir, tinder_passar, tinder_enviar, tinder_desfazer_match. Always ask user approval before liking, messaging or unmatching.",
        "rastreio" => "Package tracking across Correios, Cainiao/AliExpress, 17TRACK (Shopee, Jadlog, Loggi, J&T…). Use rastreio_rastrear with every code the user gives (up to 20 at once) and show the merged timeline as returned; offer rastreio_salvar with a short nickname so they can follow it, and rastreio_atualizar to check all saved ones for news. If a source reports it's inactive, mention once how to enable it (rastreio_fontes).",
        _ => return None,
    })
}

// ───────────────────────────── Google Flow (Veo / Nano Banana) ─────────────────────────────
//
// Não há API pública do Flow: o site só aceita geração disparada pela própria interface, num
// navegador real. O servidor stdio do Solas (tools/flow-mcp/server.js, embutido no executável)
// dirige a página flow.google.com que o Solas mantém numa WebView2 invisível, com o perfil e a
// sessão Google do próprio Solas, pelo proxy `/__cdp/flow/…` de src/webfetch.rs. Nenhum navegador
// externo é aberto e nenhum cookie é copiado. A automação da interface é o runtime de página do
// ByteLand flow-mcp v2.11.1 (MIT), revisado e vendorizado em tools/flow-mcp/flow_runtime.js.

const FLOW_ENTRY: &str = "{FLOW_MCP}";
const FLOW_SERVER_JS: &str = include_str!("../../tools/flow-mcp/server.js");
const FLOW_RUNTIME_JS: &str = include_str!("../../tools/flow-mcp/flow_runtime.js");
const FLOW_LICENSE: &str = include_str!("../../tools/flow-mcp/LICENSE-flow-mcp");
/// Páginas cujos cookies o "Já entrei" confere (só para saber se há sessão Google no Solas).
const FLOW_COOKIE_URLS: &[&str] = &["https://flow.google.com/", "https://accounts.google.com/"];

/// Login pela aba do Solas ("Já entrei"): URLs cujos cookies o main.rs lê do perfil WebView2
/// para cada conector com `auth = "browser"`.
pub fn browser_login_urls(kind: &str) -> &'static [&'static str] {
    match kind {
        "googleflow" => FLOW_COOKIE_URLS,
        _ => &[],
    }
}

/// Grava o servidor embutido em `<ai>/servers/flow-solas/` (só quando o conteúdo muda) e apaga os
/// restos da integração antiga (Chrome próprio + cookies.json em texto puro).
fn flow_ensure_installed(base_dir: &Path) -> Result<PathBuf, String> {
    let servers = base_dir.join("servers");
    for old in ["google-flow", "flow-mcp"] {
        let d = servers.join(old);
        if d.exists() {
            let _ = std::fs::remove_dir_all(&d);
        }
    }
    let dir = servers.join("flow-solas");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (name, body) in [("server.js", FLOW_SERVER_JS), ("flow_runtime.js", FLOW_RUNTIME_JS), ("LICENSE-flow-mcp", FLOW_LICENSE)] {
        let p = dir.join(name);
        if std::fs::read_to_string(&p).ok().as_deref() != Some(body) {
            std::fs::write(&p, body).map_err(|e| format!("Não consegui gravar {}: {}", p.display(), e))?;
        }
    }
    Ok(dir.join("server.js"))
}

// ───────────────────────────── Rastreio de encomendas (Cainiao + 17TRACK + Correios) ─────────────────────────────

const RASTREIO_ENTRY: &str = "{RASTREIO_MCP}";
const RASTREIO_SERVER_JS: &str = include_str!("../../tools/rastreio-mcp/server.js");

const TRELLO_ENTRY: &str = "{TRELLO_MCP}";
const TRELLO_SERVER_JS: &str = include_str!("../../tools/trello-mcp/server.js");

fn install_embedded_server(base_dir: &Path, name: &str, source: &str) -> Result<PathBuf, String> {
    let dir = base_dir.join("servers").join(name);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let p = dir.join("server.js");
    if std::fs::read_to_string(&p).ok().as_deref() != Some(source) {
        std::fs::write(&p, source).map_err(|e| format!("Não consegui gravar {}: {}", p.display(), e))?;
    }
    Ok(p)
}

fn resolve_embedded_server(base_dir: &Path, args: &mut [String], env: &mut HashMap<String, String>) -> Result<(), String> {
    for a in args {
        let js = match a.as_str() {
            TRELLO_ENTRY => install_embedded_server(base_dir, "trello-solas", TRELLO_SERVER_JS)?,
            RASTREIO_ENTRY => {
                env.insert("SOLAS_AI_DIR".into(), base_dir.to_string_lossy().to_string());
                install_embedded_server(base_dir, "rastreio-solas", RASTREIO_SERVER_JS)?
            }
            _ => continue,
        };
        *a = js.to_string_lossy().to_string();
    }
    Ok(())
}

/// Pasta onde as mídias geradas no Flow são salvas.
fn flow_files_dir(base_dir: &Path) -> PathBuf {
    base_dir.join("files").join("google-flow")
}

/// Há sessão Google no perfil do Solas? (cookies lidos pelo main.rs no "Já entrei")
fn google_signed_in(raw: &[Value]) -> bool {
    raw.iter().any(|c| {
        let d = c["domain"].as_str().unwrap_or("").trim_start_matches('.').to_ascii_lowercase();
        d == "google.com"
            && matches!(c["name"].as_str().unwrap_or(""), "SID" | "__Secure-1PSID" | "__Secure-3PSID")
            && !c["value"].as_str().unwrap_or("").is_empty()
    })
}

// ───────────────────────────── iFood (cliente) via AriOliv/ifood-mcp ─────────────────────────────

const IFOOD_REPO: &str = "https://github.com/AriOliv/ifood-mcp";
/// Commit fixado: o Solas só roda a versão revisada, nunca o HEAD do repositório.
const IFOOD_REV: &str = "f22e1a04185cf2df75332c067da509d6712f1b5f";
/// O www.ifood.com.br/site-api fica atrás do desafio do Cloudflare para clientes fora do navegador;
/// o marketplace.ifood.com.br serve a mesma API (login, pedidos, carrinho) sem o desafio.
const IFOOD_API: &str = "https://marketplace.ifood.com.br";
const IFOOD_CLIENT_KEY: &str = "41a266ee-51b7-4c37-9e9d-5cd331f280d5";
const IFOOD_ENTRY: &str = "{IFOOD_MCP}";

struct IfoodPending {
    key: String,
    device: String,
    session: String,
    identifier: String,
    is_phone: bool,
    /// token OTP já trocado (o código de 6 dígitos só vale uma vez)
    otp: Option<String>,
}

/// Primeiro e-mail encontrado em qualquer lugar da resposta (o formato do /challenges varia).
fn find_email(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if s.contains('@') => Some(s.clone()),
        Value::Array(a) => a.iter().find_map(find_email),
        Value::Object(o) => o.get("email").and_then(find_email).or_else(|| o.values().find_map(find_email)),
        _ => None,
    }
}

fn ifood_dir(base_dir: &Path) -> PathBuf {
    base_dir.join("servers").join("ifood-mcp")
}

fn run_setup_cmd(cwd: &Path, line: &str) -> Result<(), String> {
    let out = Command::new("cmd.exe")
        .args(["/d", "/c", line])
        .current_dir(cwd)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("Falha ao executar `{}`: {}", line, e))?;
    if out.status.success() {
        Ok(())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(format!("`{}` falhou: {}", line, truncate_str(err.trim(), 400)))
    }
}

/// Baixa, fixa no commit revisado e compila o servidor (precisa de git + Node ≥ 20).
fn ifood_ensure_installed(base_dir: &Path) -> Result<PathBuf, String> {
    let dir = ifood_dir(base_dir);
    let entry_js = dir.join("build").join("index.js");
    if entry_js.is_file() {
        return Ok(entry_js);
    }
    let parent = dir.parent().unwrap_or(base_dir).to_path_buf();
    std::fs::create_dir_all(&parent).map_err(|e| e.to_string())?;
    if !dir.join(".git").exists() {
        let _ = std::fs::remove_dir_all(&dir);
        run_setup_cmd(&parent, &format!("git clone --quiet {} ifood-mcp", IFOOD_REPO))
            .map_err(|e| format!("Não consegui baixar o servidor do iFood (o Git está instalado?). {}", e))?;
    }
    run_setup_cmd(&dir, &format!("git checkout --quiet {}", IFOOD_REV))?;
    run_setup_cmd(&dir, "npm install --no-audit --no-fund --loglevel=error")
        .map_err(|e| format!("Não consegui instalar as dependências (o Node.js 20+ está instalado?). {}", e))?;
    run_setup_cmd(&dir, "npm run build --silent")?;
    if entry_js.is_file() {
        Ok(entry_js)
    } else {
        Err("O build do servidor do iFood não gerou build/index.js.".into())
    }
}

fn uuid_v4() -> String {
    let mut b = random_bytes(16);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{:02x}", x)).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

fn ifood_post(path: &str, body: &Value, device: &str, session: &str) -> Result<Value, String> {
    let req = ureq::post(&format!("{}{}", IFOOD_API, path))
        .timeout(Duration::from_secs(25))
        .set("content-type", "application/json")
        .set("accept", "application/json, text/plain, */*")
        .set("accept-language", "pt-BR,pt;q=1")
        .set("app_version", "9.141.4")
        .set("browser", "Windows")
        .set("platform", "Desktop")
        .set("user-agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/147.0.0.0 Safari/537.36")
        .set("x-client-application-key", IFOOD_CLIENT_KEY)
        .set("x-device-model", "Windows Chrome")
        .set("x-ifood-device-id", device)
        .set("x-ifood-session-id", session);
    match req.send_string(&body.to_string()) {
        Ok(r) => r.into_string().map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string())),
        Err(ureq::Error::Status(code, r)) => {
            let txt = r.into_string().unwrap_or_default();
            let msg = serde_json::from_str::<Value>(&txt)
                .ok()
                .and_then(|v| {
                    ["message", "error_message", "error_description", "error"]
                        .iter()
                        .find_map(|k| v[*k].as_str().map(|s| s.to_string()))
                })
                .unwrap_or_else(|| if txt.contains("<html") || txt.contains("<!DOCTYPE") { "bloqueado pelo anti-robô do iFood (Cloudflare). Tente de novo em alguns minutos.".to_string() } else { truncate_str(&txt, 200).to_string() });
            Err(format!("iFood recusou ({}): {}", code, msg))
        }
        Err(e) => Err(format!("Sem conexão com o iFood: {}", e)),
    }
}

/// Converte "e-mail" ou celular BR em corpo da solicitação de código.
fn ifood_identity(identifier: &str) -> (Value, bool) {
    let id = identifier.trim();
    if id.contains('@') {
        return (json!({ "email": id }), false);
    }
    let mut d: String = id.chars().filter(|c| c.is_ascii_digit()).collect();
    if d.len() > 11 && d.starts_with("55") {
        d = d[2..].to_string();
    }
    let area: u32 = d.get(0..2).and_then(|x| x.parse().ok()).unwrap_or(0);
    let number = d.get(2..).unwrap_or("").to_string();
    (json!({ "phone": { "country_code": 55, "area_code": area, "number": number } }), true)
}

fn jwt_exp(token: &str) -> u64 {
    token
        .split('.')
        .nth(1)
        .and_then(|p| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(p.trim_end_matches('=')).ok())
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v["exp"].as_u64())
        .unwrap_or(0)
}

/// Renova o access token do iFood antes de subir o servidor stdio. Retorna true se mudou.
fn ifood_refresh_if_needed(rec: &mut SavedConnection) -> bool {
    let access = rec.enc_env.get("IFOOD_ACCESS_TOKEN").map(|v| dpapi_unprotect(v)).unwrap_or_default();
    if !access.is_empty() && jwt_exp(&access) > now_secs() + 180 {
        return false;
    }
    let refresh = dpapi_unprotect(&rec.enc_refresh);
    if refresh.is_empty() {
        return false;
    }
    let res = ureq::post(&format!("{}/v2/access_tokens", IFOOD_API))
        .timeout(Duration::from_secs(20))
        .set("content-type", "application/json")
        .send_string(&json!({ "refresh_token": refresh, "refreshToken": refresh, "grantType": "refresh_token" }).to_string())
        .ok()
        .and_then(|r| r.into_string().ok())
        .and_then(|t| serde_json::from_str::<Value>(&t).ok());
    let Some(v) = res else {
        rec.status = "reconnect".into();
        rec.last_error = "O login do iFood expirou. Entre de novo com o código.".into();
        return true;
    };
    let new_access = v["accessToken"].as_str().or(v["access_token"].as_str()).unwrap_or("");
    if new_access.is_empty() {
        return false;
    }
    rec.enc_env.insert("IFOOD_ACCESS_TOKEN".into(), dpapi_protect(new_access));
    if let Some(r) = v["refreshToken"].as_str().or(v["refresh_token"].as_str()).filter(|s| !s.is_empty()) {
        rec.enc_refresh = dpapi_protect(r);
    }
    true
}

/// Comando, args e env finais de um conector stdio (resolve o iFood instalado e renova o token).
/// O bool indica que `rec` mudou e deve ser salvo.
fn stdio_launch(
    base_dir: &Path,
    entry: &McpCatalogEntry,
    rec: &mut SavedConnection,
) -> Result<(String, Vec<String>, HashMap<String, String>, bool), String> {
    let mut changed = false;
    let mut args: Vec<String> = if !rec.custom_args.is_empty() {
        rec.custom_args.iter().map(|a| dpapi_unprotect(a)).collect()
    } else {
        entry.args.clone()
    };
    if args.iter().any(|a| a == IFOOD_ENTRY) {
        let js = ifood_ensure_installed(base_dir)?;
        for a in args.iter_mut().filter(|a| a.as_str() == IFOOD_ENTRY) {
            *a = js.to_string_lossy().to_string();
        }
        changed = ifood_refresh_if_needed(rec);
    }
    let mut env: HashMap<String, String> = rec.enc_env.iter().map(|(k, v)| (k.clone(), dpapi_unprotect(v))).collect();
    if args.iter().any(|a| a.contains("ifood-mcp")) {
        // Busca, home e cardápios só respondem a um navegador de verdade (Cloudflare): passam pela
        // WebView2 oculta do Solas (src/webfetch.rs). Sem o Solas aberto, cai no marketplace.
        let www = crate::webfetch::base_for(base_dir, "www.ifood.com.br").map(|b| format!("{}/site-api", b));
        env.entry("IFOOD_MAIN_URL".into()).or_insert_with(|| www.unwrap_or_else(|| IFOOD_API.to_string()));
        if let Some(w) = crate::webfetch::base_for(base_dir, "wsloja.ifood.com.br") {
            env.entry("IFOOD_WSLOJA_URL".into()).or_insert_with(|| format!("{}/ifood-ws-v3", w));
        }
        env.entry("IFOOD_REFRESH_URL".into()).or_insert_with(|| format!("{}/v2/access_tokens", IFOOD_API));
    }
    if args.iter().any(|a| a == FLOW_ENTRY) {
        let js = flow_ensure_installed(base_dir)?;
        for a in args.iter_mut().filter(|a| a.as_str() == FLOW_ENTRY) {
            *a = js.to_string_lossy().to_string();
        }
        if !rec.enc_token.is_empty() {
            // cópia de cookies da integração antiga: não é mais usada
            rec.enc_token.clear();
            changed = true;
        }
        env.insert("SOLAS_AI_DIR".into(), base_dir.to_string_lossy().to_string());
        env.insert("FLOW_FILES_DIR".into(), flow_files_dir(base_dir).to_string_lossy().to_string());
    }
    resolve_embedded_server(base_dir, &mut args, &mut env)?;
    Ok((entry.command.clone(), args, env, changed))
}

// ───────────────────────────── importação do AVORA (VPS) ─────────────────────────────

/// Traz as conexões e chaves de app do AVORA para o Solas.
/// `dump` = { keyHex, env: {AVORA_*}, rows: [{id, kind, account, status, secretB64, meta}] }
/// Retorna (importadas, ignoradas).
fn import_avora_dump(
    base_dir: &Path,
    catalog: &[McpCatalogEntry],
    saved: &mut HashMap<String, SavedConnection>,
    dump: &Value,
) -> Result<(Vec<String>, Vec<String>), String> {
    // 1. Chaves de app (Google/LinkedIn/Spotify/iFood client IDs…) → avora_env.json (DPAPI)
    if let Some(env) = dump["env"].as_object() {
        let path = base_dir.join("avora_env.json");
        let mut cur: HashMap<String, String> = std::fs::read_to_string(&path)
            .ok()
            .and_then(|r| serde_json::from_str(&r).ok())
            .unwrap_or_default();
        for (k, v) in env {
            if let Some(s) = v.as_str().filter(|s| !s.is_empty()) {
                cur.insert(k.clone(), dpapi_protect(s));
            }
        }
        let _ = std::fs::write(&path, serde_json::to_string_pretty(&cur).unwrap_or_default());
    }
    // 2. Abre o cofre AES-GCM do AVORA com a própria ponte
    let rows = dump["rows"].as_array().cloned().unwrap_or_default();
    let items: Vec<Value> = rows.iter().map(|r| json!({ "id": r["id"], "secretB64": r["secretB64"] })).collect();
    let opened = run_avora_bridge(base_dir, "open-vault", &json!({ "keyHex": dump["keyHex"], "items": items }))?;
    if opened["ok"].as_bool() != Some(true) {
        return Err(opened["error"].as_str().unwrap_or("Falha ao abrir o cofre do AVORA.").to_string());
    }
    let mut plain: HashMap<String, Value> = HashMap::new();
    for it in opened["items"].as_array().cloned().unwrap_or_default() {
        let id = it["id"].as_str().unwrap_or("").to_string();
        if let Some(b) = it["plainB64"].as_str() {
            if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(b) {
                if let Ok(v) = serde_json::from_slice::<Value>(&bytes) {
                    plain.insert(id, v);
                }
            }
        }
    }
    let (mut ok_list, mut skipped) = (Vec::new(), Vec::new());
    let now = now_secs();
    for r in rows {
        let id = r["id"].as_str().unwrap_or("").to_string();
        let mut kind = r["kind"].as_str().unwrap_or("").to_string();
        if kind.starts_with("mcp-local-") {
            kind = kind.trim_start_matches("mcp-local-").to_string();
        }
        let label = r["account"].as_str().unwrap_or("").to_string();
        let Some(entry) = catalog.iter().find(|e| e.kind == kind).cloned() else {
            skipped.push(format!("{} (sem conector equivalente)", kind));
            continue;
        };
        let Some(cred) = plain.get(&id) else {
            skipped.push(format!("{} (credencial ilegível)", kind));
            continue;
        };
        if entry.transport == "avora" {
            let mut acc = native_new_account(&label, cred);
            if r["status"].as_str() != Some("ok") {
                acc.status = "reconnect".into();
            }
            native_upsert_account(saved, &entry, acc, Vec::new());
        } else {
            let ex = &cred["extra"];
            let s = |v: &Value| v.as_str().unwrap_or("").to_string();
            // 0 = renova no primeiro uso (quando há refresh token), garantindo token fresco
            let expires_at = 0;
            let tools = r["meta"]["tools"]
                .as_array()
                .map(|_| parse_bridge_tools(&r["meta"]["tools"]))
                .unwrap_or_default();
            saved.insert(
                kind.clone(),
                SavedConnection {
                    kind: kind.clone(),
                    custom_entry: None,
                    enabled: true,
                    status: "ok".into(),
                    account: label,
                    server_name: r["meta"]["server"].as_str().unwrap_or(&entry.name).to_string(),
                    last_error: String::new(),
                    connected_at: now,
                    last_ok: now,
                    tools,
                    accounts: Vec::new(),
                    enc_token: dpapi_protect(&s(&cred["token"])),
                    enc_refresh: dpapi_protect(&s(&cred["refresh"])),
                    expires_at,
                    client_id: s(&ex["client_id"]),
                    enc_client_secret: dpapi_protect(&s(&ex["client_secret"])),
                    token_endpoint: s(&ex["token_endpoint"]),
                    resource: s(&ex["resource"]),
                    custom_url: if entry.transport == "http" { entry.url.clone() } else { String::new() },
                    custom_args: Vec::new(),
                    enc_env: HashMap::new(),
                    enc_headers: HashMap::new(),
                },
            );
        }
        if !ok_list.contains(&kind) {
            ok_list.push(kind);
        }
    }
    McpManager::save_locked(base_dir, saved);
    Ok((ok_list, skipped))
}

// ───────────────────────────── catálogo oficial curado ─────────────────────────────

fn http_oauth(
    kind: &str,
    name: &str,
    category: &str,
    url: &str,
    desc: &str,
) -> McpCatalogEntry {
    McpCatalogEntry {
        kind: kind.into(),
        name: name.into(),
        description: desc.into(),
        category: category.into(),
        transport: "http".into(),
        auth: "oauth".into(),
        supports_token_fallback: false,
        url: url.into(),
        token_header: "Authorization".into(),
        token_prefix: "Bearer ".into(),
        command: String::new(),
        args: Vec::new(),
        arg_prompt: None,
        env_fields: Vec::new(),
        help: format!(
            "Clique em Conectar para autorizar o {} direto em uma aba do Solas.",
            name
        ),
        help_url: String::new(),
        custom: false,
        via: String::new(),
        oauth_port: 0,
        apps: Vec::new(),
        pooled: false,
        ready: true,
    }
}

fn http_oauth_or_token(
    kind: &str,
    name: &str,
    category: &str,
    url: &str,
    desc: &str,
    help: &str,
    help_url: &str,
) -> McpCatalogEntry {
    let mut e = http_oauth(kind, name, category, url, desc);
    e.supports_token_fallback = true;
    e.help = help.into();
    e.help_url = help_url.into();
    e
}

fn http_open(
    kind: &str,
    name: &str,
    category: &str,
    url: &str,
    desc: &str,
    supports_token: bool,
    help: &str,
    help_url: &str,
) -> McpCatalogEntry {
    McpCatalogEntry {
        kind: kind.into(),
        name: name.into(),
        description: desc.into(),
        category: category.into(),
        transport: "http".into(),
        auth: "none".into(),
        supports_token_fallback: supports_token,
        url: url.into(),
        token_header: "Authorization".into(),
        token_prefix: "Bearer ".into(),
        command: String::new(),
        args: Vec::new(),
        arg_prompt: None,
        env_fields: Vec::new(),
        help: help.into(),
        help_url: help_url.into(),
        custom: false,
        via: String::new(),
        oauth_port: 0,
        apps: Vec::new(),
        pooled: false,
        ready: true,
    }
}

fn http_token(
    kind: &str,
    name: &str,
    category: &str,
    url: &str,
    desc: &str,
    help: &str,
    help_url: &str,
) -> McpCatalogEntry {
    McpCatalogEntry {
        kind: kind.into(),
        name: name.into(),
        description: desc.into(),
        category: category.into(),
        transport: "http".into(),
        auth: "token".into(),
        supports_token_fallback: false,
        url: url.into(),
        token_header: "Authorization".into(),
        token_prefix: "Bearer ".into(),
        command: String::new(),
        args: Vec::new(),
        arg_prompt: None,
        env_fields: Vec::new(),
        help: help.into(),
        help_url: help_url.into(),
        custom: false,
        via: String::new(),
        oauth_port: 0,
        apps: Vec::new(),
        pooled: false,
        ready: true,
    }
}

fn stdio_local(
    kind: &str,
    name: &str,
    category: &str,
    command: &str,
    args: &[&str],
    desc: &str,
    env_fields: Vec<McpEnvField>,
    arg_prompt: Option<McpEnvField>,
    help: &str,
    help_url: &str,
) -> McpCatalogEntry {
    let needs_input = !env_fields.is_empty() || arg_prompt.is_some();
    McpCatalogEntry {
        kind: kind.into(),
        name: name.into(),
        description: desc.into(),
        category: category.into(),
        transport: "stdio".into(),
        auth: if needs_input { "token" } else { "none" }.into(),
        supports_token_fallback: false,
        url: String::new(),
        token_header: String::new(),
        token_prefix: String::new(),
        command: command.into(),
        args: args.iter().map(|s| s.to_string()).collect(),
        arg_prompt,
        env_fields,
        help: help.into(),
        help_url: help_url.into(),
        custom: false,
        via: String::new(),
        oauth_port: 0,
        apps: Vec::new(),
        pooled: false,
        ready: true,
    }
}

pub fn builtin_catalog() -> Vec<McpCatalogEntry> {
    let mut list = vec![
        // WhatsApp Web da gaveta do Solas (src/wa_web.rs): ponte local, só com o Solas aberto e logado
        {
            let mut e = stdio_local(
                "whatsapp",
                "WhatsApp (Solas)",
                "Comunicação e agenda",
                "",
                &[],
                "Ler, buscar e responder suas conversas do WhatsApp do Solas. Todo envio pede a sua confirmação num cartão antes de sair.",
                vec![],
                None,
                "Usa o WhatsApp Web da gaveta do Solas (Ctrl+Shift+W, leia o QR code uma vez). Funciona só com o Solas aberto. Ative “Só leitura” nos detalhes para desligar o envio.",
                "",
            );
            e.transport = "whatsapp".into();
            e.auth = "none".into();
            e
        },
        // ── Pesquisa, Web & Docs ──
        http_open(
            "exa",
            "Exa",
            "Pesquisa e docs",
            "https://mcp.exa.ai/mcp",
            "Busca semântica na web e leitura de páginas feita para IA. Conecta em 1 clique sem login.",
            false,
            "Servidor MCP oficial aberto, sem necessidade de conta ou token.",
            "https://exa.ai",
        ),
        http_open(
            "context7",
            "Context7",
            "Pesquisa e docs",
            "https://mcp.context7.com/mcp",
            "Documentação oficial e exemplos atualizados de qualquer biblioteca ou framework.",
            true,
            "Funciona direto em 1 clique (ou cole uma Context7 API Key para limites maiores).",
            "https://context7.com/dashboard",
        ),
        http_open(
            "deepwiki",
            "DeepWiki",
            "Pesquisa e docs",
            "https://mcp.deepwiki.com/mcp",
            "Arquitetura, explicações e perguntas sobre qualquer repositório público do GitHub.",
            false,
            "Servidor aberto da Cognition/Devin, pronto em 1 clique.",
            "https://deepwiki.com",
        ),
        http_open(
            "huggingface",
            "Hugging Face",
            "Pesquisa e docs",
            "https://huggingface.co/mcp",
            "Modelos, datasets, Spaces e papers de IA diretamente nas conversas.",
            true,
            "Funciona aberto em 1 clique ou com seu token do Hugging Face (hf_...).",
            "https://huggingface.co/settings/tokens",
        ),
        http_oauth_or_token(
            "firecrawl",
            "Firecrawl",
            "Pesquisa e docs",
            "https://mcp.firecrawl.dev/v2/mcp",
            "Scraping profundo, crawl de sites inteiros e extração limpa em Markdown.",
            "Autorize no navegador ou cole sua API Key do Firecrawl (fc-...).",
            "https://www.firecrawl.dev/app/api-keys",
        ),
        http_token(
            "tavily",
            "Tavily",
            "Pesquisa e docs",
            "https://mcp.tavily.com/mcp",
            "Busca web em tempo real, extração de conteúdo e pesquisa profunda para agentes.",
            "Gere uma API Key gratuita em app.tavily.com e cole abaixo (tvly-...).",
            "https://app.tavily.com/home",
        ),
        stdio_local(
            "brave",
            "Brave Search",
            "Pesquisa e docs",
            "npx",
            &["-y", "@modelcontextprotocol/server-brave-search"],
            "Busca web, notícias e lugares locais pela API oficial do Brave Search.",
            vec![McpEnvField {
                key: "BRAVE_API_KEY".into(),
                label: "Brave API Key".into(),
                placeholder: "BSA...".into(),
                secret: true,
                optional: false,
            }],
            None,
            "Crie uma chave gratuita na Brave Search API e cole abaixo (usa npx localmente).",
            "https://brave.com/search/api/",
        ),
        stdio_local(
            "fetch",
            "Fetch Web",
            "Pesquisa e docs",
            "uvx",
            &["mcp-server-fetch"],
            "Baixa e converte páginas da web em Markdown limpo localmente via uvx.",
            vec![],
            None,
            "Executa localmente via uvx mcp-server-fetch sem precisar de conta.",
            "https://github.com/modelcontextprotocol/servers",
        ),

        // ── Tarefas e Projetos (AVORA) ──
        http_oauth(
            "clickup",
            "ClickUp",
            "Tarefas e projetos",
            "https://mcp.clickup.com/mcp",
            "Tarefas, listas, docs, comentários, chat e controle de tempo do seu workspace.",
        ),
        stdio_local(
            "trello", "Trello", "Tarefas e projetos", "node", &[TRELLO_ENTRY],
            "Buscar, criar e organizar quadros, listas, cartões, etiquetas, comentários e checklists pela API oficial.",
            vec![
                McpEnvField {
                    key: "TRELLO_API_KEY".into(), label: "Chave da API".into(),
                    placeholder: "API Key do Power-Up".into(), secret: false, optional: false,
                },
                McpEnvField {
                    key: "TRELLO_TOKEN".into(), label: "Token pessoal".into(),
                    placeholder: "Token autorizado pelo Trello".into(), secret: true, optional: false,
                },
            ],
            None,
            "Abra ou crie um Power-Up no Trello. Em API Key, gere e copie a chave. Na mesma página, clique em Token, autorize o Solas e cole o token aqui. Não use o segredo da aplicação. Requer Node.js 18+.",
            "https://trello.com/power-ups/admin",
        ),
        http_oauth(
            "notion",
            "Notion",
            "Tarefas e projetos",
            "https://mcp.notion.com/mcp",
            "Buscar, ler, criar e editar páginas e bancos de dados do Notion.",
        ),
        http_oauth(
            "linear",
            "Linear",
            "Tarefas e projetos",
            "https://mcp.linear.app/mcp",
            "Issues, projetos, ciclos, roadmaps e comentários de engenharia.",
        ),
        http_oauth(
            "asana",
            "Asana",
            "Tarefas e projetos",
            "https://mcp.asana.com/mcp",
            "Projetos, tarefas, prazos, responsáveis e comentários.",
        ),
        http_oauth(
            "monday",
            "monday.com",
            "Tarefas e projetos",
            "https://mcp.monday.com/mcp",
            "Quadros, itens, colunas, automações e atualizações.",
        ),
        http_oauth(
            "atlassian",
            "Jira e Confluence",
            "Tarefas e projetos",
            "https://mcp.atlassian.com/v1/mcp",
            "Issues, sprints do Jira e documentação de páginas no Confluence.",
        ),
        http_oauth(
            "todoist",
            "Todoist",
            "Tarefas e projetos",
            "https://ai.todoist.net/mcp",
            "Tarefas pessoais, projetos, etiquetas e prazos.",
        ),
        http_oauth(
            "airtable",
            "Airtable",
            "Tarefas e projetos",
            "https://mcp.airtable.com/mcp",
            "Bases, tabelas, views e registros estruturados.",
        ),
        http_oauth(
            "miro",
            "Miro",
            "Tarefas e projetos",
            "https://mcp.miro.com/",
            "Quadros colaborativos, post-its, fluxos e diagramas.",
        ),

        // ── Sites e Desenvolvimento (AVORA + extras) ──
        http_token(
            "github",
            "GitHub",
            "Sites e desenvolvimento",
            "https://api.githubcopilot.com/mcp/",
            "Repositórios, push de commits locais com binários, issues, pull requests, releases e GitHub Actions.",
            "Crie um Fine-grained Personal Access Token (github_pat_...) com permissão nos repositórios desejados (Contents, Issues, Pull requests, Actions).",
            "https://github.com/settings/personal-access-tokens/new",
        ),
        http_oauth(
            "gitlab",
            "GitLab",
            "Sites e desenvolvimento",
            "https://gitlab.com/api/v4/mcp",
            "Repositórios, issues, pipelines e merge requests no GitLab.",
        ),
        http_oauth(
            "supabase",
            "Supabase",
            "Sites e desenvolvimento",
            "https://mcp.supabase.com/mcp",
            "Bancos Postgres, tabelas, SQL, Edge Functions, logs e advisors.",
        ),
        http_oauth(
            "vercel",
            "Vercel",
            "Sites e desenvolvimento",
            "https://mcp.vercel.com",
            "Projetos, deploys, domínios, variáveis e logs de produção.",
        ),
        http_oauth(
            "netlify",
            "Netlify",
            "Sites e desenvolvimento",
            "https://netlify-mcp.netlify.app/mcp",
            "Sites, deploys, edge functions e formulários.",
        ),
        http_oauth_or_token(
            "cloudflare",
            "Cloudflare",
            "Sites e desenvolvimento",
            "https://mcp.cloudflare.com/mcp",
            "Workers, DNS, KV, D1, R2, Zero Trust e documentação Cloudflare.",
            "Entre com sua conta Cloudflare ou cole um API Token.",
            "https://dash.cloudflare.com/profile/api-tokens",
        ),
        http_oauth(
            "hostinger",
            "Hostinger",
            "Sites e desenvolvimento",
            "https://mcp.hostinger.com",
            "Hospedagem, domínios, zonas DNS e servidores VPS.",
        ),
        http_oauth_or_token(
            "neon",
            "Neon",
            "Sites e desenvolvimento",
            "https://mcp.neon.tech/mcp",
            "Bancos Postgres serverless, branches, migrações e queries SQL.",
            "Autorize no navegador ou cole uma Neon API Key.",
            "https://console.neon.tech/app/settings/api-keys",
        ),
        http_oauth(
            "sentry",
            "Sentry",
            "Sites e desenvolvimento",
            "https://mcp.sentry.dev/mcp",
            "Monitoramento de erros, stack traces e performance dos seus apps.",
        ),
        http_oauth(
            "posthog",
            "PostHog",
            "Sites e desenvolvimento",
            "https://mcp.posthog.com/mcp",
            "Analytics de produto, funis, eventos, experimentos e feature flags.",
        ),
        http_oauth(
            "prisma",
            "Prisma",
            "Sites e desenvolvimento",
            "https://mcp.prisma.io/mcp",
            "Bancos Prisma Postgres, schemas e consultas.",
        ),
        http_oauth(
            "clickhouse",
            "ClickHouse Cloud",
            "Sites e desenvolvimento",
            "https://mcp.clickhouse.cloud/mcp",
            "Consultas analíticas ultrarrápidas nos seus clusters ClickHouse.",
        ),
        http_token(
            "render",
            "Render",
            "Sites e desenvolvimento",
            "https://mcp.render.com/mcp",
            "Serviços web, bancos de dados, métricas, deploys e logs no Render.",
            "Gere uma API Key em Render → Account Settings → API Keys e cole abaixo.",
            "https://dashboard.render.com/u/settings#api-keys",
        ),
        stdio_local(
            "playwright",
            "Playwright",
            "Sites e desenvolvimento",
            "npx",
            &["-y", "@playwright/mcp@latest"],
            "Automação real de navegador, cliques, formulários, screenshots e testes E2E.",
            vec![],
            None,
            "Executa o servidor oficial @playwright/mcp localmente via npx.",
            "https://github.com/microsoft/playwright-mcp",
        ),
        stdio_local(
            "chrome-devtools",
            "Chrome DevTools",
            "Sites e desenvolvimento",
            "npx",
            &["-y", "chrome-devtools-mcp@latest"],
            "Depuração profunda no Chrome: console, rede, DOM, traces e performance.",
            vec![],
            None,
            "Executa o servidor oficial chrome-devtools-mcp localmente via npx.",
            "https://github.com/ChromeDevTools/chrome-devtools-mcp",
        ),
        stdio_local(
            "firebase",
            "Firebase",
            "Sites e desenvolvimento",
            "npx",
            &["-y", "firebase-tools@latest", "mcp"],
            "Firestore, Authentication, Storage, Hosting e Cloud Functions do Firebase.",
            vec![],
            None,
            "Usa a sessão autenticada da Firebase CLI local via npx firebase-tools mcp.",
            "https://firebase.google.com/docs/cli/mcp-server",
        ),
        stdio_local(
            "postgres",
            "PostgreSQL",
            "Sites e desenvolvimento",
            "npx",
            &["-y", "@modelcontextprotocol/server-postgres"],
            "Inspeção de tabelas, schemas e consultas SQL em qualquer banco PostgreSQL.",
            vec![],
            Some(McpEnvField {
                key: "POSTGRES_URL".into(),
                label: "Connection URL do PostgreSQL".into(),
                placeholder: "postgresql://user:pass@localhost:5432/mydb".into(),
                secret: true,
                optional: false,
            }),
            "Cole a URL de conexão Postgres (passada localmente ao servidor oficial MCP).",
            "https://github.com/modelcontextprotocol/servers",
        ),

        // ── Design, Voz e Conteúdo (AVORA + Figma + ElevenLabs) ──
        http_oauth_or_token(
            "figma",
            "Figma",
            "Design e conteúdo",
            "https://mcp.figma.com/mcp",
            "Inspecionar frames, componentes, tokens e transformar designs em código.",
            "Autorize sua conta Figma no navegador ou cole um Personal Access Token.",
            "https://www.figma.com/developers/api#access-tokens",
        ),
        http_oauth(
            "canva",
            "Canva",
            "Design e conteúdo",
            "https://mcp.canva.com/mcp",
            "Criar, buscar, redimensionar e exportar designs do Canva.",
        ),
        http_oauth(
            "gamma",
            "Gamma",
            "Design e conteúdo",
            "https://mcp.gamma.app/mcp",
            "Gerar apresentações, documentos visuais e páginas web.",
        ),
        http_oauth(
            "webflow",
            "Webflow",
            "Design e conteúdo",
            "https://mcp.webflow.com/mcp",
            "Sites, páginas, assets e coleções do CMS no Webflow.",
        ),
        http_oauth(
            "wix",
            "Wix",
            "Design e conteúdo",
            "https://mcp.wix.com/mcp",
            "Site, loja virtual, reservas e gestão de conteúdo no Wix.",
        ),
        http_oauth(
            "wordpress",
            "WordPress.com",
            "Design e conteúdo",
            "https://public-api.wordpress.com/wpcom/v2/mcp/v1",
            "Posts, páginas, mídia e comentários dos seus sites WordPress.",
        ),
        http_oauth_or_token(
            "elevenlabs",
            "ElevenLabs",
            "Design e conteúdo",
            "https://api.elevenlabs.io/v1/mcp",
            "TTS (v2/v3/v4), diálogo, efeitos sonoros, música, mudar/isolar voz, transcrição, dublagem, criar/clonar vozes e MCP ElevenLabs.",
            "Autorize com sua conta ElevenLabs ou cole uma API Key (xi-api-key).",
            "https://elevenlabs.io/app/developers/api-keys",
        ),

        // ── Automação, Scraping e Mercados (AVORA + n8n + Polymarket) ──
        http_oauth_or_token(
            "apify",
            "Apify",
            "Automação e dados",
            "https://mcp.apify.com",
            "Robôs (Actors) de scraping para Instagram, TikTok, Google Maps, Mercado Livre, Shopee, AliExpress e web.",
            "Entre com sua conta Apify ou cole seu Personal API Token em Settings → Integrations.",
            "https://console.apify.com/settings/integrations",
        ),
        http_oauth(
            "zapier",
            "Zapier",
            "Automação e dados",
            "https://mcp.zapier.com/api/mcp/mcp",
            "Milhares de ações e integrações dos apps conectados na sua conta Zapier.",
        ),
        http_oauth(
            "make",
            "Make",
            "Automação e dados",
            "https://mcp.make.com",
            "Executar e gerenciar cenários de automação no Make.",
        ),
        {
            let mut e = stdio_local(
                "ifood",
                "iFood",
                "Compras e mapas",
                "node",
                &[IFOOD_ENTRY],
                "Restaurantes e mercados perto de você: busca, cardápios, avaliações, carrinho, cupons, fidelidade e seus pedidos.",
                vec![],
                None,
                "Entre com o e-mail ou celular da sua conta iFood e o código de 6 dígitos (e-mail, SMS ou WhatsApp). O Solas instala o servidor AriOliv/ifood-mcp na primeira conexão (precisa de Git e Node.js 20+).",
                "https://github.com/AriOliv/ifood-mcp",
            );
            e.auth = "otp".into();
            e
        },
        {
            let mut e = stdio_local(
                "googleflow",
                "Google Flow",
                "Design e conteúdo",
                "node",
                &[FLOW_ENTRY],
                "Imagens com Nano Banana e vídeos com Veo 3.1 no Google Flow, usando a sua assinatura Google AI Pro. Os arquivos vêm para o seu PC.",
                vec![],
                None,
                "Abra o Flow numa aba do Solas, entre na sua conta Google AI Pro e clique em “Já entrei”. O Solas usa essa mesma sessão numa página invisível: nenhum outro navegador é aberto (precisa do Node.js). Imagens são grátis; vídeos gastam seus créditos do Flow.",
                "https://flow.google.com/",
            );
            e.auth = "browser".into();
            e
        },
        {
            let opt = |key: &str, label: &str, ph: &str, secret: bool| McpEnvField {
                key: key.into(),
                label: label.into(),
                placeholder: ph.into(),
                secret,
                optional: true,
            };
            let mut e = stdio_local(
                "rastreio",
                "Rastreio de Encomendas",
                "Compras e mapas",
                "node",
                &[RASTREIO_ENTRY],
                "Rastreador unificado: Correios, AliExpress/Cainiao, Shopee, Jadlog, Loggi, J&T e 2.000+ transportadoras numa linha do tempo só, com lista de encomendas acompanhadas.",
                vec![
                    opt("TRACK17_API_KEY", "Chave da API 17TRACK", "opcional, grátis em api.17track.net", true),
                    opt("CORREIOS_USUARIO", "Usuário Meu Correios", "opcional, API oficial", false),
                    opt("CORREIOS_CODIGO_ACESSO", "Código de acesso à API dos Correios", "opcional", true),
                ],
                None,
                "Funciona sem nada (Cainiao). Com a chave grátis da 17TRACK cobre Correios, Shopee e 2.000+ transportadoras; com a API dos Correios (Meu Correios › Acesso a APIs) os eventos vêm direto da fonte. Precisa do Node.js.",
                "https://api.17track.net",
            );
            e.auth = "none".into();
            e
        },
        stdio_local(
            "polymarket",
            "Polymarket",
            "Automação e dados",
            "uvx",
            &["polymarket-mcp"],
            "Mercados de previsão ao vivo, probabilidades, liquidez e eventos globais.",
            vec![],
            None,
            "Executa o servidor polymarket-mcp localmente via uvx (leitura de mercados ao vivo sem chave).",
            "https://polymarket.com",
        ),

        stdio_local(
            "x",
            "X (Twitter)",
            "Comunicação e agenda",
            "npx",
            &["-y", "-p", "x-agent-sdk@0.2.3", "x-agent-mcp"],
            "Postar, responder, curtir, repostar, buscar, ler timelines, perfis, threads e DMs no X.",
            vec![
                McpEnvField {
                    key: "AUTH_TOKEN".into(),
                    label: "auth_token".into(),
                    placeholder: "cookie auth_token de x.com".into(),
                    secret: true,
                    optional: false,
                },
                McpEnvField {
                    key: "CT0".into(),
                    label: "ct0".into(),
                    placeholder: "cookie ct0 de x.com".into(),
                    secret: true,
                    optional: false,
                },
            ],
            None,
            "Não oficial (alarok/x-agent-sdk): usa os cookies da sua sessão em x.com, sem API paga. Com x.com logado, abra F12 › Application › Cookies › https://x.com e copie auth_token e ct0. Risco: o X pode limitar ou suspender a conta por automação.",
            "https://github.com/alarok/x-agent-sdk",
        ),

        // ── Comunicação, Reuniões e Agenda (AVORA + Slack + Discord) ──
        http_oauth_or_token(
            "slack",
            "Slack",
            "Comunicação e agenda",
            "https://mcp.slack.com/mcp",
            "Canais, busca no histórico, threads, mensagens e canvases do workspace.",
            "Entre no Slack ou cole um User/Bot OAuth Token (xoxp-... / xoxb-...).",
            "https://api.slack.com/apps",
        ),
        stdio_local(
            "discord",
            "Discord",
            "Comunicação e agenda",
            "npx",
            &["-y", "mcp-discord"],
            "Ler servidores, canais de texto e enviar mensagens pelo seu bot do Discord.",
            vec![McpEnvField {
                key: "DISCORD_TOKEN".into(),
                label: "Token do Bot do Discord".into(),
                placeholder: "MTI...".into(),
                secret: true,
                optional: false,
            }],
            None,
            "Em discord.com/developers/applications → Bot → copie o token e habilite Message Content Intent.",
            "https://discord.com/developers/applications",
        ),
        http_oauth(
            "cal",
            "Cal.com",
            "Comunicação e agenda",
            "https://mcp.cal.com/mcp",
            "Agendamentos, tipos de evento e disponibilidade de horários.",
        ),
        http_oauth(
            "granola",
            "Granola",
            "Comunicação e agenda",
            "https://mcp.granola.ai/mcp",
            "Notas inteligentes e transcrições das suas reuniões.",
        ),
        http_oauth(
            "fireflies",
            "Fireflies",
            "Comunicação e agenda",
            "https://api.fireflies.ai/mcp",
            "Gravações, transcrições, action items e resumos de reuniões.",
        ),
        http_oauth(
            "tldv",
            "tl;dv",
            "Comunicação e agenda",
            "https://mcp.tldv.io/mcp",
            "Reuniões gravadas, transcrições e clipes de destaque.",
        ),

        // ── Vendas, Marketing e CRM (AVORA + HubSpot) ──
        http_oauth(
            "hubspot",
            "HubSpot",
            "Vendas e marketing",
            "https://mcp.hubspot.com",
            "CRM completo: contatos, empresas, negócios, pipeline e notas.",
        ),
        http_oauth(
            "attio",
            "Attio",
            "Vendas e marketing",
            "https://mcp.attio.com/mcp",
            "CRM flexível: pessoas, empresas, listas e negócios.",
        ),
        http_oauth(
            "intercom",
            "Intercom",
            "Vendas e marketing",
            "https://mcp.intercom.com/mcp",
            "Conversas com clientes, contatos e base de artigos de ajuda.",
        ),
        http_oauth(
            "brevo",
            "Brevo",
            "Vendas e marketing",
            "https://mcp.brevo.com/v1/brevo/mcp",
            "Contatos, listas e campanhas de e-mail marketing e SMS.",
        ),
        http_oauth(
            "semrush",
            "Semrush",
            "Vendas e marketing",
            "https://mcp.semrush.com/v1/mcp",
            "SEO, volume de palavras-chave e análise de concorrentes.",
        ),
        http_oauth(
            "ahrefs",
            "Ahrefs",
            "Vendas e marketing",
            "https://api.ahrefs.com/mcp/mcp",
            "Backlinks, palavras-chave, autoridade de domínio e tráfego orgânico.",
        ),
        http_oauth(
            "jotform",
            "Jotform",
            "Vendas e marketing",
            "https://mcp.jotform.com/",
            "Formulários, submissões e respostas coletadas.",
        ),

        // ── Pagamentos (AVORA) ──
        http_oauth(
            "mercadopago",
            "Mercado Pago",
            "Pagamentos",
            "https://mcp.mercadopago.com/mcp",
            "Pagamentos, Pix, links de cobrança, pedidos e relatórios.",
        ),
        http_oauth(
            "stripe",
            "Stripe",
            "Pagamentos",
            "https://mcp.stripe.com",
            "Clientes, cobranças, assinaturas, faturas e links de pagamento.",
        ),
        http_oauth(
            "paypal",
            "PayPal",
            "Pagamentos",
            "https://mcp.paypal.com/mcp",
            "Faturas, pedidos, reembolsos e histórico de transações.",
        ),
        http_oauth(
            "square",
            "Square",
            "Pagamentos",
            "https://mcp.squareup.com/mcp",
            "Vendas, catálogo de produtos, estoque e clientes.",
        ),

        // ── Arquivos, Notas e Memória (AVORA + extras locais) ──
        http_oauth(
            "dropbox",
            "Dropbox",
            "Arquivos e memória",
            "https://mcp.dropbox.com/mcp",
            "Buscar, ler, organizar e compartilhar arquivos na nuvem.",
        ),
        http_oauth(
            "mem",
            "Mem",
            "Arquivos e memória",
            "https://mcp.mem.ai/mcp",
            "Suas notas rápidas, conhecimento salvo e coleções.",
        ),
        http_oauth(
            "raindrop",
            "Raindrop.io",
            "Arquivos e memória",
            "https://api.raindrop.io/rest/v2/ai/mcp",
            "Favoritos, links salvos, tags e coleções da web.",
        ),
        stdio_local(
            "memory",
            "Memory Graph",
            "Arquivos e memória",
            "npx",
            &["-y", "@modelcontextprotocol/server-memory"],
            "Memória persistente em grafo de conhecimento compartilhada entre sessões.",
            vec![],
            None,
            "Executa localmente via @modelcontextprotocol/server-memory sem precisar de conta.",
            "https://github.com/modelcontextprotocol/servers",
        ),
        stdio_local(
            "sequential-thinking",
            "Sequential Thinking",
            "Arquivos e memória",
            "npx",
            &["-y", "@modelcontextprotocol/server-sequential-thinking"],
            "Raciocínio estruturado passo a passo com revisão e ramificação de hipóteses.",
            vec![],
            None,
            "Executa localmente via @modelcontextprotocol/server-sequential-thinking.",
            "https://github.com/modelcontextprotocol/servers",
        ),
    ];

    // Ajustes finos de headers customizados quando o provedor exige header específico
    for item in &mut list {
        if item.kind == "context7" {
            item.token_header = "CONTEXT7_API_KEY".into();
            item.token_prefix = String::new();
        }
    }
    list
}

// ───────────────────────────── helpers HTTP & MCP ─────────────────────────────

#[derive(Debug)]
enum ProbeErr {
    Unauthorized { www_auth: String },
    Other(String),
}

struct ProbeOk {
    server_name: String,
    tools: Vec<McpToolInfo>,
}

fn parse_sse_rpc_result(body: &str, want_id: u64) -> Option<Value> {
    let mut data_lines: Vec<&str> = Vec::new();
    let flush = |lines: &mut Vec<&str>| -> Option<Value> {
        if lines.is_empty() {
            return None;
        }
        let joined = lines.join("\n");
        lines.clear();
        let v: Value = serde_json::from_str(&joined).ok()?;
        let id_ok = v["id"].as_u64() == Some(want_id)
            || v["id"].as_str().and_then(|s| s.parse::<u64>().ok()) == Some(want_id);
        if id_ok && v["method"].is_null() {
            return Some(v);
        }
        None
    };

    for raw in body.lines() {
        let line = raw.trim_end_matches('\r');
        if line.is_empty() {
            if let Some(found) = flush(&mut data_lines) {
                return Some(found);
            }
        } else if let Some(rest) = line.strip_prefix("data:") {
            data_lines.push(rest.strip_prefix(' ').unwrap_or(rest));
        }
    }
    flush(&mut data_lines)
}

fn mcp_http_rpc(
    agent: &ureq::Agent,
    url: &str,
    headers: &[(String, String)],
    session: &mut Option<String>,
    protocol_version: Option<&str>,
    id: Option<u64>,
    method: &str,
    params: Option<Value>,
) -> Result<Option<Value>, ProbeErr> {
    let mut payload = json!({
        "jsonrpc": "2.0",
        "method": method,
    });
    if let Some(i) = id {
        payload["id"] = json!(i);
    }
    if let Some(p) = params {
        payload["params"] = p;
    }

    let mut req = agent
        .post(url)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json, text/event-stream")
        .set("User-Agent", "Solas/1.0");

    if let Some(ref sid) = session {
        req = req.set("Mcp-Session-Id", sid);
    }
    if let Some(pv) = protocol_version {
        if method != "initialize" {
            req = req.set("MCP-Protocol-Version", pv);
        }
    }
    for (k, v) in headers {
        if !k.is_empty() && !v.is_empty() {
            req = req.set(k, v);
        }
    }

    let body_str = payload.to_string();
    match req.send_string(&body_str) {
        Ok(resp) => {
            if method == "initialize" {
                if let Some(s) = resp.header("Mcp-Session-Id") {
                    if !s.is_empty() {
                        *session = Some(s.to_string());
                    }
                }
            }
            if id.is_none() {
                return Ok(None);
            }
            let ct = resp
                .header("Content-Type")
                .unwrap_or("")
                .to_ascii_lowercase();
            let text = resp
                .into_string()
                .map_err(|e| ProbeErr::Other(format!("Falha ao ler resposta MCP: {}", e)))?;
            let msg = if ct.starts_with("text/event-stream") {
                parse_sse_rpc_result(&text, id.unwrap()).ok_or_else(|| {
                    ProbeErr::Other("Resposta SSE do servidor MCP sem resultado JSON-RPC.".into())
                })?
            } else {
                serde_json::from_str::<Value>(&text)
                    .map_err(|_| ProbeErr::Other(format!("Resposta MCP inválida: {}", truncate_str(&text, 160))))?
            };
            if let Some(err) = msg.get("error").filter(|e| !e.is_null()) {
                let m = err["message"].as_str().unwrap_or("Erro JSON-RPC");
                return Err(ProbeErr::Other(m.to_string()));
            }
            Ok(Some(msg["result"].clone()))
        }
        Err(ureq::Error::Status(code, resp)) => {
            let www = resp.header("WWW-Authenticate").unwrap_or("").to_string();
            let body = resp.into_string().unwrap_or_default();
            if code == 401 || code == 403 {
                return Err(ProbeErr::Unauthorized { www_auth: www });
            }
            Err(ProbeErr::Other(format!(
                "HTTP {}: {}",
                code,
                truncate_str(body.trim(), 180)
            )))
        }
        Err(e) => Err(ProbeErr::Other(format!("Falha de rede: {}", e))),
    }
}

fn parse_tool_list(arr: &[Value]) -> Vec<McpToolInfo> {
    let mut out = Vec::with_capacity(arr.len());
    for item in arr {
        let name = item["name"].as_str().unwrap_or("").trim().to_string();
        if name.is_empty() {
            continue;
        }
        let ann = &item["annotations"];
        let title = item["title"]
            .as_str()
            .or_else(|| ann["title"].as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let description = item["description"]
            .as_str()
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let low = name.to_ascii_lowercase();
        let read_only = ann["readOnlyHint"].as_bool().unwrap_or_else(|| {
            low.starts_with("get_")
                || low.starts_with("list_")
                || low.starts_with("search_")
                || low.starts_with("read_")
                || low.starts_with("fetch_")
                || low.starts_with("find_")
                || low.starts_with("query_")
        });
        let destructive = ann["destructiveHint"].as_bool().unwrap_or_else(|| {
            low.contains("delete")
                || low.contains("remove")
                || low.contains("destroy")
                || low.contains("drop_")
                || low.contains("purge")
        });
        let mut schema = item.get("inputSchema").cloned().unwrap_or(Value::Null);
        if let Some(obj) = schema.as_object_mut() {
            obj.remove("$schema");
        }
        out.push(McpToolInfo {
            name,
            title,
            description: truncate_str(&description, 220),
            read_only,
            destructive,
            input_schema: schema,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn http_probe_mcp(url: &str, headers: &[(String, String)]) -> Result<ProbeOk, ProbeErr> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(20))
        .timeout_write(Duration::from_secs(10))
        .build();

    let mut session: Option<String> = None;
    let init_res = mcp_http_rpc(
        &agent,
        url,
        headers,
        &mut session,
        None,
        Some(1),
        "initialize",
        Some(json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": { "name": "solas", "title": "Solas Browser", "version": "1.0" }
        })),
    )?
    .unwrap_or_default();

    let proto = init_res["protocolVersion"]
        .as_str()
        .unwrap_or(MCP_PROTOCOL_VERSION)
        .to_string();
    let server_name = init_res["serverInfo"]["title"]
        .as_str()
        .or_else(|| init_res["serverInfo"]["name"].as_str())
        .unwrap_or("")
        .trim()
        .to_string();

    let _ = mcp_http_rpc(
        &agent,
        url,
        headers,
        &mut session,
        Some(&proto),
        None,
        "notifications/initialized",
        None,
    );

    let mut tools = Vec::new();
    let mut cursor = String::new();
    for page in 0..8u64 {
        let params = if cursor.is_empty() {
            None
        } else {
            Some(json!({ "cursor": cursor }))
        };
        let res = mcp_http_rpc(
            &agent,
            url,
            headers,
            &mut session,
            Some(&proto),
            Some(2 + page),
            "tools/list",
            params,
        )?
        .unwrap_or_default();
        if let Some(arr) = res["tools"].as_array() {
            tools.extend(parse_tool_list(arr));
        }
        match res["nextCursor"].as_str() {
            Some(nc) if !nc.is_empty() => cursor = nc.to_string(),
            _ => break,
        }
    }

    Ok(ProbeOk { server_name, tools })
}

// ───────────────────────────── Stdio MCP prober ─────────────────────────────

/// `StudioMCP.exe` mora dentro de `Roblox\Versions\version-<hash>` e muda a cada update do Studio.
/// Usa a pasta da versão instalada mais recente (a que tem `RobloxStudioBeta.exe`).
pub fn current_studio_mcp_exe() -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Roblox").join("Versions");
    std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|d| d.join("StudioMCP.exe").is_file())
        .max_by_key(|d| {
            (
                d.join("RobloxStudioBeta.exe").is_file(),
                std::fs::metadata(d.join("RobloxStudioBeta.exe"))
                    .or_else(|_| std::fs::metadata(d.join("StudioMCP.exe")))
                    .and_then(|m| m.modified())
                    .ok(),
            )
        })
        .map(|d| d.join("StudioMCP.exe"))
}

/// `uvx` do Solas: usa o do usuário se houver; senão baixa o uv oficial (Astral) uma única vez.
fn ensure_uvx() -> Result<PathBuf, String> {
    static LOCK: Mutex<()> = Mutex::new(());
    let _g = LOCK.lock().unwrap_or_else(|p| p.into_inner());
    // instalador oficial: fica aqui mesmo quando o PATH do Solas ainda é o antigo
    if let Some(home) = std::env::var_os("USERPROFILE") {
        let p = PathBuf::from(home).join(".local").join("bin").join("uvx.exe");
        if p.is_file() {
            return Ok(p);
        }
    }
    let base = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA não definido")?;
    let dir = PathBuf::from(base).join("Solas").join("data").join("ai").join("tools").join("uv");
    let exe = dir.join("uvx.exe");
    if exe.is_file() && dir.join("uv.exe").is_file() {
        return Ok(exe);
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x86_64" };
    let zip = dir.join("uv.zip");
    super::stt::download(
        &format!("https://github.com/astral-sh/uv/releases/latest/download/uv-{arch}-pc-windows-msvc.zip"),
        &zip,
        "uv",
        &|_, _| {},
    )?;
    // tar do Windows (bsdtar) abre .zip; o do Git, que pode vir antes no PATH, não
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into())).join("System32").join("tar.exe");
    let st = Command::new(tar).arg("-xf").arg(&zip).arg("-C").arg(&dir).creation_flags(CREATE_NO_WINDOW).status();
    let _ = std::fs::remove_file(&zip);
    if st.is_ok_and(|s| s.success()) && exe.is_file() {
        Ok(exe)
    } else {
        Err("não consegui extrair o uv".into())
    }
}

fn resolve_stdio_command(command: &str, args: &[String]) -> (String, Vec<String>) {
    let trimmed = command.trim();
    if trimmed.to_ascii_lowercase().ends_with("studiomcp.exe") {
        if let Some(cur) = current_studio_mcp_exe() {
            return (cur.to_string_lossy().into_owned(), args.to_vec());
        }
    }
    // Em Windows, comandos como npx/npm/pnpm/yarn normalmente são .cmd — usar cmd.exe /c evita ENOENT
    let resolved = if Path::new(trimmed).is_file() {
        trimmed.to_string()
    } else if let Ok(out) = Command::new("where.exe")
        .arg(trimmed)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout);
            let lines: Vec<String> = s
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect();
            // Prefere .exe se existir, senão .cmd/.bat, senão primeiro resultado
            lines
                .iter()
                .find(|l| l.to_ascii_lowercase().ends_with(".exe"))
                .or_else(|| {
                    lines.iter().find(|l| {
                        let lo = l.to_ascii_lowercase();
                        lo.ends_with(".cmd") || lo.ends_with(".bat")
                    })
                })
                .or_else(|| lines.first())
                .cloned()
                .unwrap_or_else(|| trimmed.to_string())
        } else {
            trimmed.to_string()
        }
    } else {
        trimmed.to_string()
    };

    let resolved = if resolved == trimmed && matches!(trimmed.to_ascii_lowercase().as_str(), "uvx" | "uvx.exe") {
        ensure_uvx().map(|p| p.to_string_lossy().into_owned()).unwrap_or(resolved)
    } else {
        resolved
    };

    let lo = resolved.to_ascii_lowercase();
    if lo.ends_with(".cmd") || lo.ends_with(".bat") {
        let mut full = vec!["/c".to_string(), resolved];
        full.extend(args.iter().cloned());
        ("cmd.exe".to_string(), full)
    } else {
        (resolved, args.to_vec())
    }
}

/// Pasta do cache do npx citada num erro de módulo ausente (instalação interrompida no meio).
fn broken_npx_dir(stderr: &str) -> Option<PathBuf> {
    if !stderr.contains("MODULE_NOT_FOUND") && !stderr.contains("Cannot find module") {
        return None;
    }
    // o Node imprime o caminho às vezes com as barras escapadas
    let text = stderr.replace("\\\\", "\\");
    let mark = "\\npm-cache\\_npx\\";
    let at = text.find(mark)?;
    let start = text[..at].rfind(['\'', '"', '\n', '(']).map_or(0, |i| i + 1);
    let from = text[start..at].find(":\\").map_or(start, |i| start + i.saturating_sub(1));
    let hash: String = text[at + mark.len()..].chars().take_while(|c| c.is_ascii_hexdigit()).collect();
    (hash.len() >= 12).then(|| PathBuf::from(format!("{}{}{}", &text[from..at], mark, hash)))
}

/// Última linha útil do stderr, para o erro dizer o motivo real.
fn stderr_reason(stderr: &str) -> String {
    let lines: Vec<&str> = stderr.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let pick = lines
        .iter()
        .rev()
        .find(|l| l.contains("Error:") || l.contains("error:") || l.starts_with("npm error"))
        .or(lines.last());
    pick.map(|l| truncate_str(l, 220)).unwrap_or_default()
}

fn stdio_probe_mcp(
    command: &str,
    args: &[String],
    env: &HashMap<String, String>,
) -> Result<ProbeOk, String> {
    let mut stderr = String::new();
    let first = stdio_probe_once(command, args, env, &mut stderr);
    if first.is_err() {
        // Cache do npx corrompido: apaga só esse pacote e baixa de novo, uma vez.
        if let Some(dir) = broken_npx_dir(&stderr).filter(|d| d.is_dir()) {
            if std::fs::remove_dir_all(&dir).is_ok() {
                return stdio_probe_once(command, args, env, &mut String::new());
            }
        }
    }
    first
}

fn stdio_probe_once(
    command: &str,
    args: &[String],
    env: &HashMap<String, String>,
    stderr_out: &mut String,
) -> Result<ProbeOk, String> {
    let (bin, final_args) = resolve_stdio_command(command, args);
    let mut cmd = Command::new(&bin);
    cmd.args(&final_args)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        if !k.is_empty() {
            cmd.env(k, v);
        }
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| match (e.kind(), command.trim()) {
            (std::io::ErrorKind::NotFound, "npx" | "node") => "Este conector precisa do Node.js. Instale em nodejs.org e tente de novo.".to_string(),
            (std::io::ErrorKind::NotFound, "uvx") => "Não consegui baixar o uv, que este conector usa. Confira a internet e tente de novo.".to_string(),
            _ => format!("Não consegui iniciar '{}': {}", command, e),
        })?;
    let pid = child.id();

    // Lê o stderr sempre: cheio, ele trava o servidor; e é nele que está o motivo da falha.
    let err_buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let err_thread = child.stderr.take().map(|mut e| {
        let buf = err_buf.clone();
        std::thread::spawn(move || {
            let mut b = [0u8; 4096];
            while let Ok(n) = e.read(&mut b) {
                if n == 0 {
                    break;
                }
                if let Ok(mut v) = buf.lock() {
                    v.extend_from_slice(&b[..n]);
                    let extra = v.len().saturating_sub(64 << 10);
                    v.drain(..extra);
                }
            }
        })
    });

    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "Falha ao abrir stdin do servidor MCP.".to_string())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "Falha ao abrir stdout do servidor MCP.".to_string())?;

    // Watchdog: npx/uvx baixam o pacote na primeira vez (o do Firebase leva ~1 min), e matar a
    // instalação no meio corrompe o cache. Os demais respondem em segundos.
    let limit_s: u64 = if matches!(command.trim(), "npx" | "uvx") { 240 } else { 30 };
    let timed_out = Arc::new(AtomicBool::new(false));
    let timed_c = timed_out.clone();
    let done_flag = Arc::new(AtomicBool::new(false));
    let done_c = done_flag.clone();
    std::thread::spawn(move || {
        for _ in 0..limit_s * 10 {
            if done_c.load(Ordering::Relaxed) {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if !done_c.load(Ordering::Relaxed) {
            timed_c.store(true, Ordering::Relaxed);
            kill_process_tree(pid);
        }
    });

    let init_msg = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "capabilities": {},
            "clientInfo": { "name": "solas", "title": "Solas Browser", "version": "1.0" }
        }
    });
    let _ = writeln!(stdin, "{}", init_msg);
    let _ = stdin.flush();

    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    let mut server_name = String::new();
    let mut got_init = false;

    for _ in 0..64 {
        line.clear();
        let n = reader.read_line(&mut line).unwrap_or(0);
        if n == 0 {
            break;
        }
        let t = line.trim();
        if !t.starts_with('{') {
            continue;
        }
        if let Ok(v) = serde_json::from_str::<Value>(t) {
            if v["id"].as_u64() == Some(1) {
                if let Some(err) = v.get("error").filter(|e| !e.is_null()) {
                    done_flag.store(true, Ordering::Relaxed);
                    kill_process_tree(pid);
                    return Err(err["message"].as_str().unwrap_or("Erro MCP").to_string());
                }
                server_name = v["result"]["serverInfo"]["title"]
                    .as_str()
                    .or_else(|| v["result"]["serverInfo"]["name"].as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                got_init = true;
                break;
            }
        }
    }

    if !got_init {
        done_flag.store(true, Ordering::Relaxed);
        kill_process_tree(pid);
        // o processo já morreu: o resto do stderr chega na hora
        for _ in 0..20 {
            if err_thread.as_ref().is_none_or(|t| t.is_finished()) {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        *stderr_out = err_buf.lock().map(|v| String::from_utf8_lossy(&v).into_owned()).unwrap_or_default();
        if timed_out.load(Ordering::Relaxed) {
            return Err(format!("O conector não respondeu em {limit_s}s. Confira a internet e tente de novo."));
        }
        let why = stderr_reason(stderr_out);
        return Err(if why.is_empty() {
            "O conector fechou antes de responder.".into()
        } else {
            format!("O conector fechou antes de responder: {why}")
        });
    }

    let _ = writeln!(
        stdin,
        "{}",
        json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
    );
    let _ = writeln!(
        stdin,
        "{}",
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })
    );
    let _ = stdin.flush();

    let mut tools = Vec::new();
    for _ in 0..64 {
        line.clear();
        let n = reader.read_line(&mut line).unwrap_or(0);
        if n == 0 {
            break;
        }
        let t = line.trim();
        if !t.starts_with('{') {
            continue;
        }
        if let Ok(v) = serde_json::from_str::<Value>(t) {
            if v["id"].as_u64() == Some(2) {
                if let Some(arr) = v["result"]["tools"].as_array() {
                    tools = parse_tool_list(arr);
                }
                break;
            }
        }
    }

    done_flag.store(true, Ordering::Relaxed);
    drop(stdin);
    kill_process_tree(pid);
    let _ = child.wait();

    Ok(ProbeOk { server_name, tools })
}

// ───────────────────────────── OAuth 2.1 + PKCE + DCR ─────────────────────────────

#[derive(Clone, Debug)]
struct OAuthMeta {
    resource: String,
    scope: String,
    authorization_endpoint: String,
    token_endpoint: String,
    registration_endpoint: String,
}

fn parse_url_origin(raw: &str) -> Option<(String, String)> {
    let rest = raw
        .strip_prefix("https://")
        .or_else(|| raw.strip_prefix("http://"))?;
    let scheme = if raw.starts_with("https://") {
        "https"
    } else {
        "http"
    };
    let (host, path) = match rest.find('/') {
        Some(idx) => (&rest[..idx], &rest[idx..]),
        None => (rest, ""),
    };
    if host.is_empty() {
        return None;
    }
    let clean_path = path.split(['?', '#']).next().unwrap_or("").trim_end_matches('/');
    Some((format!("{}://{}", scheme, host), clean_path.to_string()))
}

fn extract_quoted_param(header: &str, key: &str) -> Option<String> {
    let needle = format!("{}=\"", key);
    let pos = header.find(&needle)?;
    let rest = &header[pos + needle.len()..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn get_json_url(agent: &ureq::Agent, url: &str) -> Option<Value> {
    let resp = agent
        .get(url)
        .set("Accept", "application/json")
        .set("MCP-Protocol-Version", MCP_PROTOCOL_VERSION)
        .call()
        .ok()?;
    let body = resp.into_string().ok()?;
    serde_json::from_str(&body).ok()
}

fn discover_oauth(server_url: &str, www_auth: &str) -> Result<Option<OAuthMeta>, String> {
    let (origin, path) =
        parse_url_origin(server_url).ok_or_else(|| "Endereço MCP inválido.".to_string())?;
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(15))
        .build();

    let mut resource = server_url.to_string();
    let mut scope = extract_quoted_param(www_auth, "scope").unwrap_or_default();

    let mut prm: Option<Value> = None;
    if let Some(rm_url) = extract_quoted_param(www_auth, "resource_metadata") {
        prm = get_json_url(&agent, &rm_url);
    }
    if prm.is_none() {
        for cand in [
            format!("{}/.well-known/oauth-protected-resource{}", origin, path),
            format!("{}/.well-known/oauth-protected-resource", origin),
        ] {
            if let Some(v) = get_json_url(&agent, &cand) {
                prm = Some(v);
                break;
            }
        }
    }

    let mut issuer = origin.clone();
    if let Some(ref p) = prm {
        if let Some(r) = p["resource"].as_str().filter(|s| !s.is_empty()) {
            resource = r.to_string();
        }
        if scope.is_empty() {
            if let Some(arr) = p["scopes_supported"].as_array() {
                let joined: Vec<&str> = arr.iter().filter_map(|x| x.as_str()).collect();
                if !joined.is_empty() {
                    scope = joined.join(" ");
                }
            }
        }
        if let Some(first) = p["authorization_servers"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|x| x.as_str())
            .filter(|s| !s.is_empty())
        {
            issuer = first.to_string();
        }
    }

    let (iorigin, ipath) =
        parse_url_origin(&issuer).ok_or_else(|| "Servidor de login OAuth inválido.".to_string())?;
    let trimmed_issuer = issuer.trim_end_matches('/');

    let mut as_meta: Option<Value> = None;
    for cand in [
        format!("{}/.well-known/oauth-authorization-server{}", iorigin, ipath),
        format!("{}/.well-known/openid-configuration{}", iorigin, ipath),
        format!("{}/.well-known/openid-configuration", trimmed_issuer),
        format!("{}/.well-known/oauth-authorization-server", trimmed_issuer),
    ] {
        if let Some(v) = get_json_url(&agent, &cand) {
            if v["authorization_endpoint"].as_str().is_some()
                && v["token_endpoint"].as_str().is_some()
            {
                as_meta = Some(v);
                break;
            }
        }
    }

    let (auth_ep, tok_ep, reg_ep) = if let Some(ref v) = as_meta {
        (
            v["authorization_endpoint"].as_str().unwrap_or("").to_string(),
            v["token_endpoint"].as_str().unwrap_or("").to_string(),
            v["registration_endpoint"].as_str().unwrap_or("").to_string(),
        )
    } else {
        (
            format!("{}/authorize", iorigin),
            format!("{}/token", iorigin),
            format!("{}/register", iorigin),
        )
    };

    if !auth_ep.starts_with("https://") || !tok_ep.starts_with("https://") {
        return Ok(None);
    }
    if !reg_ep.starts_with("https://") {
        return Ok(None);
    }

    Ok(Some(OAuthMeta {
        resource,
        scope,
        authorization_endpoint: auth_ep,
        token_endpoint: tok_ep,
        registration_endpoint: reg_ep,
    }))
}

fn register_oauth_client(
    meta: &OAuthMeta,
    redirect_uri: &str,
) -> Result<(String, String), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(15))
        .build();
    let payload = json!({
        "client_name": "Solas Browser",
        "redirect_uris": [redirect_uri],
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
        "application_type": "native"
    });
    let resp = agent
        .post(&meta.registration_endpoint)
        .set("Content-Type", "application/json")
        .set("Accept", "application/json")
        .send_string(&payload.to_string())
        .map_err(|e| match e {
            ureq::Error::Status(code, r) => {
                let b = r.into_string().unwrap_or_default();
                format!(
                    "O servidor recusou o cadastro OAuth automático (HTTP {}): {}",
                    code,
                    truncate_str(b.trim(), 160)
                )
            }
            other => format!("Falha ao registrar cliente OAuth: {}", other),
        })?;
    let body = resp
        .into_string()
        .map_err(|e| format!("Falha ao ler resposta do cadastro OAuth: {}", e))?;
    let v: Value = serde_json::from_str(&body)
        .map_err(|_| "Resposta de cadastro OAuth inválida.".to_string())?;
    let cid = v["client_id"].as_str().unwrap_or("").to_string();
    let csec = v["client_secret"].as_str().unwrap_or("").to_string();
    if cid.is_empty() {
        return Err("Servidor OAuth não retornou client_id.".into());
    }
    Ok((cid, csec))
}

fn random_bytes(len: usize) -> Vec<u8> {
    // Entropia a partir de BCryptGenRandom (Windows) com fallback de alta resolução
    let mut out = vec![0u8; len];
    #[cfg(windows)]
    {
        use windows::Win32::Security::Cryptography::{
            BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        };
        let ok = unsafe {
            BCryptGenRandom(None, &mut out, BCRYPT_USE_SYSTEM_PREFERRED_RNG).is_ok()
        };
        if ok {
            return out;
        }
    }
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut h = Sha256::new();
    h.update(seed.to_le_bytes());
    h.update(std::process::id().to_le_bytes());
    let digest = h.finalize();
    for (i, b) in out.iter_mut().enumerate() {
        *b = digest[i % digest.len()];
    }
    out
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", b));
            }
        }
    }
    out
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        } else if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn build_auth_url(
    meta: &OAuthMeta,
    client_id: &str,
    redirect_uri: &str,
    state: &str,
    challenge: &str,
) -> String {
    let mut params = vec![
        ("response_type", "code".to_string()),
        ("client_id", client_id.to_string()),
        ("redirect_uri", redirect_uri.to_string()),
        ("state", state.to_string()),
        ("code_challenge", challenge.to_string()),
        ("code_challenge_method", "S256".to_string()),
        ("resource", meta.resource.clone()),
    ];
    if !meta.scope.is_empty() {
        params.push(("scope", meta.scope.clone()));
    }
    let query: String = params
        .into_iter()
        .map(|(k, v)| format!("{}={}", k, url_encode(&v)))
        .collect::<Vec<_>>()
        .join("&");
    let sep = if meta.authorization_endpoint.contains('?') {
        "&"
    } else {
        "?"
    };
    format!("{}{}{}", meta.authorization_endpoint, sep, query)
}

fn exchange_oauth_token(
    token_endpoint: &str,
    params: &[(&str, &str)],
) -> Result<(String, String, u64), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(20))
        .build();
    let form_body: String = params
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| format!("{}={}", url_encode(k), url_encode(v)))
        .collect::<Vec<_>>()
        .join("&");

    let resp = agent
        .post(token_endpoint)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .set("Accept", "application/json")
        .send_string(&form_body)
        .map_err(|e| match e {
            ureq::Error::Status(code, r) => {
                let b = r.into_string().unwrap_or_default();
                let parsed = serde_json::from_str::<Value>(&b).ok();
                let msg = parsed
                    .as_ref()
                    .and_then(|v| {
                        v["error_description"]
                            .as_str()
                            .or_else(|| v["error"].as_str())
                    })
                    .unwrap_or(b.trim());
                format!("Login OAuth recusado (HTTP {}): {}", code, truncate_str(msg, 180))
            }
            other => format!("Erro ao trocar token OAuth: {}", other),
        })?;
    let body = resp
        .into_string()
        .map_err(|e| format!("Falha ao ler token OAuth: {}", e))?;
    let v: Value = serde_json::from_str(&body)
        .map_err(|_| "Resposta de token OAuth inválida.".to_string())?;
    let access = v["access_token"].as_str().unwrap_or("").to_string();
    if access.is_empty() {
        let msg = v["error_description"]
            .as_str()
            .or_else(|| v["error"].as_str())
            .unwrap_or("access_token vazio");
        return Err(format!("Login OAuth falhou: {}", msg));
    }
    let refresh = v["refresh_token"].as_str().unwrap_or("").to_string();
    let expires_in = v["expires_in"]
        .as_u64()
        .or_else(|| v["expires_in"].as_str().and_then(|s| s.parse().ok()))
        .unwrap_or(0);
    let expires_at = if expires_in > 0 {
        now_secs() + expires_in
    } else {
        0
    };
    Ok((access, refresh, expires_at))
}

fn callback_html(ok: bool, title: &str, subtitle: &str) -> String {
    let dot_color = if ok { "#22c55e" } else { "#ef4444" };
    let body = format!(
        "<!doctype html><html lang=\"pt-BR\"><meta charset=\"utf-8\"><title>Solas — Conexões</title>\
         <body style=\"margin:0;height:100vh;display:grid;place-items:center;background:#0a0b0e;color:#f4f4f6;\
         font:15px system-ui,-apple-system,Segoe UI,sans-serif\"><div style=\"text-align:center;max-width:420px;\
         padding:28px 32px;border-radius:16px;background:rgba(255,255,255,.04);border:1px solid rgba(255,255,255,.1)\">\
         <div style=\"width:12px;height:12px;border-radius:50%;background:{dot};margin:0 auto 14px;\
         box-shadow:0 0 18px {dot}\"></div><div style=\"font-size:19px;font-weight:600;margin-bottom:8px\">{t}</div>\
         <div style=\"color:#9b9ea8;line-height:1.45\">{s}</div></div></body></html>",
        dot = dot_color,
        t = title,
        s = subtitle
    );
    let status = if ok { "200 OK" } else { "400 Bad Request" };
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nCache-Control: no-store\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
        body.len(),
        body
    )
}

fn wait_for_oauth_callback(
    listener: TcpListener,
    expected_state: &str,
    cancel: &Arc<AtomicBool>,
) -> Result<String, String> {
    let _ = listener.set_nonblocking(true);
    let deadline = Instant::now() + Duration::from_secs(300);

    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err("Autorização cancelada.".into());
        }
        if Instant::now() >= deadline {
            return Err("O login não foi concluído em 5 minutos. Tente novamente.".into());
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = [0u8; 8192];
                let n = stream.read(&mut buf).unwrap_or(0);
                if n == 0 {
                    continue;
                }
                let req = String::from_utf8_lossy(&buf[..n]);
                let first_line = req.lines().next().unwrap_or("");
                let target = first_line.split_whitespace().nth(1).unwrap_or("");
                if !target.starts_with("/callback") {
                    let _ = stream.write_all(
                        callback_html(false, "Solas", "Rota não reconhecida.").as_bytes(),
                    );
                    continue;
                }
                let query = target.splitn(2, '?').nth(1).unwrap_or("");
                let mut code = String::new();
                let mut state = String::new();
                let mut err_param = String::new();
                for pair in query.split('&') {
                    if let Some((k, v)) = pair.split_once('=') {
                        match k {
                            "code" => code = url_decode(v),
                            "state" => state = url_decode(v),
                            "error" => err_param = url_decode(v),
                            _ => {}
                        }
                    }
                }
                if !err_param.is_empty() {
                    let _ = stream.write_all(
                        callback_html(
                            false,
                            "Acesso não autorizado",
                            "Você pode fechar esta aba e tentar novamente no Solas.",
                        )
                        .as_bytes(),
                    );
                    return Err(format!("Autorização recusada: {}", err_param));
                }
                if state != expected_state || code.is_empty() {
                    let _ = stream.write_all(
                        callback_html(
                            false,
                            "Sessão expirada",
                            "Volte ao Solas e clique em Conectar novamente.",
                        )
                        .as_bytes(),
                    );
                    continue;
                }
                let _ = stream.write_all(
                    callback_html(
                        true,
                        "Conectado ao Solas",
                        "Tudo certo! Você já pode fechar esta aba e voltar à Área de IA.",
                    )
                    .as_bytes(),
                );
                return Ok(code);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
            }
            Err(e) => return Err(format!("Erro no callback local OAuth: {}", e)),
        }
    }
}

// ───────────────────────────── gerenciador de conexões ─────────────────────────────

struct McpInner {
    saved: HashMap<String, SavedConnection>,
    active_oauth_cancel: Option<Arc<AtomicBool>>,
    ifood_pending: Option<IfoodPending>,
}

pub struct McpManager {
    base_dir: PathBuf,
    emit: EventCallback,
    catalog: Vec<McpCatalogEntry>,
    avora_tools: HashMap<String, Vec<McpToolInfo>>,
    inner: Arc<Mutex<McpInner>>,
}

pub(super) struct ClaudeConfig(pub PathBuf);
impl Drop for ClaudeConfig {
    fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); }
}

impl McpManager {
    pub fn new(base_dir: PathBuf, emit: EventCallback) -> Self {
        let saved = Self::load_saved(&base_dir);
        let (catalog, avora_tools) = full_catalog(&base_dir);
        Self {
            base_dir,
            emit,
            catalog,
            avora_tools,
            inner: Arc::new(Mutex::new(McpInner {
                saved,
                active_oauth_cancel: None,
                ifood_pending: None,
            })),
        }
    }

    fn emit_ev(emit: &EventCallback, ev: &str, data: Value) {
        emit(json!({ "t": "ai", "ev": ev, "d": data }));
    }

    fn load_saved(base_dir: &Path) -> HashMap<String, SavedConnection> {
        let path = base_dir.join("connections.json");
        let Some(raw) = crate::store::read(&path) else {
            return HashMap::new();
        };
        let list: Vec<SavedConnection> = serde_json::from_str(&raw).unwrap_or_default();
        list.into_iter().map(|c| (c.kind.clone(), c)).collect()
    }

    fn save_locked(base_dir: &Path, saved: &HashMap<String, SavedConnection>) {
        let _ = std::fs::create_dir_all(base_dir);
        let mut list: Vec<&SavedConnection> = saved.values().collect();
        list.sort_by(|a, b| a.kind.cmp(&b.kind));
        if let Ok(s) = serde_json::to_string_pretty(&list) {
            let _ = crate::store::save(&base_dir.join("connections.json"), s);
        }
    }

    fn find_entry_in(
        catalog: &[McpCatalogEntry],
        saved: &HashMap<String, SavedConnection>,
        kind: &str,
    ) -> Option<McpCatalogEntry> {
        if let Some(c) = catalog.iter().find(|e| e.kind == kind) {
            return Some(c.clone());
        }
        saved.get(kind).and_then(|s| s.custom_entry.clone())
    }

    fn build_views_locked(
        catalog: &[McpCatalogEntry],
        avora_tools: &HashMap<String, Vec<McpToolInfo>>,
        saved: &HashMap<String, SavedConnection>,
    ) -> Vec<ConnectorView> {
        let mut views = Vec::new();
        let mut seen = std::collections::HashSet::new();

        for entry in catalog {
            seen.insert(entry.kind.clone());
            let own_saved = saved.get(&entry.kind);
            let effective_saved = if !entry.via.is_empty() {
                saved.get(&entry.via)
            } else {
                own_saved
            };
            let native_tools = avora_tools.get(&entry.kind);
            views.push(Self::make_view(entry, effective_saved, native_tools));
        }
        // Adiciona servidores MCP personalizados do usuário
        let mut customs: Vec<&SavedConnection> = saved
            .values()
            .filter(|s| !seen.contains(&s.kind) && s.custom_entry.is_some())
            .collect();
        customs.sort_by(|a, b| a.kind.cmp(&b.kind));
        for s in customs {
            if let Some(ref ce) = s.custom_entry {
                views.push(Self::make_view(ce, Some(s), None));
            }
        }
        views
    }

    fn make_view(
        entry: &McpCatalogEntry,
        saved: Option<&SavedConnection>,
        native_tools: Option<&Vec<McpToolInfo>>,
    ) -> ConnectorView {
        if let Some(s) = saved {
            let is_conn = s.status == "ok" || s.status == "reconnect" || s.status == "error";
            let is_via = !entry.via.is_empty();
            // O catálogo de conectores nativos AVORA acompanha sempre a ponte atualizada.
            let use_native = entry.transport == "avora"
                && (s.tools.is_empty() || native_tools.is_some_and(|t| !t.is_empty()));
            let src_tools: &[McpToolInfo] = if is_via || use_native {
                native_tools.map(|v| v.as_slice()).unwrap_or(&[])
            } else {
                s.tools.as_slice()
            };
            let mut view_tools: Vec<_> = src_tools.iter().map(|t| McpToolInfo {
                input_schema: Value::Null,
                ..t.clone()
            }).collect();
            github_push::advertise(entry, &mut view_tools);
            let acc_views: Vec<AccountView> = s
                .accounts
                .iter()
                .map(|a| AccountView {
                    id: a.id.clone(),
                    account: a.account.clone(),
                    status: a.status.clone(),
                    last_error: a.last_error.clone(),
                    connected_at: a.connected_at,
                    last_ok: a.last_ok,
                    usage: a.usage.clone(),
                })
                .collect();
            let account_summary = if !s.accounts.is_empty() {
                format_multi_account_summary(&s.accounts)
            } else {
                s.account.clone()
            };
            ConnectorView {
                kind: entry.kind.clone(),
                name: entry.name.clone(),
                description: entry.description.clone(),
                category: entry.category.clone(),
                transport: entry.transport.clone(),
                auth: entry.auth.clone(),
                supports_token_fallback: entry.supports_token_fallback,
                url: if !is_via && !s.custom_url.is_empty() {
                    s.custom_url.clone()
                } else {
                    entry.url.clone()
                },
                command: entry.command.clone(),
                args: if !is_via && !s.custom_args.is_empty() {
                    s.custom_args.clone()
                } else {
                    entry.args.clone()
                },
                arg_prompt: entry.arg_prompt.clone(),
                env_fields: entry.env_fields.clone(),
                help: entry.help.clone(),
                help_url: entry.help_url.clone(),
                custom: entry.custom,
                created_by: if entry.custom {
                    entry
                        .help
                        .strip_prefix("Criado por ")
                        .map(|s| s.split(" · ").next().unwrap_or(s).trim().to_string())
                        .unwrap_or_default()
                } else {
                    String::new()
                },
                via: entry.via.clone(),
                apps: entry.apps.clone(),
                pooled: entry.pooled,
                ready: entry.ready,
                connected: is_conn,
                enabled: s.enabled,
                status: s.status.clone(),
                account: account_summary,
                accounts: acc_views,
                server_name: if is_via {
                    entry.name.clone()
                } else {
                    s.server_name.clone()
                },
                last_error: s.last_error.clone(),
                connected_at: s.connected_at,
                last_ok: s.last_ok,
                tool_count: view_tools.len(),
                tools: view_tools,
            }
        } else {
            ConnectorView {
                kind: entry.kind.clone(),
                name: entry.name.clone(),
                description: entry.description.clone(),
                category: entry.category.clone(),
                transport: entry.transport.clone(),
                auth: entry.auth.clone(),
                supports_token_fallback: entry.supports_token_fallback,
                url: entry.url.clone(),
                command: entry.command.clone(),
                args: entry.args.clone(),
                arg_prompt: entry.arg_prompt.clone(),
                env_fields: entry.env_fields.clone(),
                help: entry.help.clone(),
                help_url: entry.help_url.clone(),
                custom: entry.custom,
                created_by: if entry.custom {
                    entry
                        .help
                        .strip_prefix("Criado por ")
                        .map(|s| s.split(" · ").next().unwrap_or(s).trim().to_string())
                        .unwrap_or_default()
                } else {
                    String::new()
                },
                via: entry.via.clone(),
                apps: entry.apps.clone(),
                pooled: entry.pooled,
                ready: entry.ready,
                connected: false,
                enabled: true,
                status: String::new(),
                account: String::new(),
                accounts: Vec::new(),
                server_name: String::new(),
                last_error: String::new(),
                connected_at: 0,
                last_ok: 0,
                tool_count: native_tools.map(|v| v.len()).unwrap_or(0),
                tools: Vec::new(),
            }
        }
    }

    /// Lista curta dos apps ativos, para as instruções de sistema dos agentes.
    pub fn apps_summary(&self) -> String {
        let Ok(st) = self.inner.lock() else { return String::new() };
        let mut lines = Vec::new();
        for e in &self.catalog {
            // Os apps do Google cabem numa linha só: mesmas contas e mesma regra de uso.
            if e.via == GOOGLE { continue; }
            let kids: Vec<String> = self.catalog.iter().filter(|k| e.kind == GOOGLE && k.via == GOOGLE).map(|k| format!("`{}`", k.kind)).collect();
            if !kids.is_empty() {
                if let Some(r) = st.saved.get(GOOGLE).filter(|r| r.enabled && r.status == "ok") {
                    let accs: Vec<&str> = r.accounts.iter().map(|a| a.account.as_str()).filter(|a| !a.is_empty()).collect();
                    lines.push(format!("- Google, one app per product: {} · accounts: {}\n  ↳ Call the product's own app (never `google`). Prefer its ready-made tools; `<prefix>_api_ler` (GET) and `<prefix>_api` (write, needs approval) reach the rest of that product's official API.", kids.join(", "), accs.join(", ")));
                }
                continue;
            }
            let own = st.saved.get(&e.kind);
            let rec = own.or_else(|| if e.via.is_empty() { None } else { st.saved.get(&e.via) });
            let Some(r) = rec.filter(|r| r.enabled && r.status == "ok") else { continue };
            let mut l = format!("- `{}` — {}", e.kind, e.name);
            if !e.apps.is_empty() {
                l.push_str(&format!(" ({})", e.apps.join(", ")));
            }
            let accs: Vec<&str> = r.accounts.iter().map(|a| a.account.as_str()).filter(|a| !a.is_empty()).collect();
            // Com uma conta só também: sem isso a IA não sabe qual @ é o do usuário e pega o de outra pessoa.
            if !accs.is_empty() && own.is_some() {
                l.push_str(&format!(" · the user's own {}: {}", if accs.len() > 1 { "accounts" } else { "account" }, accs.join(", ")));
            }
            if let Some(h) = agent_hint(&e.kind) {
                l.push_str(&format!("
  ↳ {}", h));
            }
            lines.push(l);
        }
        // HashMap não tem ordem estável: ordena para o system prompt não mudar entre turnos.
        let mut customs: Vec<(&String, &SavedConnection)> = st
            .saved
            .iter()
            .filter(|(_, r)| r.custom_entry.is_some() && r.enabled && r.status == "ok")
            .collect();
        customs.sort_by(|a, b| a.0.cmp(b.0));
        for (k, r) in customs {
            lines.push(format!("- `{}` — {}", k, r.custom_entry.as_ref().map(|c| c.name.as_str()).unwrap_or(k)));
        }
        lines.join("\n")
    }

    pub fn emit_connections(&self) {
        if let Ok(st) = self.inner.lock() {
            let views = Self::build_views_locked(&self.catalog, &self.avora_tools, &st.saved);
            Self::emit_ev(&self.emit, "connections", json!({ "connections": views }));
        }
    }

    /// Recarrega `mcp_connections.json` do disco (ex.: após agente criar/alterar conector via MCP Hub)
    /// e emite a lista atualizada para a UI em tempo real.
    pub fn reload_from_disk(&self) {
        let fresh = Self::load_saved(&self.base_dir);
        if let Ok(mut st) = self.inner.lock() {
            st.saved = fresh;
            let views = Self::build_views_locked(&self.catalog, &self.avora_tools, &st.saved);
            drop(st);
            Self::emit_ev(&self.emit, "connections", json!({ "connections": views }));
        }
    }

    pub fn cancel_oauth(&self) {
        if let Ok(mut st) = self.inner.lock() {
            if let Some(flag) = st.active_oauth_cancel.take() {
                flag.store(true, Ordering::Relaxed);
            }
        }
    }

    pub fn shutdown(&self) {
        self.cancel_oauth();
    }

    // ───────────────────────────── operações IPC ─────────────────────────────

    pub fn handle(&self, op: &str, v: &Value) -> bool {
        match op {
            "listConnections" => {
                self.emit_connections();
                true
            }
            "connectConnector" => {
                let kind = v["kind"].as_str().unwrap_or("").trim().to_string();
                let mode = v["mode"].as_str().unwrap_or("").trim().to_string(); // "" | "oauth" | "token"
                let token = v["token"].as_str().unwrap_or("").trim().to_string();
                let arg_value = v["argValue"].as_str().unwrap_or("").trim().to_string();
                let env_map: HashMap<String, String> = v["env"]
                    .as_object()
                    .map(|o| {
                        o.iter()
                            .filter_map(|(k, val)| {
                                val.as_str().map(|s| (k.clone(), s.trim().to_string()))
                            })
                            .filter(|(_, s)| !s.is_empty())
                            .collect()
                    })
                    .unwrap_or_default();
                self.op_connect(kind, mode, token, arg_value, env_map);
                true
            }
            "cancelConnectorAuth" => {
                self.cancel_oauth();
                Self::emit_ev(&self.emit, "connAuthCancelled", json!({}));
                true
            }
            "refreshConnUsage" => {
                let kind = v["kind"].as_str().unwrap_or("").trim().to_string();
                self.op_refresh_usage(kind);
                true
            }
            "testConnector" => {
                let kind = v["kind"].as_str().unwrap_or("").trim().to_string();
                self.op_test(kind);
                true
            }
            "toggleConnector" => {
                let kind = v["kind"].as_str().unwrap_or("").trim().to_string();
                let enabled = v["enabled"].as_bool().unwrap_or(true);
                if let Ok(mut st) = self.inner.lock() {
                    if let Some(c) = st.saved.get_mut(&kind) {
                        c.enabled = enabled;
                        Self::save_locked(&self.base_dir, &st.saved);
                    }
                }
                self.emit_connections();
                true
            }
            "disconnectConnector" => {
                let kind = v["kind"].as_str().unwrap_or("").trim().to_string();
                let account_id = v["accountId"].as_str().unwrap_or("").trim().to_string();
                let remove_custom = v["removeCustom"].as_bool().unwrap_or(false);
                if let Ok(mut st) = self.inner.lock() {
                    if !account_id.is_empty() && !remove_custom {
                        let mut empty_after = false;
                        if let Some(s) = st.saved.get_mut(&kind) {
                            s.accounts.retain(|a| a.id != account_id);
                            if s.accounts.is_empty() {
                                empty_after = true;
                            } else {
                                s.account = format_multi_account_summary(&s.accounts);
                                s.status = if s.accounts.iter().any(|a| a.status == "ok") {
                                    "ok".into()
                                } else {
                                    s.accounts[0].status.clone()
                                };
                            }
                        }
                        if empty_after {
                            st.saved.remove(&kind);
                        }
                    } else {
                        st.saved.remove(&kind);
                    }
                    Self::save_locked(&self.base_dir, &st.saved);
                }
                self.emit_connections();
                true
            }
            "addCustomHttpMcp" => {
                let url = v["url"].as_str().unwrap_or("").trim().to_string();
                let name = v["name"].as_str().unwrap_or("").trim().to_string();
                let token = v["token"].as_str().unwrap_or("").trim().to_string();
                let header_name = v["headerName"].as_str().unwrap_or("").trim().to_string();
                self.op_add_custom_http(url, name, token, header_name);
                true
            }
            "addCustomStdioMcp" => {
                let name = v["name"].as_str().unwrap_or("").trim().to_string();
                let command = v["command"].as_str().unwrap_or("").trim().to_string();
                let args: Vec<String> = v["args"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str().map(|s| s.to_string()))
                            .filter(|s| !s.is_empty())
                            .collect()
                    })
                    .unwrap_or_default();
                let env_map: HashMap<String, String> = v["env"]
                    .as_object()
                    .map(|o| {
                        o.iter()
                            .filter_map(|(k, val)| {
                                val.as_str().map(|s| (k.clone(), s.to_string()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                self.op_add_custom_stdio(name, command, args, env_map);
                true
            }
            "ifoodOtpStart" => {
                let identifier = v["identifier"].as_str().unwrap_or("").trim().to_string();
                let channel = match v["channel"].as_str().unwrap_or("EMAIL") {
                    "SMS" => "SMS",
                    "WHATSAPP" => "WHATSAPP",
                    _ => "EMAIL",
                };
                self.op_ifood_otp_start(identifier, channel.to_string());
                true
            }
            "ifoodFromBrowser" => {
                // cookies de ifood.com.br lidos do perfil do Solas (main.rs injeta em `cookies`)
                let c: HashMap<String, String> = v["cookies"]
                    .as_object()
                    .map(|o| o.iter().filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string()))).collect())
                    .unwrap_or_default();
                self.op_ifood_from_cookies(c);
                true
            }
            "browserLogin" => {
                // cookies completos (domínio, caminho, flags) lidos pelo main.rs do perfil do Solas
                let kind = v["kind"].as_str().unwrap_or("").to_string();
                let cookies = v["cookies"].as_array().cloned().unwrap_or_default();
                self.op_browser_login(kind, cookies);
                true
            }
            "ifoodOtpVerify" => {
                let code: String = v["code"].as_str().unwrap_or("").chars().filter(|c| c.is_ascii_digit()).collect();
                self.op_ifood_otp_verify(code);
                true
            }
            "importAvoraFile" => {
                // Arquivo gerado por tools/import-avora.sh (apagado logo após a importação)
                let path = self.base_dir.join("avora_import.json");
                let res = std::fs::read_to_string(&path)
                    .map_err(|_| "Arquivo de importação do AVORA não encontrado.".to_string())
                    .and_then(|raw| serde_json::from_str::<Value>(&raw).map_err(|e| e.to_string()))
                    .and_then(|dump| {
                        let mut st = self.inner.lock().map_err(|_| "lock".to_string())?;
                        import_avora_dump(&self.base_dir, &self.catalog, &mut st.saved, &dump)
                    });
                let _ = std::fs::remove_file(&path);
                match res {
                    Ok((ok, skipped)) => Self::emit_ev(&self.emit, "avoraImported", json!({ "ok": ok, "skipped": skipped })),
                    Err(e) => Self::emit_ev(&self.emit, "connError", json!({ "kind": "avora", "msg": e })),
                }
                self.emit_connections();
                true
            }
            "detectLocalMcps" => {
                self.op_detect_local_mcps();
                true
            }
            "importLocalMcp" => {
                let name = v["name"].as_str().unwrap_or("").trim().to_string();
                let transport = v["transport"].as_str().unwrap_or("stdio").to_string();
                let url = v["url"].as_str().unwrap_or("").trim().to_string();
                let command = v["command"].as_str().unwrap_or("").trim().to_string();
                let args: Vec<String> = v["args"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();
                if transport == "http" && !url.is_empty() {
                    self.op_add_custom_http(url, name, String::new(), String::new());
                } else if !command.is_empty() {
                    self.op_add_custom_stdio(name, command, args, HashMap::new());
                }
                true
            }
            _ => false,
        }
    }

    fn headers_for_entry(entry: &McpCatalogEntry, token: &str) -> Vec<(String, String)> {
        if token.is_empty() {
            return Vec::new();
        }
        let hname = if entry.token_header.is_empty() {
            "Authorization".to_string()
        } else {
            entry.token_header.clone()
        };
        let hval = if entry.token_prefix.is_empty() && entry.token_header != "Authorization" {
            token.to_string()
        } else {
            let pref = if entry.token_prefix.is_empty() {
                "Bearer "
            } else {
                &entry.token_prefix
            };
            if token.to_ascii_lowercase().starts_with("bearer ") {
                token.to_string()
            } else {
                format!("{}{}", pref, token)
            }
        };
        vec![(hname, hval)]
    }

    fn format_account_summary(entry_name: &str, server_name: &str, tool_count: usize) -> String {
        let label = if !server_name.is_empty() {
            server_name
        } else {
            entry_name
        };
        if tool_count == 1 {
            format!("{} · 1 ferramenta", label)
        } else if tool_count > 1 {
            format!("{} · {} ferramentas", label, tool_count)
        } else {
            label.to_string()
        }
    }

    fn op_connect(
        &self,
        kind: String,
        mode: String,
        token: String,
        arg_value: String,
        env_map: HashMap<String, String>,
    ) {
        let entry_opt = self
            .inner
            .lock()
            .ok()
            .and_then(|st| Self::find_entry_in(&self.catalog, &st.saved, &kind));
        let Some(entry) = entry_opt else {
            Self::emit_ev(
                &self.emit,
                "connError",
                json!({ "kind": kind, "msg": "Conector não encontrado." }),
            );
            return;
        };

        if entry.transport == "avora" {
            self.op_connect_native(entry, mode, token, env_map);
            return;
        }
        if entry.transport == "whatsapp" {
            self.op_whatsapp(entry, false);
            return;
        }

        let inner = self.inner.clone();
        let emit = self.emit.clone();
        let base_dir = self.base_dir.clone();
        let catalog = self.catalog.clone();
        let avora_tools = self.avora_tools.clone();

        // Cancela qualquer OAuth pendente antes de iniciar um novo
        if entry.transport == "http" && (mode == "oauth" || (mode.is_empty() && entry.auth == "oauth" && token.is_empty())) {
            self.cancel_oauth();
        }

        std::thread::spawn(move || {
            // ── Caso 1: Stdio local ──
            if entry.transport == "stdio" {
                let mut final_args = entry.args.clone();
                if !arg_value.is_empty() {
                    final_args.push(arg_value.clone());
                }
                let mut probe_env = env_map.clone();
                if entry.kind == "trello" {
                    probe_env.insert("TRELLO_VERIFY".into(), "1".into());
                }
                let probe = resolve_embedded_server(&base_dir, &mut final_args, &mut probe_env)
                    .and_then(|_| stdio_probe_mcp(&entry.command, &final_args, &probe_env));
                match probe {
                    Ok(probe) => {
                        let now = now_secs();
                        let account = Self::format_account_summary(
                            &entry.name,
                            &probe.server_name,
                            probe.tools.len(),
                        );
                        let enc_env: HashMap<String, String> = env_map
                            .iter()
                            .map(|(k, v)| (k.clone(), dpapi_protect(v)))
                            .collect();
                        let saved_args = if !arg_value.is_empty() {
                            // Protege se o arg for sensível (ex: Postgres URL)
                            let mut a = entry.args.clone();
                            a.push(dpapi_protect(&arg_value));
                            a
                        } else {
                            entry.args.clone()
                        };
                        let rec = SavedConnection {
                            kind: entry.kind.clone(),
                            accounts: Vec::new(),
                            custom_entry: if entry.custom { Some(entry.clone()) } else { None },
                            enabled: true,
                            status: "ok".into(),
                            account,
                            server_name: probe.server_name,
                            last_error: String::new(),
                            connected_at: now,
                            last_ok: now,
                            tools: probe.tools,
                            enc_token: String::new(),
                            enc_refresh: String::new(),
                            expires_at: 0,
                            client_id: String::new(),
                            enc_client_secret: String::new(),
                            token_endpoint: String::new(),
                            resource: String::new(),
                            custom_url: String::new(),
                            custom_args: saved_args,
                            enc_env,
                            enc_headers: HashMap::new(),
                        };
                        if let Ok(mut st) = inner.lock() {
                            st.saved.insert(entry.kind.clone(), rec);
                            Self::save_locked(&base_dir, &st.saved);
                            let views = Self::build_views_locked(&catalog, &avora_tools, &st.saved);
                            Self::emit_ev(&emit, "connections", json!({ "connections": views }));
                        }
                        Self::emit_ev(
                            &emit,
                            "connDone",
                            json!({ "kind": entry.kind, "name": entry.name }),
                        );
                    }
                    Err(e) => {
                        Self::emit_ev(
                            &emit,
                            "connError",
                            json!({ "kind": entry.kind, "msg": e }),
                        );
                    }
                }
                return;
            }

            // ── Caso 2: HTTP Open ou Token explícito ──
            let use_oauth = mode == "oauth"
                || (mode.is_empty() && entry.auth == "oauth" && token.is_empty());

            if !use_oauth {
                let hdrs = Self::headers_for_entry(&entry, &token);
                match http_probe_mcp(&entry.url, &hdrs) {
                    Ok(probe) => {
                        let now = now_secs();
                        let account = Self::format_account_summary(
                            &entry.name,
                            &probe.server_name,
                            probe.tools.len(),
                        );
                        let rec = SavedConnection {
                            kind: entry.kind.clone(),
                            accounts: Vec::new(),
                            custom_entry: if entry.custom { Some(entry.clone()) } else { None },
                            enabled: true,
                            status: "ok".into(),
                            account,
                            server_name: probe.server_name,
                            last_error: String::new(),
                            connected_at: now,
                            last_ok: now,
                            tools: probe.tools,
                            enc_token: dpapi_protect(&token),
                            enc_refresh: String::new(),
                            expires_at: 0,
                            client_id: String::new(),
                            enc_client_secret: String::new(),
                            token_endpoint: String::new(),
                            resource: String::new(),
                            custom_url: entry.url.clone(),
                            custom_args: Vec::new(),
                            enc_env: HashMap::new(),
                            enc_headers: HashMap::new(),
                        };
                        if let Ok(mut st) = inner.lock() {
                            st.saved.insert(entry.kind.clone(), rec);
                            Self::save_locked(&base_dir, &st.saved);
                            let views = Self::build_views_locked(&catalog, &avora_tools, &st.saved);
                            Self::emit_ev(&emit, "connections", json!({ "connections": views }));
                        }
                        Self::emit_ev(
                            &emit,
                            "connDone",
                            json!({ "kind": entry.kind, "name": entry.name }),
                        );
                    }
                    Err(ProbeErr::Unauthorized { .. }) => {
                        Self::emit_ev(
                            &emit,
                            "connError",
                            json!({
                                "kind": entry.kind,
                                "msg": "Token recusado ou insuficiente. Verifique as permissões da chave."
                            }),
                        );
                    }
                    Err(ProbeErr::Other(msg)) => {
                        Self::emit_ev(
                            &emit,
                            "connError",
                            json!({ "kind": entry.kind, "msg": msg }),
                        );
                    }
                }
                return;
            }

            // ── Caso 3: HTTP OAuth 2.1 + PKCE + DCR ──
            let probe_res = http_probe_mcp(&entry.url, &[]);
            match probe_res {
                Ok(probe) => {
                    // Servidor respondeu aberto sem exigir OAuth!
                    let now = now_secs();
                    let account = Self::format_account_summary(
                        &entry.name,
                        &probe.server_name,
                        probe.tools.len(),
                    );
                    let rec = SavedConnection {
                        kind: entry.kind.clone(),
                        accounts: Vec::new(),
                        custom_entry: if entry.custom { Some(entry.clone()) } else { None },
                        enabled: true,
                        status: "ok".into(),
                        account,
                        server_name: probe.server_name,
                        last_error: String::new(),
                        connected_at: now,
                        last_ok: now,
                        tools: probe.tools,
                        enc_token: String::new(),
                        enc_refresh: String::new(),
                        expires_at: 0,
                        client_id: String::new(),
                        enc_client_secret: String::new(),
                        token_endpoint: String::new(),
                        resource: String::new(),
                        custom_url: entry.url.clone(),
                        custom_args: Vec::new(),
                        enc_env: HashMap::new(),
                        enc_headers: HashMap::new(),
                    };
                    if let Ok(mut st) = inner.lock() {
                        st.saved.insert(entry.kind.clone(), rec);
                        Self::save_locked(&base_dir, &st.saved);
                        let views = Self::build_views_locked(&catalog, &avora_tools, &st.saved);
                        Self::emit_ev(&emit, "connections", json!({ "connections": views }));
                    }
                    Self::emit_ev(
                        &emit,
                        "connDone",
                        json!({ "kind": entry.kind, "name": entry.name }),
                    );
                }
                Err(ProbeErr::Unauthorized { www_auth, .. }) => {
                    let meta = match discover_oauth(&entry.url, &www_auth) {
                        Ok(Some(m)) => m,
                        Ok(None) => {
                            Self::emit_ev(
                                &emit,
                                "connError",
                                json!({
                                    "kind": entry.kind,
                                    "msg": format!(
                                        "O {} não liberou cadastro OAuth automático para este cliente.{}",
                                        entry.name,
                                        if entry.supports_token_fallback {
                                            " Você pode conectar colando sua API Key abaixo."
                                        } else { "" }
                                    )
                                }),
                            );
                            return;
                        }
                        Err(e) => {
                            Self::emit_ev(&emit, "connError", json!({ "kind": entry.kind, "msg": e }));
                            return;
                        }
                    };

                    let listener = match TcpListener::bind("127.0.0.1:0") {
                        Ok(l) => l,
                        Err(e) => {
                            Self::emit_ev(
                                &emit,
                                "connError",
                                json!({ "kind": entry.kind, "msg": format!("Não consegui abrir porta local OAuth: {}", e) }),
                            );
                            return;
                        }
                    };
                    let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
                    let redirect_uri = format!("http://127.0.0.1:{}/callback", port);

                    let (client_id, client_secret) = match register_oauth_client(&meta, &redirect_uri) {
                        Ok(pair) => pair,
                        Err(e) => {
                            Self::emit_ev(
                                &emit,
                                "connError",
                                json!({
                                    "kind": entry.kind,
                                    "msg": if entry.supports_token_fallback {
                                        format!("{} Use a opção de API Key abaixo como alternativa.", e)
                                    } else { e }
                                }),
                            );
                            return;
                        }
                    };

                    let state_str = base64::engine::general_purpose::URL_SAFE_NO_PAD
                        .encode(random_bytes(20));
                    let verifier = base64::engine::general_purpose::URL_SAFE_NO_PAD
                        .encode(random_bytes(32));
                    let challenge_hash = Sha256::digest(verifier.as_bytes());
                    let challenge =
                        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(challenge_hash);

                    let auth_url =
                        build_auth_url(&meta, &client_id, &redirect_uri, &state_str, &challenge);

                    let cancel_flag = Arc::new(AtomicBool::new(false));
                    if let Ok(mut st) = inner.lock() {
                        st.active_oauth_cancel = Some(cancel_flag.clone());
                    }

                    // Pede ao frontend do Solas para abrir a URL de autorização em uma nova aba!
                    Self::emit_ev(
                        &emit,
                        "connAuthUrl",
                        json!({
                            "kind": entry.kind,
                            "name": entry.name,
                            "url": auth_url
                        }),
                    );

                    let code = match wait_for_oauth_callback(listener, &state_str, &cancel_flag) {
                        Ok(c) => c,
                        Err(e) => {
                            Self::emit_ev(
                                &emit,
                                "connError",
                                json!({ "kind": entry.kind, "msg": e }),
                            );
                            return;
                        }
                    };

                    let token_res = exchange_oauth_token(
                        &meta.token_endpoint,
                        &[
                            ("grant_type", "authorization_code"),
                            ("code", &code),
                            ("redirect_uri", &redirect_uri),
                            ("code_verifier", &verifier),
                            ("client_id", &client_id),
                            ("client_secret", &client_secret),
                            ("resource", &meta.resource),
                        ],
                    );

                    let (access, refresh, expires_at) = match token_res {
                        Ok(t) => t,
                        Err(e) => {
                            Self::emit_ev(&emit, "connError", json!({ "kind": entry.kind, "msg": e }));
                            return;
                        }
                    };

                    let hdrs = vec![("Authorization".to_string(), format!("Bearer {}", access))];
                    let (server_name, tools) = match http_probe_mcp(&entry.url, &hdrs) {
                        Ok(p) => (p.server_name, p.tools),
                        Err(ProbeErr::Other(e)) => {
                            Self::emit_ev(
                                &emit,
                                "connError",
                                json!({ "kind": entry.kind, "msg": format!("Autenticado, mas falhou ao listar ferramentas: {}", e) }),
                            );
                            return;
                        }
                        Err(ProbeErr::Unauthorized { .. }) => {
                            Self::emit_ev(
                                &emit,
                                "connError",
                                json!({ "kind": entry.kind, "msg": "O servidor recusou o token OAuth logo após o login." }),
                            );
                            return;
                        }
                    };

                    let now = now_secs();
                    let account =
                        Self::format_account_summary(&entry.name, &server_name, tools.len());
                    let rec = SavedConnection {
                        kind: entry.kind.clone(),
                        accounts: Vec::new(),
                        custom_entry: if entry.custom { Some(entry.clone()) } else { None },
                        enabled: true,
                        status: "ok".into(),
                        account,
                        server_name,
                        last_error: String::new(),
                        connected_at: now,
                        last_ok: now,
                        tools,
                        enc_token: dpapi_protect(&access),
                        enc_refresh: dpapi_protect(&refresh),
                        expires_at,
                        client_id,
                        enc_client_secret: dpapi_protect(&client_secret),
                        token_endpoint: meta.token_endpoint,
                        resource: meta.resource,
                        custom_url: entry.url.clone(),
                        custom_args: Vec::new(),
                        enc_env: HashMap::new(),
                        enc_headers: HashMap::new(),
                    };

                    if let Ok(mut st) = inner.lock() {
                        st.active_oauth_cancel = None;
                        st.saved.insert(entry.kind.clone(), rec);
                        Self::save_locked(&base_dir, &st.saved);
                        let views = Self::build_views_locked(&catalog, &avora_tools, &st.saved);
                        Self::emit_ev(&emit, "connections", json!({ "connections": views }));
                    }
                    Self::emit_ev(
                        &emit,
                        "connDone",
                        json!({ "kind": entry.kind, "name": entry.name }),
                    );
                }
                Err(ProbeErr::Other(msg)) => {
                    Self::emit_ev(
                        &emit,
                        "connError",
                        json!({ "kind": entry.kind, "msg": msg }),
                    );
                }
            }
        });
    }

    fn refresh_token_if_needed(rec: &mut SavedConnection) -> bool {
        if rec.enc_refresh.is_empty() || rec.token_endpoint.is_empty() {
            return false;
        }
        let now = now_secs();
        if rec.expires_at > 0 && now + 240 < rec.expires_at {
            return false;
        }
        let refresh = dpapi_unprotect(&rec.enc_refresh);
        if refresh.is_empty() {
            return false;
        }
        let csec = dpapi_unprotect(&rec.enc_client_secret);
        match exchange_oauth_token(
            &rec.token_endpoint,
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", &refresh),
                ("client_id", &rec.client_id),
                ("client_secret", &csec),
                ("resource", &rec.resource),
            ],
        ) {
            Ok((acc, new_ref, exp)) => {
                rec.enc_token = dpapi_protect(&acc);
                if !new_ref.is_empty() {
                    rec.enc_refresh = dpapi_protect(&new_ref);
                }
                rec.expires_at = exp;
                rec.status = "ok".into();
                rec.last_error.clear();
                true
            }
            Err(e) => {
                rec.status = "reconnect".into();
                rec.last_error = e;
                true
            }
        }
    }

    fn op_ifood_otp_start(&self, identifier: String, channel: String) {
        let inner = self.inner.clone();
        let emit = self.emit.clone();
        std::thread::spawn(move || {
            let (mut body, is_phone) = ifood_identity(&identifier);
            if identifier.is_empty() || (is_phone && body["phone"]["number"].as_str().map_or(true, |n| n.len() < 8)) {
                return Self::emit_ev(&emit, "connError", json!({ "kind": "ifood", "msg": "Digite o e-mail ou o celular (com DDD) da conta iFood." }));
            }
            body["tenant_id"] = json!("IFO");
            body["type"] = json!(channel);
            let (device, session) = (uuid_v4(), uuid_v4());
            match ifood_post("/v2/identity-providers/OTP/authorization-codes", &body, &device, &session) {
                Ok(r) => {
                    let key = r["key"].as_str().map(|s| s.to_string()).unwrap_or_else(|| r["key"].to_string());
                    if let Ok(mut st) = inner.lock() {
                        st.ifood_pending = Some(IfoodPending { key, device, session, identifier: identifier.clone(), is_phone, otp: None });
                    }
                    Self::emit_ev(&emit, "ifoodOtpSent", json!({ "channel": channel, "identifier": identifier }));
                }
                Err(e) => Self::emit_ev(&emit, "connError", json!({ "kind": "ifood", "msg": e })),
            }
        });
    }

    /// Grava a conexão do iFood (tokens vindos do login por código ou da aba do Solas) e sobe o servidor.
    #[allow(clippy::too_many_arguments)]
    fn ifood_save(
        inner: &Arc<Mutex<McpInner>>,
        emit: &EventCallback,
        base_dir: &Path,
        catalog: &[McpCatalogEntry],
        avora_tools: &HashMap<String, Vec<McpToolInfo>>,
        entry: &McpCatalogEntry,
        access: &str,
        refresh: &str,
        account_id: &str,
        device: &str,
        session: &str,
        email: String,
    ) {
        let mut enc_env = HashMap::new();
        enc_env.insert("IFOOD_ACCESS_TOKEN".to_string(), dpapi_protect(access));
        enc_env.insert("IFOOD_ACCOUNT_ID".to_string(), dpapi_protect(account_id));
        enc_env.insert("IFOOD_DEVICE_ID".to_string(), dpapi_protect(device));
        enc_env.insert("IFOOD_SESSION_ID".to_string(), dpapi_protect(session));
        let now = now_secs();
        let mut rec = SavedConnection {
            kind: "ifood".into(),
            custom_entry: None,
            enabled: true,
            status: "ok".into(),
            account: email,
            server_name: "iFood".into(),
            last_error: String::new(),
            connected_at: now,
            last_ok: now,
            tools: Vec::new(),
            accounts: Vec::new(),
            enc_token: String::new(),
            enc_refresh: dpapi_protect(refresh),
            expires_at: 0,
            client_id: String::new(),
            enc_client_secret: String::new(),
            token_endpoint: String::new(),
            resource: String::new(),
            custom_url: String::new(),
            custom_args: Vec::new(),
            enc_env,
            enc_headers: HashMap::new(),
        };
        Self::emit_ev(emit, "ifoodInstalling", json!({}));
        match stdio_launch(base_dir, entry, &mut rec).and_then(|(cmd, args, env, _)| stdio_probe_mcp(&cmd, &args, &env)) {
            Ok(probe) => {
                rec.account = Self::format_account_summary(&rec.account, "", probe.tools.len());
                rec.tools = probe.tools;
            }
            Err(e) => return Self::emit_ev(emit, "connError", json!({ "kind": "ifood", "msg": format!("Login feito, mas o servidor do iFood não subiu: {}", e) })),
        }
        if let Ok(mut st) = inner.lock() {
            st.saved.insert("ifood".into(), rec);
            Self::save_locked(base_dir, &st.saved);
            let views = Self::build_views_locked(catalog, avora_tools, &st.saved);
            Self::emit_ev(emit, "connections", json!({ "connections": views }));
        }
        Self::emit_ev(emit, "connDone", json!({ "kind": "ifood", "name": "iFood" }));
    }

    /// Conectores com login pela aba do Solas (`auth = "browser"`): guarda a sessão com DPAPI,
    /// instala/sobe o servidor e lista as ferramentas.
    fn op_browser_login(&self, kind: String, cookies: Vec<Value>) {
        let Some(entry) = self.catalog.iter().find(|e| e.kind == kind && e.auth == "browser").cloned() else {
            return;
        };
        let (inner, emit, base_dir, catalog, avora_tools) =
            (self.inner.clone(), self.emit.clone(), self.base_dir.clone(), self.catalog.clone(), self.avora_tools.clone());
        std::thread::spawn(move || {
            let fail = |msg: String| Self::emit_ev(&emit, "connError", json!({ "kind": kind, "msg": msg }));
            // A sessão fica no perfil do Solas (a página invisível usa o mesmo perfil das abas):
            // aqui só se confere que ela existe; nada é copiado nem guardado.
            let signed_in = match kind.as_str() {
                "googleflow" => google_signed_in(&cookies),
                _ => false,
            };
            if !signed_in {
                return fail(format!("Não achei sua sessão do Google no Solas. Abra {} numa aba do Solas, entre na sua conta e depois clique em “Já entrei”.", entry.help_url));
            }
            let now = now_secs();
            let mut rec = SavedConnection {
                kind: kind.clone(),
                custom_entry: None,
                enabled: true,
                status: "ok".into(),
                account: "conta Google".into(),
                server_name: entry.name.clone(),
                last_error: String::new(),
                connected_at: now,
                last_ok: now,
                tools: Vec::new(),
                accounts: Vec::new(),
                enc_token: String::new(),
                enc_refresh: String::new(),
                expires_at: 0,
                client_id: String::new(),
                enc_client_secret: String::new(),
                token_endpoint: String::new(),
                resource: String::new(),
                custom_url: String::new(),
                custom_args: Vec::new(),
                enc_env: HashMap::new(),
                enc_headers: HashMap::new(),
            };
            Self::emit_ev(&emit, "connInstalling", json!({ "kind": kind }));
            match stdio_launch(&base_dir, &entry, &mut rec).and_then(|(cmd, args, env, _)| stdio_probe_mcp(&cmd, &args, &env)) {
                Ok(probe) => {
                    rec.account = Self::format_account_summary(&rec.account, "", probe.tools.len());
                    rec.tools = probe.tools;
                }
                Err(e) => return fail(format!("Sessão salva, mas o servidor do {} não subiu: {}", entry.name, e)),
            }
            if let Ok(mut st) = inner.lock() {
                st.saved.insert(kind.clone(), rec);
                Self::save_locked(&base_dir, &st.saved);
                let views = Self::build_views_locked(&catalog, &avora_tools, &st.saved);
                Self::emit_ev(&emit, "connections", json!({ "connections": views }));
            }
            Self::emit_ev(&emit, "connDone", json!({ "kind": kind, "name": entry.name }));
        });
    }

    /// Usa a sessão do iFood já logada numa aba do Solas (o login direto pela API cai no anti-robô).
    fn op_ifood_from_cookies(&self, cookies: HashMap<String, String>) {
        let Some(entry) = self.catalog.iter().find(|e| e.kind == "ifood").cloned() else {
            return;
        };
        let (inner, emit, base_dir, catalog, avora_tools) =
            (self.inner.clone(), self.emit.clone(), self.base_dir.clone(), self.catalog.clone(), self.avora_tools.clone());
        std::thread::spawn(move || {
            let dec = |v: &str| {
                let d = urlencoding_decode(v);
                d.trim_matches('"').to_string()
            };
            let find = |pred: &dyn Fn(&str) -> bool| -> String {
                let mut best = String::new();
                for (k, v) in &cookies {
                    let kl = k.to_ascii_lowercase();
                    if pred(&kl) {
                        let v = dec(v);
                        if v.len() > best.len() {
                            best = v;
                        }
                    }
                }
                best
            };
            let refresh = find(&|k| k.contains("refresh"));
            let access = find(&|k| k.contains("token") && !k.contains("refresh") && !k.contains("csrf") && !k.contains("push"));
            let access = if access.starts_with("eyJ") { access } else { String::new() };
            let device = find(&|k| k.contains("deviceid"));
            let session = find(&|k| k.contains("sessionid"));
            let account = find(&|k| k.contains("accountid"));
            if refresh.is_empty() && access.is_empty() {
                return Self::emit_ev(&emit, "connError", json!({ "kind": "ifood", "msg": "Não achei sua sessão do iFood. Entre na sua conta na aba do iFood que abri e depois clique em “Já entrei”." }));
            }
            let device = if device.is_empty() { uuid_v4() } else { device };
            let session = if session.is_empty() { uuid_v4() } else { session };
            let email = find(&|k| k.contains("email"));
            let label = if email.contains('@') { email } else { "conta do iFood".to_string() };
            Self::ifood_save(&inner, &emit, &base_dir, &catalog, &avora_tools, &entry, &access, &refresh, &account, &device, &session, label);
        });
    }

    fn op_ifood_otp_verify(&self, code: String) {
        let Some(entry) = self.catalog.iter().find(|e| e.kind == "ifood").cloned() else {
            return;
        };
        let inner = self.inner.clone();
        let emit = self.emit.clone();
        let base_dir = self.base_dir.clone();
        let catalog = self.catalog.clone();
        let avora_tools = self.avora_tools.clone();
        std::thread::spawn(move || {
            let fail = |msg: String| Self::emit_ev(&emit, "connError", json!({ "kind": "ifood", "msg": msg }));
            let Some(p) = inner.lock().ok().and_then(|mut st| st.ifood_pending.take()) else {
                return fail("Peça um novo código primeiro.".into());
            };
            let mut p = p;
            let mut step = || -> Result<(Value, String), String> {
                let otp = match p.otp.clone() {
                    Some(t) => t,
                    None => {
                        let t = ifood_post("/v2/identity-providers/OTP/access-tokens", &json!({ "key": p.key, "auth_code": code }), &p.device, &p.session)?;
                        let otp = t["access_token"].as_str().unwrap_or("").to_string();
                        if otp.is_empty() {
                            return Err("O iFood não aceitou o código.".into());
                        }
                        p.otp = Some(otp.clone());
                        otp
                    }
                };
                let email = if p.is_phone {
                    let c = ifood_post("/v1/identity-providers/OTP/challenges", &json!({ "token": otp, "tenant": "IFO" }), &p.device, &p.session)?;
                    find_email(&c).unwrap_or_default()
                } else {
                    p.identifier.clone()
                };
                let a = ifood_post(
                    "/v3/identity-providers/OTP/authentications",
                    &json!({ "tenant_id": "IFO", "token": otp, "device_id": p.device, "email": email }),
                    &p.device,
                    &p.session,
                )
                .map_err(|e| {
                    if p.is_phone && e.contains("(401)") {
                        format!("O iFood não aceitou o login pelo celular{}. Toque em Trocar / reenviar e entre com o e-mail da conta.", if email.is_empty() { " (não informou o e-mail da conta)" } else { "" })
                    } else {
                        e
                    }
                })?;
                if a["authenticated"].as_bool() != Some(true) {
                    return Err(a["error_message"].as_str().unwrap_or("O iFood recusou o código.").to_string());
                }
                Ok((a, email))
            };
            let (auth, email) = match step() {
                Ok(v) => v,
                Err(e) => {
                    // Código errado: mantém o pedido para tentar de novo
                    if let Ok(mut st) = inner.lock() {
                        st.ifood_pending = Some(p);
                    }
                    return fail(e);
                }
            };
            let s = |k: &str| auth[k].as_str().unwrap_or("").to_string();
            Self::ifood_save(&inner, &emit, &base_dir, &catalog, &avora_tools, &entry, &s("access_token"), &s("refresh_token"), &s("account_id"), &p.device, &p.session, email);
        });
    }

    /// Conecta mais uma conta num conector nativo (login no navegador, token ou formulário).
    fn op_connect_native(
        &self,
        entry: McpCatalogEntry,
        mode: String,
        token: String,
        fields: HashMap<String, String>,
    ) {
        let batch = entry.kind == "elevenlabs" && matches!(mode.as_str(), "oauth_batch" | "oauth_repair" | "oauth_reauth");
        let use_oauth = entry.auth == "oauth" || (entry.supports_token_fallback && (mode == "oauth" || batch))
            || (entry.supports_token_fallback && token.is_empty() && fields.is_empty() && mode != "token");
        if use_oauth {
            self.cancel_oauth();
        }
        let inner = self.inner.clone();
        let emit = self.emit.clone();
        let base_dir = self.base_dir.clone();
        let catalog = self.catalog.clone();
        let avora_tools = self.avora_tools.clone();
        std::thread::spawn(move || {
            let fail = |msg: String| Self::emit_ev(&emit, "connError", json!({ "kind": entry.kind, "msg": msg }));
            let (env, files_dir) = native_common(&base_dir);
            let resp = if use_oauth {
                if !entry.ready {
                    return fail(entry.help.clone());
                }
                let listener = match TcpListener::bind(("127.0.0.1", entry.oauth_port)) {
                    Ok(l) => l,
                    Err(e) => return fail(format!("Não consegui abrir a porta local do login: {}", e)),
                };
                let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
                let redirect_uri = format!("http://127.0.0.1:{}/callback", port);
                let state = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random_bytes(20));
                let verifier = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random_bytes(32));
                let start = match run_avora_bridge(&base_dir, "oauth-start", &json!({
                    "kind": entry.kind, "redirectUri": redirect_uri, "state": state, "verifier": verifier, "env": env
                })) {
                    Ok(v) if v["ok"].as_bool() == Some(true) => v,
                    Ok(v) => return fail(v["error"].as_str().unwrap_or("Falha ao iniciar login.").to_string()),
                    Err(e) => return fail(e),
                };
                let cancel_flag = Arc::new(AtomicBool::new(false));
                if let Ok(mut st) = inner.lock() {
                    st.active_oauth_cancel = Some(cancel_flag.clone());
                }
                Self::emit_ev(&emit, "connAuthUrl", json!({ "kind": entry.kind, "name": entry.name, "url": start["url"], "batch":batch }));
                let code = match wait_for_oauth_callback(listener, &state, &cancel_flag) {
                    Ok(c) => c,
                    Err(e) => return fail(e),
                };
                run_avora_bridge(&base_dir, "oauth-finish", &json!({
                    "kind": entry.kind, "code": code, "redirectUri": redirect_uri, "verifier": verifier,
                    "extra": start["extra"], "env": env, "filesDir": files_dir, "tz": "America/Sao_Paulo"
                }))
            } else {
                let cred = if !fields.is_empty() {
                    json!({ "token": "", "extra": fields })
                } else {
                    json!({ "token": token })
                };
                run_avora_bridge(&base_dir, "check", &json!({
                    "kind": entry.kind, "cred": cred, "env": env, "filesDir": files_dir, "tz": "America/Sao_Paulo"
                }))
                .map(|mut v| {
                    if v["cred"].is_null() {
                        v["cred"] = cred;
                    }
                    v
                })
            };
            let resp = match resp {
                Ok(v) if v["ok"].as_bool() == Some(true) => v,
                Ok(v) => return fail(v["error"].as_str().unwrap_or("Falha ao conectar.").to_string()),
                Err(e) => return fail(e),
            };
            let account = resp["account"].as_str().unwrap_or("").to_string();
            let mut acc = native_new_account(&account, &resp["cred"]);
            if !resp["usage"].is_null() {
                acc.usage = resp["usage"].clone();
                acc.usage_at = now_secs();
            }
            let tools = parse_bridge_tools(&resp["tools"]);
            let _guard = match eleven_guard(&base_dir, &entry.kind) {
                Ok(g) => g, Err(e) => return fail(e),
            };
            if let Ok(mut st) = inner.lock() {
                st.active_oauth_cancel = None;
                if _guard.is_some() {
                    if let Some(latest) = Self::load_saved(&base_dir).remove(&entry.kind) {
                        st.saved.insert(entry.kind.clone(), latest);
                    }
                }
                if batch {
                    let existing = st.saved.get(&entry.kind).and_then(|r| r.accounts.iter()
                        .find(|a| a.account.eq_ignore_ascii_case(&account)));
                    if mode == "oauth_reauth" {
                        if let Some(old) = existing {
                            acc.id.clone_from(&old.id);
                        }
                    } else if mode == "oauth_repair" {
                        let Some(old) = existing.filter(|a| a.status == "reconnect") else {
                            return fail("Essa conta não está pendente. Nenhuma conexão foi substituída.".into());
                        };
                        acc.id.clone_from(&old.id);
                    } else if existing.is_some() {
                        return fail("Conta já conectada. Escolha outra conta ou use Reconectar pendentes.".into());
                    }
                }
                native_upsert_account(&mut st.saved, &entry, acc, tools);
                Self::save_locked(&base_dir, &st.saved);
                let views = Self::build_views_locked(&catalog, &avora_tools, &st.saved);
                Self::emit_ev(&emit, "connections", json!({ "connections": views }));
            }
            Self::emit_ev(&emit, "connDone", json!({ "kind": entry.kind, "name": entry.name, "batch":batch, "account":account }));
        });
    }

    fn op_test(&self, kind: String) {
        self.op_test_ex(kind, false);
    }

    /// Atualiza créditos/uso das contas nativas ao abrir os detalhes (no máx. 1x por minuto).
    fn op_refresh_usage(&self, kind: String) {
        let fresh = self.inner.lock().ok().map_or(true, |st| {
            st.saved.get(&kind).map_or(true, |r| {
                r.accounts.is_empty() || r.accounts.iter().all(|a| now_secs() < a.usage_at + 60)
            })
        });
        let native = self.catalog.iter().any(|e| e.kind == kind && e.transport == "avora" && e.via.is_empty());
        if native && !fresh {
            self.op_test_ex(kind, true);
        }
    }

    /// WhatsApp do Solas: conecta (ou testa) pela ponte local; só fica "ok" se estiver pareado.
    fn op_whatsapp(&self, entry: McpCatalogEntry, test: bool) {
        let inner = self.inner.clone();
        let emit = self.emit.clone();
        let base_dir = self.base_dir.clone();
        let catalog = self.catalog.clone();
        let avora_tools = self.avora_tools.clone();
        std::thread::spawn(move || {
            let res = crate::wa_web::check(&base_dir);
            if let Ok(mut st) = inner.lock() {
                match &res {
                    Ok(account) => {
                        st.saved.remove(&entry.kind);
                        let tools = parse_bridge_tools(&crate::wa_web::tools(false));
                        native_upsert_account(&mut st.saved, &entry, native_new_account(account, &json!({})), tools);
                    }
                    Err(e) => {
                        if let Some(r) = st.saved.get_mut(&entry.kind) {
                            r.status = "error".into();
                            r.last_error = e.clone();
                        }
                    }
                }
                Self::save_locked(&base_dir, &st.saved);
                let views = Self::build_views_locked(&catalog, &avora_tools, &st.saved);
                Self::emit_ev(&emit, "connections", json!({ "connections": views }));
            }
            match res {
                Ok(_) if test => Self::emit_ev(&emit, "connTested", json!({ "kind": entry.kind, "ok": true })),
                Ok(_) => Self::emit_ev(&emit, "connDone", json!({ "kind": entry.kind, "name": entry.name })),
                Err(e) => Self::emit_ev(&emit, "connError", json!({ "kind": entry.kind, "msg": e })),
            }
        });
    }

    fn op_test_ex(&self, kind: String, quiet: bool) {
        let pair = self.inner.lock().ok().and_then(|st| {
            let entry = Self::find_entry_in(&self.catalog, &st.saved, &kind)?;
            let saved = st.saved.get(&kind)?.clone();
            Some((entry, saved))
        });
        let Some((entry, mut rec)) = pair else {
            return;
        };
        if entry.transport == "whatsapp" {
            if !quiet {
                self.op_whatsapp(entry, true);
            }
            return;
        }

        let inner = self.inner.clone();
        let emit = self.emit.clone();
        let base_dir = self.base_dir.clone();
        let catalog = self.catalog.clone();
        let avora_tools = self.avora_tools.clone();

        if entry.transport == "avora" {
            std::thread::spawn(move || {
                let (env, files_dir) = native_common(&base_dir);
                let mut errs = Vec::new();
                let guard = match eleven_guard(&base_dir, &entry.kind) {
                    Ok(g) => g,
                    Err(msg) => return Self::emit_ev(&emit, "connError", json!({"kind":entry.kind,"msg":msg})),
                };
                if guard.is_some() {
                    let Some(fresh) = Self::load_saved(&base_dir).remove(&entry.kind) else { return };
                    rec = fresh;
                }
                for a in rec.accounts.iter_mut() {
                    let cred: Value = serde_json::from_str(&dpapi_unprotect(&a.enc_cred)).unwrap_or_else(|_| json!({}));
                    let r = run_avora_bridge(&base_dir, "check", &json!({
                        "kind": entry.kind, "cred": cred, "env": env, "filesDir": files_dir, "tz": "America/Sao_Paulo"
                    }));
                    if let Ok(v) = &r {
                        if v["changed"] == true && v["cred"].is_object() {
                            let encrypted = dpapi_protect(&v["cred"].to_string());
                            if !encrypted.is_empty() { a.enc_cred = encrypted; }
                        }
                    }
                    match r {
                        Ok(v) if v["ok"].as_bool() == Some(true) => {
                            if !v["usage"].is_null() {
                                a.usage = v["usage"].clone();
                                a.usage_at = now_secs();
                            }
                            a.status = "ok".into();
                            a.last_error.clear();
                            a.last_ok = now_secs();
                        }
                        Ok(v) => {
                            if v["authError"] == true {
                                a.status = "reconnect".into();
                            } else if guard.is_none() {
                                a.status = "error".into();
                            }
                            a.last_error = v["error"].as_str().unwrap_or("").to_string();
                            errs.push(format!("{}: {}", a.account, a.last_error));
                        }
                        Err(e) => {
                            a.last_error = e.clone();
                            errs.push(e);
                        }
                    }
                }
                rec.status = if rec.accounts.iter().any(|a| a.status == "ok") { "ok" } else { "reconnect" }.into();
                rec.last_error = errs.join(" · ");
                if let Ok(mut st) = inner.lock() {
                    if guard.is_some() {
                        let Some(current) = st.saved.get_mut(&entry.kind) else { return };
                        for checked in rec.accounts {
                            if let Some(slot) = current.accounts.iter_mut().find(|a| a.id == checked.id) {
                                *slot = checked;
                            }
                        }
                        current.status = if current.accounts.iter().any(|a| a.status == "ok") { "ok" } else { "reconnect" }.into();
                        current.last_error = rec.last_error;
                    } else {
                        st.saved.insert(entry.kind.clone(), rec);
                    }
                    Self::save_locked(&base_dir, &st.saved);
                    let views = Self::build_views_locked(&catalog, &avora_tools, &st.saved);
                    Self::emit_ev(&emit, "connections", json!({ "connections": views }));
                }
                if quiet {
                } else if errs.is_empty() {
                    Self::emit_ev(&emit, "connTested", json!({ "kind": entry.kind, "ok": true }));
                } else {
                    Self::emit_ev(&emit, "connError", json!({ "kind": entry.kind, "msg": errs.join(" · ") }));
                }
            });
            return;
        }

        std::thread::spawn(move || {
            let res: Result<ProbeOk, String> = if entry.transport == "stdio" {
                stdio_launch(&base_dir, &entry, &mut rec)
                    .and_then(|(cmd, args, env, _)| stdio_probe_mcp(&cmd, &args, &env))
            } else {
                Self::refresh_token_if_needed(&mut rec);
                let tok = dpapi_unprotect(&rec.enc_token);
                let mut hdrs = Self::headers_for_entry(&entry, &tok);
                for (k, v) in &rec.enc_headers {
                    hdrs.push((k.clone(), dpapi_unprotect(v)));
                }
                let url = if !rec.custom_url.is_empty() {
                    &rec.custom_url
                } else {
                    &entry.url
                };
                match http_probe_mcp(url, &hdrs) {
                    Ok(p) => Ok(p),
                    Err(ProbeErr::Unauthorized { .. }) => {
                        rec.status = "reconnect".into();
                        Err("Acesso expirado ou revogado — reconecte este app.".into())
                    }
                    Err(ProbeErr::Other(m)) => {
                        rec.status = "error".into();
                        Err(m)
                    }
                }
            };

            match res {
                Ok(probe) => {
                    rec.status = "ok".into();
                    rec.last_ok = now_secs();
                    rec.last_error.clear();
                    rec.server_name = probe.server_name.clone();
                    rec.account = Self::format_account_summary(
                        &entry.name,
                        &probe.server_name,
                        probe.tools.len(),
                    );
                    rec.tools = probe.tools;
                    if let Ok(mut st) = inner.lock() {
                        st.saved.insert(kind.clone(), rec);
                        Self::save_locked(&base_dir, &st.saved);
                        let views = Self::build_views_locked(&catalog, &avora_tools, &st.saved);
                        Self::emit_ev(&emit, "connections", json!({ "connections": views }));
                    }
                    Self::emit_ev(&emit, "connTested", json!({ "kind": kind, "ok": true }));
                }
                Err(msg) => {
                    if rec.status == "ok" {
                        rec.status = "error".into();
                    }
                    rec.last_error = msg.clone();
                    if let Ok(mut st) = inner.lock() {
                        st.saved.insert(kind.clone(), rec);
                        Self::save_locked(&base_dir, &st.saved);
                        let views = Self::build_views_locked(&catalog, &avora_tools, &st.saved);
                        Self::emit_ev(&emit, "connections", json!({ "connections": views }));
                    }
                    Self::emit_ev(&emit, "connError", json!({ "kind": kind, "msg": msg }));
                }
            }
        });
    }

    fn op_add_custom_http(&self, url: String, name: String, token: String, header_name: String) {
        if !url.starts_with("https://") && !url.starts_with("http://") {
            Self::emit_ev(
                &self.emit,
                "connError",
                json!({ "kind": "__custom", "msg": "Cole uma URL válida começando com https:// ou http://." }),
            );
            return;
        }
        let host = parse_url_origin(&url)
            .map(|(o, _)| o.trim_start_matches("https://").trim_start_matches("http://").to_string())
            .unwrap_or_else(|| "mcp".into());
        let display_name = if !name.is_empty() { name } else { host.clone() };
        let slug: String = display_name
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .trim_matches('-')
            .to_string();
        let kind = format!(
            "mcp-{}",
            if slug.is_empty() {
                new_id("srv")
            } else {
                slug
            }
        );

        let entry = McpCatalogEntry {
            kind: kind.clone(),
            name: display_name,
            description: format!("Servidor MCP remoto em {}", host),
            category: "Seus servidores".into(),
            transport: "http".into(),
            auth: if !token.is_empty() { "token" } else { "oauth" }.into(),
            supports_token_fallback: true,
            url: url.clone(),
            token_header: if header_name.is_empty() {
                "Authorization".into()
            } else {
                header_name.clone()
            },
            token_prefix: if header_name.is_empty() || header_name.eq_ignore_ascii_case("authorization") {
                "Bearer ".into()
            } else {
                String::new()
            },
            command: String::new(),
            args: Vec::new(),
            arg_prompt: None,
            env_fields: Vec::new(),
            help: "Servidor MCP remoto adicionado por endereço.".into(),
            help_url: String::new(),
            custom: true,
            via: String::new(),
            oauth_port: 0,
            apps: Vec::new(),
            pooled: false,
            ready: true,
        };

        // Registra como custom (mesmo antes de autenticar) para que op_connect encontre
        if let Ok(mut st) = self.inner.lock() {
            st.saved.entry(kind.clone()).or_insert(SavedConnection {
                kind: kind.clone(),
                accounts: Vec::new(),
                custom_entry: Some(entry),
                enabled: true,
                status: "disconnected".into(),
                account: String::new(),
                server_name: String::new(),
                last_error: String::new(),
                connected_at: 0,
                last_ok: 0,
                tools: Vec::new(),
                enc_token: String::new(),
                enc_refresh: String::new(),
                expires_at: 0,
                client_id: String::new(),
                enc_client_secret: String::new(),
                token_endpoint: String::new(),
                resource: String::new(),
                custom_url: url,
                custom_args: Vec::new(),
                enc_env: HashMap::new(),
                enc_headers: HashMap::new(),
            });
            Self::save_locked(&self.base_dir, &st.saved);
        }
        self.emit_connections();

        // Já tenta conectar automaticamente!
        let mode = if token.is_empty() { "oauth" } else { "token" }.to_string();
        self.op_connect(kind, mode, token, String::new(), HashMap::new());
    }

    fn op_add_custom_stdio(
        &self,
        name: String,
        command: String,
        args: Vec<String>,
        env_map: HashMap<String, String>,
    ) {
        if command.is_empty() {
            Self::emit_ev(
                &self.emit,
                "connError",
                json!({ "kind": "__custom", "msg": "Informe o comando do servidor MCP (ex.: npx, uvx, node, python)." }),
            );
            return;
        }
        let display_name = if !name.is_empty() {
            name
        } else {
            command.clone()
        };
        let slug: String = display_name
            .to_ascii_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect::<String>()
            .trim_matches('-')
            .to_string();
        let kind = format!(
            "mcp-{}",
            if slug.is_empty() {
                new_id("local")
            } else {
                slug
            }
        );

        let entry = McpCatalogEntry {
            kind: kind.clone(),
            name: display_name,
            description: format!("Servidor MCP local ({} {})", command, args.join(" ")),
            category: "Seus servidores".into(),
            transport: "stdio".into(),
            auth: "none".into(),
            supports_token_fallback: false,
            url: String::new(),
            token_header: String::new(),
            token_prefix: String::new(),
            command,
            args,
            arg_prompt: None,
            env_fields: Vec::new(),
            help: "Servidor MCP local executado via stdio.".into(),
            help_url: String::new(),
            custom: true,
            via: String::new(),
            oauth_port: 0,
            apps: Vec::new(),
            pooled: false,
            ready: true,
        };

        if let Ok(mut st) = self.inner.lock() {
            st.saved.entry(kind.clone()).or_insert(SavedConnection {
                kind: kind.clone(),
                accounts: Vec::new(),
                custom_entry: Some(entry),
                enabled: true,
                status: "disconnected".into(),
                account: String::new(),
                server_name: String::new(),
                last_error: String::new(),
                connected_at: 0,
                last_ok: 0,
                tools: Vec::new(),
                enc_token: String::new(),
                enc_refresh: String::new(),
                expires_at: 0,
                client_id: String::new(),
                enc_client_secret: String::new(),
                token_endpoint: String::new(),
                resource: String::new(),
                custom_url: String::new(),
                custom_args: Vec::new(),
                enc_env: HashMap::new(),
                enc_headers: HashMap::new(),
            });
            Self::save_locked(&self.base_dir, &st.saved);
        }
        self.emit_connections();
        self.op_connect(kind, String::new(), String::new(), String::new(), env_map);
    }

    fn op_detect_local_mcps(&self) {
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\"));
        let existing_names: std::collections::HashSet<String> = self
            .inner
            .lock()
            .ok()
            .map(|st| {
                st.saved
                    .values()
                    .filter(|s| s.status == "ok")
                    .map(|s| {
                        s.custom_entry
                            .as_ref()
                            .map(|e| e.name.to_ascii_lowercase())
                            .unwrap_or_else(|| s.kind.to_ascii_lowercase())
                    })
                    .collect()
            })
            .unwrap_or_default();

        let mut found: Vec<DetectedLocalMcp> = Vec::new();
        let skip_internal = ["node_repl", "cua_repl", "browser_use"];

        // 1. ~/.claude.json -> mcpServers
        if let Ok(raw) = std::fs::read_to_string(home.join(".claude.json")) {
            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                if let Some(obj) = v["mcpServers"].as_object() {
                    for (name, cfg) in obj {
                        if skip_internal.contains(&name.as_str()) {
                            continue;
                        }
                        if let Some(u) = cfg["url"].as_str() {
                            found.push(DetectedLocalMcp {
                                already_added: existing_names.contains(&name.to_ascii_lowercase()),
                                name: name.clone(),
                                source: "Claude Code".into(),
                                transport: "http".into(),
                                url: u.to_string(),
                                command: String::new(),
                                args: Vec::new(),
                            });
                        } else if let Some(cmd) = cfg["command"].as_str() {
                            let args = cfg["args"]
                                .as_array()
                                .map(|a| {
                                    a.iter()
                                        .filter_map(|x| x.as_str().map(|s| s.to_string()))
                                        .collect()
                                })
                                .unwrap_or_default();
                            found.push(DetectedLocalMcp {
                                already_added: existing_names.contains(&name.to_ascii_lowercase()),
                                name: name.clone(),
                                source: "Claude Code".into(),
                                transport: "stdio".into(),
                                url: String::new(),
                                command: cmd.to_string(),
                                args,
                            });
                        }
                    }
                }
            }
        }

        // 2. ~/.codex/config.toml -> [mcp_servers.<name>]
        if let Ok(raw) = std::fs::read_to_string(home.join(".codex").join("config.toml")) {
            let mut cur_name: Option<String> = None;
            let mut cur_cmd = String::new();
            let mut cur_url = String::new();
            let mut cur_args: Vec<String> = Vec::new();

            let flush = |name_opt: &mut Option<String>,
                         cmd: &mut String,
                         url: &mut String,
                         args: &mut Vec<String>,
                         out: &mut Vec<DetectedLocalMcp>| {
                if let Some(nm) = name_opt.take() {
                    if !skip_internal.contains(&nm.as_str())
                        && !out.iter().any(|x| x.name.eq_ignore_ascii_case(&nm))
                    {
                        if !url.is_empty() {
                            out.push(DetectedLocalMcp {
                                already_added: existing_names.contains(&nm.to_ascii_lowercase()),
                                name: nm,
                                source: "Codex".into(),
                                transport: "http".into(),
                                url: url.clone(),
                                command: String::new(),
                                args: Vec::new(),
                            });
                        } else if !cmd.is_empty() {
                            out.push(DetectedLocalMcp {
                                already_added: existing_names.contains(&nm.to_ascii_lowercase()),
                                name: nm,
                                source: "Codex".into(),
                                transport: "stdio".into(),
                                url: String::new(),
                                command: cmd.clone(),
                                args: args.clone(),
                            });
                        }
                    }
                }
                cmd.clear();
                url.clear();
                args.clear();
            };

            for line in raw.lines() {
                let t = line.trim();
                if t.starts_with('[') && t.ends_with(']') {
                    flush(&mut cur_name, &mut cur_cmd, &mut cur_url, &mut cur_args, &mut found);
                    let hdr = &t[1..t.len() - 1];
                    if let Some(rest) = hdr.strip_prefix("mcp_servers.") {
                        if !rest.contains('.') {
                            cur_name = Some(rest.trim_matches('"').to_string());
                        }
                    }
                } else if cur_name.is_some() {
                    if let Some((k, v)) = t.split_once('=') {
                        let k = k.trim();
                        let v = v.trim();
                        if k == "command" {
                            cur_cmd = v.trim_matches(|c| c == '"' || c == '\'').to_string();
                        } else if k == "url" {
                            cur_url = v.trim_matches(|c| c == '"' || c == '\'').to_string();
                        } else if k == "args" && v.starts_with('[') && v.ends_with(']') {
                            let inner_s = &v[1..v.len() - 1];
                            cur_args = inner_s
                                .split(',')
                                .map(|x| x.trim().trim_matches(|c| c == '"' || c == '\'').to_string())
                                .filter(|x| !x.is_empty())
                                .collect();
                        }
                    }
                }
            }
            flush(&mut cur_name, &mut cur_cmd, &mut cur_url, &mut cur_args, &mut found);
        }

        Self::emit_ev(&self.emit, "localMcpsDetected", json!({ "servers": found }));
    }

    // ───────────────────────────── injeção On-Demand via Solas MCP Hub ─────────────────────────────

    /// Verifica rapidamente se existe pelo menos 1 conector conectado e ativo.
    #[allow(dead_code)]
    pub fn has_active_connections(&self) -> bool {
        self.inner
            .lock()
            .ok()
            .map(|st| st.saved.values().any(|s| s.enabled && s.status == "ok"))
            .unwrap_or(false)
    }

    /// Roblox Studio vira MCP nativo nos agentes (igual fora do Solas) quando o conector está ativo.
    /// O exe é resolvido na versão atual do Studio a cada sessão.
    fn roblox_native(&self) -> Option<Value> {
        let on = self
            .inner
            .lock()
            .ok()
            .map(|st| st.saved.get("mcp-roblox-studio").map(|r| r.enabled).unwrap_or(false))
            .unwrap_or(false);
        if !on {
            return None;
        }
        let exe = current_studio_mcp_exe()?;
        Some(json!({ "command": exe.to_string_lossy(), "args": [] }))
    }

    /// Gera uma configuração temporária do Solas MCP Hub por execução.
    /// Sempre ativo para expor Solas Universal Skills (`solas_skill_*`), conexões e ferramentas de agentes.
    pub(super) fn build_claude_mcp_config_for(
        &self,
        agent_id: Option<&str>,
        conv_id: Option<&str>,
        channel: Option<&str>,
    ) -> Option<ClaudeConfig> {
        let aid = agent_id.filter(|s| !s.is_empty());
        let cid = conv_id.filter(|s| !s.is_empty());
        let exe = std::env::current_exe().ok()?;
        let mut hub_args: Vec<String> = vec![
            "--mcp-hub".into(),
            self.base_dir.to_string_lossy().into_owned(),
            "--provider".into(),
            "claude".into(),
        ];
        if let Some(id) = aid {
            hub_args.push("--agent".into());
            hub_args.push(id.to_string());
        }
        if let Some(c) = cid {
            hub_args.push("--conv".into());
            hub_args.push(c.to_string());
        }
        let mut root = json!({
            "mcpServers": {
                "solas": {
                    "type": "stdio",
                    "command": exe.to_string_lossy(),
                    "args": hub_args
                }
            }
        });
        if let Some(mut rb) = self.roblox_native() {
            rb["type"] = json!("stdio");
            root["mcpServers"]["mcp-roblox-studio"] = rb;
        }
        // Um arquivo por processo. Chats simultâneos não podem compartilhar a chave do turno.
        if let Some(ch) = channel {
            root["mcpServers"]["solas"]["env"] = json!({(super::questions::ENV): ch});
        }
        let path = self.base_dir.join(format!("{}.json", super::new_id("runtime_mcp")));
        let cfg = ClaudeConfig(path);
        std::fs::write(&cfg.0, root.to_string()).ok()?;
        Some(cfg)
    }

    /// Antigravity (`agy`) só lê MCPs de `<home>/.gemini/antigravity/mcp_config.json`.
    pub fn sync_antigravity_mcp_for(
        &self,
        agy_home: &Path,
        agent_id: Option<&str>,
        conv_id: Option<&str>,
    ) {
        if let Some(user_home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
            if user_home != agy_home {
                Self::write_agy_mcp_entry(&user_home, "solas", None);
            }
        }
        let aid = agent_id.filter(|s| !s.is_empty());
        let cid = conv_id.filter(|s| !s.is_empty());
        let want = std::env::current_exe().ok().map(|exe| {
            let mut hub_args: Vec<String> = vec![
                "--mcp-hub".into(),
                self.base_dir.to_string_lossy().into_owned(),
                "--provider".into(),
                "antigravity".into(),
            ];
            if let Some(id) = aid {
                hub_args.push("--agent".into());
                hub_args.push(id.to_string());
            }
            if let Some(c) = cid {
                hub_args.push("--conv".into());
                hub_args.push(c.to_string());
            }
            json!({
                "command": exe.to_string_lossy(),
                "args": hub_args,
                "env": {},
                "disabled": false
            })
        });
        Self::write_agy_mcp_entry(agy_home, "solas", want);
        let rb = self.roblox_native().map(|mut v| {
            v["env"] = json!({});
            v["disabled"] = json!(false);
            v
        });
        Self::write_agy_mcp_entry(agy_home, "mcp-roblox-studio", rb);
    }

    /// O agy mudou de lugar o arquivo de MCPs: até ~1.4 lia `.gemini/antigravity/mcp_config.json`;
    /// a partir de 1.5 (`agy mcp add`) lê `.gemini/config/mcp_config.json`. Escreve nos dois.
    fn write_agy_mcp_entry(home: &Path, name: &str, want: Option<Value>) {
        for sub in ["config", "antigravity"] {
            Self::write_agy_mcp_file(&home.join(".gemini").join(sub), name, want.clone());
        }
    }

    fn write_agy_mcp_file(dir: &Path, name: &str, want: Option<Value>) {
        let path = dir.join("mcp_config.json");
        let mut root: Value = match std::fs::read_to_string(&path) {
            Ok(raw) if raw.trim().is_empty() => json!({}),
            Ok(raw) => match serde_json::from_str::<Value>(&raw) {
                Ok(v) if v.is_object() => v,
                _ => return, // arquivo do usuário ilegível: não sobrescreve
            },
            Err(_) => {
                if want.is_none() {
                    return;
                }
                json!({})
            }
        };
        if !root["mcpServers"].is_object() {
            root["mcpServers"] = json!({});
        }
        let Some(servers) = root["mcpServers"].as_object_mut() else { return };
        let changed = match want {
            Some(w) => {
                if servers.get(name) != Some(&w) {
                    servers.insert(name.into(), w);
                    true
                } else {
                    false
                }
            }
            None => servers.remove(name).is_some(),
        };
        if changed {
            let _ = std::fs::create_dir_all(&dir);
            if let Ok(txt) = serde_json::to_string_pretty(&root) {
                let _ = std::fs::write(&path, txt);
            }
        }
    }

    /// Injeta o **Solas MCP Hub** sob demanda no Codex via `-c mcp_servers.solas.*`.
    /// Para agentes especializados (`agent_id.is_some()`), sempre ativa o Hub para expor as ferramentas `agent_*`.
    pub fn apply_codex_mcp_args_for(
        &self,
        cmd: &mut Command,
        agent_id: Option<&str>,
        conv_id: Option<&str>,
        channel: Option<&str>,
    ) {
        let aid = agent_id.filter(|s| !s.is_empty());
        let cid = conv_id.filter(|s| !s.is_empty());
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let toml_str = |s: &str| serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into());
        let exe_s = exe.to_string_lossy();
        let dir_s = self.base_dir.to_string_lossy();
        let mut parts: Vec<String> = vec![
            "\"--mcp-hub\"".into(),
            toml_str(&dir_s),
            "\"--provider\"".into(),
            "\"codex\"".into(),
        ];
        if let Some(id) = aid {
            parts.push("\"--agent\"".into());
            parts.push(toml_str(id));
        }
        if let Some(c) = cid {
            parts.push("\"--conv\"".into());
            parts.push(toml_str(c));
        }
        let args_toml = format!("mcp_servers.solas.args=[{}]", parts.join(","));
        cmd.args([
            "-c",
            &format!("mcp_servers.solas.command={}", toml_str(&exe_s)),
            "-c",
            &args_toml,
            "-c",
            "mcp_servers.solas.startup_timeout_sec=15",
            "-c",
            "mcp_servers.solas.tool_timeout_sec=120",
        ]);
        // Só a ferramenta interativa admite espera longa. Os conectores mantêm o limite normal.
        if let Some(ch) = channel {
            cmd.args([
                "-c", &format!("mcp_servers.questions.command={}", toml_str(&exe_s)),
                "-c", &format!("mcp_servers.questions.args=[\"--mcp-hub\",{},\"--questions-only\"]", toml_str(&dir_s)),
                "-c", &format!("mcp_servers.questions.env.{}={}", super::questions::ENV, toml_str(ch)),
                "-c", "mcp_servers.questions.tool_timeout_sec=86400",
            ]);
        }
        if let Some(rb) = self.roblox_native() {
            let c = rb["command"].as_str().unwrap_or("");
            cmd.args([
                "-c",
                &format!("mcp_servers.roblox_studio.command={}", toml_str(c)),
                "-c",
                "mcp_servers.roblox_studio.startup_timeout_sec=20",
                "-c",
                "mcp_servers.roblox_studio.tool_timeout_sec=300",
            ]);
        }
    }
}

// ═══════════════════════════ ⭐ SOLAS ON-DEMAND MCP HUB (STDIO SERVER) ═══════════════════════════
//
// Processo leve executado via `solas.exe --mcp-hub <data>/ai` tanto pelo Claude Code quanto
// pelo Codex CLI. Expõe apenas 2 meta-ferramentas compactas (`solas_tools` e `solas_call`) e
// conecta/inicializa cada servidor MCP downstream SOMENTE sob demanda quando a IA precisa!

struct HubHttpSession {
    session_id: Option<String>,
    protocol_version: String,
    initialized: bool,
}

struct HubStdioSession {
    pid: u32,
    stdin: std::process::ChildStdin,
    stdout: BufReader<std::process::ChildStdout>,
    next_id: u64,
}

impl HubStdioSession {
    fn spawn(command: &str, args: &[String], env: &HashMap<String, String>) -> Result<Self, String> {
        let (bin, final_args) = resolve_stdio_command(command, args);
        let mut cmd = Command::new(&bin);
        cmd.args(&final_args)
            .creation_flags(CREATE_NO_WINDOW)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        for (k, v) in env {
            if !k.is_empty() {
                cmd.env(k, v);
            }
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Falha ao iniciar servidor MCP local '{}': {}", command, e))?;
        let pid = child.id();
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Falha ao abrir stdin do servidor MCP local.".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Falha ao abrir stdout do servidor MCP local.".to_string())?;

        let mut sess = Self {
            pid,
            stdin,
            stdout: BufReader::new(stdout),
            next_id: 1,
        };
        let _ = sess.rpc(
            "initialize",
            Some(json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {},
                "clientInfo": { "name": "solas", "title": "Solas Browser", "version": "1.0" }
            })),
        )?;
        let _ = writeln!(
            sess.stdin,
            "{}",
            json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
        );
        let _ = sess.stdin.flush();
        Ok(sess)
    }

    fn rpc(&mut self, method: &str, params: Option<Value>) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let mut msg = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
        });
        if let Some(p) = params {
            msg["params"] = p;
        }
        writeln!(self.stdin, "{}", msg)
            .and_then(|_| self.stdin.flush())
            .map_err(|e| format!("Falha ao enviar RPC para servidor MCP local: {}", e))?;

        let mut line = String::new();
        for _ in 0..128 {
            line.clear();
            let n = self
                .stdout
                .read_line(&mut line)
                .map_err(|e| format!("Falha ao ler stdout do servidor MCP local: {}", e))?;
            if n == 0 {
                return Err("O servidor MCP local encerrou antes de responder.".into());
            }
            let t = line.trim();
            if !t.starts_with('{') {
                continue;
            }
            if let Ok(v) = serde_json::from_str::<Value>(t) {
                let got_id = v["id"].as_u64() == Some(id)
                    || v["id"].as_str().and_then(|s| s.parse::<u64>().ok()) == Some(id);
                if got_id && v["method"].is_null() {
                    if let Some(err) = v.get("error").filter(|e| !e.is_null()) {
                        return Err(err["message"].as_str().unwrap_or("Erro MCP").to_string());
                    }
                    return Ok(v["result"].clone());
                }
            }
        }
        Err("Tempo excedido aguardando resposta do servidor MCP local.".into())
    }
}

impl Drop for HubStdioSession {
    fn drop(&mut self) {
        kill_process_tree(self.pid);
    }
}

/// Leitura declarada pelo conector ou, quando ele não informa, nome que só pode ser de leitura.
pub(super) fn reads_only(t: &McpToolInfo) -> bool {
    let n = t.name.to_ascii_lowercase();
    // Abrem a conversa ou mexem na tela do dono: só a pedido, nunca em vigia automática.
    if matches!(n.as_str(), "whatsapp_read" | "whatsapp_search") { return false; }
    let word = |list: &[&str]| n.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| list.contains(&w));
    !t.destructive
        && (t.read_only
            || (word(&["get", "list", "search", "filter", "find", "read", "fetch", "query", "buscar", "listar", "ler"])
                && !word(&["create", "update", "delete", "send", "add", "set", "remove", "move", "execute", "run", "write", "post", "start", "stop", "resolve", "attach"])))
}

pub(super) struct McpHubRuntime {
    base_dir: PathBuf,
    catalog: Vec<McpCatalogEntry>,
    saved: HashMap<String, SavedConnection>,
    http_agent: ureq::Agent,
    http_sessions: HashMap<String, HubHttpSession>,
    stdio_sessions: HashMap<String, HubStdioSession>,
    rpc_seq: u64,
    avora_tools: HashMap<String, Vec<McpToolInfo>>,
    /// Quem chama, para o porteiro (guard.rs). Vazio = o próprio Solas.
    pub(super) caller: super::guard::Caller,
}

impl McpHubRuntime {
    pub(super) fn new(base_dir: PathBuf) -> Self {
        let saved = McpManager::load_saved(&base_dir);
        let (catalog, avora_tools) = full_catalog(&base_dir);
        Self {
            base_dir,
            catalog,
            avora_tools,
            saved,
            http_agent: ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(12))
                .timeout_read(Duration::from_secs(60))
                .timeout_write(Duration::from_secs(15))
                .build(),
            http_sessions: HashMap::new(),
            stdio_sessions: HashMap::new(),
            rpc_seq: 10,
            caller: Default::default(),
        }
    }

    fn reload_saved(&mut self) {
        self.saved = McpManager::load_saved(&self.base_dir);
    }

    fn active_pairs(&self) -> Vec<(McpCatalogEntry, SavedConnection)> {
        let mut out = Vec::new();
        for (k, rec) in &self.saved {
            if !rec.enabled || rec.status != "ok" {
                continue;
            }
            if let Some(entry) = McpManager::find_entry_in(&self.catalog, &self.saved, k) {
                out.push((entry, rec.clone()));
            }
        }
        // Apps que usam as contas de outro (ex.: Shopee/AliExpress via Apify)
        for e in &self.catalog {
            if e.via.is_empty() || self.saved.contains_key(&e.kind) {
                continue;
            }
            if let Some(src) = self.saved.get(&e.via).filter(|r| r.enabled && r.status == "ok") {
                let mut rec = src.clone();
                rec.kind = e.kind.clone();
                rec.tools = Vec::new();
                out.push((e.clone(), rec));
            }
        }
        for (e, rec) in out.iter_mut() {
            if e.transport == "avora" {
                if let Some(tools) = self.avora_tools.get(&e.kind).filter(|t| !t.is_empty()) {
                    rec.tools.clone_from(tools);
                }
            }
            if e.transport == "whatsapp" {
                // "Só leitura" esconde o envio
                rec.tools = parse_bridge_tools(&crate::wa_web::tools(crate::wa_web::read_only_for_ai_dir(&self.base_dir)));
            }
        }
        out.sort_by(|a, b| a.0.kind.cmp(&b.0.kind));
        out
    }

    /// O que a IA e o Radar veem: o login do Google dá lugar aos apps dele.
    fn listed_pairs(&self) -> Vec<(McpCatalogEntry, SavedConnection)> {
        let mut all = self.active_pairs();
        if all.iter().any(|(e, _)| e.via == GOOGLE) {
            all.retain(|(e, _)| e.kind != GOOGLE);
        }
        all
    }

    /// Apps conectados e suas ferramentas de leitura (fontes possíveis para o radar).
    pub(super) fn sources(&self) -> Vec<Value> {
        self.listed_pairs().into_iter().filter_map(|(e, rec)| {
            let tools: Vec<Value> = rec.tools.iter().filter(|t| reads_only(t))
                .map(|t| json!({ "name": t.name, "title": t.title, "description": super::truncate_str(&t.description, 180), "schema": t.input_schema }))
                .collect();
            (!tools.is_empty()).then(|| json!({ "app": e.kind, "name": e.name, "tools": tools }))
        }).collect()
    }

    /// Contas de um app Google/Instagram com mais de um login.
    pub(super) fn pooled_accounts(&self, app: &str) -> Vec<String> {
        let app = self.catalog.iter().find(|e| e.kind == app && !e.via.is_empty()).map_or(app, |e| e.via.as_str());
        if !matches!(app, "google" | "instagram") { return Vec::new(); }
        self.saved.get(app).map(|r| r.accounts.iter().filter(|a| a.status == "ok" && !a.account.is_empty())
            .map(|a| a.account.clone()).collect()).unwrap_or_default()
    }

    /// Leitura direta pelo código, sem IA e sem cortar a resposta. Recusa o que não for leitura.
    pub(super) fn read(&mut self, app: &str, tool: &str, args: Value) -> Result<String, String> {
        self.reload_saved();
        let (entry, mut rec) = self.find_active(app).ok_or_else(|| format!("'{}' não está conectado ou está pausado.", app))?;
        if !rec.tools.iter().any(|t| t.name == tool && reads_only(t)) {
            return Err(format!("'{}' não é uma ferramenta de leitura de {}.", tool, entry.name));
        }
        let (text, is_err) = match entry.transport.as_str() {
            "avora" => (native_call(&self.base_dir, &mut self.saved, &entry, tool, args)?, false),
            "whatsapp" => (crate::wa_web::call(&self.base_dir, tool, &args)?, false),
            "stdio" => self.call_stdio_lazy(&entry, &rec, tool, args)?,
            _ => self.call_http_lazy(&entry, &mut rec, tool, args)?,
        };
        if is_err { Err(super::truncate_str(&text, 240)) } else { Ok(text) }
    }

    fn find_active(&self, query_app: &str) -> Option<(McpCatalogEntry, SavedConnection)> {
        let q = query_app.trim().to_ascii_lowercase();
        if q.is_empty() {
            return None;
        }
        let all = self.active_pairs();
        all.iter()
            .find(|(e, _)| e.kind.eq_ignore_ascii_case(&q))
            .or_else(|| all.iter().find(|(e, _)| e.name.eq_ignore_ascii_case(&q)))
            .or_else(|| google_alias(&q).and_then(|k| all.iter().find(|(e, _)| e.kind == k)))
            .or_else(|| {
                all.iter()
                    .find(|(e, _)| e.kind.to_ascii_lowercase().contains(&q) || e.name.to_ascii_lowercase().contains(&q))
            })
            .cloned()
    }

    pub(super) fn build_hub_tools(&mut self) -> Value {
        self.reload_saved();
        let pairs = self.listed_pairs();
        let summary_list: Vec<String> = pairs
            .iter()
            // Sem contagem de tools: a descrição das ferramentas precisa ficar idêntica entre
            // turnos (a contagem mudava ao conectar sob demanda e invalidava o cache de prompt).
            .map(|(e, _)| e.kind.clone())
            .collect();
        // `active_pairs` vem de um HashMap (ordem aleatória a cada processo do hub) → ordena.
        let mut summary_list = summary_list;
        summary_list.sort();
        summary_list.dedup();
        let apps_hint = if summary_list.is_empty() {
            "No apps currently enabled.".to_string()
        } else {
            format!("Connected apps: {}.", summary_list.join(", "))
        };

        json!([
            {
                "name": "solas_tools",
                "title": "Inspect Solas Connectors",
                "description": format!(
                    "On-demand discovery for apps connected in Solas Browser. {} Call with `app` (and optional `query` keyword or exact `tools` array) to inspect tool names and exact JSON input schemas before calling solas_call.",
                    apps_hint
                ),
                "annotations": { "readOnlyHint": true, "destructiveHint": false },
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "app": {
                            "type": "string",
                            "description": "Connector slug (e.g. 'exa', 'clickup', 'github'). Omit to list all connected apps."
                        },
                        "query": {
                            "type": "string",
                            "description": "Optional keyword to filter tools by name or description (recommended on apps with many tools)."
                        },
                        "tools": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "Optional exact tool names (up to 8) to fetch full JSON input schemas."
                        }
                    }
                }
            },
            {
                "name": "solas_call",
                "title": "Run Solas Connector Tool",
                "description": format!(
                    "Execute a tool on an app connected in Solas Browser (connects lazily on first use). {} Check exact tool names and parameter schemas with solas_tools first. Apps with several accounts (e.g. gmail, instagram, apify) accept an extra `conta` argument (account label/e-mail) to pick one; without it Solas picks (and pools credits) automatically.",
                    apps_hint
                ),
                "inputSchema": {
                    "type": "object",
                    "properties": {
                        "app": {
                            "type": "string",
                            "description": "Connected app slug (e.g. 'exa', 'clickup', 'github')."
                        },
                        "tool": {
                            "type": "string",
                            "description": "Exact MCP tool name returned by solas_tools."
                        },
                        "arguments": {
                            "type": "object",
                            "description": "Arguments matching the tool's inputSchema."
                        }
                    },
                    "required": ["app", "tool"]
                }
            }
        ])
    }

    fn ensure_schemas_cached(&mut self, entry: &McpCatalogEntry, rec: &mut SavedConnection) {
        let missing_schemas = rec.tools.is_empty()
            || rec.tools.iter().all(|t| t.input_schema.is_null());
        // Conexões antigas do Flow ainda podem anunciar o catálogo do servidor anterior.
        let legacy_flow = entry.kind == "googleflow"
            && !rec.tools.iter().any(|t| t.name == "flow_options");
        if !missing_schemas && !legacy_flow {
            return;
        }
        if entry.transport == "avora" {
            rec.tools = self.avora_tools.get(&entry.kind).cloned().unwrap_or_default();
            return;
        }
        let refreshed = if entry.transport == "stdio" {
            match stdio_launch(&self.base_dir, entry, rec) {
                Ok((cmd, args, env, changed)) => {
                    if changed {
                        self.saved.insert(entry.kind.clone(), rec.clone());
                        McpManager::save_locked(&self.base_dir, &self.saved);
                    }
                    stdio_probe_mcp(&cmd, &args, &env).ok()
                }
                Err(_) => None,
            }
        } else {
            if McpManager::refresh_token_if_needed(rec) {
                if let Some(slot) = self.saved.get_mut(&entry.kind) {
                    *slot = rec.clone();
                    McpManager::save_locked(&self.base_dir, &self.saved);
                }
            }
            let tok = dpapi_unprotect(&rec.enc_token);
            let mut hdrs = McpManager::headers_for_entry(entry, &tok);
            for (k, v) in &rec.enc_headers {
                hdrs.push((k.clone(), dpapi_unprotect(v)));
            }
            let url = if !rec.custom_url.is_empty() {
                &rec.custom_url
            } else {
                &entry.url
            };
            http_probe_mcp(url, &hdrs).ok()
        };

        if let Some(probe) = refreshed {
            rec.tools = probe.tools;
            if let Some(slot) = self.saved.get_mut(&entry.kind) {
                slot.tools = rec.tools.clone();
                McpManager::save_locked(&self.base_dir, &self.saved);
            }
        }
    }

    pub(super) fn handle_solas_tools(&mut self, args: &Value) -> (String, bool) {
        self.reload_saved();
        let app_q = args["app"].as_str().unwrap_or("").trim();
        let kw = args["query"].as_str().unwrap_or("").trim().to_ascii_lowercase();
        let exact_names: Vec<String> = args["tools"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        if app_q.is_empty() {
            let pairs = self.listed_pairs();
            if pairs.is_empty() {
                return ("No Solas connections are currently connected and enabled.".into(), false);
            }
            let mut lines = Vec::with_capacity(pairs.len() + 1);
            lines.push(format!("Connected & active Solas apps ({}):", pairs.len()));
            for (e, s) in pairs {
                lines.push(format!(
                    "- `{}` ({}, {} tools): {}",
                    e.kind,
                    e.name,
                    s.tools.len(),
                    truncate_str(&e.description, 110)
                ));
            }
            lines.push("\nCall `solas_tools` with `app=\"<slug>\"` (and optional `query`) to inspect tools on demand.".into());
            return (lines.join("\n"), false);
        }

        let Some((entry, mut rec)) = self.find_active(app_q) else {
            let avail: Vec<String> = self.listed_pairs().into_iter().map(|(e, _)| e.kind).collect();
            return (
                format!(
                    "App '{}' is not connected or is paused in Solas. Available connected apps: {}",
                    app_q,
                    if avail.is_empty() { "(none)".into() } else { avail.join(", ") }
                ),
                true,
            );
        };

        if entry.kind == GOOGLE && kw.is_empty() && exact_names.is_empty() {
            let kids: Vec<String> = self.listed_pairs().into_iter().filter(|(e, _)| e.via == GOOGLE)
                .map(|(e, r)| format!("- `{}` ({}, {} tools)", e.kind, e.name, r.tools.len())).collect();
            if !kids.is_empty() {
                return (format!("Google is split by product. Call `solas_tools` with one of these apps:\n{}", kids.join("\n")), false);
            }
        }

        self.ensure_schemas_cached(&entry, &mut rec);
        github_push::advertise(&entry, &mut rec.tools);

        // Filtra por nomes exatos ou palavra-chave
        let matched: Vec<&McpToolInfo> = if !exact_names.is_empty() {
            rec.tools
                .iter()
                .filter(|t| exact_names.iter().any(|n| n.eq_ignore_ascii_case(&t.name)))
                .take(8)
                .collect()
        } else if !kw.is_empty() {
            rec.tools
                .iter()
                .filter(|t| {
                    t.name.to_ascii_lowercase().contains(&kw)
                        || t.description.to_ascii_lowercase().contains(&kw)
                        || t.title.to_ascii_lowercase().contains(&kw)
                })
                .collect()
        } else {
            rec.tools.iter().collect()
        };

        if matched.is_empty() {
            return (
                format!(
                    "No tools matched in `{}` ({} total tools). Call `solas_tools(app=\"{}\")` without query to list tool names.",
                    entry.kind, rec.tools.len(), entry.kind
                ),
                false,
            );
        }

        // Modo inteligente: até 12 ferramentas (ou busca por nomes exatos) -> inclui schema completo;
        // mais de 12 ferramentas -> lista compacta de 1 linha por ferramenta (zero explosão de contexto!)
        let include_schema = !exact_names.is_empty() || matched.len() <= 12;
        let mut out = String::new();
        out.push_str(&format!(
            "# {} (`{}`) — {} tool(s){}\n\n",
            entry.name,
            entry.kind,
            matched.len(),
            if !kw.is_empty() { format!(" matching '{}'", kw) } else { String::new() }
        ));

        if include_schema {
            for t in &matched {
                let tag = if t.destructive {
                    " [destructive]"
                } else if t.read_only {
                    " [read-only]"
                } else {
                    ""
                };
                out.push_str(&format!("## `{}`{}\n", t.name, tag));
                if !t.description.is_empty() {
                    out.push_str(&format!("{}\n", t.description));
                }
                let sch = if t.input_schema.is_null() {
                    "{}".to_string()
                } else {
                    truncate_str(&t.input_schema.to_string(), 1400)
                };
                out.push_str(&format!("inputSchema: {}\n\n", sch));
            }
        } else {
            for t in matched.iter().take(80) {
                let tag = if t.read_only { " [ro]" } else { "" };
                out.push_str(&format!(
                    "- `{}`{}: {}\n",
                    t.name,
                    tag,
                    truncate_str(&t.description, 100)
                ));
            }
            if matched.len() > 80 {
                out.push_str(&format!("\n... and {} more tools.\n", matched.len() - 80));
            }
            out.push_str(&format!(
                "\nTo get exact parameter schemas before calling `solas_call`, call `solas_tools(app=\"{}\", query=\"<keyword>\")` or `solas_tools(app=\"{}\", tools=[\"tool_name\"])`.",
                entry.kind, entry.kind
            ));
        }

        (out, false)
    }

    fn save_mcp_binary_image(base_dir: &Path, mime: &str, data_b64: &str) -> Option<String> {
        let clean = data_b64.trim();
        let clean = clean
            .split_once(",")
            .map(|(_, b)| b)
            .unwrap_or(clean);
        let raw = base64::engine::general_purpose::STANDARD
            .decode(clean.as_bytes())
            .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(clean.as_bytes()))
            .ok()?;
        if raw.is_empty() || raw.len() > 40 * 1024 * 1024 {
            return None;
        }
        let m = mime.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
        let ext = match m.as_str() {
            "image/jpeg" | "image/jpg" => "jpg",
            "image/webp" => "webp",
            "image/gif" => "gif",
            "image/svg+xml" => "svg",
            "image/bmp" => "bmp",
            "image/avif" => "avif",
            _ => "png",
        };
        let dir = base_dir.join("files").join("mcp");
        let _ = std::fs::create_dir_all(&dir);
        let ts = now_secs();
        let rnd = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .encode(random_bytes(4))
            .to_ascii_lowercase();
        let path = dir.join(format!("mcp-{}-{}.{}", ts, rnd, ext));
        std::fs::write(&path, raw).ok()?;
        Some(path.to_string_lossy().to_string())
    }

    fn format_call_result(base_dir: &Path, res: &Value) -> (String, bool) {
        let is_err = res["isError"].as_bool().unwrap_or(false);
        let mut parts = Vec::new();
        if let Some(arr) = res["content"].as_array() {
            for item in arr {
                let cty = item["type"].as_str().unwrap_or("");
                match cty {
                    "text" => {
                        if let Some(t) = item["text"].as_str() {
                            parts.push(t.to_string());
                        }
                    }
                    "resource_link" => {
                        let nm = item["name"].as_str().unwrap_or("link");
                        let uri = item["uri"].as_str().unwrap_or("");
                        parts.push(format!("[{}] {}", nm, uri));
                    }
                    "resource" => {
                        if let Some(t) = item["resource"]["text"].as_str() {
                            parts.push(t.to_string());
                        } else if let (Some(blob), Some(mime)) = (
                            item["resource"]["blob"].as_str(),
                            item["resource"]["mimeType"].as_str(),
                        ) {
                            if mime.to_ascii_lowercase().starts_with("image/") {
                                if let Some(saved) = Self::save_mcp_binary_image(base_dir, mime, blob) {
                                    parts.push(format!("[image saved: {}]", saved));
                                    continue;
                                }
                            }
                            if let Some(u) = item["resource"]["uri"].as_str() {
                                parts.push(u.to_string());
                            }
                        } else if let Some(u) = item["resource"]["uri"].as_str() {
                            parts.push(u.to_string());
                        }
                    }
                    "image" => {
                        let mime = item["mimeType"].as_str().unwrap_or("image/png");
                        if let Some(data) = item["data"].as_str() {
                            if let Some(saved) = Self::save_mcp_binary_image(base_dir, mime, data) {
                                parts.push(format!("[image saved: {}]", saved));
                                continue;
                            }
                        }
                        parts.push(format!("[binary {} returned]", mime));
                    }
                    "audio" => {
                        let mime = item["mimeType"].as_str().unwrap_or(cty);
                        parts.push(format!("[binary {} returned]", mime));
                    }
                    _ => {}
                }
            }
        }
        if parts.is_empty() {
            if let Some(sc) = res.get("structuredContent").filter(|v| !v.is_null()) {
                parts.push(sc.to_string());
            }
        }
        let joined = if parts.is_empty() {
            "OK (empty response).".to_string()
        } else {
            parts.join("\n")
        };
        (truncate_str(&joined, 48_000), is_err)
    }

    fn call_http_lazy(
        &mut self,
        entry: &McpCatalogEntry,
        rec: &mut SavedConnection,
        tool: &str,
        arguments: Value,
    ) -> Result<(String, bool), String> {
        if McpManager::refresh_token_if_needed(rec) {
            if let Some(slot) = self.saved.get_mut(&entry.kind) {
                *slot = rec.clone();
                McpManager::save_locked(&self.base_dir, &self.saved);
            }
        }
        let url = if !rec.custom_url.is_empty() {
            rec.custom_url.clone()
        } else {
            entry.url.clone()
        };

        for attempt in 0..2 {
            let tok = dpapi_unprotect(&rec.enc_token);
            let mut hdrs = McpManager::headers_for_entry(entry, &tok);
            for (k, v) in &rec.enc_headers {
                hdrs.push((k.clone(), dpapi_unprotect(v)));
            }

            let need_init = !self
                .http_sessions
                .get(&entry.kind)
                .map(|s| s.initialized)
                .unwrap_or(false);

            if need_init {
                let mut sid: Option<String> = None;
                self.rpc_seq += 1;
                let init_id = self.rpc_seq;
                match mcp_http_rpc(
                    &self.http_agent,
                    &url,
                    &hdrs,
                    &mut sid,
                    None,
                    Some(init_id),
                    "initialize",
                    Some(json!({
                        "protocolVersion": MCP_PROTOCOL_VERSION,
                        "capabilities": {},
                        "clientInfo": { "name": "solas", "title": "Solas Browser", "version": "1.0" }
                    })),
                ) {
                    Ok(res) => {
                        let proto = res
                            .as_ref()
                            .and_then(|v| v["protocolVersion"].as_str())
                            .unwrap_or(MCP_PROTOCOL_VERSION)
                            .to_string();
                        let _ = mcp_http_rpc(
                            &self.http_agent,
                            &url,
                            &hdrs,
                            &mut sid,
                            Some(&proto),
                            None,
                            "notifications/initialized",
                            None,
                        );
                        self.http_sessions.insert(
                            entry.kind.clone(),
                            HubHttpSession {
                                session_id: sid,
                                protocol_version: proto,
                                initialized: true,
                            },
                        );
                    }
                    Err(ProbeErr::Unauthorized { .. }) if attempt == 0 => {
                        rec.expires_at = 1; // força refresh
                        if McpManager::refresh_token_if_needed(rec) && rec.status == "ok" {
                            if let Some(slot) = self.saved.get_mut(&entry.kind) {
                                *slot = rec.clone();
                                McpManager::save_locked(&self.base_dir, &self.saved);
                            }
                            continue;
                        }
                        return Err(format!(
                            "Acesso ao {} expirou. Reconecte o app em Conexões no Solas.",
                            entry.name
                        ));
                    }
                    Err(ProbeErr::Unauthorized { .. }) => {
                        return Err(format!(
                            "Acesso ao {} recusado (401). Reconecte em Conexões no Solas.",
                            entry.name
                        ));
                    }
                    Err(ProbeErr::Other(e)) => return Err(e),
                }
            }

            let (mut sid, proto) = match self.http_sessions.get(&entry.kind) {
                Some(s) => (s.session_id.clone(), s.protocol_version.clone()),
                None => (None, MCP_PROTOCOL_VERSION.to_string()),
            };
            self.rpc_seq += 1;
            let call_id = self.rpc_seq;
            match mcp_http_rpc(
                &self.http_agent,
                &url,
                &hdrs,
                &mut sid,
                Some(&proto),
                Some(call_id),
                "tools/call",
                Some(json!({ "name": tool, "arguments": arguments })),
            ) {
                Ok(res) => return Ok(Self::format_call_result(&self.base_dir, &res.unwrap_or_default())),
                Err(ProbeErr::Unauthorized { .. }) if attempt == 0 => {
                    self.http_sessions.remove(&entry.kind);
                    rec.expires_at = 1;
                    if McpManager::refresh_token_if_needed(rec) && rec.status == "ok" {
                        if let Some(slot) = self.saved.get_mut(&entry.kind) {
                            *slot = rec.clone();
                            McpManager::save_locked(&self.base_dir, &self.saved);
                        }
                        continue;
                    }
                    return Err(format!(
                        "Acesso ao {} expirou. Reconecte o app em Conexões no Solas.",
                        entry.name
                    ));
                }
                Err(ProbeErr::Other(e)) if attempt == 0 && e.to_ascii_lowercase().contains("session") => {
                    self.http_sessions.remove(&entry.kind);
                    continue;
                }
                Err(ProbeErr::Unauthorized { .. }) => {
                    return Err(format!("Acesso ao {} recusado (401).", entry.name));
                }
                Err(ProbeErr::Other(e)) => return Err(e),
            }
        }
        Err("Falha ao executar ferramenta MCP.".into())
    }

    fn call_stdio_lazy(
        &mut self,
        entry: &McpCatalogEntry,
        rec: &SavedConnection,
        tool: &str,
        arguments: Value,
    ) -> Result<(String, bool), String> {
        if !self.stdio_sessions.contains_key(&entry.kind) {
            let mut rec = rec.clone();
            let (cmd, args, env, changed) = stdio_launch(&self.base_dir, entry, &mut rec)?;
            if changed {
                self.saved.insert(entry.kind.clone(), rec);
                McpManager::save_locked(&self.base_dir, &self.saved);
            }
            let sess = HubStdioSession::spawn(&cmd, &args, &env)?;
            self.stdio_sessions.insert(entry.kind.clone(), sess);
        }

        let res = {
            let sess = self.stdio_sessions.get_mut(&entry.kind).unwrap();
            sess.rpc("tools/call", Some(json!({ "name": tool, "arguments": arguments })))
        };
        match res {
            Ok(v) => Ok(Self::format_call_result(&self.base_dir, &v)),
            Err(e) => {
                // Se o subprocesso morreu, limpa da cache para reiniciar limpo na próxima chamada
                self.stdio_sessions.remove(&entry.kind);
                Err(e)
            }
        }
    }

    /// Ação que o usuário acabou de aprovar no cartão: executa sem perguntar de novo.
    pub(super) fn approved(&mut self, app: &str, tool: &str, mut args: Value) -> (String, bool) {
        if app == "whatsapp" { args[crate::wa_web::APPROVED] = json!(crate::wa_web::approve_once()); }
        self.solas_call(&json!({ "app": app, "tool": tool, "arguments": args }), false)
    }

    /// Ferramentas que agem em nome do usuário, por app.
    pub(super) fn actions(&self, acts: impl Fn(&str, &McpToolInfo) -> bool) -> Vec<Value> {
        self.listed_pairs().into_iter().filter_map(|(e, rec)| {
            let tools: Vec<Value> = rec.tools.iter().filter(|t| acts(&e.kind, t))
                .map(|t| json!({ "name": t.name, "title": t.title, "destructive": t.destructive })).collect();
            (!tools.is_empty()).then(|| json!({ "app": e.kind, "name": e.name, "tools": tools }))
        }).collect()
    }

    pub(super) fn handle_solas_call(&mut self, args: &Value) -> (String, bool) {
        self.solas_call(args, true)
    }

    fn solas_call(&mut self, args: &Value, guarded: bool) -> (String, bool) {
        self.reload_saved();
        let app_q = args["app"].as_str().unwrap_or("").trim();
        let tool = args["tool"].as_str().unwrap_or("").trim();
        let tool_args = args
            .get("arguments")
            .filter(|v| v.is_object())
            .cloned()
            .unwrap_or_else(|| json!({}));

        if app_q.is_empty() || tool.is_empty() {
            return ("Both `app` and `tool` are required for solas_call.".into(), true);
        }

        let Some((entry, mut rec)) = self.find_active(app_q) else {
            return (
                format!("App '{}' is not connected or is paused in Solas Connections.", app_q),
                true,
            );
        };

        if guarded {
            // Catálogo ainda não lido: busca antes de julgar, para leitura não virar pedido de aprovação.
            if rec.tools.is_empty() { self.ensure_schemas_cached(&entry, &mut rec); }
            let info = rec.tools.iter().find(|t| t.name == tool);
            if let super::guard::Verdict::Stop(text, err) = super::guard::check(&self.base_dir, &self.caller, &entry.kind, &entry.name, tool, info, &tool_args) {
                return (text, err);
            }
        }

        let result = if github_push::available(&entry) && tool == github_push::NAME {
            github_push::push(&tool_args, &dpapi_unprotect(&rec.enc_token)).map(|t| (t, false))
        } else if entry.transport == "avora" {
            native_call(&self.base_dir, &mut self.saved, &entry, tool, tool_args).map(|t| (t, false))
        } else if entry.transport == "whatsapp" {
            crate::wa_web::call(&self.base_dir, tool, &tool_args).map(|t| (t, false))
        } else if entry.transport == "stdio" {
            self.call_stdio_lazy(&entry, &rec, tool, tool_args)
        } else {
            self.call_http_lazy(&entry, &mut rec, tool, tool_args)
        };

        if result.is_ok() && !super::guard::own_words(&entry.kind) { super::brain::outside(&entry.name); }
        match result {
            Ok((text, is_err)) => (cap_output(&self.base_dir, &entry.kind, tool, slim_output(&entry.kind, tool, text)), is_err),
            Err(e) => (format!("[{}] {}", entry.name, e), true),
        }
    }
}

/// Enxuga respostas JSON grandes antes de entregar ao agente: tira imagens, cores, rastreio e
/// vazios, e minifica. Sem isso, respostas de layout (ex.: busca do iFood, dezenas de KB com
/// filtros e banners) estouram o limite de saída do agente e os dados úteis são cortados.
fn slim_output(kind: &str, tool: &str, text: String) -> String {
    if text.len() < 2_000 {
        return text;
    }
    let kind_l = kind.to_ascii_lowercase();
    let tool_l = tool.to_ascii_lowercase();
    let keep_images = matches!(
        kind_l.as_str(),
        "googleflow" | "canva" | "figma" | "instagram" | "pinterest" | "unsplash" | "pexels" | "giphy"
    ) || ["image", "photo", "media", "pic", "art", "draw", "design", "generate", "avatar", "thumb", "cover", "visual"]
        .iter()
        .any(|kw| tool_l.contains(kw));
    let Ok(mut v) = serde_json::from_str::<Value>(text.trim()) else { return text };
    fn noise(kind: &str, keep_images: bool, k: &str) -> bool {
        let k = k.to_ascii_lowercase();
        if keep_images && matches!(k.as_str(), "image" | "images" | "image_url" | "imageurl" | "thumbnail" | "thumbnails" | "thumb" | "photo" | "photos" | "media" | "url") {
            return false;
        }
        const ANY: &[&str] = &[
            "image", "logo", "icon", "banner", "thumbnail", "color", "colour", "style", "tracking", "analytics",
            "accessibility", "resolution", "placeholder", "animation", "lottie", "font", "theme",
        ];
        if ANY.iter().any(|n| {
            if keep_images && (*n == "image" || *n == "thumbnail") {
                false
            } else {
                k.contains(n)
            }
        }) {
            return true;
        }
        // iFood: cabeçalho de filtros/ordenação/formas de pagamento repetido em toda busca
        kind == "ifood" && matches!(k.as_str(), "operations" | "sortoptions" | "paymenttypes" | "paymentmethods" | "supported-cards" | "headertype")
    }
    fn prune(kind: &str, keep_images: bool, v: &mut Value) -> bool {
        match v {
            Value::Object(o) => {
                o.retain(|k, x| !noise(kind, keep_images, k) && !prune(kind, keep_images, x));
                o.is_empty()
            }
            Value::Array(a) => {
                a.retain_mut(|x| !prune(kind, keep_images, x));
                a.is_empty()
            }
            Value::String(s) => s.is_empty(),
            Value::Null => true,
            _ => false,
        }
    }
    prune(kind, keep_images, &mut v);
    tabulate(&mut v);
    let out = v.to_string();
    if out.len() < text.len() { out } else { text }
}

/// Contadores zerados e `archived:false` só ocupam espaço (ClickUp manda em todo item).
fn idle_field(k: &str, x: &Value) -> bool {
    let k = k.to_ascii_lowercase();
    (k.ends_with("_count") || k.ends_with("count")) && x.as_f64() == Some(0.0)
        || matches!(k.as_str(), "archived" | "deleted") && x == &Value::Bool(false)
}

/// Listas de objetos viram tabela `{cols, rows}`: as chaves aparecem uma vez em vez de
/// repetidas em cada item (busca de 50 tarefas do ClickUp cai pela metade).
fn tabulate(v: &mut Value) {
    fn flat(prefix: &str, v: &Value, out: &mut Vec<(String, Value)>) {
        match v {
            Value::Object(o) if !o.is_empty() => {
                for (k, x) in o {
                    let key = if prefix.is_empty() { k.clone() } else { format!("{}.{}", prefix, k) };
                    flat(&key, x, out);
                }
            }
            _ => out.push((prefix.to_string(), v.clone())),
        }
    }
    match v {
        Value::Object(o) => {
            o.retain(|k, x| !idle_field(k, x));
            o.values_mut().for_each(tabulate);
        }
        Value::Array(a) => {
            a.iter_mut().for_each(tabulate);
            if a.len() < 3 || !a.iter().all(|x| x.is_object()) {
                return;
            }
            let rows: Vec<Vec<(String, Value)>> = a
                .iter()
                .map(|x| {
                    let mut r = Vec::new();
                    flat("", x, &mut r);
                    r
                })
                .collect();
            let mut cols: Vec<String> = Vec::new();
            for r in &rows {
                for (k, _) in r {
                    if !cols.contains(k) {
                        cols.push(k.clone());
                    }
                }
            }
            if cols.len() > 30 {
                return;
            }
            let table: Vec<Value> = rows
                .into_iter()
                .map(|r| {
                    Value::Array(
                        cols.iter()
                            .map(|c| r.iter().find(|(k, _)| k == c).map(|(_, x)| x.clone()).unwrap_or(Value::Null))
                            .collect(),
                    )
                })
                .collect();
            *v = json!({ "cols": cols, "rows": table });
        }
        _ => {}
    }
}

/// Resposta gigante: entrega o começo e salva a íntegra num arquivo para o agente ler por partes.
fn cap_output(base_dir: &Path, kind: &str, tool: &str, text: String) -> String {
    const MAX: usize = 40_000;
    if text.len() <= MAX {
        return text;
    }
    let dir = base_dir.join("files").join("tool-output");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join(format!("{}_{}_{}.txt", kind, tool.replace(|c: char| !c.is_ascii_alphanumeric(), "_"), super::scheduler::now_secs()));
    let saved = std::fs::write(&path, &text).is_ok();
    let mut cut = MAX;
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    let mut out = text[..cut].to_string();
    if saved {
        out.push_str(&format!(
            "\n\n[… cortado: {} de {} caracteres mostrados. Íntegra em {} — use Grep/Read com offset nesse arquivo em vez de repetir a chamada.]",
            cut, text.len(), path.display()
        ));
    } else {
        out.push_str(&format!("\n\n[… cortado: {} de {} caracteres mostrados. Refine a busca/filtros.]", cut, text.len()));
    }
    out
}

/// `solas.exe --import-avora <dump.json> [<data>/ai]`: importa as conexões do AVORA e apaga o dump.
pub fn run_import_avora_cli(dump_path: &Path, base_dir: &Path) {
    let res = std::fs::read_to_string(dump_path)
        .map_err(|e| e.to_string())
        .and_then(|raw| serde_json::from_str::<Value>(&raw).map_err(|e| e.to_string()))
        .and_then(|dump| {
            let (catalog, _) = full_catalog(base_dir);
            let mut saved = McpManager::load_saved(base_dir);
            import_avora_dump(base_dir, &catalog, &mut saved, &dump)
        });
    let _ = std::fs::remove_file(dump_path);
    let out = match res {
        Ok((ok, skipped)) => json!({ "ok": ok, "skipped": skipped }),
        Err(e) => json!({ "error": e }),
    };
    let _ = std::fs::write(base_dir.join("avora_import_result.json"), out.to_string());
}

/// Ponto de entrada do servidor MCP Stdio On-Demand (`solas.exe --mcp-hub <data>/ai [--provider <p>] [--agent <id>] [--conv <id>]`).
pub fn run_mcp_hub_stdio(
    base_dir: &Path,
    agent_id: Option<&str>,
    provider: Option<&str>,
    conv_id: Option<&str>,
    questions_only: bool,
) {
    let mut hub = (!questions_only).then(|| McpHubRuntime::new(base_dir.to_path_buf()));
    let channel = std::env::var(super::questions::ENV).ok().filter(|s| !s.is_empty());
    let agent_id_owned = agent_id.map(|s| s.to_string());
    if let Some(h) = &mut hub {
        // Sem canal de perguntas não há ninguém na conversa: rotina, radar ou missão.
        super::brain::begin(conv_id.unwrap_or(""), channel.is_none());
        h.caller = super::guard::Caller { agent: agent_id.unwrap_or("").into(), conv: conv_id.unwrap_or("").into(), alone: channel.is_none() };
    }
    let skill_actor = super::skills::SkillActor {
        agent_id: agent_id_owned.clone(),
        provider: provider.map(|s| s.to_string()),
        conv_id: conv_id.map(|s| s.to_string()),
    };
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let reader = BufReader::new(stdin.lock());

    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let method = req["method"].as_str().unwrap_or("");
        let id = req.get("id").cloned();

        // Notificações não recebem resposta
        if id.is_none() || id.as_ref().map(|v| v.is_null()).unwrap_or(false) {
            continue;
        }
        let id_val = id.unwrap();

        let resp = match method {
            "initialize" => {
                let req_proto = req["params"]["protocolVersion"]
                    .as_str()
                    .unwrap_or(MCP_PROTOCOL_VERSION);
                json!({
                    "jsonrpc": "2.0",
                    "id": id_val,
                    "result": {
                        "protocolVersion": req_proto,
                        "capabilities": { "tools": {} },
                        "serverInfo": {
                            "name": "solas-mcp-hub",
                            "title": "Solas Connections, Skills & Agents Hub",
                            "version": "1.2.0"
                        }
                    }
                })
            }
            "ping" => json!({ "jsonrpc": "2.0", "id": id_val, "result": {} }),
            "tools/list" => {
                let mut tools = hub.as_mut().map_or_else(|| json!([]), McpHubRuntime::build_hub_tools);
                if let Some(arr) = tools.as_array_mut().filter(|_| !questions_only) {
                    arr.extend(super::skills::mcp_skill_tools());
                    arr.extend(super::server::mcp_tools());
                    arr.push(super::docs::tool());
                    if let Some(ref aid) = agent_id_owned {
                        arr.extend(super::agents::mcp_agent_tools_for(base_dir, aid));
                    }
                }
                if channel.is_some() {
                    if let Some(arr) = tools.as_array_mut() {
                        arr.push(super::questions::tool());
                        arr.push(crate::browser::tool());
                        if super::pc::enabled(base_dir) { arr.push(super::pc::tool()); }
                        // Este servidor só existe no Codex, dono do plugin de sons.
                        if questions_only { arr.push(super::sound::tool()); }
                        arr.push(super::questions::title_tool());
                        arr.push(super::questions::thread_tool());
                        if provider == Some("antigravity") { arr.push(super::questions::inbox_tool()); }
                    }
                }
                json!({
                    "jsonrpc": "2.0",
                    "id": id_val,
                    "result": { "tools": tools }
                })
            }
            "tools/call" if req["params"]["name"] == "solas_browser" && channel.is_some() => {
                super::brain::outside("navegador");
                let result = super::questions::browser_call(channel.as_deref().unwrap(), &req["params"]["arguments"]);
                json!({"jsonrpc":"2.0","id":id_val,"result":result})
            }
            "tools/call" if req["params"]["name"] == "solas_pc" && channel.is_some() => {
                super::brain::outside("tela do PC");
                json!({"jsonrpc":"2.0","id":id_val,"result":super::pc::call(channel.as_deref().unwrap(), &req["params"]["arguments"])})
            }
            "tools/call" => {
                let tname = req["params"]["name"].as_str().unwrap_or("");
                let targs = req["params"]
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let (text, is_err) = if tname == "solas_save_sound" {
                    super::sound::call(channel.as_deref().unwrap_or_default(), &targs)
                } else if tname == "solas_title" {
                    super::questions::title_call(channel.as_deref().unwrap_or_default(), &targs)
                } else if tname == "solas_thread" {
                    super::questions::thread_call(channel.as_deref().unwrap_or_default(), &targs)
                } else if tname == "solas_inbox" {
                    super::questions::inbox_call(channel.as_deref().unwrap_or_default())
                } else if tname == "solas_ask" {
                    super::questions::call(channel.as_deref().unwrap_or_default(), &targs)
                } else if let Some(hub) = &mut hub {
                    match tname {
                        "solas_tools" => hub.handle_solas_tools(&targs),
                        "solas_call" => hub.handle_solas_call(&targs),
                        "solas_doc" => super::docs::call(base_dir, agent_id_owned.as_deref().unwrap_or(""), &targs),
                        "agent_connector_manage" => {
                            if let Some(ref aid) = agent_id_owned {
                                let res = agent_manage_connector_tool(base_dir, aid, &targs);
                                hub.reload_saved();
                                res
                            } else {
                                ("Ferramenta exclusiva de agentes especializados.".into(), true)
                            }
                        }
                        _ => {
                            if let Some(res) = super::server::handle_mcp_tool(base_dir, tname, &targs) {
                                res
                            } else if let Some(res) = super::skills::handle_mcp_skill_tool(base_dir, &skill_actor, tname, &targs) {
                                res
                            } else if let Some(ref aid) = agent_id_owned {
                                if let Some(res) = super::agents::handle_mcp_agent_tool(base_dir, aid, tname, &targs) {
                                    res
                                } else {
                                    (format!("Unknown tool '{}'.", tname), true)
                                }
                            } else {
                                (format!("Unknown tool '{}'. Use solas_tools, solas_call, solas_skill_read, or solas_skill_manage.", tname), true)
                            }
                        }
                    }
                } else {
                    ("Unknown question tool".into(), true)
                };
                json!({
                    "jsonrpc": "2.0",
                    "id": id_val,
                    "result": {
                        "content": [{ "type": "text", "text": text }],
                        "isError": is_err
                    }
                })
            }
            _ => json!({
                "jsonrpc": "2.0",
                "id": id_val,
                "error": { "code": -32601, "message": format!("Method not found: {}", method) }
            }),
        };

        if writeln!(out, "{}", resp).is_err() || out.flush().is_err() {
            break;
        }
    }
    // `hub` cai fora de escopo aqui e mata automaticamente todos os subprocessos stdio criados!
}

/// Gestão nativa de conectores customizados do Solas pelo Braço Direito / agentes autorizados.
fn agent_manage_connector_tool(base_dir: &Path, agent_id: &str, args: &Value) -> (String, bool) {
    let agents = super::agents::load_agents(base_dir);
    let Some(actor) = agents.iter().find(|a| a.id == agent_id) else {
        return ("Agente não encontrado.".into(), true);
    };
    if !(actor.is_right_hand || actor.capabilities.can_manage_team) {
        return (
            "Apenas o Braço Direito ou agentes com permissão de gestão de equipe podem criar/gerenciar conectores do Solas.".into(),
            true,
        );
    }

    let action = args["action"].as_str().unwrap_or("list").trim();
    let mut saved = McpManager::load_saved(base_dir);
    let custom_dir = base_dir.join("custom_mcps");
    let _ = std::fs::create_dir_all(&custom_dir);

    match action {
        "list" => {
            let mut lines = vec![format!(
                "Diretório recomendado para scripts MCP locais do Solas: `{}`\n\n## Conectores Customizados no Solas",
                custom_dir.display()
            )];
            let mut customs: Vec<&SavedConnection> = saved
                .values()
                .filter(|s| s.custom_entry.is_some())
                .collect();
            customs.sort_by(|a, b| a.kind.cmp(&b.kind));
            if customs.is_empty() {
                lines.push("- (nenhum conector customizado ainda)".into());
            } else {
                for s in customs {
                    if let Some(ref e) = s.custom_entry {
                        lines.push(format!(
                            "- `{}` — **{}** ({}) | status: `{}` | ativo: {} | {} tools",
                            e.kind,
                            e.name,
                            e.transport,
                            s.status,
                            s.enabled,
                            s.tools.len()
                        ));
                    }
                }
            }
            (lines.join("\n"), false)
        }

        "create_stdio" => {
            let name = args["name"].as_str().unwrap_or("").trim().to_string();
            let command = args["command"].as_str().unwrap_or("").trim().to_string();
            if name.is_empty() || command.is_empty() {
                return ("`name` e `command` são obrigatórios para `create_stdio`.".into(), true);
            }
            let cmd_args: Vec<String> = args["args"]
                .as_array()
                .map(|arr| arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            let env_plain: HashMap<String, String> = args["env"]
                .as_object()
                .map(|obj| {
                    obj.iter()
                        .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                        .collect()
                })
                .unwrap_or_default();

            let raw_slug = args["slug"].as_str().unwrap_or(&name);
            let slug: String = raw_slug
                .to_ascii_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect::<String>()
                .trim_matches('-')
                .to_string();
            let kind = if slug.starts_with("mcp-") {
                slug
            } else if slug.is_empty() {
                format!("mcp-{}", new_id("srv"))
            } else {
                format!("mcp-{}", slug)
            };

            let desc = args["description"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|| format!("Servidor MCP local ({} {})", command, cmd_args.join(" ")));

            let entry = McpCatalogEntry {
                kind: kind.clone(),
                name: name.clone(),
                description: desc,
                category: "Seus servidores".into(),
                transport: "stdio".into(),
                auth: "none".into(),
                supports_token_fallback: false,
                url: String::new(),
                token_header: String::new(),
                token_prefix: String::new(),
                command: command.clone(),
                args: cmd_args.clone(),
                arg_prompt: None,
                env_fields: Vec::new(),
                help: format!("Criado por {} · Servidor MCP local (stdio).", actor.name),
                help_url: String::new(),
                custom: true,
                via: String::new(),
                oauth_port: 0,
                apps: Vec::new(),
                pooled: false,
                ready: true,
            };

            let enc_env: HashMap<String, String> = env_plain
                .iter()
                .map(|(k, v)| (k.clone(), dpapi_protect(v)))
                .collect();

            // Testa conexão + descobre tools imediatamente via handshake MCP real!
            let now = now_secs();
            let probe = stdio_probe_mcp(&command, &cmd_args, &env_plain);
            let (status, server_name, tools, last_error, connected_at, last_ok, report, is_err) = match probe {
                Ok(ok) => {
                    let tnames: Vec<String> = ok.tools.iter().map(|t| t.name.clone()).collect();
                    let msg = format!(
                        "Conector customizado **{}** (`{}`) criado, testado e ATIVO no Solas! Aparece em Conexões › Conectores Customizados e já está disponível via `solas_call(app=\"{}\", ...)` para Claude Code, Codex, Antigravity e toda a equipe.\nFerramentas descobertas ({}): {}",
                        name,
                        kind,
                        kind,
                        tnames.len(),
                        if tnames.is_empty() { "(nenhuma)".into() } else { tnames.join(", ") }
                    );
                    ("ok".to_string(), ok.server_name, ok.tools, String::new(), now, now, msg, false)
                }
                Err(err) => {
                    let msg = format!(
                        "Conector **{}** (`{}`) salvo em Conexões › Conectores Customizados, mas o teste inicial falhou: {}\nCorrija o script/comando e chame `agent_connector_manage(action=\"create_stdio\", slug=\"{}\", ...)` novamente para reconectar.",
                        name, kind, err, kind
                    );
                    ("error".to_string(), String::new(), Vec::new(), err, 0, 0, msg, true)
                }
            };

            saved.insert(
                kind.clone(),
                SavedConnection {
                    kind: kind.clone(),
                    accounts: Vec::new(),
                    custom_entry: Some(entry),
                    enabled: true,
                    status,
                    account: String::new(),
                    server_name,
                    last_error,
                    connected_at,
                    last_ok,
                    tools,
                    enc_token: String::new(),
                    enc_refresh: String::new(),
                    expires_at: 0,
                    client_id: String::new(),
                    enc_client_secret: String::new(),
                    token_endpoint: String::new(),
                    resource: String::new(),
                    custom_url: String::new(),
                    custom_args: Vec::new(),
                    enc_env,
                    enc_headers: HashMap::new(),
                },
            );
            McpManager::save_locked(base_dir, &saved);
            super::agents::write_sync_signal(
                base_dir,
                agent_id,
                "connector_create",
                &format!("{} criou o conector \"{}\"", actor.name, name),
            );
            (report, is_err)
        }

        "create_http" => {
            let name = args["name"].as_str().unwrap_or("").trim().to_string();
            let url = args["url"].as_str().unwrap_or("").trim().to_string();
            if name.is_empty() || (!url.starts_with("https://") && !url.starts_with("http://")) {
                return ("`name` e uma `url` válida (http:// ou https://) são obrigatórios para `create_http`.".into(), true);
            }
            let token = args["token"].as_str().unwrap_or("").trim().to_string();
            let header_name = args["headerName"].as_str().unwrap_or("Authorization").trim().to_string();
            let raw_slug = args["slug"].as_str().unwrap_or(&name);
            let slug: String = raw_slug
                .to_ascii_lowercase()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect::<String>()
                .trim_matches('-')
                .to_string();
            let kind = if slug.starts_with("mcp-") {
                slug
            } else if slug.is_empty() {
                format!("mcp-{}", new_id("srv"))
            } else {
                format!("mcp-{}", slug)
            };

            let desc = args["description"]
                .as_str()
                .filter(|s| !s.trim().is_empty())
                .map(|s| s.trim().to_string())
                .unwrap_or_else(|| format!("Servidor MCP HTTP em {}", url));

            let token_prefix = if header_name.eq_ignore_ascii_case("authorization") {
                "Bearer ".to_string()
            } else {
                String::new()
            };

            let entry = McpCatalogEntry {
                kind: kind.clone(),
                name: name.clone(),
                description: desc,
                category: "Seus servidores".into(),
                transport: "http".into(),
                auth: if token.is_empty() { "none" } else { "token" }.into(),
                supports_token_fallback: true,
                url: url.clone(),
                token_header: header_name.clone(),
                token_prefix: token_prefix.clone(),
                command: String::new(),
                args: Vec::new(),
                arg_prompt: None,
                env_fields: Vec::new(),
                help: format!("Criado por {} · Servidor MCP HTTP.", actor.name),
                help_url: String::new(),
                custom: true,
                via: String::new(),
                oauth_port: 0,
                apps: Vec::new(),
                pooled: false,
                ready: true,
            };

            let hdrs = McpManager::headers_for_entry(&entry, &token);
            let now = now_secs();
            let probe = http_probe_mcp(&url, &hdrs);
            let (status, server_name, tools, last_error, connected_at, last_ok, report, is_err) = match probe {
                Ok(ok) => {
                    let tnames: Vec<String> = ok.tools.iter().map(|t| t.name.clone()).collect();
                    let msg = format!(
                        "Conector HTTP **{}** (`{}`) conectado e ativo em Conexões › Conectores Customizados!\nFerramentas ({}): {}",
                        name,
                        kind,
                        tnames.len(),
                        if tnames.is_empty() { "(nenhuma)".into() } else { tnames.join(", ") }
                    );
                    ("ok".to_string(), ok.server_name, ok.tools, String::new(), now, now, msg, false)
                }
                Err(err) => {
                    let err_s = match err {
                        ProbeErr::Unauthorized { .. } => "Servidor exige autenticação (401 Unauthorized). Informe `token` ou autentique em Conexões.".to_string(),
                        ProbeErr::Other(s) => s,
                    };
                    let msg = format!(
                        "Conector HTTP **{}** (`{}`) salvo em Conexões › Conectores Customizados, mas o probe inicial falhou: {}",
                        name, kind, err_s
                    );
                    ("error".to_string(), String::new(), Vec::new(), err_s, 0, 0, msg, true)
                }
            };

            saved.insert(
                kind.clone(),
                SavedConnection {
                    kind: kind.clone(),
                    accounts: Vec::new(),
                    custom_entry: Some(entry),
                    enabled: true,
                    status,
                    account: String::new(),
                    server_name,
                    last_error,
                    connected_at,
                    last_ok,
                    tools,
                    enc_token: if token.is_empty() { String::new() } else { dpapi_protect(&token) },
                    enc_refresh: String::new(),
                    expires_at: 0,
                    client_id: String::new(),
                    enc_client_secret: String::new(),
                    token_endpoint: String::new(),
                    resource: String::new(),
                    custom_url: url,
                    custom_args: Vec::new(),
                    enc_env: HashMap::new(),
                    enc_headers: HashMap::new(),
                },
            );
            McpManager::save_locked(base_dir, &saved);
            super::agents::write_sync_signal(
                base_dir,
                agent_id,
                "connector_create",
                &format!("{} criou o conector \"{}\"", actor.name, name),
            );
            (report, is_err)
        }

        "toggle" => {
            let kind = args["kind"].as_str().unwrap_or("").trim();
            let Some(rec) = saved.get_mut(kind) else {
                return (format!("Conector '{}' não encontrado.", kind), true);
            };
            let next = args["enabled"].as_bool().unwrap_or(!rec.enabled);
            rec.enabled = next;
            let cname = rec.custom_entry.as_ref().map(|e| e.name.clone()).unwrap_or_else(|| kind.to_string());
            McpManager::save_locked(base_dir, &saved);
            super::agents::write_sync_signal(
                base_dir,
                agent_id,
                "connector_toggle",
                &format!("{} {} o conector \"{}\"", actor.name, if next { "ativou" } else { "pausou" }, cname),
            );
            (format!("Conector `{}` agora está {}.", kind, if next { "ativo" } else { "pausado" }), false)
        }

        "delete" => {
            let kind = args["kind"].as_str().unwrap_or("").trim();
            let is_custom = saved.get(kind).and_then(|s| s.custom_entry.as_ref()).is_some();
            if !is_custom {
                return (format!("Conector customizado '{}' não encontrado (apenas conectores customizados podem ser removidos por aqui).", kind), true);
            }
            let removed = saved.remove(kind).unwrap();
            let cname = removed.custom_entry.map(|e| e.name).unwrap_or_else(|| kind.to_string());
            McpManager::save_locked(base_dir, &saved);
            super::agents::write_sync_signal(
                base_dir,
                agent_id,
                "connector_delete",
                &format!("{} removeu o conector \"{}\"", actor.name, cname),
            );
            (format!("Conector customizado **{}** (`{}`) removido do Solas.", cname, kind), false)
        }

        _ => ("Ação inválida. Use list, create_stdio, create_http, toggle ou delete.".into(), true),
    }
}

/// Decodifica %XX (valores de cookie).
fn urlencoding_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(x) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(x);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Transcreve um arquivo com as contas de `kind` ("deepgram" | "elevenlabs") conectadas por API Key.
/// `None` = nenhuma conta utilizável (só login ou nenhuma) → caller usa outro motor.
pub fn native_transcribe(base_dir: &Path, kind: &str, audio_path: &str, mime: &str) -> Option<Result<String, String>> {
    let saved = McpManager::load_saved(base_dir);
    let rec = saved.get(kind)?;
    if !rec.enabled {
        return None;
    }
    let creds: Vec<Value> = native_accounts_input(Some(rec))
        .into_iter()
        .map(|a| a["cred"].clone())
        .filter(|c| c["extra"]["login"].as_str() != Some("oauth") && !c["token"].as_str().unwrap_or("").is_empty())
        .collect();
    if creds.is_empty() {
        return None;
    }
    let (env, files_dir) = native_common(base_dir);
    let mut last_err = String::new();
    for cred in creds {
        match run_avora_bridge(base_dir, "transcribe", &json!({
            "kind": kind, "cred": cred, "env": env, "filesDir": files_dir,
            "audioPath": audio_path, "mime": mime,
        })) {
            Ok(v) if v["ok"].as_bool() == Some(true) => {
                return Some(Ok(v["text"].as_str().unwrap_or("").trim().to_string()));
            }
            Ok(v) => last_err = v["error"].as_str().unwrap_or("erro desconhecido").to_string(),
            Err(e) => last_err = e,
        }
    }
    Some(Err(last_err))
}

/// Token temporário do ditado ao vivo: as chaves nunca chegam à interface.
pub struct DictationToken {
    pub provider: &'static str,
    pub token: String,
    pub account: String,
}

/// Deepgram primeiro (crédito grátis), ElevenLabs de reserva.
/// `skip` = contas que já falharam nesta sessão (ex.: sem crédito).
pub fn dictation_token(base_dir: &Path, skip: &[String]) -> Result<DictationToken, String> {
    static LAST_OK: Mutex<[String; 2]> = Mutex::new([String::new(), String::new()]);
    let saved = McpManager::load_saved(base_dir);
    let mut errs: Vec<String> = Vec::new();
    for (slot, provider) in ["deepgram", "elevenlabs"].into_iter().enumerate() {
        let Some(rec) = saved.get(provider).filter(|r| r.enabled) else { continue };
        let preferred = LAST_OK.lock().map(|g| g[slot].clone()).unwrap_or_default();
        let mut accs: Vec<(String, String)> = native_accounts_input(Some(rec))
            .into_iter()
            .filter(|a| a["cred"]["extra"]["login"].as_str() != Some("oauth"))
            .filter_map(|a| Some((a["id"].as_str()?.to_string(), a["cred"]["token"].as_str()?.trim().to_string())))
            .filter(|(id, key)| !key.is_empty() && !skip.contains(id))
            .collect();
        accs.sort_by_key(|(id, _)| *id != preferred);
        for (account, key) in accs {
            match request_dictation_token(provider, &key) {
                Ok(token) => {
                    if let Ok(mut g) = LAST_OK.lock() { g[slot] = account.clone(); }
                    return Ok(DictationToken { provider, token, account });
                }
                Err(e) => errs.push(format!("{provider}: {e}")),
            }
        }
    }
    Err(errs.pop().unwrap_or_else(|| "nenhuma chave do Deepgram ou da ElevenLabs disponível".into()))
}

fn request_dictation_token(provider: &str, key: &str) -> Result<String, String> {
    let post = |url: &str| ureq::post(url).timeout(std::time::Duration::from_secs(6));
    let (res, field) = if provider == "deepgram" {
        // Vale 10 min para poder ser pedido antes do clique no microfone.
        (post("https://api.deepgram.com/v1/auth/grant")
            .set("Authorization", &format!("Token {key}"))
            .set("Content-Type", "application/json")
            .send_string(r#"{"ttl_seconds":600}"#), "access_token")
    } else {
        (post("https://api.elevenlabs.io/v1/single-use-token/realtime_scribe")
            .set("xi-api-key", key)
            .send_bytes(&[]), "token")
    };
    match res {
        Ok(r) => r.into_string().ok()
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v[field].as_str().map(String::from))
            .ok_or_else(|| "resposta sem token".into()),
        Err(ureq::Error::Status(code, _)) => Err(format!("HTTP {code}")),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod dictation_tests {
    /// Manual: SOLAS_AI_DIR=<data/ai> DICT_OUT=<arquivo> cargo test dictation_token -- --ignored
    #[test]
    #[ignore]
    fn dictation_token() {
        let base = std::path::PathBuf::from(std::env::var("SOLAS_AI_DIR").unwrap());
        let (mut skip, mut toks) = (Vec::new(), Vec::new());
        loop {
            match super::dictation_token(&base, &skip) {
                Ok(t) => { skip.push(t.account); toks.push(format!("{} {}", t.provider, t.token)); }
                Err(e) => { println!("contas ok: {} · fim: {e}", toks.len()); break; }
            }
        }
        std::fs::write(std::env::var("DICT_OUT").unwrap(), toks.join("\n")).unwrap();
        assert!(!toks.is_empty());
    }
}

/// Exporta conexões com credenciais DESCRIPTOGRAFADAS (DPAPI só abre neste PC) para envio ao Solas Hub remoto.
/// Retorna (connections.json em texto puro, avora_env.json).
pub fn export_plain_connections(base_dir: &Path) -> (Value, Value) {
    let saved = McpManager::load_saved(base_dir);
    let (catalog, _) = full_catalog(base_dir);
    let mut out = serde_json::Map::new();
    for (kind, rec) in saved.iter() {
        let mut v = serde_json::to_value(rec).unwrap_or(Value::Null);
        if let Some(o) = v.as_object_mut() {
            for (enc, plain) in [("encToken", "token"), ("encRefresh", "refresh"), ("encClientSecret", "clientSecret")] {
                let s = o.remove(enc).and_then(|x| x.as_str().map(String::from)).unwrap_or_default();
                if !s.is_empty() {
                    o.insert(plain.into(), Value::String(dpapi_unprotect(&s)));
                }
            }
            o.remove("tools");
            // O servidor não tem o catálogo do Solas: leva pronto como falar com cada app.
            if let Some(e) = McpManager::find_entry_in(&catalog, &saved, kind) {
                let url = if rec.custom_url.is_empty() { e.url.clone() } else { rec.custom_url.clone() };
                let mut headers = McpManager::headers_for_entry(&e, &dpapi_unprotect(&rec.enc_token));
                headers.extend(rec.enc_headers.iter().map(|(k, v)| (k.clone(), dpapi_unprotect(v))));
                let headers: HashMap<String, String> = headers.into_iter().collect();
                let transport = if matches!(e.transport.as_str(), "avora" | "whatsapp" | "stdio") { e.transport.as_str() } else { "http" };
                // Apps que rodam nas contas deste (Gmail, Drive… no Google; Shopee no Apify)
                let apps: Vec<Value> = catalog.iter().filter(|k| k.via == *kind).map(|k| json!({ "kind": k.kind, "name": k.name })).collect();
                o.insert("hub".into(), json!({ "transport": transport, "name": e.name, "url": url, "headers": headers, "apps": apps }));
            }
        }
        let accs: Vec<Value> = rec.accounts.iter().map(|a| {
            let mut cred: Value = serde_json::from_str(&dpapi_unprotect(&a.enc_cred)).unwrap_or_else(|_| json!({}));
            // OAuth de MCP (ElevenLabs etc.) gira o refresh token: se o servidor renovar
            // com a cópia dele, a do PC morre. O servidor recebe só o access token.
            if cred.pointer("/extra/token_endpoint").and_then(|x| x.as_str()).map_or(false, |s| !s.is_empty()) {
                if let Some(o) = cred.as_object_mut() { o.remove("refresh"); }
            }
            json!({ "id": a.id, "account": a.account, "status": a.status, "cred": cred })
        }).collect();
        v["accounts"] = Value::Array(accs);
        out.insert(kind.clone(), v);
    }
    let env = serde_json::to_value(load_avora_env(base_dir)).unwrap_or(Value::Null);
    (Value::Object(out), env)
}

#[cfg(test)]
mod slim_tests {
    use super::*;

    #[test]
    fn nomes_dos_apps_google() {
        assert_eq!(google_alias("google calendar"), Some("agenda"));
        assert_eq!(google_alias("sheets"), Some("planilhas"));
        assert_eq!(google_alias("google"), None);
        assert_eq!(google_alias("clickup"), None);
    }

    #[test]
    fn tabula_lista_do_clickup() {
        let item = |i: u32| json!({"id": format!("t{i}"), "type": "task", "name": format!("Tarefa {i}"),
            "hierarchy": {"project": {"id": "9013", "name": "Shared"}, "category": {"id": "9014", "name": "Clients"}},
            "status": "to do", "assignees": [{"id": 1, "username": "Ana"}], "archived": false, "checklists_count": 0});
        let raw = json!({"overview": "x", "results": (0..50).map(item).collect::<Vec<_>>()}).to_string();
        let out = slim_output("clickup", "clickup_search", raw.clone());
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["results"]["rows"].as_array().unwrap().len(), 50);
        assert!(v["results"]["cols"].as_array().unwrap().iter().any(|c| c == "hierarchy.category.name"));
        assert!(!out.contains("archived") && !out.contains("checklists_count"));
        println!("{} -> {} ({}%)", raw.len(), out.len(), out.len() * 100 / raw.len());
        assert!(out.len() * 10 < raw.len() * 6);
    }
}

#[cfg(test)]
mod stdio_tests {
    use super::*;

    #[test]
    fn acha_cache_npx_quebrado() {
        let want = PathBuf::from(r"C:\Users\A B\AppData\Local\npm-cache\_npx\ba4f1959e38407b5");
        let raw = "Error: Cannot find module './x'\n  requireStack: [\n    'C:\\\\Users\\\\A B\\\\AppData\\\\Local\\\\npm-cache\\\\_npx\\\\ba4f1959e38407b5\\\\node_modules\\\\w.js'";
        assert_eq!(broken_npx_dir(raw), Some(want.clone()));
        let plain = "Error: Cannot find module 'C:\\Users\\A B\\AppData\\Local\\npm-cache\\_npx\\ba4f1959e38407b5\\node_modules\\w.js'";
        assert_eq!(broken_npx_dir(plain), Some(want));
        assert_eq!(broken_npx_dir("Error: outro erro em C:\\x\\npm-cache\\_npx\\ba4f1959e38407b5"), None);
        assert_eq!(broken_npx_dir("Cannot find module C:\\npm-cache\\_npx\\..\\.."), None);
    }

    /// Rede: `cargo test conecta_de_verdade -- --ignored`
    #[test]
    #[ignore]
    fn conecta_de_verdade_firebase() {
        let a: Vec<String> = ["-y", "firebase-tools@latest", "mcp"].map(String::from).into();
        assert!(!stdio_probe_mcp("npx", &a, &HashMap::new()).unwrap().tools.is_empty());
    }

    #[test]
    #[ignore]
    fn conecta_de_verdade_polymarket() {
        assert!(!stdio_probe_mcp("uvx", &["polymarket-mcp".into()], &HashMap::new()).unwrap().tools.is_empty());
    }

    #[test]
    #[ignore]
    fn conecta_de_verdade_fetch() {
        assert!(!stdio_probe_mcp("uvx", &["mcp-server-fetch".into()], &HashMap::new()).unwrap().tools.is_empty());
    }
}

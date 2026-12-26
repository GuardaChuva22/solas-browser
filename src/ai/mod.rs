//! Área de IA Agêntica do Solas — Backend nativo em Rust.
//!
//! Suporta múltiplas assinaturas conectadas (Claude Code e OpenAI Codex) com:
//! - Perfis isolados por assinatura (`CLAUDE_CONFIG_DIR` / `CODEX_HOME`) + importação 1-clique das sessões do PC
//! - Login OAuth oficial via CLI em segundo plano (sem janela de console)
//! - Medição real de quota/limites (`/api/oauth/usage` na Anthropic e `/backend-api/wham/usage` na OpenAI)
//! - Execução agêntica com streaming em tempo real (texto, raciocínio e chamadas de ferramentas)
//! - Troca livre de assinatura e modelo antes ou durante qualquer conversa
//! - Persistência local de contas e conversas em `<data>/ai/`

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub mod agents;
mod autonomy;
mod brain;
mod changes;
mod docs;
pub(crate) use docs::{absorb as docs_absorb, page_for_chat, save_capture, snapshot as docs_snapshot};
pub(crate) use media::pick_files_native as pick_files;
mod guard;
mod jobs;
mod missions;
mod oneshot;
mod pc;
mod radar;
mod context;
mod convs;
pub mod instructions;
pub mod mcp;
pub mod media;
mod questions;
mod turns;
mod titles;
mod rotation;
mod codex_live;
mod date_photo;
pub mod scheduler;
pub mod server;
mod sidebar;
mod sound;
mod triggers;
pub mod skills;
mod lmstudio;
pub mod stt;

use media::{AiAttachment, AiMediaItem};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

pub type EventCallback = Arc<dyn Fn(Value) + Send + Sync>;

// ───────────────────────────── modelos de dados ─────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiEffortLevel {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub warning: String,
}

fn default_section() -> String {
    "main".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiModelInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local: Option<lmstudio::Capabilities>,
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default)]
    pub badge: String,
    #[serde(default = "default_section")]
    pub section: String,
    #[serde(default)]
    pub effort_levels: Vec<AiEffortLevel>,
    #[serde(default)]
    pub default_effort: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaSnapshot {
    /// Percentual RESTANTE (100 = nada usado, pronto para usar; 0 = esgotado)
    pub remaining_pct: f64,
    /// Percentual USADO (0..100)
    pub used_pct: f64,
    pub primary_label: String,
    pub primary_remaining: f64,
    #[serde(default)]
    pub primary_resets_at: Option<String>,
    #[serde(default)]
    pub secondary_label: Option<String>,
    #[serde(default)]
    pub secondary_remaining: Option<f64>,
    #[serde(default)]
    pub secondary_resets_at: Option<String>,
    #[serde(default)]
    pub extra_note: Option<String>,
    pub updated_at: u64,
    /// "live" | "cached" | "unavailable"
    pub source: String,
    /// Barras extras quando o provedor tem mais de duas janelas (ex.: Antigravity: Gemini/Claude × 5h/semanal).
    /// Se presente, a UI mostra estas barras no lugar de primary/secondary.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buckets: Vec<QuotaBucket>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaBucket {
    pub label: String,
    pub remaining: f64,
    #[serde(default)]
    pub resets_at: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiAccount {
    pub id: String,
    /// "claude" | "codex"
    pub provider: String,
    pub label: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub plan: String,
    /// "isolated" | "system"
    pub mode: String,
    /// "connected" | "authenticating" | "needs_auth" | "error"
    pub status: String,
    #[serde(default)]
    pub status_detail: String,
    #[serde(default)]
    pub quota: Option<QuotaSnapshot>,
    #[serde(default)]
    pub models: Vec<AiModelInfo>,
    /// Teto de contexto (tokens) definido pelo usuário para esta assinatura; 0 = janela do modelo.
    #[serde(default)]
    pub ctx_limit: u64,
    /// ID do grupo/pool compartilhado (vazio = conta separada na barra e sem rotação).
    #[serde(default)]
    pub pool_id: String,
    /// Último uso (unix secs) para desempate round-robin na rotação por conversa.
    #[serde(default)]
    pub last_used_at: u64,
    pub created_at: u64,
}

/// Faz parse de `resets_at` (unix timestamp em string ou RFC3339 simplificado) para unix secs.
fn parse_reset_ts(raw: Option<&str>) -> Option<u64> {
    let s = raw?.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(n) = s.parse::<u64>() {
        return Some(if n > 10_000_000_000 { n / 1000 } else { n });
    }
    // RFC3339 básico: YYYY-MM-DDTHH:MM:SS...
    if s.len() >= 19 && s.as_bytes()[4] == b'-' && s.as_bytes()[10] == b'T' {
        let y: i64 = s[0..4].parse().ok()?;
        let m: i64 = s[5..7].parse().ok()?;
        let d: i64 = s[8..10].parse().ok()?;
        let hh: i64 = s[11..13].parse().ok()?;
        let mm: i64 = s[14..16].parse().ok()?;
        let ss: i64 = s[17..19].parse().ok()?;
        // Civil-to-days (Howard Hinnant)
        let y_adj = y - if m <= 2 { 1 } else { 0 };
        let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
        let yoe = y_adj - era * 400;
        let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146097 + doe - 719468;
        let secs = days * 86400 + hh * 3600 + mm * 60 + ss;
        if secs > 0 {
            return Some(secs as u64);
        }
    }
    None
}

fn account_has_quota(acc: &AiAccount) -> bool {
    if acc.status != "connected" {
        return false;
    }
    let Some(q) = acc.quota.as_ref() else {
        return true;
    };
    let weekly_rem = q.secondary_remaining.unwrap_or(q.remaining_pct);
    let session_rem = q.primary_remaining;
    session_rem > 3.0 && weekly_rem > 1.0
}

/// Remove `pool_id` de grupos que ficaram com menos de 2 contas (sem pools órfãos).
fn cleanup_orphan_pools(accounts: &mut [AiAccount], rotation_disabled: &mut HashSet<String>) -> bool {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for a in accounts.iter() {
        if !a.pool_id.is_empty() {
            *counts.entry(a.pool_id.clone()).or_insert(0) += 1;
        }
    }
    let mut rot_changed = false;
    for a in accounts.iter_mut() {
        if !a.pool_id.is_empty() && counts.get(&a.pool_id).copied().unwrap_or(0) < 2 {
            if rotation_disabled.remove(&a.pool_id) {
                rot_changed = true;
            }
            a.pool_id.clear();
        }
    }
    rot_changed
}

/// Escolhe a melhor conta conectada do pool para iniciar uma nova conversa,
/// otimizando o orçamento semanal (`weekly_rem / days_left`) com proteção da janela de 5h
/// e desempate LRU (`last_used_at`) para rotação uniforme entre contas equivalentes.
fn pick_best_account_for_pool(
    accounts: &[AiAccount],
    provider: &str,
    pool_id: &str,
    now: u64,
) -> Option<AiAccount> {
    let mut best: Option<(&AiAccount, f64)> = None;
    for acc in accounts {
        if acc.provider != provider || acc.pool_id != pool_id || acc.status != "connected" {
            continue;
        }
        let (weekly_rem, session_rem, days_left) = if let Some(q) = acc.quota.as_ref() {
            let w = q.secondary_remaining.unwrap_or(q.remaining_pct).clamp(0.0, 100.0);
            let s = q.primary_remaining.clamp(0.0, 100.0);
            let d = parse_reset_ts(q.secondary_resets_at.as_deref())
                .and_then(|ts| ts.checked_sub(now))
                .map(|rem_s| (rem_s as f64 / 86400.0).clamp(0.25, 7.0))
                .unwrap_or(7.0);
            (w, s, d)
        } else {
            (100.0, 100.0, 7.0)
        };

        let available = session_rem > 3.0 && weekly_rem > 1.0;
        let score = if available {
            let weekly_pace = weekly_rem / days_left;
            let session_factor = if session_rem >= 30.0 {
                1.0
            } else {
                0.4 + 0.6 * (session_rem / 30.0).clamp(0.0, 1.0)
            };
            weekly_pace * session_factor
        } else {
            -1000.0 + weekly_rem.min(session_rem)
        };

        let replace = match best {
            None => true,
            Some((cur_acc, cur_score)) => {
                if (score - cur_score).abs() < 1.5 {
                    acc.last_used_at < cur_acc.last_used_at
                } else {
                    score > cur_score
                }
            }
        };
        if replace {
            best = Some((acc, score));
        }
    }
    best.map(|(a, _)| a.clone())
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiToolEvent {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    /// "running" | "done" | "error" | "interrupted"
    pub status: String,
    #[serde(default)]
    pub output: String,
    /// Posição (unidades UTF-16 do `thinking`) em que a ação começou — intercala raciocínio e ações na UI.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<u32>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiMessage {
    pub id: String,
    /// "user" | "assistant" | "system"
    pub role: String,
    pub content: String,
    #[serde(default)]
    pub thinking: String,
    #[serde(default)]
    pub tools: Vec<AiToolEvent>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub questions: Vec<questions::Answer>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub interjections: Vec<Value>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source_thread_id: String,
    /// Mensagem que o agente mandou por conta própria (rotina, radar, conversa paralela).
    #[serde(default, skip_serializing_if = "Value::is_null")]
    pub origin: Value,
    #[serde(default)]
    pub account_id: String,
    #[serde(default)]
    pub account_label: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub effort: String,
    pub ts: u64,
    #[serde(default)]
    pub duration_ms: u64,
    #[serde(default)]
    pub tokens_in: u64,
    #[serde(default)]
    pub tokens_out: u64,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<AiAttachment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub media: Vec<AiMediaItem>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub starred: bool,
    /// Outras respostas para a mesma pergunta (tentar de novo).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alts: Vec<AiMessage>,
}

fn default_project_icon() -> String {
    "folder".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiProject {
    pub id: String,
    pub name: String,
    #[serde(default = "default_project_icon")]
    pub icon: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub folders: Vec<String>,
    #[serde(default)]
    pub collapsed: bool,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiConversation {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub title_pending: Option<bool>,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub agent_id: String,
    #[serde(default)]
    pub account_id: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub cwd: String,
    /// "readonly" | "agent" (aceita legado "workspace" / "full")
    #[serde(default = "default_perm_mode")]
    pub perm_mode: String,
    /// "low" | "medium" | "high" | "xhigh" | "max" | "ultra"
    #[serde(default = "default_effort")]
    pub effort: String,
    #[serde(default)]
    pub cli_session_id: String,
    #[serde(default)]
    pub cli_session_account_id: String,
    /// Pasta em que a sessão da CLI nasceu (vazio = a atual).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cli_session_cwd: String,
    #[serde(default)]
    pub cli_tab_contract: u8,
    /// Ocupação real da janela de contexto na última chamada ao modelo (não o total faturado do turno).
    #[serde(default)]
    pub ctx_used: u64,
    /// Janela de contexto do modelo informada pela CLI (0 = desconhecida).
    #[serde(default)]
    pub ctx_window: u64,
    #[serde(default)]
    pub pinned: bool,
    /// Thread: id da conversa-mãe (vazio = conversa de primeiro nível).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub parent_id: String,
    pub created_at: u64,
    pub updated_at: u64,
    #[serde(default)]
    pub messages: Vec<AiMessage>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub queue: Vec<Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiConvSummary {
    pub id: String,
    pub title: String,
    pub project_id: String,
    #[serde(default)]
    pub agent_id: String,
    pub account_id: String,
    pub provider: String,
    pub model: String,
    pub cwd: String,
    pub perm_mode: String,
    pub pinned: bool,
    #[serde(default)]
    pub parent_id: String,
    pub created_at: u64,
    pub updated_at: u64,
    pub message_count: usize,
    pub preview: String,
}

/// Mantém a mesma linha do tempo em chats visíveis e em segundo plano.
/// A confirmação de uma intervenção lê esse estado sob o mesmo mutex.
fn wrap_tool_order(state: &Arc<Mutex<InnerState>>, emit: &EventCallback, msg_id: &str) -> (EventCallback, Arc<Mutex<HashMap<String, u32>>>) {
    let order: Arc<Mutex<HashMap<String, u32>>> = Arc::new(Mutex::new(HashMap::new()));
    let state = state.clone();
    let inner = emit.clone();
    let ord = order.clone();
    let mid = msg_id.to_string();
    let cb: EventCallback = Arc::new(move |mut v: Value| {
        // Eventos de fila podem ser emitidos com o estado já bloqueado.
        let ev = v["ev"].as_str().unwrap_or_default();
        if matches!(ev, "turnThinking" | "turnDelta" | "turnPromoteThinking" | "turnTool")
            && v["d"]["msgId"] == mid {
            if let Ok(mut st) = state.lock() {
                let cid = v["d"]["convId"].as_str().unwrap_or_default();
                let Some(msg) = st.conversations.get_mut(cid).and_then(|c| c.messages.last_mut())
                    .filter(|m| m.id == mid) else { return };
                match ev {
                    "turnThinking" => msg.thinking.push_str(v["d"]["text"].as_str().unwrap_or_default()),
                    "turnDelta" => msg.content.push_str(v["d"]["text"].as_str().unwrap_or_default()),
                    "turnPromoteThinking" => {
                        let piece = msg.content.trim();
                        if !piece.is_empty() {
                            if !msg.thinking.is_empty() { msg.thinking.push_str("\n\n"); }
                            msg.thinking.push_str(piece);
                        }
                        msg.content.clear();
                    }
                    "turnTool" => {
                        if let Ok(mut tool) = serde_json::from_value::<AiToolEvent>(v["d"]["tool"].clone()) {
                            let at = *ord.lock().unwrap().entry(tool.id.clone())
                                .or_insert_with(|| msg.thinking.encode_utf16().count() as u32);
                            tool.at = Some(at);
                            v["d"]["tool"]["at"] = json!(at);
                            upsert_tool(&mut msg.tools, tool);
                        }
                    }
                    _ => {}
                }
            }
        }
        (inner)(v)
    });
    (cb, order)
}

fn apply_tool_order(tools: &mut [AiToolEvent], order: &Arc<Mutex<HashMap<String, u32>>>) {
    if let Ok(o) = order.lock() {
        for t in tools.iter_mut() {
            if let Some(at) = o.get(&t.id) {
                t.at = Some(*at);
            }
        }
    }
}

fn default_perm_mode() -> String {
    "agent".to_string()
}

fn default_effort() -> String {
    "medium".to_string()
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

fn new_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{}_{}_{}", prefix, now_millis(), n)
}

fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\"))
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max_chars {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                while let Some(&n) = chars.peek() {
                    chars.next();
                    if ('@'..='~').contains(&n) {
                        break;
                    }
                }
            } else if chars.peek() == Some(&']') {
                chars.next();
                while let Some(n) = chars.next() {
                    if n == '\x07' {
                        break;
                    }
                }
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out
}

fn extract_url(line: &str) -> Option<String> {
    let clean = strip_ansi(line);
    for token in clean.split_whitespace() {
        let t = token.trim_matches(|c: char| {
            matches!(c, '"' | '\'' | '(' | ')' | '[' | ']' | '<' | '>' | ',' | ';')
        });
        if t.starts_with("https://") || t.starts_with("http://localhost") || t.starts_with("http://127.0.0.1") {
            return Some(t.to_string());
        }
    }
    None
}

fn extract_device_code(line: &str) -> Option<String> {
    let clean = strip_ansi(line);
    // Padrão típico de device code: ABCD-1234 ou XXXX-XXXXX
    for token in clean.split_whitespace() {
        let t = token.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-');
        if t.len() >= 7 && t.len() <= 11 && t.contains('-') {
            let parts: Vec<&str> = t.split('-').collect();
            if parts.len() == 2
                && parts[0].len() >= 3
                && parts[1].len() >= 3
                && parts.iter().all(|p| {
                    p.chars()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                })
                && t.chars().any(|c| c.is_ascii_uppercase())
            {
                return Some(t.to_string());
            }
        }
    }
    None
}

fn kill_process_tree(pid: u32) {
    if pid == 0 { return; }
    let _ = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .creation_flags(CREATE_NO_WINDOW)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

// ───────────────────────────── descoberta de CLIs ─────────────────────────────

fn find_cli(provider: &str) -> Option<PathBuf> {
    let home = home_dir();
    let local_app = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join("AppData\\Local"));
    let roaming_app = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join("AppData\\Roaming"));

    let candidates: Vec<PathBuf> = match provider {
        "claude" => vec![
            home.join(".local\\bin\\claude.exe"),
            local_app.join("Programs\\claude\\claude.exe"),
            roaming_app.join("npm\\claude.cmd"),
            home.join(".claude\\local\\claude.exe"),
        ],
        "codex" => vec![
            local_app.join("Programs\\OpenAI\\Codex\\bin\\codex.exe"),
            roaming_app.join("npm\\codex.cmd"),
            home.join(".local\\bin\\codex.exe"),
        ],
        // Antigravity CLI oficial (`agy`), instalada pelo próprio Antigravity
        "antigravity" => vec![
            local_app.join("agy\\bin\\agy.exe"),
            home.join(".local\\bin\\agy.exe"),
        ],
        _ => vec![],
    };

    if provider == "codex" {
        if let Some(p) = newest_codex(&candidates) {
            return Some(p);
        }
    }

    for p in candidates {
        if p.is_file() {
            return Some(p);
        }
    }

    // Fallback: consulta `where.exe`
    let exe_name = if provider == "antigravity" { "agy" } else { provider };
    let out = Command::new("where.exe")
        .arg(exe_name)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if out.status.success() {
        let s = String::from_utf8_lossy(&out.stdout);
        for line in s.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() {
                let p = PathBuf::from(trimmed);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Vários Codex podem coexistir (app desktop, npm, nvm). O backend só lista
/// modelos novos para clientes recentes, então usa o de maior versão.
/// Resultado em cache por 10 min para não rodar `--version` a cada chamada.
fn newest_codex(candidates: &[PathBuf]) -> Option<PathBuf> {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};
    static CACHE: Mutex<Option<(Instant, Option<PathBuf>)>> = Mutex::new(None);
    if let Ok(g) = CACHE.lock() {
        if let Some((t, p)) = g.as_ref() {
            if t.elapsed() < Duration::from_secs(600) {
                return p.clone();
            }
        }
    }
    let mut all: Vec<PathBuf> = candidates.iter().filter(|p| p.is_file()).cloned().collect();
    if let Ok(out) = Command::new("where.exe")
        .arg("codex")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    {
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let p = PathBuf::from(line.trim());
            let ok_ext = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| ["exe", "cmd", "bat"].iter().any(|x| e.eq_ignore_ascii_case(x)))
                .unwrap_or(false);
            if ok_ext && p.is_file() && !all.contains(&p) {
                all.push(p);
            }
        }
    }
    // Shims .cmd do npm passam por cmd.exe (limite de 8191 chars na linha):
    // troca pelo codex.exe nativo que vem dentro do pacote.
    let all: Vec<PathBuf> = all
        .into_iter()
        .map(|p| {
            let is_cmd = p
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
                .unwrap_or(false);
            if !is_cmd {
                return p;
            }
            let dir = p.parent().map(|d| d.join("node_modules\\@openai")).unwrap_or_default();
            let tail = "codex-win32-x64\\vendor\\x86_64-pc-windows-msvc\\bin\\codex.exe";
            [dir.join("codex\\node_modules\\@openai").join(tail), dir.join(tail)]
                .into_iter()
                .find(|x| x.is_file())
                .unwrap_or(p)
        })
        .collect();
    let best = all
        .into_iter()
        .filter_map(|p| {
            let out = build_cli_cmd(&p).arg("--version").output().ok()?;
            let s = String::from_utf8_lossy(&out.stdout).to_string();
            let ver: Vec<u64> = s
                .split_whitespace()
                .last()?
                .split('.')
                .map(|n| n.trim().parse().unwrap_or(0))
                .collect();
            Some((ver, p))
        })
        .max_by(|a, b| a.0.cmp(&b.0))
        .map(|(_, p)| p);
    if let Ok(mut g) = CACHE.lock() {
        *g = Some((Instant::now(), best.clone()));
    }
    best
}

/// Texto longo entregue às CLIs por arquivo: a linha de comando do Windows aceita só ~32 mil
/// caracteres (8 mil via cmd.exe) e, acima disso, o processo nem inicia (os error 206).
struct PromptFile(PathBuf);
impl PromptFile {
    fn new(base_dir: &Path, text: &str) -> std::io::Result<Self> {
        let dir = base_dir.join("prompts");
        std::fs::create_dir_all(&dir)?;
        let file = Self(dir.join(format!("{}.md", new_id("sys"))));
        std::fs::write(&file.0, text)?;
        Ok(file)
    }
}
impl Drop for PromptFile {
    fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); }
}

fn build_cli_cmd(bin: &Path) -> Command {
    let is_cmd = bin
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"))
        .unwrap_or(false);
    let mut cmd = if is_cmd {
        let mut c = Command::new("cmd.exe");
        c.args(["/C", &bin.to_string_lossy()]);
        c
    } else {
        Command::new(bin)
    };
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

// ───────────────────────────── modelos dinâmicos & níveis de reasoning ─────────────────────────────

fn effort_display_label(id: &str, raw_name: Option<&str>) -> String {
    if let Some(n) = raw_name.filter(|s| !s.trim().is_empty()) {
        return n.trim().to_string();
    }
    match id {
        "low" => "Low".into(),
        "medium" => "Medium".into(),
        "high" => "High".into(),
        "xhigh" => "Extra".into(),
        "max" => "Max".into(),
        "ultra" => "Ultra".into(),
        other => {
            let mut c = other.chars();
            match c.next() {
                None => String::new(),
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            }
        }
    }
}

fn default_claude_effort_levels() -> Vec<AiEffortLevel> {
    vec![
        AiEffortLevel { id: "low".into(), label: "Low".into(), description: "Respostas rápidas com raciocínio leve.".into(), warning: String::new() },
        AiEffortLevel { id: "medium".into(), label: "Medium".into(), description: "Equilíbrio recomendado entre velocidade e profundidade.".into(), warning: String::new() },
        AiEffortLevel { id: "high".into(), label: "High".into(), description: "Raciocínio mais profundo para tarefas complexas.".into(), warning: String::new() },
        AiEffortLevel { id: "xhigh".into(), label: "Extra".into(), description: "Esforço extra para arquitetura e problemas difíceis.".into(), warning: String::new() },
        AiEffortLevel { id: "max".into(), label: "Max".into(), description: "Máxima profundidade de raciocínio do modelo.".into(), warning: "Consome 3.5× ou mais quota".into() },
    ]
}

fn default_codex_effort_levels(with_ultra: bool) -> Vec<AiEffortLevel> {
    let mut v = vec![
        AiEffortLevel { id: "low".into(), label: "Low".into(), description: "Fast responses with lighter reasoning.".into(), warning: String::new() },
        AiEffortLevel { id: "medium".into(), label: "Medium".into(), description: "Balances speed and reasoning depth for everyday tasks.".into(), warning: String::new() },
        AiEffortLevel { id: "high".into(), label: "High".into(), description: "Greater reasoning depth for complex problems.".into(), warning: String::new() },
        AiEffortLevel { id: "xhigh".into(), label: "Extra".into(), description: "Extra high reasoning depth for complex problems.".into(), warning: String::new() },
        AiEffortLevel { id: "max".into(), label: "Max".into(), description: "Maximum reasoning depth for the hardest problems.".into(), warning: "Uso elevado de quota".into() },
    ];
    if with_ultra {
        v.push(AiEffortLevel {
            id: "ultra".into(),
            label: "Ultra".into(),
            description: "Maximum reasoning with automatic task delegation.".into(),
            warning: "Consumo máximo de quota".into(),
        });
    }
    v
}

fn default_claude_models() -> Vec<AiModelInfo> {
    let eff = default_claude_effort_levels();
    vec![
        AiModelInfo {
            local: None,
            id: "claude-opus-5-6".into(),
            name: "Claude Opus 5.6".into(),
            description: "Máxima capacidade para engenharia, arquitetura e raciocínio complexo.".into(),
            badge: "Padrão".into(),
            section: "main".into(),
            effort_levels: eff.clone(),
            default_effort: "medium".into(),
        },
        AiModelInfo {
            local: None,
            id: "claude-opus-5-5".into(),
            name: "Claude Opus 5.5".into(),
            description: "Alta capacidade para engenharia, arquitetura e raciocínio complexo.".into(),
            badge: String::new(),
            section: "main".into(),
            effort_levels: eff.clone(),
            default_effort: "medium".into(),
        },
        AiModelInfo {
            local: None,
            id: "claude-sonnet-5-6".into(),
            name: "Claude Sonnet 5.6".into(),
            description: "Equilíbrio ideal entre velocidade, código e raciocínio diário.".into(),
            badge: String::new(),
            section: "main".into(),
            effort_levels: eff.clone(),
            default_effort: "medium".into(),
        },
        AiModelInfo {
            local: None,
            id: "claude-sonnet-5-5".into(),
            name: "Claude Sonnet 5.5".into(),
            description: "Equilíbrio entre velocidade, código e uso diário.".into(),
            badge: String::new(),
            section: "main".into(),
            effort_levels: eff.clone(),
            default_effort: "medium".into(),
        },
        AiModelInfo {
            local: None,
            id: "claude-fable-5-2".into(),
            name: "Claude Fable 5.2".into(),
            description: "Modelo especializado executado sob créditos de uso.".into(),
            badge: "Créditos".into(),
            section: "main".into(),
            effort_levels: eff.clone(),
            default_effort: "medium".into(),
        },
        AiModelInfo {
            local: None,
            id: "claude-haiku-5-5".into(),
            name: "Claude Haiku 5.5".into(),
            description: "Ultra-rápido e econômico para tarefas diretas.".into(),
            badge: "Rápido".into(),
            section: "main".into(),
            effort_levels: eff,
            default_effort: "medium".into(),
        },
    ]
}

fn default_codex_models() -> Vec<AiModelInfo> {
    vec![
        AiModelInfo {
            local: None,
            id: "gpt-6.2-sol".into(),
            name: "GPT-6.2-Sol".into(),
            description: "Fast, go-to model for coding and everyday work.".into(),
            badge: "Padrão".into(),
            section: "main".into(),
            effort_levels: default_codex_effort_levels(true),
            default_effort: "low".into(),
        },
        AiModelInfo {
            local: None,
            id: "gpt-6.3-astra".into(),
            name: "GPT-6.3-Astra".into(),
            description: "Most capable model for complex coding and professional work.".into(),
            badge: "Pro".into(),
            section: "main".into(),
            effort_levels: default_codex_effort_levels(true),
            default_effort: "low".into(),
        },
        AiModelInfo {
            local: None,
            id: "gpt-6.2-astra".into(),
            name: "GPT-6.2-Astra".into(),
            description: "Most capable model for complex coding and professional work.".into(),
            badge: "Pro".into(),
            section: "main".into(),
            effort_levels: default_codex_effort_levels(true),
            default_effort: "low".into(),
        },
        AiModelInfo {
            local: None,
            id: "gpt-6.1-terra".into(),
            name: "GPT-6.1 Terra".into(),
            description: "Efficient model for visual understanding and agentic work.".into(),
            badge: String::new(),
            section: "main".into(),
            effort_levels: default_codex_effort_levels(true),
            default_effort: "low".into(),
        },
        AiModelInfo {
            local: None,
            id: "gpt-reserve".into(),
            name: "GPT-Reserve".into(),
            description: "Fast and affordable agentic coding model.".into(),
            badge: "Rápido".into(),
            section: "main".into(),
            effort_levels: default_codex_effort_levels(false),
            default_effort: "medium".into(),
        },
    ]
}

fn newest_claude_catalog_file(dir: &Path) -> Option<PathBuf> {
    let rd = std::fs::read_dir(dir).ok()?;
    let mut best: Option<(SystemTime, PathBuf)> = None;
    for ent in rd.flatten() {
        let p = ent.path();
        if p.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let mtime = ent
            .metadata()
            .and_then(|m| m.modified())
            .unwrap_or(UNIX_EPOCH);
        if best.as_ref().map(|(t, _)| mtime > *t).unwrap_or(true) {
            best = Some((mtime, p));
        }
    }
    best.map(|(_, p)| p)
}

fn load_claude_models(profile_dir: &Path) -> Vec<AiModelInfo> {
    let mut dirs = vec![profile_dir.join("cache\\model-catalog")];
    if let Some(parent) = profile_dir.parent() {
        if parent.file_name().and_then(|n| n.to_str()) == Some("profiles") {
            if let Ok(rd) = std::fs::read_dir(parent) {
                for ent in rd.flatten() {
                    let name = ent.file_name().to_string_lossy().to_string();
                    if name.starts_with("claude_") {
                        let d = ent.path().join("cache\\model-catalog");
                        if !dirs.contains(&d) {
                            dirs.push(d);
                        }
                    }
                }
            }
        }
    }
    let sys_dir = home_dir().join(".claude\\cache\\model-catalog");
    if !dirs.contains(&sys_dir) {
        dirs.push(sys_dir);
    }

    // Escolhe o catálogo mais recente (por `fetchedAt` e depois `mtime`) entre o perfil,
    // demais perfis Claude do Solas e o `~/.claude` do sistema.
    let mut candidates: Vec<(u64, SystemTime, Value)> = Vec::new();
    for dir in dirs {
        let Some(file) = newest_claude_catalog_file(&dir) else {
            continue;
        };
        let mtime = std::fs::metadata(&file)
            .and_then(|m| m.modified())
            .unwrap_or(UNIX_EPOCH);
        let Ok(raw) = std::fs::read_to_string(&file) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
        if val["catalog"]["config"]["models"].as_array().is_none_or(|a| a.is_empty()) {
            continue;
        }
        let fetched_at = val["fetchedAt"].as_u64().unwrap_or(0);
        candidates.push((fetched_at, mtime, val));
    }
    candidates.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));

    for (_, _, val) in candidates {
        let Some(arr) = val["catalog"]["config"]["models"].as_array() else {
            continue;
        };
        let state_model = val["catalog"]["state"]["model"].as_str().unwrap_or("");
        let mut out = Vec::new();
        for item in arr {
            let id = item["id"].as_str().unwrap_or("").trim();
            if id.is_empty() {
                continue;
            }
            let raw_name = item["name"].as_str().filter(|s| !s.is_empty()).unwrap_or(id);
            let name = if raw_name.starts_with("Claude ") {
                raw_name.to_string()
            } else {
                format!("Claude {}", raw_name)
            };
            let section = match item["section"].as_str() {
                Some("overflow") => "overflow".to_string(),
                _ => "main".to_string(),
            };
            let family = item["runtime"]["family"].as_str().unwrap_or("");
            let billing = item["billing"].as_str().unwrap_or("");
            let badge = if let Some(bmsg) = item["badge"]["message"].as_str() {
                if bmsg.to_lowercase().contains("credit") {
                    "Créditos".into()
                } else {
                    bmsg.to_string()
                }
            } else if id == state_model {
                "Padrão".into()
            } else if family == "haiku" && section == "main" {
                "Rápido".into()
            } else {
                String::new()
            };

            let desc = if let Some(tip) = item["tooltip"]["content"].as_str() {
                tip.to_string()
            } else if billing == "usage_credits" {
                "Executa com créditos de uso separados do plano.".into()
            } else {
                match family {
                    "opus" => "Máxima capacidade para engenharia e raciocínio complexo.".into(),
                    "sonnet" => "Equilíbrio entre velocidade, código e uso diário.".into(),
                    "haiku" => "Ultra-rápido e leve para tarefas ágeis.".into(),
                    "fable" => "Modelo avançado com pensamento adaptativo.".into(),
                    _ => "Modelo Claude Code.".into(),
                }
            };

            // Lê níveis reais de effort deste modelo específico
            let mut effort_levels = Vec::new();
            if let Some(opts) = item["thinking"]["effort_options"].as_array() {
                for opt in opts {
                    let oid = opt["id"].as_str().unwrap_or("").trim();
                    if oid.is_empty() {
                        continue;
                    }
                    let oname = effort_display_label(oid, opt["name"].as_str());
                    let odesc = opt["tooltip"]["content"]
                        .as_str()
                        .unwrap_or_else(|| match oid {
                            "low" => "Respostas mais rápidas com raciocínio leve.",
                            "medium" => "Equilíbrio recomendado entre velocidade e profundidade.",
                            "high" => "Maior profundidade para problemas complexos.",
                            "xhigh" => "Esforço extra para raciocínio estendido.",
                            "max" => "Esforço máximo para os desafios mais difíceis.",
                            _ => "",
                        })
                        .to_string();
                    let owarn = if opt["badge"]["variant"].as_str() == Some("warning") {
                        opt["badge"]["message"].as_str().unwrap_or("").to_string()
                    } else if oid == "max" {
                        "Uso elevado de quota".into()
                    } else {
                        String::new()
                    };
                    effort_levels.push(AiEffortLevel {
                        id: oid.to_string(),
                        label: oname,
                        description: odesc,
                        warning: owarn,
                    });
                }
            } else if let Some(lvls) = item["runtime"]["effort_levels"].as_array() {
                for lv in lvls {
                    if let Some(oid) = lv.as_str() {
                        effort_levels.push(AiEffortLevel {
                            id: oid.to_string(),
                            label: effort_display_label(oid, None),
                            description: String::new(),
                            warning: if oid == "max" { "Uso elevado de quota".into() } else { String::new() },
                        });
                    }
                }
            }

            let default_effort = item["runtime"]["default_effort"]
                .as_str()
                .map(|s| s.to_string())
                .or_else(|| effort_levels.first().map(|e| e.id.clone()))
                .unwrap_or_default();

            out.push(AiModelInfo {
                local: None,
                id: id.to_string(),
                name,
                description: desc,
                badge,
                section,
                effort_levels,
                default_effort,
            });
        }
        if !out.is_empty() {
            return out;
        }
    }
    default_claude_models()
}

fn load_codex_models(profile_dir: &Path) -> Vec<AiModelInfo> {
    let mut paths = vec![profile_dir.join("models_cache.json")];
    let sys_cache = home_dir().join(".codex\\models_cache.json");
    if sys_cache != paths[0] {
        paths.push(sys_cache);
    }
    for p in paths {
        if let Ok(raw) = std::fs::read_to_string(&p) {
            if let Ok(val) = serde_json::from_str::<Value>(&raw) {
                if let Some(arr) = val["models"].as_array() {
                    let mut out = Vec::new();
                    for item in arr {
                        let slug = item["slug"].as_str().unwrap_or("").trim();
                        if slug.is_empty() || slug.contains("auto-review") {
                            continue;
                        }
                        let desc = item["description"].as_str().unwrap_or("");
                        let is_overflow = desc.starts_with("Legacy ")
                            || desc.starts_with("Previous generation")
                            || slug.contains("legacy");
                        let section = if is_overflow { "overflow" } else { "main" };
                        let name = item["display_name"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .unwrap_or(slug);
                        let badge = if out.is_empty() && !is_overflow {
                            "Padrão"
                        } else if !is_overflow && (slug.contains("astra") || slug.contains("pro")) {
                            "Pro"
                        } else if !is_overflow && (slug.contains("luna") || slug.contains("mini") || slug.contains("reserve")) {
                            "Rápido"
                        } else {
                            ""
                        };

                        let mut effort_levels = Vec::new();
                        if let Some(lvls) = item["supported_reasoning_levels"].as_array() {
                            for lv in lvls {
                                let eid = lv["effort"].as_str().unwrap_or("").trim();
                                if eid.is_empty() {
                                    continue;
                                }
                                let edesc = lv["description"].as_str().unwrap_or("").to_string();
                                let ewarn = match eid {
                                    "max" => "Consome mais quota".into(),
                                    "ultra" => "Consumo máximo + delegação".into(),
                                    _ => String::new(),
                                };
                                effort_levels.push(AiEffortLevel {
                                    id: eid.to_string(),
                                    label: effort_display_label(eid, None),
                                    description: edesc,
                                    warning: ewarn,
                                });
                            }
                        }
                        let default_effort = item["default_reasoning_level"]
                            .as_str()
                            .map(|s| s.to_string())
                            .or_else(|| effort_levels.first().map(|e| e.id.clone()))
                            .unwrap_or_default();

                        out.push(AiModelInfo {
                            local: None,
                            id: slug.to_string(),
                            name: name.to_string(),
                            description: desc.to_string(),
                            badge: badge.to_string(),
                            section: section.to_string(),
                            effort_levels,
                            default_effort,
                        });
                    }
                    if !out.is_empty() {
                        return out;
                    }
                }
            }
        }
    }
    default_codex_models()
}

fn load_models_for(provider: &str, profile_dir: &Path) -> Vec<AiModelInfo> {
    if provider == "codex" {
        load_codex_models(profile_dir)
    } else if provider == "antigravity" {
        load_antigravity_models(profile_dir)
    } else {
        load_claude_models(profile_dir)
    }
}

fn resolve_effort_for_model(acc: &AiAccount, model_id: &str, requested: &str) -> Option<String> {
    let mdl = acc
        .models
        .iter()
        .find(|m| m.id == model_id)
        .or_else(|| acc.models.first());

    let Some(m) = mdl else {
        return (!requested.is_empty()).then(|| requested.to_string());
    };
    if m.effort_levels.is_empty() {
        return None;
    }
    if m.effort_levels.iter().any(|e| e.id == requested) {
        return Some(requested.to_string());
    }
    if !m.default_effort.is_empty() && m.effort_levels.iter().any(|e| e.id == m.default_effort) {
        return Some(m.default_effort.clone());
    }
    m.effort_levels.first().map(|e| e.id.clone())
}

// ───────────────────────────── Antigravity (CLI `agy`) ─────────────────────────────

const AGY_EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// Saída de `agy models` usada quando ainda não há cache (catálogo real é buscado em segundo plano).
const AGY_DEFAULT_MODELS: &str = "gemini-4-neon-high\tGemini 4 Neon (High)
gemini-4-neon-xhigh\tGemini 4 Neon (XHigh)
gemini-4-neon-medium\tGemini 4 Neon (Medium)
gemini-4-neon-low\tGemini 4 Neon (Low)
gemini-4-carbon-medium\tGemini 4 Carbon (Medium)
gemini-4-carbon-high\tGemini 4 Carbon (High)
gemini-4-carbon-low\tGemini 4 Carbon (Low)
gemini-4-hydrogen-high\tGemini 4 Hydrogen (High)
gemini-4-hydrogen-xhigh\tGemini 4 Hydrogen (XHigh)
gemini-4-hydrogen-medium\tGemini 4 Hydrogen (Medium)
gemini-4-hydrogen-low\tGemini 4 Hydrogen (Low)
gemini-pro-orchestrator-neon\tOrchestrator (Neon)
gemini-pro-orchestrator\tOrchestrator (Carbon)
gemini-pro-orchestrator-argon\tOrchestrator (Argon)
claude-opus-5-5-low\tClaude Opus 5.5 (Low)
claude-opus-5-5-medium\tClaude Opus 5.5 (Medium)
claude-opus-5-5-high\tClaude Opus 5.5 (High)
claude-sonnet-5-5-low\tClaude Sonnet 5.5 (Low)
claude-sonnet-5-5-medium\tClaude Sonnet 5.5 (Medium)
claude-sonnet-5-5-high\tClaude Sonnet 5.5 (High)";

/// Agrupa `gemini-4-neon-high`, `gemini-4-neon-low`… em um único modelo `gemini-4-neon`
/// com níveis de esforço; no turno o id real é remontado como `<base>-<esforço>`.
fn parse_agy_models(raw: &str) -> Vec<AiModelInfo> {
    let mut out: Vec<AiModelInfo> = Vec::new();
    for line in raw.lines() {
        let mut parts = line.splitn(2, '\t');
        let id = parts.next().unwrap_or("").trim();
        let name = parts.next().unwrap_or("").trim();
        if id.is_empty() || name.is_empty() || id.contains(' ') {
            continue;
        }
        let (base, eff) = match id.rsplit_once('-') {
            Some((b, e)) if AGY_EFFORTS.contains(&e) => (b.to_string(), Some(e.to_string())),
            _ => (id.to_string(), None),
        };
        let base_name = match name.rfind(" (") {
            Some(i) if eff.is_some() => name[..i].trim().to_string(),
            _ => name.to_string(),
        };
        let idx = match out.iter().position(|m| m.id == base) {
            Some(i) => i,
            None => {
                let badge = if out.is_empty() {
                    "Padrão"
                } else if base.contains("orchestrator") {
                    "Agentes"
                } else if base.starts_with("claude") {
                    "Claude"
                } else {
                    ""
                };
                out.push(AiModelInfo {
                    local: None,
                    id: base.clone(),
                    name: base_name,
                    description: if base.contains("orchestrator") {
                        "Orquestra subagentes do Antigravity para tarefas longas.".into()
                    } else {
                        "Modelo servido pela sua conta Google no Antigravity.".into()
                    },
                    badge: badge.into(),
                    section: "main".into(),
                    effort_levels: Vec::new(),
                    default_effort: String::new(),
                });
                out.len() - 1
            }
        };
        if let Some(e) = eff {
            let m = &mut out[idx];
            if !m.effort_levels.iter().any(|l| l.id == e) {
                m.effort_levels.push(AiEffortLevel {
                    id: e.clone(),
                    label: effort_display_label(&e, None),
                    description: String::new(),
                    warning: if e == "xhigh" || e == "max" { "Consome mais quota".into() } else { String::new() },
                });
            }
        }
    }
    for m in &mut out {
        m.effort_levels.sort_by_key(|l| AGY_EFFORTS.iter().position(|e| *e == l.id).unwrap_or(9));
        m.default_effort = if m.effort_levels.iter().any(|l| l.id == "medium") {
            "medium".into()
        } else {
            m.effort_levels.first().map(|l| l.id.clone()).unwrap_or_default()
        };
    }
    out
}

fn load_antigravity_models(profile_dir: &Path) -> Vec<AiModelInfo> {
    if let Ok(raw) = std::fs::read_to_string(profile_dir.join("agy_models.txt")) {
        let m = parse_agy_models(&raw);
        if !m.is_empty() {
            return m;
        }
    }
    parse_agy_models(AGY_DEFAULT_MODELS)
}

/// Roda `agy models` (rede) e grava o cache; devolve o catálogo novo.
fn refresh_antigravity_models(profile_dir: &Path) -> Option<Vec<AiModelInfo>> {
    let bin = find_cli("antigravity")?;
    let out = build_cli_cmd(&bin)
        .arg("models")
        .current_dir(home_dir())
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let raw = String::from_utf8_lossy(&out.stdout).to_string();
    let models = parse_agy_models(&raw);
    if models.is_empty() {
        return None;
    }
    let _ = std::fs::create_dir_all(profile_dir);
    let _ = std::fs::write(profile_dir.join("agy_models.txt"), raw);
    Some(models)
}

struct AgyAuthInfo {
    logged_in: bool,
    email: String,
}

/// O login do Antigravity fica no cofre do Windows (keyring); o e-mail ativo aparece no log da CLI
/// (`OAuth: authenticated successfully as …`). Fallback: conta Google ativa em ~/.gemini.
fn read_antigravity_auth() -> AgyAuthInfo {
    let gem = home_dir().join(".gemini");
    let mut info = AgyAuthInfo { logged_in: false, email: String::new() };
    for log in [gem.join("antigravity-cli").join("cli.log"), gem.join("antigravity").join("cli.log")] {
        if let Ok(raw) = std::fs::read(&log) {
            let txt = String::from_utf8_lossy(&raw);
            if let Some(email) = agy_last_auth_email(&txt) {
                info.logged_in = true;
                info.email = email;
                return info;
            }
        }
    }
    if find_cli("antigravity").is_some() {
        if let Ok(raw) = std::fs::read_to_string(gem.join("google_accounts.json")) {
            if let Ok(v) = serde_json::from_str::<Value>(&raw) {
                if let Some(e) = v["active"].as_str().filter(|e| e.contains('@')) {
                    info.logged_in = true;
                    info.email = e.to_string();
                }
            }
        }
    }
    info
}

// ── Quota do Antigravity (Google Cloud Code, somente leitura) ──

const AGY_UNAUTH: &str = "agy_unauthorized";

#[repr(C)]
struct AgyCredentialW {
    flags: u32,
    cred_type: u32,
    target_name: *mut u16,
    comment: *mut u16,
    last_written: [u32; 2],
    blob_size: u32,
    blob: *mut u8,
    persist: u32,
    attribute_count: u32,
    attributes: *mut std::ffi::c_void,
    target_alias: *mut u16,
    user_name: *mut u16,
}

#[link(name = "advapi32")]
extern "system" {
    fn CredReadW(target: *const u16, cred_type: u32, flags: u32, out: *mut *mut AgyCredentialW) -> i32;
    fn CredFree(buf: *mut std::ffi::c_void);
}

/// Token OAuth que o `agy` guarda no Cofre de Credenciais do Windows (`gemini:antigravity`).
fn read_agy_access_token() -> Option<String> {
    let target: Vec<u16> = "gemini:antigravity".encode_utf16().chain(std::iter::once(0)).collect();
    let mut p: *mut AgyCredentialW = std::ptr::null_mut();
    // SAFETY: CredReadW preenche `p` com um buffer do sistema que liberamos com CredFree.
    let raw = unsafe {
        if CredReadW(target.as_ptr(), 1 /* CRED_TYPE_GENERIC */, 0, &mut p) == 0 || p.is_null() {
            return None;
        }
        let c = &*p;
        let bytes = if c.blob.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(c.blob, c.blob_size as usize).to_vec()
        };
        CredFree(p as *mut std::ffi::c_void);
        bytes
    };
    let v: Value = serde_json::from_slice(&raw).ok()?;
    v["token"]["access_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

fn agy_post(agent: &ureq::Agent, token: &str, method: &str, body: Value) -> Result<Value, String> {
    let mut last = String::new();
    for host in ["https://daily-cloudcode-pa.googleapis.com", "https://cloudcode-pa.googleapis.com"] {
        let res = agent
            .post(&format!("{}/v1internal:{}", host, method))
            .set("Authorization", &format!("Bearer {}", token))
            .set("Content-Type", "application/json")
            .set("User-Agent", "antigravity")
            .send_string(&body.to_string());
        match res {
            Ok(r) => {
                let txt = r.into_string().map_err(|e| format!("Falha ao ler resposta: {}", e))?;
                return serde_json::from_str(&txt).map_err(|e| format!("Resposta inválida: {}", e));
            }
            Err(ureq::Error::Status(401, _)) | Err(ureq::Error::Status(403, _)) => return Err(AGY_UNAUTH.into()),
            Err(ureq::Error::Status(429, _)) => return Err("Rate limit na API de quota do Antigravity".into()),
            Err(e) => last = format!("Falha ao consultar quota do Antigravity: {}", e),
        }
    }
    Err(last)
}

fn load_agy_account(agent: &ureq::Agent, token: &str) -> Result<(String, Option<String>), String> {
    let lca = agy_post(
        agent,
        token,
        "loadCodeAssist",
        json!({ "metadata": { "ideType": "ANTIGRAVITY", "platform": "PLATFORM_UNSPECIFIED", "pluginType": "GEMINI" } }),
    )?;
    let project = lca["cloudaicompanionProject"]
        .as_str()
        .or_else(|| lca["cloudaicompanionProject"]["id"].as_str())
        .unwrap_or("")
        .to_string();
    let plan = lca["paidTier"]["name"]
        .as_str()
        .or_else(|| lca["currentTier"]["name"].as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());
    Ok((project, plan))
}

fn read_agy_cli_quota() -> Option<QuotaSnapshot> {
    let bin = find_cli("antigravity")?;
    // Perfil vazio: o agy não sobe os MCPs do usuário (cmd/npx piscando) só pra ler a cota.
    // O login fica no cofre do Windows, então continua autenticado.
    let qhome = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Solas\\data\\ai\\agy-quota-home");
    let _ = std::fs::create_dir_all(&qhome);
    let out = build_cli_cmd(&bin)
        .args(["usage", "--output-format", "json"])
        .env("USERPROFILE", &qhome)
        .env("HOME", &qhome)
        .current_dir(&qhome)
        .stdin(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    parse_agy_cli_quota(&serde_json::from_slice(&out.stdout).ok()?)
}

fn parse_agy_cli_quota(result: &Value) -> Option<QuotaSnapshot> {
    if result["status"].as_str() != Some("SUCCESS") || result["command"]["name"].as_str() != Some("usage") {
        return None;
    }
    let mut buckets = Vec::new();
    for group in result["command"]["data"]["groups"].as_array()? {
        let Some(name) = group["name"].as_str().filter(|name| !name.is_empty()) else { continue };
        let name = match name {
            "Gemini Models" => "Gemini",
            "Claude and GPT models" => "Claude",
            other => other,
        };
        let Some(windows) = group["buckets"].as_array() else { continue };
        let mut windows: Vec<_> = windows.iter().collect();
        windows.sort_by_key(|b| match b["window"].as_str() {
            Some("5h") => 0,
            Some("weekly") => 1,
            _ => 2,
        });
        for b in windows {
            if b["disabled"].as_bool() == Some(true) {
                continue;
            }
            let (Some(window), Some(frac)) = (b["window"].as_str(), b["remaining_fraction"].as_f64()) else {
                continue;
            };
            let reset = b["reset_time"].as_str()
                .filter(|s| !s.is_empty() && *s != "1970-01-01T00:00:00Z");
            buckets.push(agy_quota_bucket(name, window, frac, reset));
        }
    }
    agy_quota_snapshot(buckets)
}

/// Consulta alternativa para versões da CLI que não expõem `/usage` em JSON.
fn fetch_antigravity_quota(token: &str) -> Result<(QuotaSnapshot, Option<String>), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .build();
    let (project, plan) = load_agy_account(&agent, token)?;
    let body = if project.is_empty() { json!({}) } else { json!({ "project": project }) };
    let fam = agy_post(&agent, token, "fetchAvailableModels", body)?;
    let models = fam["models"].as_object().ok_or("Resposta sem modelos")?;

    // (grupo, % restante mínimo, próximo reset)
    let mut groups: Vec<(String, f64, Option<String>)> = Vec::new();
    for (_id, m) in models {
        let q = &m["quotaInfo"];
        if m["displayName"].as_str().map_or(true, |s| s.is_empty()) || !q.is_object() {
            continue;
        }
        let frac = q["remainingFraction"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0);
        let reset = q["resetTime"].as_str().filter(|s| !s.is_empty()).map(|s| s.to_string());
        let group = match m["modelProvider"].as_str().unwrap_or("") {
            "MODEL_PROVIDER_GOOGLE" => "Gemini".to_string(),
            "MODEL_PROVIDER_ANTHROPIC" => "Claude".to_string(),
            "MODEL_PROVIDER_OPENAI" => "GPT".to_string(),
            _ => m["displayName"].as_str().unwrap_or("Outros").split_whitespace().next().unwrap_or("Outros").to_string(),
        };
        match groups.iter_mut().find(|g| g.0 == group) {
            Some(g) => {
                g.1 = g.1.min(frac);
                if let Some(r) = reset {
                    if g.2.as_ref().map_or(true, |cur| r < *cur) {
                        g.2 = Some(r);
                    }
                }
            }
            None => groups.push((group, frac, reset)),
        }
    }
    if groups.is_empty() {
        return Err("O Antigravity não informou quota para esta conta".into());
    }
    groups.sort_by_key(|g| agy_group_rank(&g.0));

    // Janelas 5h + semanal por grupo (`retrieveUserQuotaSummary`). `resetTime` só vem depois que a
    // janela começa; para a de 5h usamos o reset por modelo do fetchAvailableModels como fallback.
    let summary = agy_post(&agent, token, "retrieveUserQuotaSummary", json!({ "project": project })).ok();
    let mut sum_groups: Vec<(String, Vec<(String, f64, Option<String>)>)> = Vec::new();
    if let Some(sm) = summary.as_ref() {
        for g in sm["groups"].as_array().into_iter().flatten() {
            let name = g["displayName"].as_str().unwrap_or("");
            let label = if name.contains("Gemini") {
                "Gemini".to_string()
            } else if name.contains("Claude") {
                "Claude".to_string()
            } else if name.contains("GPT") {
                "GPT".to_string()
            } else {
                name.split_whitespace().next().unwrap_or("Outros").to_string()
            };
            let mut windows = Vec::new();
            for b in g["buckets"].as_array().into_iter().flatten() {
                if b["disabled"].as_bool().unwrap_or(false) {
                    continue;
                }
                let Some(frac) = b["remainingFraction"].as_f64() else { continue };
                let win = b["window"].as_str().unwrap_or("").to_string();
                let reset = b["resetTime"].as_str().filter(|s| !s.is_empty()).map(|s| s.to_string());
                windows.push((win, frac.clamp(0.0, 1.0), reset));
            }
            if !windows.is_empty() {
                sum_groups.push((label, windows));
            }
        }
    }

    let mut buckets: Vec<QuotaBucket> = Vec::new();
    for (name, frac, reset) in &groups {
        if let Some((_, wins)) = sum_groups.iter().find(|(l, _)| l == name) {
            let mut wins = wins.clone();
            wins.sort_by_key(|w| match w.0.as_str() { "5h" => 0, "weekly" => 1, _ => 2 });
            for (w, f, r) in wins {
                let r = if r.is_none() && w == "5h" { reset.clone() } else { r };
                buckets.push(agy_quota_bucket(name, &w, f, r.as_deref()));
            }
        } else {
            // Sem resumo para o grupo: só a janela por modelo (a de 5h)
            buckets.push(agy_quota_bucket(name, "5h", *frac, reset.as_deref()));
        }
    }
    // Grupos que só aparecem no resumo
    for (name, wins) in &sum_groups {
        if groups.iter().any(|g| &g.0 == name) {
            continue;
        }
        for (w, f, r) in wins {
            buckets.push(agy_quota_bucket(name, w, *f, r.as_deref()));
        }
    }

    agy_quota_snapshot(buckets)
        .map(|snapshot| (snapshot, plan))
        .ok_or_else(|| "O Antigravity não informou quota para esta conta".into())
}

fn agy_quota_bucket(group: &str, window: &str, fraction: f64, reset: Option<&str>) -> QuotaBucket {
    let window = match window {
        "5h" => "5 horas",
        "weekly" => "Semanal",
        "daily" => "Diário",
        other => other,
    };
    QuotaBucket {
        label: format!("{} · {}", group, window),
        remaining: (fraction.clamp(0.0, 1.0) * 1000.0).round() / 10.0,
        resets_at: reset.map(str::to_string),
    }
}

fn agy_quota_snapshot(buckets: Vec<QuotaBucket>) -> Option<QuotaSnapshot> {
    let first = buckets.first()?.clone();
    let effective = buckets.iter().map(|b| b.remaining).fold(100.0_f64, f64::min);
    let second = buckets.get(1).cloned();
    Some(QuotaSnapshot {
        remaining_pct: effective,
        used_pct: ((100.0 - effective) * 10.0).round() / 10.0,
        primary_label: first.label,
        primary_remaining: first.remaining,
        primary_resets_at: first.resets_at,
        secondary_label: second.as_ref().map(|b| b.label.clone()),
        secondary_remaining: second.as_ref().map(|b| b.remaining),
        secondary_resets_at: second.and_then(|b| b.resets_at),
        extra_note: None,
        updated_at: now_secs(),
        source: "live".into(),
        buckets,
    })
}

#[cfg(test)]
#[test]
fn agy_cli_quota_includes_gemini_weekly() {
    let result = json!({
        "status": "SUCCESS",
        "command": { "name": "usage", "data": { "groups": [
            { "name": "Gemini Models", "buckets": [
                { "window": "weekly", "remaining_fraction": 0.062,
                  "reset_time": "2026-12-08T15:00:45Z" },
                { "window": "5h", "remaining_fraction": 1.0 }
            ] },
            { "name": "Claude and GPT models", "buckets": [
                { "window": "weekly", "remaining_fraction": 1.0,
                  "reset_time": "1970-01-01T00:00:00Z" }
            ] }
        ] } }
    });
    let snapshot = parse_agy_cli_quota(&result).unwrap();
    assert_eq!(snapshot.buckets.len(), 3);
    assert_eq!(snapshot.primary_label, "Gemini · 5 horas");
    assert_eq!(snapshot.secondary_label.as_deref(), Some("Gemini · Semanal"));
    assert_eq!(snapshot.remaining_pct, 6.2);
    assert_eq!(snapshot.buckets[1].resets_at.as_deref(), Some("2026-12-08T15:00:45Z"));
    assert_eq!(snapshot.buckets[2].label, "Claude · Semanal");
    assert_eq!(snapshot.buckets[2].resets_at, None);
}

fn agy_group_rank(name: &str) -> u8 {
    match name {
        "Gemini" => 0,
        "Claude" => 1,
        _ => 2,
    }
}

fn agy_last_auth_email(log: &str) -> Option<String> {
    const MARK: &str = "authenticated successfully as ";
    let i = log.rfind(MARK)?;
    let rest = &log[i + MARK.len()..];
    let email: String = rest
        .chars()
        .take_while(|c| !c.is_whitespace())
        .collect();
    (email.contains('@')).then_some(email)
}

// ───────────────────────────── leitura de credenciais & JWT ─────────────────────────────

fn decode_jwt_payload(jwt: &str) -> Option<Value> {
    let mut parts = jwt.split('.');
    let _header = parts.next()?;
    let payload = parts.next()?;
    let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(payload))
        .ok()?;
    serde_json::from_slice(&decoded).ok()
}

fn title_case_plan(raw: &str) -> String {
    let s = raw.trim().to_lowercase();
    match s.as_str() {
        "" => String::new(),
        "plus" => "ChatGPT Plus".into(),
        "pro" => "Pro".into(),
        "team" => "Team".into(),
        "enterprise" => "Enterprise".into(),
        "max" => "Claude Max".into(),
        "free" => "Free".into(),
        "claude_pro" | "claude-pro" => "Claude Pro".into(),
        "claude_max" | "claude-max" => "Claude Max".into(),
        _ => {
            let mut c = s.chars();
            match c.next() {
                None => String::new(),
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            }
        }
    }
}

struct CodexAuthInfo {
    logged_in: bool,
    access_token: String,
    account_id: String,
    email: String,
    plan: String,
    is_api_key: bool,
}

fn read_codex_auth(codex_home: &Path) -> CodexAuthInfo {
    let mut info = CodexAuthInfo {
        logged_in: false,
        access_token: String::new(),
        account_id: String::new(),
        email: String::new(),
        plan: String::new(),
        is_api_key: false,
    };
    let auth_path = codex_home.join("auth.json");
    let Ok(raw) = std::fs::read_to_string(&auth_path) else {
        return info;
    };
    let Ok(val) = serde_json::from_str::<Value>(&raw) else {
        return info;
    };

    if let Some(tok) = val["tokens"]["access_token"].as_str() {
        if !tok.is_empty() {
            info.logged_in = true;
            info.access_token = tok.to_string();
            info.account_id = val["tokens"]["account_id"]
                .as_str()
                .unwrap_or("")
                .to_string();
            if let Some(id_tok) = val["tokens"]["id_token"].as_str() {
                if let Some(claims) = decode_jwt_payload(id_tok) {
                    if let Some(email) = claims["email"].as_str() {
                        info.email = email.to_string();
                    }
                    if let Some(auth_obj) = claims["https://api.openai.com/auth"].as_object() {
                        if let Some(pt) = auth_obj.get("chatgpt_plan_type").and_then(|v| v.as_str()) {
                            info.plan = title_case_plan(pt);
                        }
                        if info.account_id.is_empty() {
                            if let Some(aid) = auth_obj.get("chatgpt_account_id").and_then(|v| v.as_str()) {
                                info.account_id = aid.to_string();
                            }
                        }
                    }
                }
            }
            return info;
        }
    }

    if let Some(api_key) = val["OPENAI_API_KEY"].as_str() {
        if !api_key.is_empty() {
            info.logged_in = true;
            info.is_api_key = true;
            info.plan = "API Key".into();
        }
    }
    info
}

struct ClaudeAuthInfo {
    logged_in: bool,
    access_token: String,
    email: String,
    plan: String,
    org_name: String,
}

fn read_claude_auth(claude_dir: &Path, cli_bin: Option<&Path>) -> ClaudeAuthInfo {
    let mut info = ClaudeAuthInfo {
        logged_in: false,
        access_token: String::new(),
        email: String::new(),
        plan: String::new(),
        org_name: String::new(),
    };

    // 1. Lê .credentials.json se existir
    let cred_path = claude_dir.join(".credentials.json");
    if let Ok(raw) = std::fs::read_to_string(&cred_path) {
        if let Ok(val) = serde_json::from_str::<Value>(&raw) {
            let oauth = &val["claudeAiOauth"];
            if let Some(tok) = oauth["accessToken"].as_str() {
                if !tok.is_empty() {
                    info.logged_in = true;
                    info.access_token = tok.to_string();
                    if let Some(sub) = oauth["subscriptionType"].as_str() {
                        info.plan = title_case_plan(sub);
                    }
                }
            }
        }
    }

    // 2. Complementa com `claude auth status` (retorna JSON com email, orgName, loggedIn)
    if let Some(bin) = cli_bin {
        let mut cmd = build_cli_cmd(bin);
        cmd.args(["auth", "status"])
            .env("CLAUDE_CONFIG_DIR", claude_dir);
        if let Ok(out) = cmd.output() {
            let text = String::from_utf8_lossy(&out.stdout);
            if let Ok(val) = serde_json::from_str::<Value>(text.trim()) {
                if val["loggedIn"].as_bool().unwrap_or(false) {
                    info.logged_in = true;
                }
                if let Some(em) = val["email"].as_str() {
                    if !em.is_empty() {
                        info.email = em.to_string();
                    }
                }
                if let Some(sub) = val["subscriptionType"].as_str() {
                    if !sub.is_empty() {
                        info.plan = title_case_plan(sub);
                    }
                }
                if let Some(org) = val["orgName"].as_str() {
                    if !org.is_empty() {
                        info.org_name = org.to_string();
                    }
                }
            }
        }
    }

    info
}

// ───────────────────────────── consulta real de quota ─────────────────────────────

const CLAUDE_OAUTH_CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
const CLAUDE_TOKEN_URLS: &[&str] = &[
    "https://platform.claude.com/v1/oauth/token",
    "https://console.anthropic.com/v1/oauth/token",
];

/// Token de acesso do Claude válido para consultar a quota.
/// O access token do `.credentials.json` vence em poucas horas e a CLI só o renova quando
/// roda — por isso o Solas lia um token vencido, recebia 401 e pedia "Reconectar" numa conta
/// que funcionava. Aqui renovamos com o refresh token (como a CLI faz) e gravamos de volta,
/// para a CLI e o Solas continuarem usando o mesmo par de tokens.
/// Err(true) = sessão realmente perdida (refresh recusado); Err(false) = falha temporária.
fn claude_fresh_access_token(claude_dir: &Path, force_refresh: bool, allow_refresh: bool) -> Result<String, bool> {
    let cred_path = claude_dir.join(".credentials.json");
    let raw = std::fs::read_to_string(&cred_path).map_err(|_| true)?;
    let mut root: Value = serde_json::from_str(&raw).map_err(|_| false)?;
    let oauth = &root["claudeAiOauth"];
    let access = oauth["accessToken"].as_str().unwrap_or("").to_string();
    let refresh = oauth["refreshToken"].as_str().unwrap_or("").to_string();
    let expires_ms = oauth["expiresAt"].as_u64().unwrap_or(0);
    let now_ms = now_millis();
    // Margem de 5 min para não usar um token que vence durante a consulta
    let still_valid = !access.is_empty() && (expires_ms == 0 || expires_ms > now_ms + 5 * 60 * 1000);
    if still_valid && !force_refresh {
        return Ok(access);
    }
    // Sem permissão para renovar (CLI usando esta conta agora, ou login compartilhado do PC):
    // a própria CLI renova no próximo uso e a consulta seguinte já pega o token novo.
    if !allow_refresh {
        return if still_valid { Ok(access) } else { Err(false) };
    }
    if refresh.is_empty() {
        return if access.is_empty() { Err(true) } else { Ok(access) };
    }
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(15)).build();
    let body = json!({
        "grant_type": "refresh_token",
        "refresh_token": refresh,
        "client_id": CLAUDE_OAUTH_CLIENT_ID,
    })
    .to_string();
    let mut rejected = false;
    for url in CLAUDE_TOKEN_URLS {
        let resp = agent
            .post(url)
            .set("Content-Type", "application/json")
            .set("Accept", "application/json")
            .set("User-Agent", "claude-code/2.1.322")
            .send_string(&body);
        let val: Value = match resp {
            Ok(r) => match r.into_string().ok().and_then(|b| serde_json::from_str(&b).ok()) {
                Some(v) => v,
                None => continue,
            },
            // invalid_grant: o refresh token foi revogado/rotacionado → login de novo
            Err(ureq::Error::Status(400, _)) | Err(ureq::Error::Status(401, _)) => {
                rejected = true;
                continue;
            }
            Err(_) => continue,
        };
        let Some(new_access) = val["access_token"].as_str().filter(|t| !t.is_empty()) else { continue };
        let oauth_mut = &mut root["claudeAiOauth"];
        oauth_mut["accessToken"] = json!(new_access);
        if let Some(rt) = val["refresh_token"].as_str().filter(|t| !t.is_empty()) {
            oauth_mut["refreshToken"] = json!(rt);
        }
        if let Some(exp) = val["expires_in"].as_u64() {
            oauth_mut["expiresAt"] = json!(now_ms + exp * 1000);
        }
        // Escrita atômica: a CLI pode ler o arquivo a qualquer momento
        if let Ok(txt) = serde_json::to_string(&root) {
            let tmp = cred_path.with_extension("json.solas-tmp");
            if std::fs::write(&tmp, txt).is_ok() && std::fs::rename(&tmp, &cred_path).is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
        }
        return Ok(new_access.to_string());
    }
    // Token atual ainda vale (só pedimos refresh forçado) → usa ele
    if still_valid {
        return Ok(access);
    }
    Err(rejected)
}

/// Controle de frequência das consultas de quota por conta (a API do Claude limita forte).
fn quota_gate() -> &'static Mutex<HashMap<String, (u64, u32)>> {
    static GATE: std::sync::OnceLock<Mutex<HashMap<String, (u64, u32)>>> = std::sync::OnceLock::new();
    GATE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Erros da consulta de quota do Claude, separados para o chamador reagir certo.
enum ClaudeQuotaErr {
    /// Token recusado (401) — renovar e tentar de novo.
    Unauthorized,
    /// 429 — segundos sugeridos pela API (Retry-After) até a próxima tentativa.
    RateLimited(u64),
    Other(String),
}

fn fetch_claude_quota(access_token: &str) -> Result<QuotaSnapshot, ClaudeQuotaErr> {
    if access_token.is_empty() {
        return Err(ClaudeQuotaErr::Unauthorized);
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(12))
        .build();
    let resp = agent
        .get("https://api.anthropic.com/api/oauth/usage")
        .set("Authorization", &format!("Bearer {}", access_token))
        .set("anthropic-beta", "oauth-2025-04-20")
        .set("Accept", "application/json")
        .set("User-Agent", "claude-code/2.1.322")
        .call();

    match resp {
        Ok(r) => {
            let body = r
                .into_string()
                .map_err(|e| ClaudeQuotaErr::Other(format!("Falha ao ler resposta: {}", e)))?;
            let val: Value = serde_json::from_str(&body)
                .map_err(|e| ClaudeQuotaErr::Other(format!("JSON inválido: {}", e)))?;
            let five_used: f64 = val["five_hour"]["utilization"].as_f64().unwrap_or(0.0);
            let five_rem = (100.0_f64 - five_used).clamp(0.0, 100.0);
            let five_reset = val["five_hour"]["resets_at"]
                .as_str()
                .map(|s| s.to_string());

            let (sec_label, sec_rem, sec_reset) = if let Some(u) = val["seven_day"]["utilization"].as_f64() {
                (
                    Some("Semanal (7d)".to_string()),
                    Some((100.0 - u).clamp(0.0, 100.0)),
                    val["seven_day"]["resets_at"].as_str().map(|s| s.to_string()),
                )
            } else {
                (None, None, None)
            };

            let effective_rem = match sec_rem {
                Some(sr) => five_rem.min(sr),
                None => five_rem,
            };

            let extra_note = if val["extra_usage"]["is_enabled"].as_bool().unwrap_or(false) {
                Some("Extra usage ativo".to_string())
            } else {
                None
            };

            Ok(QuotaSnapshot {
                remaining_pct: (effective_rem * 10.0).round() / 10.0,
                used_pct: ((100.0 - effective_rem) * 10.0).round() / 10.0,
                primary_label: "Sessão (5h)".into(),
                primary_remaining: (five_rem * 10.0).round() / 10.0,
                primary_resets_at: five_reset,
                secondary_label: sec_label,
                secondary_remaining: sec_rem.map(|v| (v * 10.0).round() / 10.0),
                secondary_resets_at: sec_reset,
                extra_note,
                updated_at: now_secs(),
                source: "live".into(),
                buckets: Vec::new(),
            })
        }
        Err(ureq::Error::Status(429, r)) => {
            let secs = r
                .header("retry-after")
                .and_then(|v| v.trim().parse::<u64>().ok())
                .unwrap_or(0);
            Err(ClaudeQuotaErr::RateLimited(secs))
        }
        Err(ureq::Error::Status(401, _)) | Err(ureq::Error::Status(403, _)) => Err(ClaudeQuotaErr::Unauthorized),
        Err(e) => Err(ClaudeQuotaErr::Other(format!("Falha ao consultar quota Claude: {}", e))),
    }
}

fn fetch_codex_quota(access_token: &str, account_id: &str) -> Result<(QuotaSnapshot, Option<String>), String> {
    if access_token.is_empty() {
        return Err("Token de acesso Codex não encontrado".into());
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(12))
        .build();
    let mut req = agent
        .get("https://chatgpt.com/backend-api/wham/usage")
        .set("Authorization", &format!("Bearer {}", access_token))
        .set("Accept", "application/json")
        .set("User-Agent", "codex_cli_rs/0.169.0");
    if !account_id.is_empty() {
        req = req.set("ChatGPT-Account-Id", account_id);
    }

    match req.call() {
        Ok(r) => {
            let body = r.into_string().map_err(|e| format!("Falha ao ler resposta: {}", e))?;
            let val: Value = serde_json::from_str(&body).map_err(|e| format!("JSON inválido: {}", e))?;
            let plan = val["plan_type"].as_str().map(title_case_plan);

            let rl = &val["rate_limit"];
            let pw = &rl["primary_window"];
            let sw = &rl["secondary_window"];

            let p_used: f64 = pw["used_percent"].as_f64().unwrap_or(0.0);
            let p_rem = (100.0_f64 - p_used).clamp(0.0, 100.0);
            let p_win_h = pw["limit_window_seconds"].as_u64().unwrap_or(18000) / 3600;
            let p_label = if p_win_h >= 24 {
                format!("Janela ({}d)", p_win_h / 24)
            } else {
                format!("Sessão ({}h)", p_win_h.max(1))
            };
            let p_reset = pw["reset_at"]
                .as_u64()
                .map(|ts| ts.to_string())
                .or_else(|| {
                    pw["reset_after_seconds"]
                        .as_u64()
                        .map(|sec| (now_secs() + sec).to_string())
                });

            let (s_label, s_rem, s_reset) = if let Some(su) = sw["used_percent"].as_f64() {
                let s_win_h = sw["limit_window_seconds"].as_u64().unwrap_or(604800) / 3600;
                let lbl = if s_win_h >= 24 {
                    format!("Semanal ({}d)", (s_win_h / 24).max(1))
                } else {
                    format!("Janela ({}h)", s_win_h.max(1))
                };
                let rst = sw["reset_at"]
                    .as_u64()
                    .map(|ts| ts.to_string())
                    .or_else(|| {
                        sw["reset_after_seconds"]
                            .as_u64()
                            .map(|sec| (now_secs() + sec).to_string())
                    });
                (Some(lbl), Some((100.0 - su).clamp(0.0, 100.0)), rst)
            } else {
                (None, None, None)
            };

            let effective_rem = match s_rem {
                Some(sr) => p_rem.min(sr),
                None => p_rem,
            };

            let extra_note = if rl["limit_reached"].as_bool().unwrap_or(false) {
                Some("Limite atingido".to_string())
            } else {
                None
            };

            let snap = QuotaSnapshot {
                remaining_pct: (effective_rem * 10.0).round() / 10.0,
                used_pct: ((100.0 - effective_rem) * 10.0).round() / 10.0,
                primary_label: p_label,
                primary_remaining: (p_rem * 10.0).round() / 10.0,
                primary_resets_at: p_reset,
                secondary_label: s_label,
                secondary_remaining: s_rem.map(|v| (v * 10.0).round() / 10.0),
                secondary_resets_at: s_reset,
                extra_note,
                updated_at: now_secs(),
                source: "live".into(),
                buckets: Vec::new(),
            };
            Ok((snap, plan))
        }
        Err(ureq::Error::Status(429, _)) => Err("Rate limit na API de quota".into()),
        Err(ureq::Error::Status(401, _)) => Err("Sessão expirada — clique em Reconectar".into()),
        Err(e) => Err(format!("Falha ao consultar quota Codex: {}", e)),
    }
}

// ───────────────────────────── pasta nativa Windows ─────────────────────────────

pub(crate) fn pick_folder_native(initial: &str) -> Option<String> {
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName,
        FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
    };

    unsafe {
        let hr_init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| -> Option<String> {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
            let mut opts = dialog.GetOptions().ok()?;
            opts |= FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM;
            dialog.SetOptions(opts).ok()?;
            let _ = dialog.SetTitle(&HSTRING::from("Escolher pasta de trabalho do Agente IA"));
            if !initial.is_empty() && Path::new(initial).is_dir() {
                if let Ok(item) =
                    SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(initial), None)
                {
                    let _ = dialog.SetFolder(&item);
                }
            }
            if dialog.Show(None).is_err() {
                return None;
            }
            let item = dialog.GetResult().ok()?;
            let pw: PWSTR = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let s = pw.to_string().ok();
            CoTaskMemFree(Some(pw.0 as _));
            s
        })();
        if hr_init.is_ok() {
            CoUninitialize();
        }
        result
    }
}

fn detect_folder_docs(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for name in ["AGENTS.md", "CLAUDE.md", "README.md"] {
        if dir.join(name).is_file() {
            found.push(name.to_string());
        }
    }
    found
}

// ───────────────────────────── cliente principal ─────────────────────────────

#[cfg_attr(test, derive(Default))]
struct InnerState {
    questions: questions::Questions,
    live: HashMap<String, turns::Live>,
    accounts: Vec<AiAccount>,
    projects: Vec<AiProject>,
    agents: Vec<agents::AiAgent>,
    conversations: HashMap<String, AiConversation>,
    schedules: Vec<scheduler::ScheduledTask>,
    skills: Vec<skills::SolasSkill>,
    last_agent_sync_seq: u64,
    /// task_id -> conv_id da execução agendada ativa
    active_schedule_runs: HashMap<String, String>,
    /// conv_id -> PID do processo CLI ativo
    active_runs: HashMap<String, u32>,
    /// account_id -> PID do processo de login OAuth ativo
    active_auths: HashMap<String, u32>,
    /// Provedores onde a rotação automática por conversa foi desativada pelo usuário.
    rotation_disabled: HashSet<String>,
}

#[derive(Clone)]
pub struct AiClient {
    base_dir: PathBuf,
    emit: EventCallback,
    state: Arc<Mutex<InnerState>>,
    mcp: Arc<mcp::McpManager>,
    shutdown_flag: Arc<AtomicBool>,
}

impl AiClient {
    pub(crate) fn enable_browser(&self, proxy: tao::event_loop::EventLoopProxy<crate::Ev>) {
        if let Ok(mut st) = self.state.lock() { st.questions.browser = Some(proxy); }
    }
    pub fn new(data_dir: &Path, emit: impl Fn(Value) + Send + Sync + 'static) -> Self {
        let base_dir = data_dir.join("ai");
        let _ = std::fs::create_dir_all(base_dir.join("profiles"));
        let _ = std::fs::create_dir_all(base_dir.join("convs"));
        let _ = std::fs::create_dir_all(base_dir.join("attachments"));
        let _ = std::fs::create_dir_all(base_dir.join("files").join("generated"));

        let accounts = Self::load_accounts(&base_dir);
        let rotation_disabled = Self::load_rotation_disabled(&base_dir);
        let projects = Self::load_projects(&base_dir);
        let agents_list = agents::load_agents(&base_dir);
        let mut conversations = convs::load(&base_dir);
        for c in conversations.values_mut() {
            titles::migrate(c);
            for item in &mut c.queue { item["sending"] = json!(false); }
        }
        let schedules = scheduler::load_schedules(&base_dir);
        let skills_list = skills::load_skills(&base_dir);
        let last_agent_sync_seq = agents::read_sync_signal(&base_dir).map(|s| s.seq).unwrap_or(0);
        let emit_cb: EventCallback = Arc::new(emit);
        let mcp = Arc::new(mcp::McpManager::new(base_dir.clone(), emit_cb.clone()));
        let shutdown_flag = Arc::new(AtomicBool::new(false));

        let state = Arc::new(Mutex::new(InnerState {
            questions: questions::Questions::default(),
            live: HashMap::new(),
            accounts,
            projects,
            agents: agents_list,
            conversations,
            schedules,
            skills: skills_list,
            last_agent_sync_seq,
            active_schedule_runs: HashMap::new(),
            active_runs: HashMap::new(),
            active_auths: HashMap::new(),
            rotation_disabled,
        }));

        questions::Questions::start(&state, emit_cb.clone(), base_dir.clone());

        // Solas AI Hub: reenvio de agendados, coleta de execuções e reconciliação de logins
        server::start_background(base_dir.clone(), emit_cb.clone(), Self::make_hub_runs_cb(state.clone(), base_dir.clone(), emit_cb.clone()));

        lmstudio::monitor(state.clone(), emit_cb.clone(), shutdown_flag.clone());
        // Inicia loop em segundo plano do agendador de tarefas
        Self::spawn_scheduler_loop(
            state.clone(),
            base_dir.clone(),
            emit_cb.clone(),
            mcp.clone(),
            shutdown_flag.clone(),
        );

        let client = Self {
            base_dir,
            emit: emit_cb,
            state,
            mcp,
            shutdown_flag,
        };
        autonomy::register(&client);
        radar::start(client.clone());
        guard::start(client.clone());
        docs::start(client.clone());
        missions::start(client.clone());
        triggers::start(client.clone());
        jobs::start(client.clone());
        brain::start(client.clone());
        client
    }

    pub fn has_accounts(&self) -> bool {
        self.state
            .lock()
            .map(|s| !s.accounts.is_empty())
            .unwrap_or(false)
    }

    /// Arquivos locais arrastados sobre a Área de IA: avisa a interface na hora e
    /// prepara os anexos em paralelo, sem Base64/FileReader.
    pub fn native_drag_handler(&self) -> impl Fn(crate::comp::AiDrag) + 'static {
        let emit = self.emit.clone();
        let base_dir = self.base_dir.clone();
        move |ev| {
            use crate::comp::AiDrag;
            let (x, y, paths) = match ev {
                AiDrag::Drop(x, y, paths) => (x, y, paths),
                AiDrag::Enter | AiDrag::Leave => {
                    let on = matches!(ev, AiDrag::Enter);
                    Self::emit_ev_cb(&emit, "nativeDrag", json!({ "on": on }));
                    return;
                }
            };
            let name = Path::new(&paths[0]).file_name().map(|n| n.to_string_lossy().into_owned());
            let batch = new_id("drop");
            Self::emit_ev_cb(
                &emit,
                "nativeDrop",
                json!({ "x": x, "y": y, "count": paths.len(), "paths": paths, "name": name, "batch": batch }),
            );
            let emit_bg = emit.clone();
            let base_dir_bg = base_dir.clone();
            std::thread::spawn(move || {
                let mut staged = Vec::with_capacity(paths.len());
                let mut errors = Vec::new();
                for p in paths {
                    match media::stage_local_path(&base_dir_bg, &p) {
                        Ok(att) => staged.push(att),
                        Err(e) => errors.push(e),
                    }
                }
                Self::emit_ev_cb(
                    &emit_bg,
                    "attachmentsPicked",
                    json!({ "attachments": staged, "errors": errors, "fromDrop": true, "batch": batch }),
                );
            });
        }
    }

    pub fn shutdown(&self) {
        self.shutdown_flag.store(true, Ordering::SeqCst);
        self.mcp.shutdown();
        if let Ok(mut st) = self.state.lock() {
            for (_, pid) in st.active_runs.drain() {
                kill_process_tree(pid);
            }
            for (_, pid) in st.active_auths.drain() {
                kill_process_tree(pid);
            }
            st.live.clear();
            st.questions = questions::Questions::default();
            st.active_schedule_runs.clear();
        }
    }

    fn emit_ev(&self, ev: &str, d: Value) {
        (self.emit)(json!({ "t": "ai", "ev": ev, "d": d }));
    }

    fn emit_ev_cb(emit: &EventCallback, ev: &str, d: Value) {
        (emit)(json!({ "t": "ai", "ev": ev, "d": d }));
    }

    fn profile_dir_for(base_dir: &Path, acc: &AiAccount) -> PathBuf {
        if acc.mode == "system" {
            match acc.provider.as_str() {
                "claude" => home_dir().join(".claude"),
                "codex" => home_dir().join(".codex"),
                _ => base_dir.join("profiles").join(&acc.id),
            }
        } else {
            base_dir.join("profiles").join(&acc.id)
        }
    }

    fn load_accounts(base_dir: &Path) -> Vec<AiAccount> {
        let p = base_dir.join("accounts.json");
        let Some(raw) = crate::store::read(&p) else {
            return Vec::new();
        };
        let mut list: Vec<AiAccount> = serde_json::from_str(&raw).unwrap_or_default();
        for acc in &mut list {
            if acc.provider == "lmstudio" {
                acc.status = "checking".into();
                acc.status_detail = "Verificando servidor…".into();
                acc.models.clear();
                continue;
            }
            if acc.status == "authenticating" {
                acc.status = "needs_auth".into();
                acc.status_detail = "Autenticação interrompida".into();
            }
            // Sempre sincroniza o catálogo real de modelos & níveis de reasoning no boot
            acc.models = load_models_for(&acc.provider, &Self::profile_dir_for(base_dir, acc));
        }
        list
    }

    fn save_accounts_locked(base_dir: &Path, accounts: &[AiAccount]) {
        let p = base_dir.join("accounts.json");
        if let Ok(s) = serde_json::to_string_pretty(accounts) {
            let _ = crate::store::save(&p, s);
        }
    }

    fn load_rotation_disabled(base_dir: &Path) -> HashSet<String> {
        let p = base_dir.join("rotation.json");
        let Some(raw) = crate::store::read(&p) else {
            return HashSet::new();
        };
        serde_json::from_str::<Vec<String>>(&raw)
            .map(|v| v.into_iter().collect())
            .unwrap_or_default()
    }

    fn save_rotation_disabled_locked(base_dir: &Path, set: &HashSet<String>) {
        let p = base_dir.join("rotation.json");
        let list: Vec<&String> = set.iter().collect();
        if let Ok(s) = serde_json::to_string_pretty(&list) {
            let _ = crate::store::save(&p, s);
        }
    }

    fn load_projects(base_dir: &Path) -> Vec<AiProject> {
        let p = base_dir.join("projects.json");
        let Some(raw) = crate::store::read(&p) else {
            return Vec::new();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    fn save_projects_locked(base_dir: &Path, projects: &[AiProject]) {
        let p = base_dir.join("projects.json");
        if let Ok(s) = serde_json::to_string_pretty(projects) {
            let _ = crate::store::save(&p, s);
        }
    }

    fn save_conversation(base_dir: &Path, conv: &AiConversation) {
        let p = base_dir.join("convs").join(format!("{}.json", conv.id));
        if let Ok(s) = serde_json::to_string_pretty(conv) {
            let _ = crate::store::write(&p, s);
        }
    }

    fn delete_conversation_file(base_dir: &Path, conv_id: &str) {
        let p = base_dir.join("convs").join(format!("{}.json", conv_id));
        let _ = std::fs::remove_file(p);
    }

    fn summaries_locked(st: &InnerState) -> Vec<AiConvSummary> {
        let mut out: Vec<AiConvSummary> = st
            .conversations
            .values()
            .filter(|c| !c.id.starts_with("cmp_"))
            .map(|c| {
                let preview = c
                    .messages
                    .last()
                    .map(|m| truncate_str(m.content.trim(), 90))
                    .unwrap_or_default();
                AiConvSummary {
                    id: c.id.clone(),
                    title: c.title.clone(),
                    project_id: c.project_id.clone(),
                    agent_id: c.agent_id.clone(),
                    account_id: c.account_id.clone(),
                    provider: c.provider.clone(),
                    model: c.model.clone(),
                    cwd: c.cwd.clone(),
                    perm_mode: c.perm_mode.clone(),
                    pinned: c.pinned,
                    parent_id: c.parent_id.clone(),
                    created_at: c.created_at,
                    updated_at: c.updated_at,
                    message_count: c.messages.len(),
                    preview,
                }
            })
            .collect();
        out.sort_by(|a, b| {
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b.updated_at.cmp(&a.updated_at))
        });
        out
    }

    fn emit_accounts(&self) {
        if let Ok(st) = self.state.lock() {
            let rot_dis: Vec<&String> = st.rotation_disabled.iter().collect();
            self.emit_ev(
                "accounts",
                json!({ "accounts": st.accounts, "rotationDisabled": rot_dis }),
            );
        }
    }

    fn emit_projects(&self) {
        if let Ok(st) = self.state.lock() {
            self.emit_ev("projects", json!({ "projects": st.projects }));
        }
    }

    fn emit_conversations(&self) {
        if let Ok(st) = self.state.lock() {
            let list = Self::summaries_locked(&st);
            self.emit_ev("conversations", json!({ "conversations": list }));
        }
    }

    fn emit_schedules(&self) {
        if let Ok(st) = self.state.lock() {
            let running_ids: Vec<String> = st.active_schedule_runs.keys().cloned().collect();
            self.emit_ev(
                "schedules",
                json!({
                    "schedules": st.schedules,
                    "runningIds": running_ids,
                }),
            );
        }
    }

    fn emit_schedules_cb(emit: &EventCallback, st: &InnerState) {
        let running_ids: Vec<String> = st.active_schedule_runs.keys().cloned().collect();
        Self::emit_ev_cb(
            emit,
            "schedules",
            json!({
                "schedules": st.schedules,
                "runningIds": running_ids,
            }),
        );
    }

    fn agents_payload_locked(base_dir: &Path, st: &InnerState) -> Value {
        let team_mem_count = brain::memories(base_dir, brain::TEAM).len();
        let list: Vec<Value> = st
            .agents
            .iter()
            .map(|a| {
                let mut v = serde_json::to_value(a).unwrap_or_else(|_| json!({}));
                let mem_count = brain::memories(base_dir, &a.id).len();
                let unread_notes = agents::load_inbox(base_dir, &a.id)
                    .iter()
                    .filter(|n| !n.read)
                    .count();
                let dm_msg_count = st
                    .conversations
                    .get(&a.dm_conv_id)
                    .map(|c| c.messages.len())
                    .unwrap_or(0);
                let running = !a.dm_conv_id.is_empty() && st.active_runs.contains_key(&a.dm_conv_id);
                if let Some(obj) = v.as_object_mut() {
                    obj.insert("memoryCount".into(), json!(mem_count));
                    obj.insert("unreadNotes".into(), json!(unread_notes));
                    obj.insert("dmMessageCount".into(), json!(dm_msg_count));
                    obj.insert("running".into(), json!(running));
                    obj.insert("workspaceDir".into(), json!(agents::ensure_agent_workspace(base_dir, &a.id)));
                    obj.insert("workDir".into(), json!(agents::work_dir(base_dir, a, &st.projects)));
                }
                v
            })
            .collect();
        json!({
            "agents": list,
            "teamMemoryCount": team_mem_count,
        })
    }

    fn emit_agents(&self) {
        if let Ok(st) = self.state.lock() {
            let payload = Self::agents_payload_locked(&self.base_dir, &st);
            self.emit_ev("agents", payload);
        }
    }

    fn emit_agents_cb(emit: &EventCallback, base_dir: &Path, st: &InnerState) {
        let payload = Self::agents_payload_locked(base_dir, st);
        Self::emit_ev_cb(emit, "agents", payload);
    }

    /// Detecta alterações feitas pelo processo `--mcp-hub` (auto-configuração, memórias, criação de agentes)
    /// e sincroniza em tempo real para o estado em memória e para a UI.
    fn sync_agents_from_disk_if_changed(
        state: &Arc<Mutex<InnerState>>,
        base_dir: &Path,
        emit: &EventCallback,
        mcp: &mcp::McpManager,
    ) {
        let Some(sig) = agents::read_sync_signal(base_dir) else {
            return;
        };
        let Ok(mut st) = state.lock() else { return };
        if sig.seq <= st.last_agent_sync_seq {
            return;
        }
        st.last_agent_sync_seq = sig.seq;
        let fresh = agents::load_agents(base_dir);
        // Sincroniza modelo/permissão/título nas DMs abertas caso o agente tenha se auto-alterado
        for ag in &fresh {
            if let Some(conv) = st.conversations.get_mut(&ag.dm_conv_id) {
                let model_changed = conv.model != ag.model || conv.account_id != ag.account_id;
                conv.title = ag.name.clone();
                conv.account_id = ag.account_id.clone();
                conv.provider = ag.provider.clone();
                conv.model = ag.model.clone();
                conv.effort = ag.effort.clone();
                conv.perm_mode = ag.perm_mode.clone();
                if model_changed {
                    conv.cli_session_id.clear();
                    conv.cli_session_account_id.clear();
                    conv.ctx_used = 0;
                }
                Self::save_conversation(base_dir, conv);
            }
        }
        st.agents = fresh;
        Self::emit_agents_cb(emit, base_dir, &st);
        let summary = sig.summary.clone();
        let action = sig.action.clone();
        let agent_id = sig.agent_id.clone();
        if action.starts_with("schedule_") {
            st.schedules = scheduler::load_schedules(base_dir);
            Self::emit_schedules_cb(emit, &st);
        }
        if action.starts_with("skill_") {
            st.skills = skills::load_skills(base_dir);
            Self::emit_skills_cb(emit, &st);
        }
        drop(st);
        if action.starts_with("connector_") {
            mcp.reload_from_disk();
        }
        Self::emit_ev_cb(
            emit,
            "agentActivity",
            json!({
                "agentId": agent_id,
                "action": action,
                "summary": summary,
            }),
        );
    }

    // ───────────────────────────── dispatch IPC ─────────────────────────────

    pub fn handle(&self, v: &Value) {
        let op = v["op"].as_str().unwrap_or("");
        if self.mcp.handle(op, v) {
            return;
        }
        if op.starts_with("server") {
            let emit = self.emit.clone();
            let emit: server::Emit = std::sync::Arc::new(move |x| (emit)(x));
            if server::handle(op, v, &self.base_dir, &emit) {
                return;
            }
            if server::handle_hub(op, v, &self.base_dir, &emit, self.hub_runs_cb()) {
                return;
            }
        }
        match op {
            "getInstructions" => {
                let apps = self.mcp.apps_summary();
                self.emit_ev("instructions", instructions::view(&self.base_dir, &apps));
            }
            "setInstructions" => {
                let cur = instructions::load(&self.base_dir);
                let text = v["text"].as_str().map(|t| t.trim().to_string());
                let custom = if v["reset"].as_bool().unwrap_or(false) {
                    None
                } else if let Some(t) = text {
                    if t == instructions::DEFAULT.trim() { None } else { Some(t) }
                } else {
                    cur.custom
                };
                let ue_text = v["ultraEfficientText"].as_str().map(|t| t.trim().to_string());
                let custom_ultra_efficient = if v["resetUltraEfficient"].as_bool().unwrap_or(false) {
                    None
                } else if let Some(t) = ue_text {
                    if t == instructions::DEFAULT_ULTRA_EFFICIENT.trim() { None } else { Some(t) }
                } else {
                    cur.custom_ultra_efficient
                };
                let location = v["location"].as_str().map(|s| s.trim().to_string()).unwrap_or(cur.location);
                let enabled = v["enabled"].as_bool().unwrap_or(cur.enabled);
                let ultra_efficient = v["ultraEfficient"].as_bool().unwrap_or(cur.ultra_efficient);
                let i = instructions::Instructions {
                    enabled,
                    custom,
                    location,
                    ultra_efficient,
                    custom_ultra_efficient,
                };
                instructions::save(&self.base_dir, &i);
                let apps = self.mcp.apps_summary();
                self.emit_ev("instructions", instructions::view(&self.base_dir, &apps));
            }
            "init" => self.op_init(),
            "detectSystem" => self.op_detect_system(),
            "importSystem" => {
                let provider = v["provider"].as_str().unwrap_or("").to_string();
                let label = v["label"].as_str().unwrap_or("").to_string();
                self.op_import_system(provider, label);
            }
            "connectAccount" => {
                let provider = v["provider"].as_str().unwrap_or("").to_string();
                let label = v["label"].as_str().unwrap_or("").to_string();
                let device_auth = v["deviceAuth"].as_bool().unwrap_or(false);
                let pool_id = v["poolId"].as_str().unwrap_or("").trim().to_string();
                let join_account_id = v["joinAccountId"].as_str().unwrap_or("").trim().to_string();
                self.op_connect_account(provider, label, device_auth, pool_id, join_account_id);
            }
            "reconnectAccount" => {
                let id = v["accountId"].as_str().unwrap_or("").to_string();
                let device_auth = v["deviceAuth"].as_bool().unwrap_or(false);
                self.op_reconnect_account(id, device_auth);
            }
            "cancelAuth" => {
                let id = v["accountId"].as_str().unwrap_or("").to_string();
                self.op_cancel_auth(id);
            }
            "renameAccount" => {
                let id = v["accountId"].as_str().unwrap_or("");
                let label = v["label"].as_str().unwrap_or("").trim();
                if !id.is_empty() && !label.is_empty() {
                    if let Ok(mut st) = self.state.lock() {
                        if let Some(a) = st.accounts.iter_mut().find(|a| a.id == id) {
                            a.label = label.to_string();
                            Self::save_accounts_locked(&self.base_dir, &st.accounts);
                        }
                    }
                    self.emit_accounts();
                }
            }
            "setAccountCtxLimit" => {
                let id = v["accountId"].as_str().unwrap_or("");
                // 0 = janela do modelo; valores absurdos são presos a 8k–10M
                let raw = v["ctxLimit"].as_u64().unwrap_or(0);
                let limit = if raw == 0 { 0 } else { raw.clamp(8_000, 10_000_000) };
                if !id.is_empty() {
                    if let Ok(mut st) = self.state.lock() {
                        if let Some(a) = st.accounts.iter_mut().find(|a| a.id == id) {
                            a.ctx_limit = limit;
                            Self::save_accounts_locked(&self.base_dir, &st.accounts);
                        }
                    }
                    self.emit_accounts();
                }
            }
            "setProviderRotation" | "setPoolRotation" => {
                let key = v["poolId"]
                    .as_str()
                    .or_else(|| v["provider"].as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let enabled = v["enabled"].as_bool().unwrap_or(true);
                if !key.is_empty() {
                    if let Ok(mut st) = self.state.lock() {
                        if enabled {
                            st.rotation_disabled.remove(&key);
                        } else {
                            st.rotation_disabled.insert(key);
                        }
                        Self::save_rotation_disabled_locked(&self.base_dir, &st.rotation_disabled);
                    }
                    self.emit_accounts();
                }
            }
            "setAccountPool" => {
                let acc_id = v["accountId"].as_str().unwrap_or("").trim().to_string();
                let req_pool = v["poolId"].as_str().unwrap_or("").trim().to_string();
                let target_id = v["targetAccountId"].as_str().unwrap_or("").trim().to_string();
                if !acc_id.is_empty() {
                    if let Ok(mut st) = self.state.lock() {
                        if !target_id.is_empty() && target_id != acc_id {
                            let same_prov = st
                                .accounts
                                .iter()
                                .find(|a| a.id == acc_id)
                                .zip(st.accounts.iter().find(|a| a.id == target_id))
                                .filter(|(a, b)| a.provider == b.provider)
                                .map(|(a, b)| {
                                    if !b.pool_id.is_empty() {
                                        b.pool_id.clone()
                                    } else if !a.pool_id.is_empty() {
                                        a.pool_id.clone()
                                    } else {
                                        new_id("pool")
                                    }
                                });
                            if let Some(pid) = same_prov {
                                for a in st.accounts.iter_mut() {
                                    if a.id == acc_id || a.id == target_id {
                                        a.pool_id = pid.clone();
                                    }
                                }
                            }
                        } else if let Some(a) = st.accounts.iter_mut().find(|a| a.id == acc_id) {
                            a.pool_id = req_pool;
                        }
                        let st = &mut *st;
                        let rot_changed = cleanup_orphan_pools(&mut st.accounts, &mut st.rotation_disabled);
                        Self::save_accounts_locked(&self.base_dir, &st.accounts);
                        if rot_changed {
                            Self::save_rotation_disabled_locked(&self.base_dir, &st.rotation_disabled);
                        }
                    }
                    self.emit_accounts();
                }
            }
            "dissolvePool" => {
                let pid = v["poolId"].as_str().unwrap_or("").trim().to_string();
                if !pid.is_empty() {
                    if let Ok(mut st) = self.state.lock() {
                        for a in st.accounts.iter_mut() {
                            if a.pool_id == pid {
                                a.pool_id.clear();
                            }
                        }
                        if st.rotation_disabled.remove(&pid) {
                            Self::save_rotation_disabled_locked(&self.base_dir, &st.rotation_disabled);
                        }
                        Self::save_accounts_locked(&self.base_dir, &st.accounts);
                    }
                    self.emit_accounts();
                }
            }
            "connectLmStudio" => {
                if let Some(port) = v["port"].as_u64().filter(|p| (1..=65535).contains(p)) {
                    self.connect_lm(port as u16);
                }
            }
            "removeAccount" => {
                let id = v["accountId"].as_str().unwrap_or("").to_string();
                self.op_remove_account(id);
            }
            "refreshQuota" => {
                let id = v["accountId"].as_str().unwrap_or("").to_string();
                let force = v["force"].as_bool().unwrap_or(true);
                self.op_refresh_quota(id, force);
            }
            "refreshAllQuotas" => {
                let force = v["force"].as_bool().unwrap_or(false);
                self.op_refresh_all_quotas(force);
            }
            "createConv" => {
                let account_id = v["accountId"].as_str().unwrap_or("").to_string();
                let model = v["model"].as_str().unwrap_or("").to_string();
                let cwd = v["cwd"].as_str().unwrap_or("").to_string();
                let perm_mode = v["permMode"].as_str().unwrap_or("workspace").to_string();
                self.op_create_conv(account_id, model, cwd, perm_mode);
            }
            "openConv" => {
                let id = v["convId"].as_str().unwrap_or("");
                if let Ok(st) = self.state.lock() {
                    if let Some(c) = st.conversations.get(id) {
                        let running = st.active_runs.contains_key(id);
                        self.emit_ev("convDetail", json!({ "conv": c, "running": running, "requestedId": c.id }));
                    }
                }
            }
            "createProject" => {
                let name = v["name"].as_str().unwrap_or("").trim().to_string();
                let icon = v["icon"].as_str().unwrap_or("folder").trim().to_string();
                let color = v["color"].as_str().unwrap_or("").trim().to_string();
                let folders: Vec<String> = v["folders"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                            .filter(|s| !s.is_empty())
                            .collect()
                    })
                    .unwrap_or_default();
                if !name.is_empty() {
                    let now = now_secs();
                    let proj = AiProject {
                        id: new_id("proj"),
                        name,
                        icon: if icon.is_empty() { "folder".into() } else { icon },
                        color,
                        folders,
                        collapsed: false,
                        created_at: now,
                        updated_at: now,
                    };
                    let proj_id = proj.id.clone();
                    if let Ok(mut st) = self.state.lock() {
                        st.projects.push(proj.clone());
                        Self::save_projects_locked(&self.base_dir, &st.projects);
                    }
                    self.emit_projects();
                    self.emit_ev("projectCreated", json!({ "projectId": proj_id, "project": proj }));
                }
            }
            "updateProject" => {
                let id = v["projectId"].as_str().unwrap_or("");
                if !id.is_empty() {
                    if let Ok(mut st) = self.state.lock() {
                        if let Some(p) = st.projects.iter_mut().find(|x| x.id == id) {
                            if let Some(n) = v["name"].as_str() {
                                if !n.trim().is_empty() {
                                    p.name = n.trim().to_string();
                                }
                            }
                            if let Some(ic) = v["icon"].as_str() {
                                if !ic.trim().is_empty() {
                                    p.icon = ic.trim().to_string();
                                }
                            }
                            if let Some(col) = v["color"].as_str() {
                                p.color = col.trim().to_string();
                            }
                            if let Some(arr) = v["folders"].as_array() {
                                p.folders = arr
                                    .iter()
                                    .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                                    .filter(|s| !s.is_empty())
                                    .collect();
                            }
                            if let Some(col_b) = v["collapsed"].as_bool() {
                                p.collapsed = col_b;
                            }
                            p.updated_at = now_secs();
                            Self::save_projects_locked(&self.base_dir, &st.projects);
                        }
                    }
                    self.emit_projects();
                }
            }
            "deleteProject" => {
                let id = v["projectId"].as_str().unwrap_or("").to_string();
                if !id.is_empty() {
                    if let Ok(mut st) = self.state.lock() {
                        st.projects.retain(|p| p.id != id);
                        Self::save_projects_locked(&self.base_dir, &st.projects);
                        // Desvincula conversas do projeto sem apagar o histórico do usuário
                        let mut changed_convs = false;
                        for c in st.conversations.values_mut() {
                            if c.project_id == id {
                                c.project_id.clear();
                                Self::save_conversation(&self.base_dir, c);
                                changed_convs = true;
                            }
                        }
                        // Agentes que estavam dentro dele voltam a ser universais
                        let inside: Vec<String> = st.agents.iter().filter(|a| a.home_project_id == id).map(|a| a.id.clone()).collect();
                        for a in &inside {
                            changed_convs |= Self::set_home_locked(&self.base_dir, &mut st, a, "");
                        }
                        if !inside.is_empty() {
                            agents::save_agents(&self.base_dir, &st.agents);
                            Self::emit_agents_cb(&self.emit, &self.base_dir, &st);
                        }
                        sidebar::forget_project(&self.base_dir, &id);
                        if changed_convs {
                            let list = Self::summaries_locked(&st);
                            self.emit_ev("conversations", json!({ "conversations": list }));
                        }
                    }
                    self.emit_projects();
                }
            }
            "pickProjectFolder" => {
                let current = v["current"].as_str().unwrap_or("").to_string();
                let emit = self.emit.clone();
                std::thread::spawn(move || {
                    if let Some(path) = pick_folder_native(&current) {
                        let docs = detect_folder_docs(Path::new(&path));
                        Self::emit_ev_cb(
                            &emit,
                            "projectFolderPicked",
                            json!({ "path": path, "docs": docs }),
                        );
                    }
                });
            }
            "inspectFolder" => {
                let path = v["path"].as_str().unwrap_or("").to_string();
                if !path.is_empty() {
                    let docs = detect_folder_docs(Path::new(&path));
                    self.emit_ev("folderDocs", json!({ "path": path, "docs": docs }));
                }
            }
            "updateConv" => {
                let id = v["convId"].as_str().unwrap_or("");
                if let Ok(mut st) = self.state.lock() {
                    let target_proj_cwd = v["projectId"].as_str().and_then(|pid| {
                        if pid.is_empty() {
                            None
                        } else {
                            st.projects
                                .iter()
                                .find(|p| p.id == pid)
                                .and_then(|p| p.folders.first().cloned())
                        }
                    });
                    let mut moved_threads: Option<(String, String, String)> = None;
                    if let Some(c) = st.conversations.get_mut(id) {
                        if let Some(t) = v["title"].as_str() {
                            if !t.trim().is_empty() {
                                c.title = t.trim().to_string();
                                c.title_pending = Some(false);
                            }
                        }
                        if let Some(pid) = v["projectId"].as_str() {
                            c.project_id = pid.to_string();
                            if let Some(pcwd) = target_proj_cwd {
                                moved_threads = Some((pid.to_string(), c.cwd.clone(), pcwd.clone()));
                                context::set_cwd(c, &pcwd);
                            } else {
                                moved_threads = Some((pid.to_string(), String::new(), String::new()));
                            }
                        }
                        if let Some(p) = v["pinned"].as_bool() {
                            c.pinned = p;
                        }
                        if let Some(cwd) = v["cwd"].as_str() {
                            context::set_cwd(c, cwd);
                        }
                        if let Some(pm) = v["permMode"].as_str() {
                            c.perm_mode = pm.to_string();
                        }
                        if let Some(ef) = v["effort"].as_str() {
                            c.effort = ef.to_string();
                        }
                        if let Some(aid) = v["accountId"].as_str() {
                            c.account_id = aid.to_string();
                        }
                        if let Some(prov) = v["provider"].as_str() {
                            c.provider = prov.to_string();
                        }
                        if let Some(mdl) = v["model"].as_str() {
                            c.model = mdl.to_string();
                        }
                        Self::save_conversation(&self.base_dir, c);
                    }
                    // As threads vão junto com a conversa-mãe
                    if let Some((pid, old, new)) = moved_threads {
                        for t in st.conversations.values_mut().filter(|t| t.parent_id == id && t.agent_id.is_empty()) {
                            t.project_id = pid.clone();
                            if !new.is_empty() && t.cwd == old {
                                context::set_cwd(t, &new);
                            }
                            Self::save_conversation(&self.base_dir, t);
                        }
                    }
                }
                self.emit_conversations();
            }
            "deleteConv" => {
                let id = v["convId"].as_str().unwrap_or("").to_string();
                if let Ok(mut st) = self.state.lock() {
                    if let Some(pid) = st.active_runs.remove(&id) {
                        kill_process_tree(pid);
                    }
                    st.live.remove(&id);
                    st.questions.end(&id, &self.emit);
                    questions::finish_child(&mut st, &self.base_dir, &self.emit, &id, "Thread excluída.", false);
                    if convs::bin(&mut st, &self.base_dir, &id) { self.emit_ev("convBinned", json!({ "convId": id })); }
                }
                self.emit_conversations();
            }
            "pickFolder" => {
                let conv_id = v["convId"].as_str().unwrap_or("").to_string();
                let current = v["current"].as_str().unwrap_or("").to_string();
                let emit = self.emit.clone();
                let state = self.state.clone();
                let base_dir = self.base_dir.clone();
                std::thread::spawn(move || {
                    if let Some(path) = pick_folder_native(&current) {
                        if !conv_id.is_empty() {
                            if let Ok(mut st) = state.lock() {
                                if let Some(c) = st.conversations.get_mut(&conv_id) {
                                    context::set_cwd(c, &path);
                                    Self::save_conversation(&base_dir, c);
                                }
                            }
                        }
                        Self::emit_ev_cb(&emit, "folderPicked", json!({ "convId": conv_id, "path": path }));
                    }
                });
            }
            "pickFiles" => {
                let batch = v["batch"].clone();
                let current = v["current"].as_str().unwrap_or("").to_string();
                let emit = self.emit.clone();
                let base_dir = self.base_dir.clone();
                std::thread::spawn(move || {
                    let paths = media::pick_files_native(&current);
                    let mut staged = Vec::new();
                    let mut errors = Vec::new();
                    for p in paths {
                        match media::stage_local_path(&base_dir, &p) {
                            Ok(att) => staged.push(att),
                            Err(e) => errors.push(e),
                        }
                    }
                    Self::emit_ev_cb(
                        &emit,
                        "attachmentsPicked",
                        json!({ "attachments": staged, "errors": errors, "batch": batch }),
                    );
                });
            }
            "stageAttachment" => {
                let temp_id = v["tempId"].as_str().unwrap_or("").to_string();
                let name = v["name"].as_str().unwrap_or("anexo").to_string();
                let mime = v["mime"].as_str().unwrap_or("").to_string();
                let data_b64 = v["dataB64"].as_str().unwrap_or("").to_string();
                let emit = self.emit.clone();
                let base_dir = self.base_dir.clone();
                std::thread::spawn(move || match media::stage_uploaded_bytes(&base_dir, &name, &mime, &data_b64) {
                    Ok(att) => {
                        Self::emit_ev_cb(
                            &emit,
                            "attachmentStaged",
                            json!({ "tempId": temp_id, "attachment": att }),
                        );
                    }
                    Err(e) => {
                        Self::emit_ev_cb(
                            &emit,
                            "attachmentStageError",
                            json!({ "tempId": temp_id, "msg": e }),
                        );
                    }
                });
            }
            "dictationToken" => {
                let req_id = v["reqId"].as_str().unwrap_or("").to_string();
                let skip: Vec<String> = v["skip"].as_array()
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                let emit = self.emit.clone();
                let base_dir = self.base_dir.clone();
                std::thread::spawn(move || {
                    let ev = match mcp::dictation_token(&base_dir, &skip) {
                        Ok(t) => json!({ "reqId": req_id, "token": t.token, "acc": t.account, "provider": t.provider }),
                        Err(e) => json!({ "reqId": req_id, "error": e }),
                    };
                    Self::emit_ev_cb(&emit, "dictationToken", ev);
                });
            }
            // Ditado sem conexão ao vivo: transcreve o WAV e apaga o arquivo temporário.
            "transcribeAudio" => {
                let req_id = v["reqId"].as_str().unwrap_or("").to_string();
                let data_b64 = v["dataB64"].as_str().unwrap_or("").to_string();
                let emit = self.emit.clone();
                let base_dir = self.base_dir.clone();
                std::thread::spawn(move || {
                    let prog = |label: &str, pct: f64| {
                        Self::emit_ev_cb(&emit, "audioTranscribeProgress", json!({ "reqId": req_id, "label": label, "pct": pct }));
                    };
                    let res = media::stage_uploaded_bytes(&base_dir, "ditado.wav", "audio/wav", &data_b64).and_then(|att| {
                        let r = stt::transcribe(&base_dir, &att.path, "audio/wav", &prog);
                        let _ = std::fs::remove_file(&att.path);
                        r
                    });
                    let ev = match res {
                        Ok((text, engine)) => json!({ "reqId": req_id, "text": text, "engine": engine }),
                        Err(e) => json!({ "reqId": req_id, "text": "", "error": e }),
                    };
                    Self::emit_ev_cb(&emit, "audioTranscribed", ev);
                });
            }
            "removeStagedAttachment" => {
                let path = v["path"].as_str().unwrap_or("").trim();
                if !path.is_empty() {
                    let att_dir = media::attachments_dir(&self.base_dir)
                        .to_string_lossy()
                        .to_ascii_lowercase();
                    if path.to_ascii_lowercase().starts_with(&att_dir) {
                        let _ = std::fs::remove_file(path);
                    }
                }
            }
            "saveImage" => {
                let src = v["src"].as_str().unwrap_or("").to_string();
                let source = v["source"].as_str().unwrap_or("local").to_string();
                let name = v["name"].as_str().unwrap_or("").to_string();
                let emit = self.emit.clone();
                std::thread::spawn(move || match media::save_image_to_downloads(&src, &source, &name) {
                    Ok(saved_path) => {
                        Self::emit_ev_cb(&emit, "imageSaved", json!({ "path": saved_path }));
                    }
                    Err(e) => {
                        Self::emit_ev_cb(&emit, "error", json!({ "msg": e }));
                    }
                });
            }
            "prepareImageCopy" => {
                let req_id = v["reqId"].as_str().unwrap_or("").to_string();
                let url = v["url"].as_str().unwrap_or("").to_string();
                let emit = self.emit.clone();
                let base_dir = self.base_dir.clone();
                std::thread::spawn(move || match media::cache_remote_image_for_copy(&base_dir, &url) {
                    Ok(path) => {
                        Self::emit_ev_cb(&emit, "imageCopyReady", json!({ "reqId": req_id, "path": path }));
                    }
                    Err(e) => {
                        Self::emit_ev_cb(&emit, "imageCopyError", json!({ "reqId": req_id, "msg": e }));
                    }
                });
            }
            "sendMessage" | "queueMessage" | "editQueued" | "deleteQueued" | "steerQueued" => self.queue_op(op, v),
            "startThread" | "answerThread" => self.thread_op(op, v),
            "listProjectSkills" => {
                let conv_id = v["convId"].as_str().unwrap_or("").to_string();
                let project_id = v["projectId"].as_str().unwrap_or("").to_string();
                let agent_id = v["agentId"].as_str().unwrap_or("").to_string();
                let cwd = v["cwd"].as_str().unwrap_or("").to_string();
                self.op_list_project_skills(conv_id, project_id, agent_id, cwd);
            }
            "answerQuestion" => {
                if let Ok(mut st) = self.state.lock() {
                    questions::answer(&mut st, &self.base_dir, &self.emit, v);
                }
            }
            "stopTurn" => {
                let conv_id = v["convId"].as_str().unwrap_or("").to_string();
                if let Ok(mut st) = self.state.lock() {
                    if let Some(id) = v["questionId"].as_str() {
                        if !st.questions.is_pending(&conv_id, id) {
                            st.questions.snapshot(&self.emit);
                            return;
                        }
                        if let Some(msg) = st.conversations.get_mut(&conv_id).and_then(|c| c.messages.last_mut()) {
                            msg.content = "Tarefa interrompida antes da resposta.".into();
                        }
                    }
                    if let Some(child) = st.questions.child_of(&conv_id) {
                        if let Some(pid) = st.active_runs.remove(&child) {
                            kill_process_tree(pid);
                        }
                        st.live.remove(&child);
                        st.questions.end(&child, &self.emit);
                        self.emit_ev("turnStopped", json!({"convId":child}));
                    }
                    if let Some(pid) = st.active_runs.remove(&conv_id) {
                        kill_process_tree(pid);
                    }
                    st.live.remove(&conv_id);
                    st.questions.end(&conv_id, &self.emit);
                    questions::finish_child(&mut st, &self.base_dir, &self.emit, &conv_id, "Thread interrompida pelo usuário.", false);
                }
                self.emit_ev("turnStopped", json!({ "convId": conv_id }));
            }
            "listSchedules" => {
                self.emit_schedules();
                triggers::emit(self);
            }
            "createSchedule" => {
                self.op_create_schedule(v);
            }
            "updateSchedule" => {
                self.op_update_schedule(v);
            }
            "toggleSchedule" => {
                let id = v["id"].as_str().unwrap_or("");
                let enabled = v["enabled"].as_bool();
                self.op_toggle_schedule(id, enabled);
            }
            "deleteSchedule" => {
                let id = v["id"].as_str().unwrap_or("");
                self.op_delete_schedule(id);
            }
            "runScheduleNow" => {
                let id = v["id"].as_str().unwrap_or("").to_string();
                if !id.is_empty() {
                    Self::execute_scheduled_task_static(self.clone(), id, "manual");
                }
            }
            "stopScheduleRun" => {
                let id = v["id"].as_str().unwrap_or("");
                self.op_stop_schedule_run(id);
            }
            "clearScheduleRuns" => {
                let id = v["id"].as_str().unwrap_or("");
                if !id.is_empty() {
                    if let Ok(mut st) = self.state.lock() {
                        if let Some(t) = st.schedules.iter_mut().find(|x| x.id == id) {
                            t.runs.clear();
                            scheduler::save_schedules(&self.base_dir, &st.schedules);
                        }
                    }
                    self.emit_schedules();
                }
            }
            "pickScheduleFolder" => {
                let current = v["current"].as_str().unwrap_or("").to_string();
                let emit = self.emit.clone();
                std::thread::spawn(move || {
                    if let Some(path) = pick_folder_native(&current) {
                        Self::emit_ev_cb(&emit, "scheduleFolderPicked", json!({ "path": path }));
                    }
                });
            }
            "listAgents" => {
                self.emit_agents();
            }
            "createAgent" => {
                self.op_create_agent(v);
            }
            "updateAgent" => {
                self.op_update_agent(v);
            }
            "moveAgent" => {
                self.op_move_agent(v["agentId"].as_str().unwrap_or(""), v["projectId"].as_str().unwrap_or(""));
            }
            "setSideOrder" => {
                sidebar::set(&self.base_dir, v["key"].as_str().unwrap_or(""), Self::parse_str_vec(v, "ids"));
            }
            "deleteAgent" => {
                let id = v["agentId"].as_str().unwrap_or("");
                self.op_delete_agent(id);
            }
            "openAgentDm" => {
                let id = v["agentId"].as_str().unwrap_or("");
                self.op_open_agent_dm(id);
            }
            "newAgentSide" => self.op_new_agent_side(v["agentId"].as_str().unwrap_or("")),
            "sideToDm" => self.op_side_to_dm(v["convId"].as_str().unwrap_or("")),
            "agentDmSeen" => self.op_agent_dm_seen(v["agentId"].as_str().unwrap_or("")),
            op if op.starts_with("radar") => radar::handle(self, op, v),
            op if op.starts_with("guard") => guard::handle(self, op, v),
            op if op.starts_with("brain") => brain::handle(self, op, v),
            op if op.starts_with("doc") => docs::handle(self, op, v),
            op if op.starts_with("changes") => changes::handle(self, op, v),
            op if op.starts_with("jobs") => jobs::handle(self, op, v),
            op if op.starts_with("conv") => convs::handle(self, op, v),
            op @ ("pcGet" | "pcSet") => pc::handle(self, op, v),
            "clearAgentDm" => {
                let id = v["agentId"].as_str().unwrap_or("");
                self.op_clear_agent_dm(id);
            }
            "getAgentBrain" => {
                let id = v["agentId"].as_str().unwrap_or("");
                self.op_get_agent_brain(id);
            }
            "addAgentMemory" => {
                self.op_add_agent_memory(v);
            }
            "deleteAgentMemory" => {
                self.op_delete_agent_memory(v);
            }
            "togglePinAgentMemory" => {
                self.op_toggle_pin_agent_memory(v);
            }
            "updateAgentSoul" => {
                self.op_update_agent_soul(v);
            }
            "addAgentSkill" => {
                self.op_add_agent_skill(v);
            }
            "deleteAgentSkill" => {
                self.op_delete_agent_skill(v);
            }
            "clearAgentInbox" => {
                let id = v["agentId"].as_str().unwrap_or("");
                if !id.is_empty() {
                    agents::save_inbox(&self.base_dir, id, &[]);
                    self.emit_agents();
                    self.op_get_agent_brain(id);
                }
            }
            "pickAgentFolder" => {
                let current = v["current"].as_str().unwrap_or("").to_string();
                let emit = self.emit.clone();
                std::thread::spawn(move || {
                    if let Some(path) = pick_folder_native(&current) {
                        Self::emit_ev_cb(&emit, "agentFolderPicked", json!({ "path": path }));
                    }
                });
            }
            "datePhoto" => {
                let url = v["url"].as_str().unwrap_or("").to_string();
                let base = self.base_dir.clone();
                let emit = self.emit.clone();
                std::thread::spawn(move || {
                    let path = date_photo::fetch(&base, &url);
                    Self::emit_ev_cb(&emit, "datePhoto", json!({ "url": url, "path": path }));
                });
            }
            "listSkills" => {
                if let Ok(mut st) = self.state.lock() {
                    st.skills = skills::load_skills(&self.base_dir);
                }
                self.emit_skills();
            }
            "saveSkill" => self.op_save_skill(v),
            "toggleSkill" => {
                let id = v["skillId"].as_str().unwrap_or("");
                let enabled = v["enabled"].as_bool();
                if !id.is_empty() {
                    if let Ok(mut st) = self.state.lock() {
                        if let Some(sk) = st.skills.iter_mut().find(|s| s.id == id) {
                            sk.enabled = enabled.unwrap_or(!sk.enabled);
                            sk.updated_at = now_secs();
                            skills::sort_skills(&mut st.skills);
                            skills::save_skills(&self.base_dir, &st.skills);
                        }
                    }
                    self.emit_skills();
                }
            }
            "toggleSkillPin" => {
                let id = v["skillId"].as_str().unwrap_or("");
                if !id.is_empty() {
                    if let Ok(mut st) = self.state.lock() {
                        if let Some(sk) = st.skills.iter_mut().find(|s| s.id == id) {
                            sk.pinned = !sk.pinned;
                            sk.updated_at = now_secs();
                            skills::sort_skills(&mut st.skills);
                            skills::save_skills(&self.base_dir, &st.skills);
                        }
                    }
                    self.emit_skills();
                }
            }
            "duplicateSkill" => self.op_duplicate_skill(v),
            "deleteSkill" => {
                let id = v["skillId"].as_str().unwrap_or("");
                if !id.is_empty() {
                    if let Ok(mut st) = self.state.lock() {
                        if let Some(pos) = st.skills.iter().position(|s| s.id == id) {
                            let removed = st.skills.remove(pos);
                            skills::delete_skill_folder(&self.base_dir, &removed.slug);
                            skills::save_skills(&self.base_dir, &st.skills);
                        }
                    }
                    self.emit_skills();
                    self.op_detect_external_skills();
                }
            }
            "detectExternalSkills" => self.op_detect_external_skills(),
            "migrateExternalSkill" => {
                let path = v["path"].as_str().unwrap_or("").to_string();
                let source = v["source"].as_str().unwrap_or("").to_string();
                self.op_migrate_external_skill(path, source);
            }
            "migrateAllExternalSkills" => {
                let items: Vec<(String, String)> = v["items"]
                    .as_array()
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|x| {
                                let p = x["path"].as_str()?.trim().to_string();
                                let s = x["source"].as_str().unwrap_or("").trim().to_string();
                                if p.is_empty() { None } else { Some((p, s)) }
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                self.op_migrate_all_external_skills(items);
            }
            _ => {}
        }
    }

    fn emit_skills(&self) {
        if let Ok(st) = self.state.lock() {
            Self::emit_skills_cb(&self.emit, &st);
        }
    }

    fn emit_skills_cb(emit: &EventCallback, st: &InnerState) {
        Self::emit_ev_cb(emit, "skills", json!({ "skills": st.skills }));
    }

    fn op_save_skill(&self, v: &Value) {
        let id_in = v["id"].as_str().unwrap_or("").trim().to_string();
        let name = v["name"].as_str().unwrap_or("").trim().to_string();
        let instructions = v["instructions"].as_str().unwrap_or("").trim().to_string();
        if name.is_empty() || instructions.is_empty() {
            self.emit_ev("error", json!({ "msg": "Informe nome e instruções para a skill." }));
            return;
        }
        let description = v["description"].as_str().unwrap_or("").trim().to_string();
        let trigger = v["trigger"].as_str().unwrap_or("").trim().to_string();
        let category = skills::normalize_category(v["category"].as_str().unwrap_or("custom"));
        let activation = match v["activation"].as_str().unwrap_or("auto") {
            "always" => "always",
            "manual" => "manual",
            _ => "auto",
        }
        .to_string();
        let scope = if v["scope"].as_str() == Some("agents") { "agents" } else { "global" }.to_string();
        let agent_ids: Vec<String> = v["agentIds"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let tags: Vec<String> = v["tags"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let examples: Vec<String> = v["examples"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        let icon = v["icon"].as_str().unwrap_or("sparkles").trim().to_string();
        let color = v["color"].as_str().unwrap_or("").trim().to_string();
        let enabled = v["enabled"].as_bool().unwrap_or(true);
        let pinned = v["pinned"].as_bool().unwrap_or(false);
        let desired_slug = v["slug"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(&name);
        let now = now_secs();

        let mut created = false;
        let saved_skill = if let Ok(mut st) = self.state.lock() {
            if !id_in.is_empty() {
                let new_slug = skills::unique_slug(&st.skills, desired_slug, Some(&id_in));
                if let Some(sk) = st.skills.iter_mut().find(|s| s.id == id_in) {
                    if sk.slug != new_slug {
                        let old_dir = skills::skill_folder(&self.base_dir, &sk.slug);
                        let new_dir = skills::skill_folder(&self.base_dir, &new_slug);
                        if old_dir.exists() && !new_dir.exists() {
                            let _ = std::fs::rename(&old_dir, &new_dir);
                        }
                        sk.slug = new_slug;
                    }
                    sk.name = name;
                    sk.description = description;
                    sk.trigger = trigger;
                    sk.category = category;
                    sk.activation = activation;
                    sk.scope = scope;
                    sk.agent_ids = agent_ids;
                    sk.instructions = instructions;
                    sk.tags = tags;
                    sk.examples = examples;
                    sk.icon = if icon.is_empty() { "sparkles".into() } else { icon };
                    sk.color = color;
                    sk.enabled = enabled;
                    sk.pinned = pinned;
                    sk.updated_at = now;
                    let snap = sk.clone();
                    skills::sync_skill_markdown(&self.base_dir, &snap);
                    skills::sort_skills(&mut st.skills);
                    skills::save_skills(&self.base_dir, &st.skills);
                    Some(snap)
                } else {
                    None
                }
            } else {
                created = true;
                let slug = skills::unique_slug(&st.skills, desired_slug, None);
                let sk = skills::SolasSkill {
                    id: new_id("skill"),
                    slug,
                    name,
                    description,
                    category,
                    trigger,
                    instructions,
                    examples,
                    tags,
                    icon: if icon.is_empty() { "sparkles".into() } else { icon },
                    color,
                    enabled,
                    activation,
                    scope,
                    agent_ids,
                    created_by: "user".into(),
                    created_by_name: String::new(),
                    created_by_agent_id: String::new(),
                    created_by_provider: String::new(),
                    migrated_from: String::new(),
                    source_path: String::new(),
                    companion_files: Vec::new(),
                    pinned,
                    use_count: 0,
                    created_at: now,
                    updated_at: now,
                };
                skills::sync_skill_markdown(&self.base_dir, &sk);
                st.skills.insert(0, sk.clone());
                skills::sort_skills(&mut st.skills);
                skills::save_skills(&self.base_dir, &st.skills);
                Some(sk)
            }
        } else {
            None
        };

        self.emit_skills();
        if let Some(sk) = saved_skill {
            self.emit_ev("skillSaved", json!({ "created": created, "skill": sk }));
        }
    }

    fn op_duplicate_skill(&self, v: &Value) {
        let id = v["skillId"].as_str().unwrap_or("");
        if id.is_empty() {
            return;
        }
        let now = now_secs();
        let dup_opt = if let Ok(mut st) = self.state.lock() {
            let orig = st.skills.iter().find(|s| s.id == id).cloned();
            if let Some(mut copy) = orig {
                copy.id = new_id("skill");
                copy.name = format!("{} (cópia)", copy.name);
                copy.slug = skills::unique_slug(&st.skills, &format!("{}-copia", copy.slug), None);
                copy.created_by = "user".into();
                copy.created_by_name.clear();
                copy.created_by_agent_id.clear();
                copy.created_by_provider.clear();
                copy.migrated_from.clear();
                copy.source_path.clear();
                copy.companion_files.clear();
                copy.pinned = false;
                copy.use_count = 0;
                copy.created_at = now;
                copy.updated_at = now;
                skills::sync_skill_markdown(&self.base_dir, &copy);
                st.skills.insert(0, copy.clone());
                skills::sort_skills(&mut st.skills);
                skills::save_skills(&self.base_dir, &st.skills);
                Some(copy)
            } else {
                None
            }
        } else {
            None
        };
        self.emit_skills();
        if let Some(sk) = dup_opt {
            self.emit_ev("skillSaved", json!({ "created": true, "skill": sk }));
        }
    }

    fn op_detect_external_skills(&self) {
        let base_dir = self.base_dir.clone();
        let emit = self.emit.clone();
        let proj_folders: Vec<String> = self
            .state
            .lock()
            .map(|st| {
                st.projects
                    .iter()
                    .flat_map(|p| p.folders.iter().cloned())
                    .collect()
            })
            .unwrap_or_default();
        std::thread::spawn(move || {
            let detected = skills::detect_external_skills(&base_dir, &proj_folders);
            Self::emit_ev_cb(&emit, "externalSkillsDetected", json!({ "skills": detected }));
        });
    }

    fn op_migrate_external_skill(&self, path: String, source: String) {
        if path.is_empty() {
            return;
        }
        let base_dir = self.base_dir.clone();
        let state = self.state.clone();
        let emit = self.emit.clone();
        let proj_folders: Vec<String> = self
            .state
            .lock()
            .map(|st| st.projects.iter().flat_map(|p| p.folders.iter().cloned()).collect())
            .unwrap_or_default();
        std::thread::spawn(move || match skills::migrate_external_skill(&base_dir, &path, &source) {
            Ok(sk) => {
                if let Ok(mut st) = state.lock() {
                    st.skills = skills::load_skills(&base_dir);
                    Self::emit_skills_cb(&emit, &st);
                }
                Self::emit_ev_cb(&emit, "skillMigrated", json!({ "skill": sk }));
                let detected = skills::detect_external_skills(&base_dir, &proj_folders);
                Self::emit_ev_cb(&emit, "externalSkillsDetected", json!({ "skills": detected }));
            }
            Err(err) => {
                Self::emit_ev_cb(&emit, "error", json!({ "msg": err }));
            }
        });
    }

    fn op_migrate_all_external_skills(&self, items: Vec<(String, String)>) {
        if items.is_empty() {
            return;
        }
        let base_dir = self.base_dir.clone();
        let state = self.state.clone();
        let emit = self.emit.clone();
        let proj_folders: Vec<String> = self
            .state
            .lock()
            .map(|st| st.projects.iter().flat_map(|p| p.folders.iter().cloned()).collect())
            .unwrap_or_default();
        std::thread::spawn(move || {
            let mut count = 0usize;
            for (p, src) in items {
                if skills::migrate_external_skill(&base_dir, &p, &src).is_ok() {
                    count += 1;
                }
            }
            if let Ok(mut st) = state.lock() {
                st.skills = skills::load_skills(&base_dir);
                Self::emit_skills_cb(&emit, &st);
            }
            Self::emit_ev_cb(&emit, "externalSkillsMigrated", json!({ "count": count }));
            let detected = skills::detect_external_skills(&base_dir, &proj_folders);
            Self::emit_ev_cb(&emit, "externalSkillsDetected", json!({ "skills": detected }));
        });
    }

    // ───────────────────────────── operações ─────────────────────────────

    fn op_init(&self) {
        self.emit_accounts();
        self.emit_ev("sidebar", json!({ "lists": sidebar::load(&self.base_dir) }));
        self.emit_projects();
        self.emit_agents();
        self.emit_conversations();
        self.emit_schedules();
        if let Ok(st) = self.state.lock() {
            st.questions.snapshot(&self.emit);
            for c in st.conversations.values().filter(|c| !c.queue.is_empty()) {
                turns::snapshot(c, &self.emit);
            }
        }
        self.emit_skills();
        self.mcp.emit_connections();
        let apps = self.mcp.apps_summary();
        self.emit_ev("instructions", instructions::view(&self.base_dir, &apps));
        self.emit_ev(
            "defaultCwd",
            json!({ "cwd": home_dir().to_string_lossy() }),
        );
        self.op_detect_system();
        self.op_refresh_all_quotas(false);
        convs::ready(self);
        convs::handle(self, "convPrompts", &Value::Null);
    }

    fn op_detect_system(&self) {
        let emit = self.emit.clone();
        let state = self.state.clone();
        std::thread::spawn(move || {
            let claude_bin = find_cli("claude");
            let codex_bin = find_cli("codex");

            let claude_dir = home_dir().join(".claude");
            let codex_dir = home_dir().join(".codex");

            let claude_sys = read_claude_auth(&claude_dir, claude_bin.as_deref());
            let codex_sys = read_codex_auth(&codex_dir);
            let agy_bin = find_cli("antigravity");
            let agy_sys = read_antigravity_auth();

            let (has_sys_claude, has_sys_codex, has_sys_agy) = state
                .lock()
                .map(|st| {
                    let hc = st.accounts.iter().any(|a| a.provider == "claude" && a.mode == "system");
                    let hx = st.accounts.iter().any(|a| a.provider == "codex" && a.mode == "system");
                    let hg = st.accounts.iter().any(|a| a.provider == "antigravity");
                    (hc, hx, hg)
                })
                .unwrap_or((false, false, false));

            Self::emit_ev_cb(
                &emit,
                "systemInfo",
                json!({
                    "cli": {
                        "claude": { "installed": claude_bin.is_some(), "path": claude_bin.as_ref().map(|p| p.to_string_lossy().to_string()) },
                        "codex": { "installed": codex_bin.is_some(), "path": codex_bin.as_ref().map(|p| p.to_string_lossy().to_string()) },
                        "antigravity": { "installed": agy_bin.is_some(), "path": agy_bin.as_ref().map(|p| p.to_string_lossy().to_string()) },
                    },
                    "detected": [
                        {
                            "provider": "claude",
                            "available": claude_sys.logged_in,
                            "alreadyLinked": has_sys_claude,
                            "email": claude_sys.email,
                            "plan": claude_sys.plan,
                        },
                        {
                            "provider": "codex",
                            "available": codex_sys.logged_in,
                            "alreadyLinked": has_sys_codex,
                            "email": codex_sys.email,
                            "plan": codex_sys.plan,
                        },
                        {
                            "provider": "antigravity",
                            "available": agy_bin.is_some() && agy_sys.logged_in,
                            "alreadyLinked": has_sys_agy,
                            "email": agy_sys.email,
                            "plan": "Google",
                        }
                    ]
                }),
            );
        });
    }

    fn op_import_system(&self, provider: String, label: String) {
        if provider != "claude" && provider != "codex" && provider != "antigravity" {
            return;
        }
        let emit = self.emit.clone();
        let state = self.state.clone();
        let base_dir = self.base_dir.clone();

        std::thread::spawn(move || {
            let cli_bin = find_cli(&provider);
            let (logged_in, email, plan, models) = if provider == "claude" {
                let dir = home_dir().join(".claude");
                let info = read_claude_auth(&dir, cli_bin.as_deref());
                let mdls = load_claude_models(&dir);
                (info.logged_in, info.email, info.plan, mdls)
            } else if provider == "antigravity" {
                let info = read_antigravity_auth();
                (info.logged_in && cli_bin.is_some(), info.email, "Google".to_string(), parse_agy_models(AGY_DEFAULT_MODELS))
            } else {
                let dir = home_dir().join(".codex");
                let info = read_codex_auth(&dir);
                let mdls = load_codex_models(&dir);
                (info.logged_in, info.email, info.plan, mdls)
            };

            if !logged_in {
                Self::emit_ev_cb(
                    &emit,
                    "error",
                    json!({ "msg": "Nenhuma sessão ativa encontrada neste PC para este provedor." }),
                );
                return;
            }

            let acc_id = new_id(&provider);
            let default_label = if !label.trim().is_empty() {
                label.trim().to_string()
            } else if provider == "claude" {
                "Claude Code · PC".to_string()
            } else if provider == "antigravity" {
                "Antigravity · PC".to_string()
            } else {
                "Codex · PC".to_string()
            };

            let acc = AiAccount {
                id: acc_id.clone(),
                provider: provider.clone(),
                label: default_label,
                email,
                plan,
                mode: "system".into(),
                status: "connected".into(),
                status_detail: "Sessão do PC vinculada".into(),
                quota: None,
                models,
                ctx_limit: 0,
                pool_id: String::new(),
                last_used_at: 0,
                created_at: now_secs(),
            };

            if let Ok(mut st) = state.lock() {
                if !st
                    .accounts
                    .iter()
                    .any(|a| a.provider == provider && (a.mode == "system" || provider == "antigravity"))
                {
                    st.accounts.push(acc);
                    Self::save_accounts_locked(&base_dir, &st.accounts);
                }
                Self::emit_ev_cb(&emit, "accounts", json!({ "accounts": st.accounts }));
            }

            // Busca quota imediatamente
            Self::refresh_quota_worker(state, base_dir, emit.clone(), acc_id, true);
            Self::emit_ev_cb(&emit, "authDone", json!({ "provider": provider, "imported": true }));
        });
    }

    fn op_connect_account(
        &self,
        provider: String,
        label: String,
        device_auth: bool,
        pool_id: String,
        join_account_id: String,
    ) {
        if provider != "claude" && provider != "codex" && provider != "antigravity" {
            return;
        }
        // Antigravity guarda o login no cofre do Windows (um login por usuário do PC):
        // a conta é sempre a "do PC"; reconectar reaproveita a existente.
        if provider == "antigravity" {
            let existing = self
                .state
                .lock()
                .ok()
                .and_then(|st| st.accounts.iter().find(|a| a.provider == "antigravity").map(|a| a.id.clone()));
            if let Some(id) = existing {
                self.op_reconnect_account(id, false);
                return;
            }
        }
        let acc_id = new_id(&provider);
        let default_label = if !label.trim().is_empty() {
            label.trim().to_string()
        } else {
            let count = self
                .state
                .lock()
                .map(|s| s.accounts.iter().filter(|a| a.provider == provider).count())
                .unwrap_or(0);
            if provider == "claude" {
                if count == 0 {
                    "Claude Code".into()
                } else {
                    format!("Claude Code #{}", count + 1)
                }
            } else if provider == "antigravity" {
                "Antigravity".into()
            } else if count == 0 {
                "OpenAI Codex".into()
            } else {
                format!("OpenAI Codex #{}", count + 1)
            }
        };

        let profile_dir = self.base_dir.join("profiles").join(&acc_id);
        let _ = std::fs::create_dir_all(&profile_dir);

        let models = load_models_for(&provider, &profile_dir);

        let acc = AiAccount {
            id: acc_id.clone(),
            provider: provider.clone(),
            label: default_label,
            email: String::new(),
            plan: String::new(),
            mode: if provider == "antigravity" { "system".into() } else { "isolated".into() },
            status: "authenticating".into(),
            status_detail: "Aguardando login no navegador…".into(),
            quota: None,
            models,
            ctx_limit: 0,
            pool_id: String::new(),
            last_used_at: 0,
            created_at: now_secs(),
        };

        if let Ok(mut st) = self.state.lock() {
            let mut acc = acc;
            if !pool_id.is_empty() {
                if st.accounts.iter().any(|a| a.provider == provider && a.pool_id == pool_id) {
                    acc.pool_id = pool_id;
                }
            } else if !join_account_id.is_empty() {
                let target_pid = st
                    .accounts
                    .iter()
                    .find(|a| a.id == join_account_id && a.provider == provider)
                    .map(|a| {
                        if a.pool_id.is_empty() {
                            new_id("pool")
                        } else {
                            a.pool_id.clone()
                        }
                    });
                if let Some(pid) = target_pid {
                    if let Some(t) = st.accounts.iter_mut().find(|a| a.id == join_account_id) {
                        t.pool_id = pid.clone();
                    }
                    acc.pool_id = pid;
                }
            }
            st.accounts.push(acc);
            Self::save_accounts_locked(&self.base_dir, &st.accounts);
        }
        self.emit_accounts();
        self.spawn_oauth_flow(acc_id, device_auth);
    }

    fn op_reconnect_account(&self, acc_id: String, device_auth: bool) {
        if let Ok(mut st) = self.state.lock() {
            if let Some(a) = st.accounts.iter_mut().find(|a| a.id == acc_id) {
                a.status = "authenticating".into();
                a.status_detail = "Aguardando login no navegador…".into();
                Self::save_accounts_locked(&self.base_dir, &st.accounts);
            } else {
                return;
            }
        }
        self.emit_accounts();
        self.spawn_oauth_flow(acc_id, device_auth);
    }

    fn op_cancel_auth(&self, acc_id: String) {
        if let Ok(mut st) = self.state.lock() {
            if let Some(pid) = st.active_auths.remove(&acc_id) {
                kill_process_tree(pid);
            }
            if let Some(pos) = st.accounts.iter().position(|a| a.id == acc_id) {
                if st.accounts[pos].email.is_empty() && st.accounts[pos].status == "authenticating" {
                    let removed = st.accounts.remove(pos);
                    if removed.mode == "isolated" {
                        let _ = std::fs::remove_dir_all(self.base_dir.join("profiles").join(&removed.id));
                    }
                } else {
                    st.accounts[pos].status = "needs_auth".into();
                    st.accounts[pos].status_detail = "Login cancelado".into();
                }
                Self::save_accounts_locked(&self.base_dir, &st.accounts);
            }
        }
        self.emit_accounts();
        self.emit_ev("authCancelled", json!({ "accountId": acc_id }));
    }

    fn op_remove_account(&self, acc_id: String) {
        if let Ok(mut st) = self.state.lock() {
            if let Some(pid) = st.active_auths.remove(&acc_id) {
                kill_process_tree(pid);
            }
            if let Some(pos) = st.accounts.iter().position(|a| a.id == acc_id) {
                let removed = st.accounts.remove(pos);
                if removed.mode == "isolated" {
                    let _ = std::fs::remove_dir_all(self.base_dir.join("profiles").join(&removed.id));
                }
                let st = &mut *st;
                let rot_changed = cleanup_orphan_pools(&mut st.accounts, &mut st.rotation_disabled);
                Self::save_accounts_locked(&self.base_dir, &st.accounts);
                if rot_changed {
                    Self::save_rotation_disabled_locked(&self.base_dir, &st.rotation_disabled);
                }
            }
        }
        self.emit_accounts();
        self.op_detect_system();
    }

    fn spawn_oauth_flow(&self, acc_id: String, device_auth: bool) {
        let emit = self.emit.clone();
        let state = self.state.clone();
        let base_dir = self.base_dir.clone();

        std::thread::spawn(move || {
            let acc_opt = state
                .lock()
                .ok()
                .and_then(|st| st.accounts.iter().find(|a| a.id == acc_id).cloned());
            let Some(acc) = acc_opt else { return };

            let Some(cli_bin) = find_cli(&acc.provider) else {
                let msg = if acc.provider == "claude" {
                    "Claude Code CLI não encontrado. Instale via: irm https://claude.ai/install.ps1 | iex"
                } else if acc.provider == "antigravity" {
                    "CLI do Antigravity (agy) não encontrada. Instale o Antigravity em antigravity.google e rode `agy install`."
                } else {
                    "Codex CLI não encontrado. Instale via: npm i -g @openai/codex"
                };
                if let Ok(mut st) = state.lock() {
                    if let Some(a) = st.accounts.iter_mut().find(|a| a.id == acc_id) {
                        a.status = "error".into();
                        a.status_detail = msg.into();
                        Self::save_accounts_locked(&base_dir, &st.accounts);
                    }
                    Self::emit_ev_cb(&emit, "accounts", json!({ "accounts": st.accounts }));
                }
                Self::emit_ev_cb(&emit, "authError", json!({ "accountId": acc_id, "msg": msg }));
                return;
            };

            let profile_dir = Self::profile_dir_for(&base_dir, &acc);
            let _ = std::fs::create_dir_all(&profile_dir);

            if acc.provider == "antigravity" {
                Self::antigravity_login_flow(&state, &base_dir, &emit, &acc_id, &cli_bin, &profile_dir);
                return;
            }

            let mut cmd = build_cli_cmd(&cli_bin);
            if acc.provider == "claude" {
                cmd.args(["auth", "login", "--claudeai"])
                    .env("CLAUDE_CONFIG_DIR", &profile_dir);
            } else {
                cmd.arg("login");
                if device_auth {
                    cmd.arg("--device-auth");
                }
                cmd.env("CODEX_HOME", &profile_dir);
            }
            // Impede a CLI de abrir o navegador padrão do Windows (ex: Brave);
            // o Solas captura a URL no stdout/stderr e abre diretamente numa aba interna.
            cmd.env("NO_BROWSER", "1")
                .env("BROWSER", "none")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped());

            let child_res = cmd.spawn();
            let mut child: Child = match child_res {
                Ok(c) => c,
                Err(e) => {
                    let msg = format!("Erro ao iniciar login: {}", e);
                    Self::emit_ev_cb(&emit, "authError", json!({ "accountId": acc_id, "msg": msg }));
                    return;
                }
            };

            let pid = child.id();
            if let Ok(mut st) = state.lock() {
                st.active_auths.insert(acc_id.clone(), pid);
            }

            Self::emit_ev_cb(
                &emit,
                "authProgress",
                json!({
                    "accountId": acc_id,
                    "provider": acc.provider,
                    "stage": "waiting_browser",
                    "msg": "Conclua o login na janela do navegador aberta…"
                }),
            );

            // Lê stdout e stderr em paralelo para capturar URLs / device codes
            let stdout = child.stdout.take();
            let stderr = child.stderr.take();
            let last_lines = Arc::new(Mutex::new(Vec::<String>::new()));

            let spawn_reader = |stream: Box<dyn std::io::Read + Send>,
                                emit_c: EventCallback,
                                acc_id_c: String,
                                prov_c: String,
                                lines_c: Arc<Mutex<Vec<String>>>| {
                std::thread::spawn(move || {
                    let reader = BufReader::new(stream);
                    for line in reader.lines().map_while(Result::ok) {
                        let clean = strip_ansi(&line);
                        if clean.trim().is_empty() {
                            continue;
                        }
                        if let Ok(mut l) = lines_c.lock() {
                            if l.len() > 24 {
                                l.remove(0);
                            }
                            l.push(clean.clone());
                        }
                        let url = extract_url(&clean);
                        let code = extract_device_code(&clean);
                        if url.is_some() || code.is_some() {
                            Self::emit_ev_cb(
                                &emit_c,
                                "authProgress",
                                json!({
                                    "accountId": acc_id_c,
                                    "provider": prov_c,
                                    "url": url,
                                    "deviceCode": code,
                                    "log": clean
                                }),
                            );
                        }
                    }
                })
            };

            let t_out = stdout.map(|s| {
                spawn_reader(
                    Box::new(s),
                    emit.clone(),
                    acc_id.clone(),
                    acc.provider.clone(),
                    last_lines.clone(),
                )
            });
            let t_err = stderr.map(|s| {
                spawn_reader(
                    Box::new(s),
                    emit.clone(),
                    acc_id.clone(),
                    acc.provider.clone(),
                    last_lines.clone(),
                )
            });

            let status = child.wait();
            if let Some(t) = t_out {
                let _ = t.join();
            }
            if let Some(t) = t_err {
                let _ = t.join();
            }

            let was_cancelled = state
                .lock()
                .map(|mut st| st.active_auths.remove(&acc_id).is_none())
                .unwrap_or(false);
            if was_cancelled {
                return;
            }

            let ok_exit = status.map(|s| s.success()).unwrap_or(false);
            if ok_exit {
                let (logged_in, email, plan, models) = if acc.provider == "claude" {
                    let info = read_claude_auth(&profile_dir, Some(&cli_bin));
                    let mdls = load_claude_models(&profile_dir);
                    (info.logged_in, info.email, info.plan, mdls)
                } else {
                    let info = read_codex_auth(&profile_dir);
                    let mdls = load_codex_models(&profile_dir);
                    (info.logged_in, info.email, info.plan, mdls)
                };

                if logged_in {
                    if let Ok(mut st) = state.lock() {
                        if let Some(a) = st.accounts.iter_mut().find(|a| a.id == acc_id) {
                            a.status = "connected".into();
                            a.status_detail = "Assinatura conectada".into();
                            if !email.is_empty() {
                                a.email = email;
                            }
                            if !plan.is_empty() {
                                a.plan = plan;
                            }
                            a.models = models;
                            Self::save_accounts_locked(&base_dir, &st.accounts);
                        }
                        Self::emit_ev_cb(&emit, "accounts", json!({ "accounts": st.accounts }));
                    }
                    Self::refresh_quota_worker(state, base_dir, emit.clone(), acc_id.clone(), true);
                    Self::emit_ev_cb(
                        &emit,
                        "authDone",
                        json!({ "accountId": acc_id, "provider": acc.provider }),
                    );
                    return;
                }
            }

            let detail = last_lines
                .lock()
                .ok()
                .and_then(|l| l.last().cloned())
                .unwrap_or_else(|| "Autenticação não foi concluída.".to_string());

            if let Ok(mut st) = state.lock() {
                if let Some(a) = st.accounts.iter_mut().find(|a| a.id == acc_id) {
                    a.status = "needs_auth".into();
                    a.status_detail = truncate_str(&detail, 140);
                    Self::save_accounts_locked(&base_dir, &st.accounts);
                }
                Self::emit_ev_cb(&emit, "accounts", json!({ "accounts": st.accounts }));
            }
            Self::emit_ev_cb(
                &emit,
                "authError",
                json!({ "accountId": acc_id, "msg": detail }),
            );
        });
    }

    fn op_refresh_quota(&self, acc_id: String, force: bool) {
        let state = self.state.clone();
        let base_dir = self.base_dir.clone();
        let emit = self.emit.clone();
        std::thread::spawn(move || {
            Self::refresh_quota_worker(state, base_dir, emit, acc_id, force);
        });
    }

    fn op_refresh_all_quotas(&self, force: bool) {
        let ids: Vec<String> = self
            .state
            .lock()
            .map(|st| {
                st.accounts
                    .iter()
                    .filter(|a| a.status == "connected" || (a.provider == "claude" && a.status != "authenticating"))
                    .map(|a| a.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        for id in ids {
            self.op_refresh_quota(id, force);
        }
    }

    /// Quota + status de uma assinatura Claude, com renovação de token e backoff de 429.
    fn refresh_claude_quota(
        state: Arc<Mutex<InnerState>>,
        base_dir: PathBuf,
        emit: EventCallback,
        acc: AiAccount,
        force: bool,
    ) {
        let now = now_secs();
        // Intervalo mínimo entre consultas: 30 s pedidas pelo usuário/fim de turno, 90 s automáticas;
        // depois de um 429, respeita o backoff (que vale até para cliques).
        {
            let Ok(gate) = quota_gate().lock() else { return };
            if let Some(&(next_ok, _)) = gate.get(&acc.id) {
                if now < next_ok {
                    return;
                }
            }
        }
        if let Some(ref q) = acc.quota {
            let min_gap = if force { 30 } else { 90 };
            if acc.status == "connected" && q.source == "live" && now.saturating_sub(q.updated_at) < min_gap {
                return;
            }
        }
        if let Ok(mut gate) = quota_gate().lock() {
            let strikes = gate.get(&acc.id).map(|g| g.1).unwrap_or(0);
            // reserva a vaga já (evita consultas paralelas da mesma conta)
            gate.insert(acc.id.clone(), (now + 20, strikes));
        }

        let profile_dir = Self::profile_dir_for(&base_dir, &acc);
        // `claude auth status` abre um Node inteiro: só quando faltam e-mail/plano ou o usuário pediu
        let cli_bin = if force || acc.email.is_empty() || acc.plan.is_empty() { find_cli("claude") } else { None };
        let auth = read_claude_auth(&profile_dir, cli_bin.as_deref());
        let models = load_claude_models(&profile_dir);

        // Renovar o token rotaciona o refresh token. Só o Solas renova quando ele é o dono do
        // login (perfil isolado) e nenhuma conversa está rodando com esta conta; o login do PC
        // (~/.claude) é compartilhado com o Claude Code do terminal e fica a cargo da CLI.
        let busy = state
            .lock()
            .map(|st| {
                st.active_runs
                    .keys()
                    .any(|cid| st.conversations.get(cid).map(|c| c.account_id == acc.id).unwrap_or(false))
            })
            .unwrap_or(true);
        let allow_refresh = acc.mode != "system" && !busy;

        let mut session_lost = false;
        let mut res = match claude_fresh_access_token(&profile_dir, false, allow_refresh) {
            Ok(tok) => fetch_claude_quota(&tok),
            Err(lost) => {
                session_lost = lost;
                Err(ClaudeQuotaErr::Unauthorized)
            }
        };
        // 401 com token "válido" (revogado/rotacionado pela CLI): força a renovação e tenta 1x
        if matches!(res, Err(ClaudeQuotaErr::Unauthorized)) && !session_lost && allow_refresh {
            res = match claude_fresh_access_token(&profile_dir, true, allow_refresh) {
                Ok(tok) => fetch_claude_quota(&tok),
                Err(lost) => {
                    session_lost = lost;
                    Err(ClaudeQuotaErr::Unauthorized)
                }
            };
        }

        // Próxima janela permitida para esta conta
        if let Ok(mut gate) = quota_gate().lock() {
            let strikes = gate.get(&acc.id).map(|g| g.1).unwrap_or(0);
            let entry = match &res {
                Err(ClaudeQuotaErr::RateLimited(retry)) => {
                    let s = strikes.saturating_add(1);
                    let backoff = (60u64 << (s.min(4) - 1)).max(*retry).min(15 * 60);
                    (now + backoff, s)
                }
                Err(ClaudeQuotaErr::Other(_)) => (now + 45, strikes),
                _ => (now + 15, 0),
            };
            gate.insert(acc.id.clone(), entry);
        }

        let Ok(mut st) = state.lock() else { return };
        if let Some(a) = st.accounts.iter_mut().find(|a| a.id == acc.id) {
            if a.status == "authenticating" {
                return;
            }
            if !auth.plan.is_empty() {
                a.plan = auth.plan.clone();
            }
            if !auth.email.is_empty() {
                a.email = auth.email.clone();
            }
            if !models.is_empty() {
                a.models = models;
            }
            match res {
                Ok(snap) => {
                    a.quota = Some(snap);
                    a.status = "connected".into();
                    a.status_detail = "Conectado".into();
                }
                Err(ClaudeQuotaErr::Unauthorized) if session_lost && !auth.logged_in => {
                    a.status = "needs_auth".into();
                    a.status_detail = "Sessão do Claude expirada — clique em Reconectar".into();
                }
                Err(ClaudeQuotaErr::Unauthorized) if session_lost => {
                    // A CLI ainda se diz logada: não derruba a conta, só avisa
                    a.status = "connected".into();
                    let msg = "Não foi possível renovar o acesso à quota — se o chat falhar, reconecte".to_string();
                    match a.quota.as_mut() {
                        Some(q) => { q.source = "cached".into(); q.extra_note = Some(msg); }
                        None => a.status_detail = msg,
                    }
                }
                Err(e) => {
                    // Falha temporária (rate limit/rede): conta continua conectada, mantém o último valor
                    if auth.logged_in {
                        a.status = "connected".into();
                        if a.status_detail.is_empty() || a.status_detail.contains("Reconect") || a.status_detail.contains("interrompida") {
                            a.status_detail = "Conectado".into();
                        }
                    }
                    let msg = match e {
                        ClaudeQuotaErr::RateLimited(_) => {
                            let next = quota_gate()
                                .lock()
                                .ok()
                                .and_then(|g| g.get(&acc.id).map(|x| x.0))
                                .unwrap_or(now);
                            let mins = (next.saturating_sub(now) + 59) / 60;
                            format!("A Anthropic limitou as consultas de quota — nova tentativa em ~{} min", mins.max(1))
                        }
                        ClaudeQuotaErr::Other(m) => m,
                        ClaudeQuotaErr::Unauthorized => "Token de acesso vencido — a quota atualiza no próximo uso do Claude".into(),
                    };
                    match a.quota.as_mut() {
                        Some(q) => { q.source = "cached".into(); q.extra_note = Some(msg); }
                        None => a.status_detail = msg,
                    }
                }
            }
            Self::save_accounts_locked(&base_dir, &st.accounts);
        }
        Self::emit_ev_cb(&emit, "accounts", json!({ "accounts": st.accounts }));
    }

    fn refresh_quota_worker(
        state: Arc<Mutex<InnerState>>,
        base_dir: PathBuf,
        emit: EventCallback,
        acc_id: String,
        force: bool,
    ) {
        let acc_opt = state
            .lock()
            .ok()
            .and_then(|st| st.accounts.iter().find(|a| a.id == acc_id).cloned());
        let Some(acc) = acc_opt else { return };
        if acc.provider == "lmstudio" { return; }
        // Claude: uma conta marcada "reconectar" por engano (login interrompido, token vencido
        // lido antes da CLI renovar) é reavaliada aqui; só login em andamento fica de fora.
        let claude_recheck = acc.provider == "claude" && acc.status != "authenticating";
        if acc.status != "connected" && !claude_recheck {
            return;
        }
        if acc.provider == "claude" {
            Self::refresh_claude_quota(state, base_dir, emit, acc, force);
            return;
        }
        // Evita hammering da API se já foi atualizado há menos de 45s (exceto force)
        if !force {
            if let Some(ref q) = acc.quota {
                if now_secs().saturating_sub(q.updated_at) < 45 {
                    return;
                }
            }
        }

        let profile_dir = Self::profile_dir_for(&base_dir, &acc);

        if acc.provider == "antigravity" {
            let auth = read_antigravity_auth();
            // `agy models` vai à rede: no máximo a cada 6h (ou se ainda não há cache)
            let stale = std::fs::metadata(profile_dir.join("agy_models.txt"))
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .map(|age| age > Duration::from_secs(6 * 3600))
                .unwrap_or(true);
            let mut models = if stale { refresh_antigravity_models(&profile_dir) } else { None };
            // O resumo remoto pode omitir o Gemini; /usage retorna as janelas que a CLI exibe.
            let mut quota = if let Some(snapshot) = read_agy_cli_quota() {
                let plan = if force || acc.plan.is_empty() {
                    read_agy_access_token().and_then(|token| {
                        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(15)).build();
                        load_agy_account(&agent, &token).ok().and_then(|(_, plan)| plan)
                    })
                } else {
                    None
                };
                Ok((snapshot, plan))
            } else {
                match read_agy_access_token() {
                    Some(tok) => fetch_antigravity_quota(&tok),
                    None => Err(AGY_UNAUTH.to_string()),
                }
            };
            // Token do cofre expirado: o próprio `agy` renova (qualquer comando autenticado) e tentamos de novo
            if matches!(quota, Err(ref e) if e == AGY_UNAUTH) {
                if let Some(m) = refresh_antigravity_models(&profile_dir) {
                    models = Some(m);
                }
                if let Some(tok) = read_agy_access_token() {
                    quota = fetch_antigravity_quota(&tok);
                }
            }
            if let Ok(mut st) = state.lock() {
                if let Some(a) = st.accounts.iter_mut().find(|a| a.id == acc_id) {
                    if !auth.email.is_empty() {
                        a.email = auth.email;
                    }
                    if let Some(m) = models {
                        a.models = m;
                    }
                    match quota {
                        Ok((snap, plan)) => {
                            a.quota = Some(snap);
                            if let Some(p) = plan {
                                a.plan = p;
                            }
                            a.status_detail = "Conectado".into();
                        }
                        Err(e) => {
                            let msg = if e == AGY_UNAUTH {
                                "Sessão do Antigravity expirada — clique em Reconectar".to_string()
                            } else {
                                e
                            };
                            if let Some(ref mut q) = a.quota {
                                q.source = "cached".into();
                                q.extra_note = Some(msg);
                            } else {
                                a.status_detail = msg;
                            }
                        }
                    }
                    Self::save_accounts_locked(&base_dir, &st.accounts);
                }
                Self::emit_ev_cb(&emit, "accounts", json!({ "accounts": st.accounts }));
            }
            return;
        }

        let (res, updated_plan, updated_email, updated_models) = {
            let auth = read_codex_auth(&profile_dir);
            let mdls = load_codex_models(&profile_dir);
            if auth.is_api_key {
                (
                    Ok(QuotaSnapshot {
                        remaining_pct: 100.0,
                        used_pct: 0.0,
                        primary_label: "API Key (Pay-as-you-go)".into(),
                        primary_remaining: 100.0,
                        primary_resets_at: None,
                        secondary_label: None,
                        secondary_remaining: None,
                        secondary_resets_at: None,
                        extra_note: Some("Uso cobrado por token".into()),
                        updated_at: now_secs(),
                        source: "cached".into(),
                        buckets: Vec::new(),
                    }),
                    Some("API Key".into()),
                    None,
                    Some(mdls),
                )
            } else {
                match fetch_codex_quota(&auth.access_token, &auth.account_id) {
                    Ok((snap, plan)) => (
                        Ok(snap),
                        plan.or_else(|| (!auth.plan.is_empty()).then_some(auth.plan)),
                        (!auth.email.is_empty()).then_some(auth.email),
                        Some(mdls),
                    ),
                    Err(e) => (
                        Err(e),
                        (!auth.plan.is_empty()).then_some(auth.plan),
                        (!auth.email.is_empty()).then_some(auth.email),
                        Some(mdls),
                    ),
                }
            }
        };

        if let Ok(mut st) = state.lock() {
            if let Some(a) = st.accounts.iter_mut().find(|a| a.id == acc_id) {
                if let Some(p) = updated_plan {
                    a.plan = p;
                }
                if let Some(e) = updated_email {
                    a.email = e;
                }
                if let Some(m) = updated_models {
                    if !m.is_empty() {
                        a.models = m;
                    }
                }
                match res {
                    Ok(snap) => {
                        a.quota = Some(snap);
                        a.status_detail = "Conectado".into();
                    }
                    Err(err_msg) => {
                        if let Some(ref mut existing) = a.quota {
                            existing.source = "cached".into();
                            existing.extra_note = Some(err_msg.clone());
                        } else {
                            a.status_detail = err_msg;
                        }
                    }
                }
                Self::save_accounts_locked(&base_dir, &st.accounts);
            }
            Self::emit_ev_cb(&emit, "accounts", json!({ "accounts": st.accounts }));
        }
    }

    fn op_create_conv(&self, account_id: String, model: String, cwd: String, perm_mode: String) {
        let now = now_secs();
        let conv_id = new_id("conv");
        let work_dir = if cwd.trim().is_empty() {
            home_dir().to_string_lossy().to_string()
        } else {
            cwd
        };

        let (aid, prov, mdl) = self
            .state
            .lock()
            .ok()
            .and_then(|st| {
                let acc = st
                    .accounts
                    .iter()
                    .find(|a| a.id == account_id)
                    .or_else(|| st.accounts.iter().find(|a| !account_id.starts_with("lmstudio-") && a.status == "connected"))?;
                let chosen_model = if !model.is_empty() {
                    model.clone()
                } else {
                    acc.models
                        .first()
                        .map(|m| m.id.clone())
                        .unwrap_or_default()
                };
                Some((acc.id.clone(), acc.provider.clone(), chosen_model))
            })
            .unwrap_or((account_id, String::new(), model));

        let conv = AiConversation {
            id: conv_id.clone(),
            title: "Nova conversa".into(),
            title_pending: Some(true),
            project_id: String::new(),
            agent_id: String::new(),
            account_id: aid,
            provider: prov,
            model: mdl,
            cwd: work_dir,
            perm_mode,
            effort: default_effort(),
            cli_tab_contract: 0,
            cli_session_id: String::new(),
            cli_session_account_id: String::new(),
            cli_session_cwd: String::new(),
            ctx_used: 0,
            ctx_window: 0,
            pinned: false,
            created_at: now,
            updated_at: now,
            parent_id: String::new(),
            messages: Vec::new(), queue: Vec::new(),
        };

        if let Ok(mut st) = self.state.lock() {
            Self::save_conversation(&self.base_dir, &conv);
            st.conversations.insert(conv_id.clone(), conv.clone());
            let list = Self::summaries_locked(&st);
            self.emit_ev("conversations", json!({ "conversations": list }));
            self.emit_ev("convDetail", json!({ "conv": conv, "running": false }));
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn op_send_message(
        &self,
        mut conv_id: String,
        parent_id: String,
        thread_title: String,
        project_id: String,
        agent_id: String,
        text: String,
        account_id: String,
        model: String,
        cwd: String,
        perm_mode: String,
        effort: String,
        attachments: Vec<AiAttachment>,
        queue_id: &str,
        legacy_thread: bool,
    ) -> bool {
        let background = !parent_id.is_empty() || !queue_id.is_empty() || conv_id.starts_with("job_") || conv_id.starts_with("cmp_");
        let trimmed = text.trim();
        let request_tab = !background && questions::asks_for_tab(trimmed);
        let attachments: Vec<AiAttachment> = attachments
            .into_iter()
            .filter(|a| !a.path.trim().is_empty() && Path::new(&a.path).is_file())
            .collect();
        if trimmed.is_empty() && attachments.is_empty() {
            return false;
        }

        // Busca conta selecionada e aplica rotação otimizada por conversa quando ativa para o provedor
        let now = now_secs();
        let acc_opt = self.state.lock().ok().and_then(|mut st| {
            let req_acc = st
                .accounts
                .iter()
                .find(|a| a.id == account_id && a.status == "connected")
                .cloned()?;

            let prov = req_acc.provider.clone();
            let pool_id = req_acc.pool_id.clone();
            let pool_count = if pool_id.is_empty() {
                1
            } else {
                st.accounts
                    .iter()
                    .filter(|a| a.provider == prov && a.pool_id == pool_id && a.status == "connected")
                    .count()
            };
            let rotation_on = !pool_id.is_empty() && pool_count > 1 && !st.rotation_disabled.contains(&pool_id);

            let chosen = if rotation_on && parent_id.is_empty() {
                let existing_conv = if !conv_id.is_empty() {
                    st.conversations.get(&conv_id)
                } else {
                    None
                };
                let is_new_conv = existing_conv
                    .map(|c| c.messages.is_empty() && c.cli_session_id.is_empty())
                    .unwrap_or(true);

                if existing_conv.is_some_and(|c| c.messages.iter().rev().find(|m| m.role=="assistant")
                    .is_some_and(|m| m.account_id != account_id)) {
                    req_acc
                } else if is_new_conv {
                    // Nova conversa: escolhe a melhor conta do pool para equilibrar o limite semanal + 5h
                    pick_best_account_for_pool(&st.accounts, &prov, &pool_id, now).unwrap_or(req_acc)
                } else if let Some(c) = existing_conv {
                    // Conversa existente: mantém a mesma conta para preservar cache/sessão CLI,
                    // fazendo failover automático apenas se a conta atual esgotou ou desconectou.
                    let cur_same_pool = st
                        .accounts
                        .iter()
                        .find(|a| a.id == c.account_id && a.provider == prov && a.pool_id == pool_id)
                        .cloned();
                    match cur_same_pool {
                        Some(cur) if account_has_quota(&cur) => cur,
                        _ => pick_best_account_for_pool(&st.accounts, &prov, &pool_id, now)
                            .unwrap_or(req_acc),
                    }
                } else {
                    req_acc
                }
            } else {
                req_acc
            };

            if let Some(a_mut) = st.accounts.iter_mut().find(|a| a.id == chosen.id) {
                a_mut.last_used_at = now;
                Self::save_accounts_locked(&self.base_dir, &st.accounts);
            }
            let rotation = rotation_on.then(|| rotation::Pool::new(&st.accounts, &chosen));
            Some((chosen, rotation))
        });
        let Some((acc, rotation)) = acc_opt else {
            self.emit_ev(
                "error",
                json!({ "msg": "Conecte e selecione uma assinatura de IA antes de enviar." }),
            );
            return false;
        };
        self.emit_accounts();

        let chosen_model = if !model.trim().is_empty() {
            model.trim().to_string()
        } else {
            acc.models
                .first()
                .map(|m| m.id.clone())
                .unwrap_or_else(|| {
                    if acc.provider == "claude" {
                        "claude-opus-5-6".into()
                    } else {
                        "gpt-6.2-sol".into()
                    }
                })
        };

        let resolved_effort = resolve_effort_for_model(&acc, &chosen_model, &effort);
        let effort_str = resolved_effort.clone().unwrap_or_default();

        let title_source = if !trimmed.is_empty() {
            trimmed.lines().next().unwrap_or(trimmed).to_string()
        } else if attachments.len() == 1 {
            attachments[0].name.clone()
        } else {
            format!("{} anexos", attachments.len())
        };

        let mut user_msg = AiMessage {
            id: new_id("msg"),
            role: "user".into(),
            content: trimmed.to_string(),
            thinking: String::new(),
            tools: Vec::new(), questions: Vec::new(), interjections: Vec::new(), starred: false, alts: Vec::new(), source_thread_id: String::new(), origin: Value::Null,
            account_id: acc.id.clone(),
            account_label: acc.label.clone(),
            provider: acc.provider.clone(),
            model: chosen_model.clone(),
            effort: effort_str.clone(),
            ts: now,
            duration_ms: 0,
            tokens_in: 0,
            tokens_out: 0,
            error: None,
            attachments: attachments.clone(),
            media: Vec::new(),
        };

        let assistant_msg_id = new_id("msg");
        let mut assistant_placeholder = AiMessage {
            id: assistant_msg_id.clone(),
            role: "assistant".into(),
            content: String::new(),
            thinking: String::new(),
            tools: Vec::new(), questions: Vec::new(), interjections: Vec::new(), starred: false, alts: Vec::new(), source_thread_id: String::new(), origin: Value::Null,
            account_id: acc.id.clone(),
            account_label: acc.label.clone(),
            provider: acc.provider.clone(),
            model: chosen_model.clone(),
            effort: effort_str.clone(),
            ts: now,
            duration_ms: 0,
            tokens_in: 0,
            tokens_out: 0,
            error: None,
            attachments: Vec::new(),
            media: Vec::new(),
        };

        let (work_dir, mut extra_dirs, mut resume_session_id, history_context, eff_agent_id_opt, agent_sys_opt, compact_first) = {
            let Ok(mut st) = self.state.lock() else { return false };
            if !queue_id.is_empty() && !st.conversations.get(&conv_id)
                .is_some_and(|c| c.queue.first().is_some_and(|item| item["id"] == queue_id)) {
                return false;
            }
            if !parent_id.is_empty() {
                if !st.conversations.contains_key(&parent_id) { return false; }
                if !legacy_thread && !st.questions.can_start_thread(&st, &parent_id, &conv_id) {
                    return false;
                }
            }
            if st.active_runs.contains_key(&conv_id) {
                self.emit_ev(
                    "error",
                    json!({ "msg": "Aguarde a resposta atual terminar ou clique em Parar." }),
                );
                return false;
            }

            // Descobre se esta conversa é a DM privada de um agente especializado
            let eff_agent_id = if !agent_id.is_empty() {
                agent_id.clone()
            } else {
                st.conversations
                    .get(&conv_id)
                    .map(|c| c.agent_id.clone())
                    .unwrap_or_default()
            };
            let agent_opt = if !eff_agent_id.is_empty() {
                st.agents.iter().find(|a| a.id == eff_agent_id).cloned()
            } else {
                None
            };

            // Descobre pastas do projeto vinculado (ou de todos os projetos + pastas extras do agente)
            let eff_project_id = if !project_id.is_empty() {
                project_id.clone()
            } else {
                st.conversations
                    .get(&conv_id)
                    .map(|c| c.project_id.clone())
                    .unwrap_or_default()
            };
            let mut proj_folders: Vec<String> = Vec::new();
            let mut agent_ws: Option<String> = None;
            if let Some(ref ag) = agent_opt {
                // Dentro de um projeto ele trabalha na pasta do projeto; fora, na própria. O resto entra via --add-dir.
                proj_folders = agents::work_folders(&self.base_dir, ag, &st.projects);
                agent_ws = Some(proj_folders.remove(0));
            } else if !eff_project_id.is_empty() {
                proj_folders = st
                    .projects
                    .iter()
                    .find(|p| p.id == eff_project_id)
                    .map(|p| p.folders.clone())
                    .unwrap_or_default();
            }
            let (proj_primary, proj_extras) = if let Some(ws) = agent_ws {
                (ws, proj_folders)
            } else {
                let first = proj_folders.first().cloned().unwrap_or_default();
                let rest: Vec<String> = proj_folders.into_iter().skip(1).collect();
                (first, rest)
            };

            let agent_sys_opt = agent_opt.as_ref().map(|ag| {
                let mut prompt = agents::build_agent_system_prompt(&self.base_dir, ag, &st.agents, &st.projects);
                prompt.push_str(&autonomy::chat_context(&self.base_dir, &st, ag, &conv_id));
                // Marca notas da inbox como lidas depois de injetar neste turno
                let mut inbox = agents::load_inbox(&self.base_dir, &ag.id);
                if inbox.iter().any(|n| !n.read) {
                    for n in &mut inbox {
                        n.read = true;
                    }
                    agents::save_inbox(&self.base_dir, &ag.id, &inbox);
                }
                prompt
            });

            if let Some(ref ag) = agent_opt {
                if let Some(a_mut) = st.agents.iter_mut().find(|x| x.id == ag.id) {
                    a_mut.last_active_at = now;
                    a_mut.dm_unread = 0;
                    agents::save_agents(&self.base_dir, &st.agents);
                }
            }

            if conv_id.is_empty() || !st.conversations.contains_key(&conv_id) {
                if parent_id.is_empty() && !conv_id.starts_with("job_") && !conv_id.starts_with("cmp_") {
                    conv_id = agent_opt
                        .as_ref()
                        .filter(|a| !a.dm_conv_id.is_empty())
                        .map(|a| a.dm_conv_id.clone())
                        .unwrap_or_else(|| new_id("conv"));
                }
                let wd = if !proj_primary.is_empty() {
                    proj_primary.clone()
                } else if !cwd.trim().is_empty() {
                    cwd.clone()
                } else {
                    home_dir().to_string_lossy().to_string()
                };
                let c = AiConversation {
                    id: conv_id.clone(),
                    title: agent_opt
                        .as_ref()
                        .map(|a| a.name.clone())
                        .unwrap_or_default(),
                    title_pending: Some(agent_opt.is_none() && parent_id.is_empty() && !conv_id.starts_with("cmp_")),
                    project_id: eff_project_id.clone(),
                    agent_id: eff_agent_id.clone(),
                    account_id: acc.id.clone(),
                    provider: acc.provider.clone(),
                    model: chosen_model.clone(),
                    cwd: wd,
                    perm_mode: perm_mode.clone(),
                    effort: effort_str.clone(),
                    cli_tab_contract: 0,
                    cli_session_id: String::new(),
                    cli_session_account_id: String::new(),
                    cli_session_cwd: String::new(),
                    ctx_used: 0,
                    ctx_window: 0,
                    pinned: false,
                    created_at: now,
                    updated_at: now,
                    parent_id: parent_id.clone(),
                    messages: Vec::new(), queue: Vec::new(),
                };
                st.conversations.insert(conv_id.clone(), c);
            }

            let conv = st.conversations.get_mut(&conv_id).unwrap();
            if conv.agent_id.is_empty() && !eff_agent_id.is_empty() {
                conv.agent_id = eff_agent_id.clone();
            }
            if conv.title_pending == Some(true) && conv.messages.is_empty() {
                conv.title = if trimmed.is_empty() { truncate_str(&title_source, 36) } else { titles::provisional(trimmed) };
            } else if let Some(ref ag) = agent_opt.as_ref().filter(|_| !autonomy::is_secondary(&conv_id)) {
                conv.title = ag.name.clone();
            }
            if !thread_title.is_empty() && conv.messages.is_empty() {
                conv.title = truncate_str(&thread_title, 48);
                conv.title_pending = Some(false);
            }
            if !eff_project_id.is_empty() && conv.project_id.is_empty() {
                conv.project_id = eff_project_id.clone();
            }
            if !proj_primary.is_empty() {
                context::set_cwd(conv, &proj_primary);
            } else if !cwd.trim().is_empty() {
                context::set_cwd(conv, &cwd);
            }
            let mut same_session = context::prepare(conv, &acc.id, &acc.provider, &chosen_model);
            // Older Codex sessions can retain the original connector-only instructions.
            // Keep the old session intact until the user approves and the new run succeeds.
            if request_tab && acc.provider == "codex" && conv.cli_tab_contract == 0 {
                same_session = false;
            }
            conv.account_id = acc.id.clone();
            conv.provider = acc.provider.clone();
            conv.model = chosen_model.clone();
            conv.perm_mode = perm_mode.clone();
            conv.effort = effort_str.clone();
            conv.updated_at = now;

            // Teto de contexto da assinatura. Passou dele → antes do turno o Claude compacta a
            // sessão (/compact); Codex/Antigravity recomeçam a sessão com um resumo do histórico
            // recente. Sem isso, cada chamada reenviava a janela inteira e queimava o limite.
            let ctx_limit = effective_ctx_limit(acc.ctx_limit, conv.ctx_window);
            let mut compact_first: Option<(String, u64)> = None;
            let mut rolled_over = false;
            if same_session && ctx_limit > 0 && conv.ctx_used > 0 {
                let threshold = match acc.provider.as_str() {
                    "claude" => ctx_limit.saturating_mul(85) / 100,
                    // o Codex já auto-compacta no teto; só intervimos se ele não conseguiu
                    "codex" => ctx_limit.saturating_mul(105) / 100,
                    _ => ctx_limit,
                };
                if conv.ctx_used >= threshold {
                    if acc.provider == "claude" {
                        compact_first = Some((conv.cli_session_id.clone(), conv.ctx_used));
                    } else {
                        same_session = false;
                        rolled_over = true;
                        conv.cli_session_id.clear();
                        conv.cli_session_account_id.clear();
                        conv.ctx_used = 0;
                    }
                }
            }

            let resume = if same_session {
                Some(conv.cli_session_id.clone())
            } else {
                None
            };

            // Skills de projeto chamadas por /slug: lidas da pasta do projeto e anexadas à mensagem.
            let project_skill_block = {
                let mut folders: Vec<String> = Vec::new();
                if !proj_primary.is_empty() {
                    folders.push(proj_primary.clone());
                } else if !conv.cwd.is_empty() {
                    folders.push(conv.cwd.clone());
                }
                folders.extend(proj_extras.iter().cloned());
                skills::render_project_invoked(&folders, trimmed)
            };
            let user_turn_text = {
                let att_block = media::format_attachments_prompt(&attachments, &acc.provider);
                let att_block = [docs::cited(&self.base_dir, &conv.agent_id, trimmed), att_block].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n");
                let att_block = if project_skill_block.is_empty() {
                    att_block
                } else if att_block.is_empty() {
                    project_skill_block.clone()
                } else {
                    format!("{}

{}", project_skill_block, att_block)
                };
                if att_block.is_empty() {
                    trimmed.to_string()
                } else if trimmed.is_empty() {
                    format!(
                        "{}\n\nAnalise os arquivos anexados acima e ajude o usuário com base neles.",
                        att_block
                    )
                } else {
                    format!("{}\n\n{}", att_block, trimmed)
                }
            };

            // O que o agente mandou sozinho não passou pela sessão da CLI: conta para ele agora.
            let user_turn_text = if same_session {
                autonomy::with_own_messages(&conv.messages, user_turn_text)
            } else {
                user_turn_text
            };
            let ctx = if acc.provider != "lmstudio" && !same_session && !conv.messages.is_empty() {
                context::handoff(&conv.messages, &user_turn_text)
            } else {
                user_turn_text
            };

            if !queue_id.is_empty() {
                let item = conv.queue.remove(0);
                user_msg.source_thread_id = item["sourceThreadId"].as_str().unwrap_or_default().into();
                turns::snapshot(conv, &self.emit);
            }
            assistant_placeholder.alts = convs::take_versions(&conv_id);
            conv.messages.push(user_msg.clone());
            conv.messages.push(assistant_placeholder.clone());
            Self::save_conversation(&self.base_dir, conv);

            let wd = if conv.cwd.is_empty() {
                home_dir().to_string_lossy().to_string()
            } else {
                conv.cwd.clone()
            };

            let conv_clone = conv.clone();
            st.active_runs.insert(conv_id.clone(), 0);
            st.questions.begin(&conv_id, &assistant_msg_id);
            st.questions.browser_turn(&conv_id, perm_mode != "readonly" &&
                agent_opt.as_ref().is_none_or(|a| a.perm_mode != "readonly"));
            let list = Self::summaries_locked(&st);
            let has_agent = agent_opt.is_some();
            if has_agent {
                Self::emit_agents_cb(&self.emit, &self.base_dir, &st);
            }
            drop(st);

            self.emit_ev("conversations", json!({ "conversations": list }));
            self.emit_ev(
                "turnStart",
                json!({
                    "convId": conv_id,
                    "conv": conv_clone,
                    "userMsg": user_msg,
                    "assistantMsg": assistant_placeholder,
                    "background": background,
                }),
            );
            if rolled_over {
                self.emit_ev(
                    "turnCompacted",
                    json!({ "convId": conv_id, "auto": false, "ok": true, "rollover": true }),
                );
            }
            (
                wd,
                proj_extras,
                resume,
                ctx,
                agent_opt.map(|a| a.id),
                agent_sys_opt,
                compact_first,
            )
        };

        for d in media::attachment_extra_dirs(&self.base_dir, &attachments) {
            if !extra_dirs.iter().any(|x| x.eq_ignore_ascii_case(&d)) {
                extra_dirs.push(d);
            }
        }

        let emit = self.emit.clone();
        let state = self.state.clone();
        let base_dir = self.base_dir.clone();
        let mcp = self.mcp.clone();
        let client = self.clone();
        let asked = trimmed.to_string();

        std::thread::spawn(move || {
            let started_at = now_millis();
            let mut stopped_early = false;
            if let Some((sid, pre)) = compact_first {
                match Self::compact_claude_session(
                    &state, &base_dir, &emit, &conv_id, &acc, &chosen_model, &work_dir, &sid, pre,
                ) {
                    Ok(new_sid) => {
                        resume_session_id = Some(new_sid.clone());
                        if let Ok(mut st) = state.lock() {
                            if let Some(c) = st.conversations.get_mut(&conv_id) {
                                c.cli_session_id = new_sid;
                                c.ctx_used = 0;
                                Self::save_conversation(&base_dir, c);
                            }
                        }
                    }
                    Err(e) if e == "stopped" => stopped_early = true,
                    // Segue o turno: a auto-compactação da CLI (teto via env) ainda protege.
                    Err(_) => {}
                }
            }
            let mut acc = acc;
            let mut assistant_msg_id = assistant_msg_id;
            let mut prompt = history_context;
            jobs::turn_started(&client, &conv_id);
            let photo = changes::begin(&base_dir, &conv_id, &assistant_msg_id, &work_dir, perm_mode == "readonly" || acc.provider == "lmstudio" || stopped_early);
            // Fora da trava: lembrar leva uma fração de segundo e não segura a janela.
            if let Some(aid) = eff_agent_id_opt.as_deref().filter(|_| !stopped_early) {
                prompt = brain::enrich(&client, aid, &conv_id, &assistant_msg_id, &asked, prompt);
            }
            let mut rotation = if request_tab { None } else { rotation };
            let tab_result = if request_tab && !stopped_early {
                let channel = state.lock().ok().and_then(|st| st.questions.channel(&conv_id, &assistant_msg_id));
                channel.ok_or_else(|| "Compartilhamento indisponível nesta conversa.".to_string())
                    .and_then(|ch| questions::request_personal_tab(&ch))
                    .map(|()| prompt.push_str("\n\n[Solas] A aba já foi compartilhada neste turno. Use solas_browser action=list e observe a aba kind=shared, respeitando a permissão concedida. Não repita request_tab nem use conectores para este pedido. Se a aba não estiver disponível, informe isso e pare."))
            } else { Ok(()) };
            let (result, tool_order) = loop {
                let progress = rotation.as_ref().map(|_| Arc::new(Mutex::new(rotation::Progress::default())));
                let capture = rotation::capture(&emit, &assistant_msg_id, progress.clone());
                let (events, order) = wrap_tool_order(&state, &capture, &assistant_msg_id);
                let attempt = if let Err(reason) = &tab_result {
                    Err(reason.clone())
                } else if stopped_early {
                    Err("Interrompido durante a compactação do contexto.".to_string())
                } else {
                    let run = match acc.provider.as_str() {
                        "lmstudio" => Self::run_lm_turn,
                        "claude" => Self::run_claude_turn,
                        "antigravity" => Self::run_antigravity_turn,
                        _ => Self::run_codex_turn,
                    };
                    run(
                        &state,
                        &base_dir,
                        &events,
                        &mcp,
                        &conv_id,
                        &assistant_msg_id,
                        &acc,
                        &chosen_model,
                        &work_dir,
                        &extra_dirs,
                        &perm_mode,
                        &effort,
                        resume_session_id.as_deref(),
                        &prompt,
                        &attachments,
                        eff_agent_id_opt.as_deref(),
                        agent_sys_opt.as_deref(),
                    )
                };
                let Some(pool) = rotation.as_mut().filter(|_| attempt.as_ref().is_err_and(|e| rotation::exhausted(e))) else {
                    break (attempt, order);
                };
                let progress = progress.and_then(|p| p.lock().ok().map(|mut p| std::mem::take(&mut *p))).unwrap_or_default();
                let Some((next, mid, continuation)) = pool.advance(
                    &client, &conv_id, &assistant_msg_id, &acc, &assistant_placeholder,
                    progress, context::current_request(&prompt),
                ) else { break (attempt, order) };
                client.op_refresh_quota(acc.id.clone(), true);
                acc = next;
                assistant_msg_id = mid;
                resume_session_id = None;
                prompt = continuation;
            };

            let elapsed = now_millis().saturating_sub(started_at);
            // Antes de liberar a conversa: o próximo turno não pode começar no meio da foto.
            let changed = photo.finish(&client, &assistant_msg_id);
            let mut ended = None;

            if let Ok(mut st) = state.lock() {
                // Um novo turno pode ter começado depois de Parar.
                if !st.conversations.get(&conv_id).and_then(|c| c.messages.last()).is_some_and(|m| m.id == assistant_msg_id) {
                    return;
                }
                let stopped = st.active_runs.remove(&conv_id).is_none();
                st.live.remove(&conv_id);
                st.questions.end(&conv_id, &emit);
                if let Some(conv) = st.conversations.get_mut(&conv_id) {
                    if let Ok(ref outcome) = result {
                        context::record(conv, &acc.id, &chosen_model, &work_dir, outcome);
                    }
                    if let Some(msg) = conv.messages.iter_mut().find(|m| m.id == assistant_msg_id) {
                        msg.duration_ms = elapsed;
                        let cancelled_question = stopped && !msg.content.is_empty();
                        match &result {
                            _ if cancelled_question => {}
                            Ok(o) => {
                                if !o.final_text.is_empty() {
                                    msg.content = o.final_text.clone();
                                }
                                if !o.thinking.is_empty() {
                                    msg.thinking = o.thinking.clone();
                                }
                                msg.tools = o.tools.clone();
                                apply_tool_order(&mut msg.tools, &tool_order);
                                msg.media = o.media.clone();
                                msg.tokens_in = o.tokens_in;
                                msg.tokens_out = o.tokens_out;
                            }
                            Err(err) => {
                                msg.error = Some(err.clone());
                                if msg.content.is_empty() {
                                    msg.content = format!("Erro ao executar resposta: {}", err);
                                }
                            }
                        }
                    }
                    for item in &mut conv.queue { item["sending"] = json!(false); }
                    turns::snapshot(conv, &emit);
                    conv.updated_at = now_secs();
                    Self::save_conversation(&base_dir, conv);
                    let final_msg = conv
                        .messages
                        .iter()
                        .find(|m| m.id == assistant_msg_id)
                        .cloned();
                    let (ctx_used, ctx_window) = (conv.ctx_used, conv.ctx_window);
                    let turn_error = final_msg.as_ref().and_then(|m| m.error.clone());
                    let success = !stopped && turn_error.is_none();
                    ended = Some((turn_error.clone(), stopped));
                    let reply = final_msg.as_ref().map(|m| m.content.as_str()).unwrap_or_default();
                    let returned = questions::finish_child(&mut st, &base_dir, &emit, &conv_id, reply, success);
                    let list = Self::summaries_locked(&st);
                    Self::emit_ev_cb(
                        &emit,
                        "turnDone",
                        json!({
                            "convId": conv_id,
                            "msg": final_msg,
                            "error": turn_error,
                            "ctxUsed": ctx_used,
                            "ctxWindow": ctx_window,
                        }),
                    );
                    Self::emit_ev_cb(&emit, "conversations", json!({ "conversations": list }));
                    drop(st);
                    if legacy_thread && !returned && !stopped {
                        client.return_legacy(&parent_id, &conv_id, &thread_title, reply);
                    }
                    if success { client.drain_next(&conv_id); }
                    if eff_agent_id_opt.is_some() { brain::settle(&base_dir, &assistant_msg_id, &asked, final_msg.as_ref().map_or("", |m| m.content.as_str())); }
                }
            }

            if eff_agent_id_opt.is_some() {
                Self::sync_agents_from_disk_if_changed(&state, &base_dir, &emit, &mcp);
                if let Ok(st) = state.lock() {
                    Self::emit_agents_cb(&emit, &base_dir, &st);
                }
            }

            // Atualiza quota real dessa assinatura após o uso!
            Self::refresh_quota_worker(state, base_dir, emit, acc.id, true);
            if let Some((error, stopped)) = ended { jobs::turn_done(&client, &conv_id, &assistant_msg_id, error, stopped, changed.as_ref()); }
        });
        true
    }

    // ───────────────────────────── agendamentos (automações) ─────────────────────────────

    fn parse_schedule_spec(v: &Value) -> scheduler::ScheduleSpec {
        let s = &v["schedule"];
        let kind = s["kind"].as_str().unwrap_or("daily").trim().to_string();
        // Inválido vira nulo, e validate_spec explica o motivo.
        let event = if kind == "event" { triggers::normalize(&s["event"]).unwrap_or_else(|e| json!({ "error": e })) } else { Value::Null };
        let interval_value = s["intervalValue"].as_u64().unwrap_or(30).max(1);
        let interval_unit = s["intervalUnit"].as_str().unwrap_or("minutes").trim().to_string();
        let time_hhmm = s["timeHhmm"].as_str().unwrap_or("09:00").trim().to_string();
        let days_of_week: Vec<u8> = s["daysOfWeek"]
            .as_array()
            .map(|arr| {
                let mut d: Vec<u8> = arr
                    .iter()
                    .filter_map(|x| x.as_u64().map(|n| n as u8))
                    .filter(|&n| n <= 6)
                    .collect();
                d.sort_unstable();
                d.dedup();
                d
            })
            .unwrap_or_else(|| vec![1, 2, 3, 4, 5]);
        let day_of_month = s["dayOfMonth"].as_u64().unwrap_or(1).clamp(1, 31) as u8;
        let once_at = s["onceAt"].as_u64().filter(|&x| x > 0);
        let cron_expr = s["cronExpr"].as_str().unwrap_or("").trim().to_string();

        scheduler::ScheduleSpec {
            kind,
            interval_value,
            interval_unit,
            time_hhmm,
            days_of_week,
            day_of_month,
            once_at,
            cron_expr,
            event,
        }
    }

    fn op_create_schedule(&self, v: &Value) {
        let name = v["name"].as_str().unwrap_or("").trim().to_string();
        let prompt = v["prompt"].as_str().unwrap_or("").trim().to_string();
        if name.is_empty() || prompt.is_empty() {
            self.emit_ev(
                "scheduleError",
                json!({ "msg": "Informe um nome e o prompt da tarefa agendada." }),
            );
            return;
        }
        let spec = Self::parse_schedule_spec(v);
        if let Err(err) = scheduler::validate_spec(&spec) {
            self.emit_ev("scheduleError", json!({ "msg": err }));
            return;
        }

        let enabled = v["enabled"].as_bool().unwrap_or(true);
        let now = now_secs();
        let next_run_at = if enabled {
            scheduler::compute_next_run(&spec, now)
        } else {
            None
        };
        let perm_mode = match v["permMode"].as_str().unwrap_or("agent") {
            "readonly" => "readonly".to_string(),
            _ => "agent".to_string(),
        };
        let session_mode = match v["sessionMode"].as_str().unwrap_or("new") {
            "reuse" => "reuse".to_string(),
            _ => "new".to_string(),
        };

        let task = scheduler::ScheduledTask {
            id: new_id("sched"),
            name,
            prompt,
            enabled,
            schedule: spec,
            agent_id: v["agentId"].as_str().unwrap_or("").trim().to_string(),
            account_id: v["accountId"].as_str().unwrap_or("").trim().to_string(),
            model: v["model"].as_str().unwrap_or("").trim().to_string(),
            effort: v["effort"].as_str().unwrap_or("medium").trim().to_string(),
            project_id: v["projectId"].as_str().unwrap_or("").trim().to_string(),
            cwd: v["cwd"].as_str().unwrap_or("").trim().to_string(),
            perm_mode,
            session_mode,
            persistent_conv_id: String::new(),
            notify_on_done: v["notifyOnDone"].as_bool().unwrap_or(true),
            created_at: now,
            updated_at: now,
            last_run_at: None,
            next_run_at,
            last_status: String::new(),
            last_error: None,
            last_conv_id: None,
            run_count: 0,
            runs: Vec::new(),
        };
        let task_id = task.id.clone();
        let run_now = v["runNow"].as_bool().unwrap_or(false);

        if let Ok(mut st) = self.state.lock() {
            st.schedules.insert(0, task.clone());
            scheduler::save_schedules(&self.base_dir, &st.schedules);
            Self::emit_schedules_cb(&self.emit, &st);
        }
        self.emit_ev(
            "scheduleSaved",
            json!({ "id": task_id, "created": true, "task": task }),
        );

        if run_now {
            Self::execute_scheduled_task_static(self.clone(), task_id, "manual");
        }
    }

    fn op_update_schedule(&self, v: &Value) {
        let id = v["id"].as_str().unwrap_or("").trim().to_string();
        if id.is_empty() {
            return;
        }
        let name = v["name"].as_str().unwrap_or("").trim().to_string();
        let prompt = v["prompt"].as_str().unwrap_or("").trim().to_string();
        if name.is_empty() || prompt.is_empty() {
            self.emit_ev(
                "scheduleError",
                json!({ "msg": "Informe um nome e o prompt da tarefa agendada." }),
            );
            return;
        }
        let spec = Self::parse_schedule_spec(v);
        if let Err(err) = scheduler::validate_spec(&spec) {
            self.emit_ev("scheduleError", json!({ "msg": err }));
            return;
        }

        let now = now_secs();
        let run_now = v["runNow"].as_bool().unwrap_or(false);
        let mut updated_task = None;

        if let Ok(mut st) = self.state.lock() {
            if let Some(t) = st.schedules.iter_mut().find(|x| x.id == id) {
                t.name = name;
                t.prompt = prompt;
                if let Some(en) = v["enabled"].as_bool() {
                    t.enabled = en;
                }
                t.schedule = spec;
                t.agent_id = v["agentId"].as_str().unwrap_or("").trim().to_string();
                t.account_id = v["accountId"].as_str().unwrap_or("").trim().to_string();
                t.model = v["model"].as_str().unwrap_or("").trim().to_string();
                t.effort = v["effort"].as_str().unwrap_or("medium").trim().to_string();
                t.project_id = v["projectId"].as_str().unwrap_or("").trim().to_string();
                t.cwd = v["cwd"].as_str().unwrap_or("").trim().to_string();
                t.perm_mode = match v["permMode"].as_str().unwrap_or("agent") {
                    "readonly" => "readonly".to_string(),
                    _ => "agent".to_string(),
                };
                t.session_mode = match v["sessionMode"].as_str().unwrap_or("new") {
                    "reuse" => "reuse".to_string(),
                    _ => "new".to_string(),
                };
                t.notify_on_done = v["notifyOnDone"].as_bool().unwrap_or(t.notify_on_done);
                t.updated_at = now;
                t.next_run_at = if t.enabled {
                    scheduler::compute_next_run(&t.schedule, now)
                } else {
                    None
                };
                updated_task = Some(t.clone());
                scheduler::save_schedules(&self.base_dir, &st.schedules);
                Self::emit_schedules_cb(&self.emit, &st);
            }
        }

        if let Some(task) = updated_task {
            self.emit_ev(
                "scheduleSaved",
                json!({ "id": id, "created": false, "task": task }),
            );
            if run_now {
                Self::execute_scheduled_task_static(self.clone(), id, "manual");
            }
        }
    }

    fn op_toggle_schedule(&self, id: &str, enabled_opt: Option<bool>) {
        if id.is_empty() {
            return;
        }
        let now = now_secs();
        if let Ok(mut st) = self.state.lock() {
            if let Some(t) = st.schedules.iter_mut().find(|x| x.id == id) {
                let next_en = enabled_opt.unwrap_or(!t.enabled);
                t.enabled = next_en;
                t.updated_at = now;
                t.next_run_at = if next_en {
                    scheduler::compute_next_run(&t.schedule, now)
                } else {
                    None
                };
                scheduler::save_schedules(&self.base_dir, &st.schedules);
                Self::emit_schedules_cb(&self.emit, &st);
            }
        }
    }

    fn op_delete_schedule(&self, id: &str) {
        if id.is_empty() {
            return;
        }
        self.op_stop_schedule_run(id);
        if let Ok(mut st) = self.state.lock() {
            st.schedules.retain(|x| x.id != id);
            scheduler::save_schedules(&self.base_dir, &st.schedules);
            Self::emit_schedules_cb(&self.emit, &st);
        }
    }

    fn op_stop_schedule_run(&self, id: &str) {
        if id.is_empty() {
            return;
        }
        let stopped_conv = if let Ok(mut st) = self.state.lock() {
            if let Some(conv_id) = st.active_schedule_runs.remove(id) {
                if let Some(pid) = st.active_runs.remove(&conv_id) {
                    kill_process_tree(pid);
                }
                if let Some(t) = st.schedules.iter_mut().find(|x| x.id == id) {
                    t.last_status = "stopped".to_string();
                    scheduler::save_schedules(&self.base_dir, &st.schedules);
                }
                Self::emit_schedules_cb(&self.emit, &st);
                Some(conv_id)
            } else {
                None
            }
        } else {
            None
        };
        if let Some(conv_id) = stopped_conv {
            self.emit_ev("turnStopped", json!({ "convId": conv_id }));
        }
    }

    fn hub_runs_cb(&self) -> server::OnRuns {
        Self::make_hub_runs_cb(self.state.clone(), self.base_dir.clone(), self.emit.clone())
    }

    fn make_hub_runs_cb(state: Arc<Mutex<InnerState>>, base_dir: PathBuf, emit: EventCallback) -> server::OnRuns {
        Arc::new(move |runs: Vec<Value>| Self::apply_hub_runs(&state, &base_dir, &emit, runs))
    }

    /// Execuções concluídas no Solas AI Hub viram conversas no PC (e entram no histórico do agendado).
    fn apply_hub_runs(state: &Arc<Mutex<InnerState>>, base_dir: &Path, emit: &EventCallback, runs: Vec<Value>) {
        let accounts = Self::load_accounts(base_dir);
        let Ok(mut st) = state.lock() else { return };
        let mut notes = Vec::new();
        for r in runs {
            let s = |k: &str| r[k].as_str().unwrap_or("").to_string();
            let started = r["startedAt"].as_u64().unwrap_or_else(now_secs);
            let finished = r["finishedAt"].as_u64().unwrap_or(started);
            let acc = accounts.iter().find(|a| a.id == s("accountId"));
            let provider = acc.map(|a| a.provider.clone()).unwrap_or_else(|| s("provider"));
            let label = acc.map(|a| a.label.clone()).unwrap_or_default();
            let err = r["error"].as_str().map(String::from);
            let sched = st.schedules.iter().find(|t| t.id == s("scheduleId")).cloned();
            let agent = st.agents.iter().find(|a| a.id == s("agentId")).cloned();
            let output = s("output");
            let conv_id = new_id(if agent.is_some() { "run" } else { "conv" });
            guard::attach(base_dir, &s("id"), &conv_id);
            let cards = guard::waiting(base_dir, &conv_id);
            let mute = agent.is_some() && err.is_none() && autonomy::is_silent(&output);
            let extra = s("scheduleId").starts_with("mission_").then(|| missions::from_hub(base_dir, &s("scheduleId"), &r, &conv_id, mute)).flatten();
            let output = match (mute, extra) {
                (true, Some(x)) => x,
                (true, None) if cards > 0 => "Deixei uma ação pronta, só falta o seu ok.".to_string(),
                (false, Some(x)) => format!("{}\n\n{x}", output.trim_end()),
                _ => output,
            };
            let silent = agent.is_some() && err.is_none() && autonomy::is_silent(&output);
            let mk = |role: &str, content: String, ts: u64, error: Option<String>| AiMessage {
                id: new_id("msg"), role: role.into(), content, thinking: String::new(), tools: Vec::new(), questions: Vec::new(), interjections: Vec::new(), starred: false, alts: Vec::new(), source_thread_id: String::new(), origin: Value::Null,
                account_id: s("accountId"), account_label: label.clone(), provider: provider.clone(), model: s("model"),
                effort: s("effort"), ts, duration_ms: finished.saturating_sub(started) * 1000,
                tokens_in: r["tokensIn"].as_u64().unwrap_or(0), tokens_out: r["tokensOut"].as_u64().unwrap_or(0),
                error, attachments: Vec::new(), media: Vec::new(),
            };
            let conv = AiConversation {
                id: conv_id.clone(),
                title: truncate_str(&format!("🖥 {} · {}", s("name"), scheduler::format_local_short(started)), 60),
                title_pending: Some(false),
                project_id: sched.as_ref().map(|t| t.project_id.clone()).unwrap_or_default(),
                agent_id: s("agentId"),
                account_id: s("accountId"),
                provider: provider.clone(),
                model: s("model"),
                cwd: String::new(),
                perm_mode: "agent".into(),
                effort: s("effort"),
                cli_tab_contract: 0,
                cli_session_id: String::new(),
                cli_session_account_id: String::new(),
                cli_session_cwd: String::new(),
                ctx_used: 0,
                ctx_window: 0,
                pinned: false,
                created_at: started,
                updated_at: finished,
                parent_id: String::new(),
                queue: Vec::new(), messages: vec![
                    mk("user", s("prompt"), started, None),
                    mk("assistant", s("output"), finished, err.clone()),
                ],
            };
            if let Some(ref ag) = agent {
                autonomy::hub_delivery(base_dir, ag, r["memories"].as_array(), (!silent).then(|| (
                    err.as_ref().map(|e| format!("Tentei rodar **{}** no servidor, mas falhou: {}", s("name"), e)).unwrap_or(output),
                    {
                        let kind = s("kind");
                        let mut o = json!({ "kind": if matches!(kind.as_str(), "radar" | "mission") { kind.as_str() } else { "routine" }, "name": s("name"), "convId": conv_id });
                        for k in ["check", "signals"] { if !r[k].is_null() { o[k] = r[k].clone(); } }
                        o
                    }, conv.messages[1].clone(),
                )));
            }
            let conv_id = if silent { String::new() } else { conv_id };
            if !silent {
                Self::save_conversation(base_dir, &conv);
                st.conversations.insert(conv_id.clone(), conv);
            }
            if let Some(t) = st.schedules.iter_mut().find(|t| t.id == s("scheduleId")) {
                t.last_run_at = Some(finished);
                t.last_status = if err.is_some() { "error".into() } else { "ok".into() };
                t.last_error = err.clone();
                t.last_conv_id = (!silent).then(|| conv_id.clone());
                t.run_count += 1;
                if t.schedule.kind == "once" {
                    t.enabled = false;
                    t.next_run_at = None;
                } else {
                    t.next_run_at = scheduler::compute_next_run(&t.schedule, now_secs());
                }
                t.runs.insert(0, scheduler::ScheduledRunRecord {
                    id: s("id"), started_at: started, finished_at: finished,
                    duration_ms: finished.saturating_sub(started) * 1000,
                    status: t.last_status.clone(), trigger: "schedule".into(), conv_id: conv_id.clone(),
                    summary: truncate_str(&s("output"), 280), error: err.clone(), provider: provider.clone(),
                    model: s("model"), tokens_in: r["tokensIn"].as_u64().unwrap_or(0), tokens_out: r["tokensOut"].as_u64().unwrap_or(0),
                });
                t.runs.truncate(scheduler::MAX_RUN_HISTORY);
            }
            if agent.is_none() { notes.push(json!({ "convId": conv_id, "name": s("name"), "status": if err.is_some() { "error" } else { "ok" } })); }
        }
        scheduler::save_schedules(base_dir, &st.schedules);
        let conv_list = Self::summaries_locked(&st);
        Self::emit_schedules_cb(emit, &st);
        drop(st);
        Self::emit_ev_cb(emit, "conversations", json!({ "conversations": conv_list }));
        Self::emit_ev_cb(emit, "hubRuns", json!({ "runs": notes }));
    }

    fn spawn_scheduler_loop(
        state: Arc<Mutex<InnerState>>,
        base_dir: PathBuf,
        emit: EventCallback,
        mcp: Arc<mcp::McpManager>,
        shutdown_flag: Arc<AtomicBool>,
    ) {
        let _ = std::thread::Builder::new()
            .name("solas-ai-scheduler".into())
            .spawn(move || {
                let mut tick: u64 = 0;
                while !shutdown_flag.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_secs(1));
                    if shutdown_flag.load(Ordering::Relaxed) {
                        break;
                    }
                    // Sincroniza em tempo real qualquer alteração feita por agentes via --mcp-hub
                    Self::sync_agents_from_disk_if_changed(&state, &base_dir, &emit, &mcp);
                    tick = tick.wrapping_add(1);
                    if tick % 5 != 0 {
                        continue;
                    }
                    // Com o Solas AI Hub ligado, os agendados rodam no servidor; o PC não dispara nem altera nada
                    let on_hub = server::schedules_on_hub(&base_dir);
                    let now = now_secs();
                    let due_ids = {
                        let Ok(mut st) = state.lock() else { continue };
                        let mut due: Vec<(String, u64, bool)> = Vec::new();
                        let mut changed = false;
                        let InnerState {
                            schedules,
                            active_schedule_runs,
                            ..
                        } = &mut *st;
                        for t in schedules.iter_mut() {
                            if !t.enabled || (on_hub && !server::runs_on_pc(t)) {
                                continue;
                            }
                            if active_schedule_runs.contains_key(&t.id) {
                                continue;
                            }
                            if let Some(next_at) = t.next_run_at {
                                if next_at <= now {
                                    due.push((t.id.clone(), next_at, on_hub && !t.agent_id.is_empty()));
                                    // Avança o próximo disparo imediatamente para evitar disparo duplo
                                    if t.schedule.kind == "once" {
                                        t.enabled = false;
                                        t.next_run_at = None;
                                    } else {
                                        t.next_run_at = scheduler::compute_next_run(&t.schedule, now);
                                    }
                                    changed = true;
                                }
                            } else {
                                let computed = scheduler::compute_next_run(&t.schedule, now);
                                if computed.is_some() {
                                    t.next_run_at = computed;
                                    changed = true;
                                }
                            }
                        }
                        if changed {
                            scheduler::save_schedules(&base_dir, &st.schedules);
                            Self::emit_schedules_cb(&emit, &st);
                        }
                        due
                    };

                    for (id, at, shared) in due_ids {
                        let client = Self {
                            state: state.clone(), base_dir: base_dir.clone(), emit: emit.clone(),
                            mcp: mcp.clone(), shutdown_flag: shutdown_flag.clone(),
                        };
                        if !shared {
                            Self::execute_scheduled_task_static(client, id, "schedule");
                            continue;
                        }
                        // PC e servidor dividem a rotina: só roda aqui se o Hub não rodou este horário.
                        std::thread::spawn(move || if server::claim(&client.base_dir, &id, at) {
                            Self::execute_scheduled_task_static(client, id, "schedule");
                        });
                    }
                }
            });
    }

    fn execute_scheduled_task_static(client: Self, task_id: String, trigger: &str) {
        let task = client.state.lock().ok()
            .and_then(|st| st.schedules.iter().find(|t| t.id == task_id).cloned());
        if let Some(task) = task {
            Self::execute_task(client, task, trigger, Value::Null);
        }
    }

    /// Roda uma tarefa agendada ou um disparo do radar. Com agente dono, usa o SOUL, a memória e o
    /// cérebro dele numa conversa `run_…` própria e entrega o resultado na DM.
    fn execute_task(client: Self, task: scheduler::ScheduledTask, trigger: &str, origin: Value) {
        let task_id = task.id.clone();
        let Self {state, base_dir, emit, mcp, ..} = client.clone();
        let trigger_str = trigger.to_string();
        let started_secs = now_secs();

        // Prepara conta, modelo, conversa e marca execução ativa
        let prepared = {
            let Ok(mut st) = state.lock() else { return };
            if st.active_schedule_runs.contains_key(&task_id) {
                Self::emit_ev_cb(
                    &emit,
                    "scheduleError",
                    json!({ "msg": "Esta tarefa agendada já está em execução." }),
                );
                return;
            }
            let agent = st.agents.iter().find(|a| !task.agent_id.is_empty() && a.id == task.agent_id).cloned();
            let mut task = task;
            if let Some(ref ag) = agent {
                autonomy::adopt(&mut task, ag, &st.accounts);
            }
            let orphan = agent.is_none() && !task.agent_id.is_empty();

            // Resolve assinatura (escolhida ou primeira conectada)
            let acc_opt = if orphan {
                None
            } else if !task.account_id.is_empty() {
                st.accounts
                    .iter()
                    .find(|a| a.id == task.account_id && a.status == "connected"
                        && (a.provider != "lmstudio" || task.model.is_empty() || a.models.iter().any(|m| m.id == task.model)))
                    .cloned()
                    .or_else(|| {
                        if task.account_id.starts_with("lmstudio-") { return None; }
                        st.accounts
                            .iter()
                            .find(|a| a.status == "connected")
                            .cloned()
                    })
            } else {
                st.accounts
                    .iter()
                    .find(|a| a.status == "connected")
                    .cloned()
            };

            let Some(acc) = acc_opt else {
                let err_msg = if orphan {
                    "O agente dono desta tarefa foi removido. Escolha outro agente na edição.".to_string()
                } else {
                    "Nenhuma assinatura de IA conectada para executar a tarefa agendada.".to_string()
                };
                let rec = scheduler::ScheduledRunRecord {
                    id: new_id("run"),
                    started_at: started_secs,
                    finished_at: started_secs,
                    duration_ms: 0,
                    status: "error".into(),
                    trigger: trigger_str.clone(),
                    conv_id: String::new(),
                    summary: String::new(),
                    error: Some(err_msg.clone()),
                    provider: String::new(),
                    model: String::new(),
                    tokens_in: 0,
                    tokens_out: 0,
                };
                if let Some(t) = st.schedules.iter_mut().find(|t| t.id == task_id) {
                    t.last_run_at = Some(started_secs);
                    t.last_status = "error".into();
                    t.last_error = Some(err_msg.clone());
                    t.run_count += 1;
                    t.runs.insert(0, rec);
                    t.runs.truncate(scheduler::MAX_RUN_HISTORY);
                }
                scheduler::save_schedules(&base_dir, &st.schedules);
                Self::emit_schedules_cb(&emit, &st);
                Self::emit_ev_cb(
                    &emit,
                    "scheduleRunDone",
                    json!({
                        "taskId": task_id,
                        "taskName": task.name,
                        "status": "error",
                        "error": err_msg,
                        "notify": task.notify_on_done,
                    }),
                );
                return;
            };

            let chosen_model = if !task.model.trim().is_empty()
                && acc.models.iter().any(|m| m.id == task.model.trim())
            {
                task.model.trim().to_string()
            } else {
                acc.models
                    .first()
                    .map(|m| m.id.clone())
                    .unwrap_or_else(|| {
                        if acc.provider == "claude" {
                            "claude-opus-5-6".into()
                        } else {
                            "gpt-6.2-sol".into()
                        }
                    })
            };

            let resolved_effort = resolve_effort_for_model(&acc, &chosen_model, &task.effort);
            let effort_str = resolved_effort.clone().unwrap_or_default();

            let proj_folders: Vec<String> = if !task.project_id.is_empty() {
                st.projects
                    .iter()
                    .find(|p| p.id == task.project_id)
                    .map(|p| p.folders.clone())
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let proj_folders = match agent {
                Some(ref ag) => autonomy::agent_folders(&base_dir, ag, &st.projects, proj_folders),
                None => proj_folders,
            };
            let proj_primary = proj_folders.first().cloned().unwrap_or_default();
            let proj_extras: Vec<String> = proj_folders.into_iter().skip(1).collect();

            let work_dir = if !proj_primary.is_empty() {
                proj_primary.clone()
            } else if !task.cwd.trim().is_empty() {
                task.cwd.trim().to_string()
            } else {
                home_dir().to_string_lossy().to_string()
            };

            // Determina conversa (reutiliza se session_mode == "reuse" e existir; senão cria nova)
            let reuse_existing = task.session_mode == "reuse"
                && !task.persistent_conv_id.is_empty()
                && st.conversations.contains_key(&task.persistent_conv_id);

            let conv_id = if reuse_existing {
                task.persistent_conv_id.clone()
            } else {
                let cid = new_id(if agent.is_some() { "run" } else { "conv" });
                let title = if task.session_mode == "reuse" {
                    truncate_str(&task.name, 48)
                } else {
                    truncate_str(
                        &format!("{} · {}", task.name, scheduler::format_local_short(started_secs)),
                        56,
                    )
                };
                let c = AiConversation {
                    id: cid.clone(),
                    title,
                    title_pending: Some(false),
                    project_id: task.project_id.clone(),
                    agent_id: task.agent_id.clone(),
                    account_id: acc.id.clone(),
                    provider: acc.provider.clone(),
                    model: chosen_model.clone(),
                    cwd: work_dir.clone(),
                    perm_mode: task.perm_mode.clone(),
                    effort: effort_str.clone(),
                    cli_tab_contract: 0,
                    cli_session_id: String::new(),
                    cli_session_account_id: String::new(),
                    cli_session_cwd: String::new(),
                    ctx_used: 0,
                    ctx_window: 0,
                    pinned: false,
                    created_at: started_secs,
                    updated_at: started_secs,
                    parent_id: String::new(),
                    messages: Vec::new(), queue: Vec::new(),
                };
                st.conversations.insert(cid.clone(), c);
                cid
            };

            let user_msg = AiMessage {
                id: new_id("msg"),
                role: "user".into(),
                content: task.prompt.clone(),
                thinking: String::new(),
                tools: Vec::new(), questions: Vec::new(), interjections: Vec::new(), starred: false, alts: Vec::new(), source_thread_id: String::new(), origin: Value::Null,
                account_id: acc.id.clone(),
                account_label: acc.label.clone(),
                provider: acc.provider.clone(),
                model: chosen_model.clone(),
                effort: effort_str.clone(),
                ts: started_secs,
                duration_ms: 0,
                tokens_in: 0,
                tokens_out: 0,
                error: None,
                attachments: Vec::new(),
                media: Vec::new(),
            };

            let assistant_msg_id = new_id("msg");
            let assistant_placeholder = AiMessage {
                id: assistant_msg_id.clone(),
                role: "assistant".into(),
                content: String::new(),
                thinking: String::new(),
                tools: Vec::new(), questions: Vec::new(), interjections: Vec::new(), starred: false, alts: Vec::new(), source_thread_id: String::new(), origin: Value::Null,
                account_id: acc.id.clone(),
                account_label: acc.label.clone(),
                provider: acc.provider.clone(),
                model: chosen_model.clone(),
                effort: effort_str.clone(),
                ts: started_secs,
                duration_ms: 0,
                tokens_in: 0,
                tokens_out: 0,
                error: None,
                attachments: Vec::new(),
                media: Vec::new(),
            };

            let conv = st.conversations.get_mut(&conv_id).unwrap();
            context::set_cwd(conv, &work_dir);
            let same_session = context::prepare(conv, &acc.id, &acc.provider, &chosen_model);
            let resume_session_id = if same_session {
                Some(conv.cli_session_id.clone())
            } else {
                None
            };
            let prompt_with_ctx = if !same_session && !conv.messages.is_empty() {
                let mut buf = String::from(
                    "Contexto das execuções anteriores desta tarefa agendada:\n\n",
                );
                let start = conv.messages.len().saturating_sub(6);
                for m in &conv.messages[start..] {
                    let who = if m.role == "user" { "Prompt" } else { "Resultado" };
                    buf.push_str(&format!("{}: {}\n\n", who, truncate_str(&m.content, 1200)));
                }
                buf.push_str("Nova execução agendada:\n");
                buf.push_str(&task.prompt);
                buf
            } else {
                task.prompt.clone()
            };
            let prompt_with_ctx = if agent.is_some() {
                format!("{}{}", autonomy::RUN_RULES, prompt_with_ctx)
            } else {
                prompt_with_ctx
            };

            conv.account_id = acc.id.clone();
            conv.provider = acc.provider.clone();
            conv.model = chosen_model.clone();
            conv.perm_mode = task.perm_mode.clone();
            conv.effort = effort_str.clone();
            conv.updated_at = started_secs;
            conv.messages.push(user_msg.clone());
            conv.messages.push(assistant_placeholder.clone());
            Self::save_conversation(&base_dir, conv);
            let conv_clone = conv.clone();

            let agent_sys = agent.as_ref().map(|ag| {
                let mut p = agents::build_agent_system_prompt(&base_dir, ag, &st.agents, &st.projects);
                p.push_str(&autonomy::chat_context(&base_dir, &st, ag, &conv_id));
                p
            });
            st.active_schedule_runs.insert(task_id.clone(), conv_id.clone());
            if let Some(t) = st.schedules.iter_mut().find(|x| x.id == task_id) {
                t.last_status = "running".into();
                t.last_error = None;
                t.last_conv_id = Some(conv_id.clone());
                if t.session_mode == "reuse" {
                    t.persistent_conv_id = conv_id.clone();
                }
            }
            scheduler::save_schedules(&base_dir, &st.schedules);
            let conv_list = Self::summaries_locked(&st);
            Self::emit_schedules_cb(&emit, &st);
            drop(st);

            Self::emit_ev_cb(&emit, "conversations", json!({ "conversations": conv_list }));
            Self::emit_ev_cb(
                &emit,
                "turnStart",
                json!({
                    "convId": conv_id,
                    "conv": conv_clone,
                    "userMsg": user_msg,
                    "assistantMsg": assistant_placeholder,
                    "scheduledTaskId": task_id,
                }),
            );
            Self::emit_ev_cb(
                &emit,
                "scheduleRunStart",
                json!({
                    "taskId": task_id,
                    "taskName": task.name,
                    "convId": conv_id,
                    "trigger": trigger_str,
                }),
            );

            (
                task,
                acc,
                chosen_model,
                effort_str,
                work_dir,
                proj_extras,
                conv_id,
                assistant_msg_id,
                resume_session_id,
                prompt_with_ctx,
                agent_sys,
            )
        };

        let (
            task,
            acc,
            chosen_model,
            effort_str,
            work_dir,
            extra_dirs,
            conv_id,
            assistant_msg_id,
            resume_session_id,
            prompt_with_ctx,
            agent_sys,
        ) = prepared;
        let agent_id = task.agent_id.clone();

        std::thread::spawn(move || {
            let started_ms = now_millis();
            let prompt_with_ctx = if agent_id.is_empty() { prompt_with_ctx } else { brain::enrich(&client, &agent_id, &conv_id, &assistant_msg_id, &task.prompt, prompt_with_ctx) };
            let photo = changes::begin(&base_dir, &conv_id, &assistant_msg_id, &work_dir, task.perm_mode == "readonly" || acc.provider == "lmstudio");
            let (emit, tool_order) = wrap_tool_order(&state, &emit, &assistant_msg_id);
            let aid = Some(agent_id.as_str()).filter(|s| !s.is_empty());
            let result = if acc.provider == "lmstudio" {
                Self::run_lm_turn(&state, &base_dir, &emit, &mcp, &conv_id, &assistant_msg_id,
                    &acc, &chosen_model, &work_dir, &[], "readonly", "", None, &prompt_with_ctx, &[], aid, agent_sys.as_deref())
            } else if acc.provider == "antigravity" {
                Self::run_antigravity_turn(
                    &state,
                    &base_dir,
                    &emit,
                    &mcp,
                    &conv_id,
                    &assistant_msg_id,
                    &acc,
                    &chosen_model,
                    &work_dir,
                    &extra_dirs,
                    &task.perm_mode,
                    &effort_str,
                    resume_session_id.as_deref(),
                    &prompt_with_ctx,
                    &[],
                    aid,
                    agent_sys.as_deref(),
                )
            } else if acc.provider == "claude" {
                Self::run_claude_turn(
                    &state,
                    &base_dir,
                    &emit,
                    &mcp,
                    &conv_id,
                    &assistant_msg_id,
                    &acc,
                    &chosen_model,
                    &work_dir,
                    &extra_dirs,
                    &task.perm_mode,
                    &effort_str,
                    resume_session_id.as_deref(),
                    &prompt_with_ctx,
                    &[],
                    aid,
                    agent_sys.as_deref(),
                )
            } else {
                Self::run_codex_turn(
                    &state,
                    &base_dir,
                    &emit,
                    &mcp,
                    &conv_id,
                    &assistant_msg_id,
                    &acc,
                    &chosen_model,
                    &work_dir,
                    &extra_dirs,
                    &task.perm_mode,
                    &effort_str,
                    resume_session_id.as_deref(),
                    &prompt_with_ctx,
                    &[],
                    aid,
                    agent_sys.as_deref(),
                )
            };

            photo.finish(&client, &assistant_msg_id);
            let after = client.after_run(&task, &acc, &conv_id, &trigger_str, &origin, &result);
            if let (false, Ok(o)) = (task.agent_id.is_empty(), &result) { brain::settle(&base_dir, &assistant_msg_id, &task.prompt, &o.final_text); }
            let elapsed = now_millis().saturating_sub(started_ms);
            let finished_secs = now_secs();

            if let Ok(mut st) = state.lock() {
                let was_active = st.active_schedule_runs.remove(&task_id).is_some();
                st.active_runs.remove(&conv_id);

                let (status_str, summary_str, err_opt, tokens_in, tokens_out, final_msg) = {
                    let mut final_msg_opt = None;
                    let mut summary = String::new();
                    let mut t_in = 0u64;
                    let mut t_out = 0u64;

                    if let Some(conv) = st.conversations.get_mut(&conv_id) {
                        if let Ok(ref outcome) = result {
                            context::record(conv, &acc.id, &chosen_model, &work_dir, outcome);
                        }
                        if let Some(msg) = conv.messages.iter_mut().find(|m| m.id == assistant_msg_id) {
                            msg.duration_ms = elapsed;
                            match &result {
                                Ok(o) => {
                                    if !o.final_text.is_empty() {
                                        msg.content = o.final_text.clone();
                                    }
                                    if !o.thinking.is_empty() {
                                        msg.thinking = o.thinking.clone();
                                    }
                                    msg.tools = o.tools.clone();
                                apply_tool_order(&mut msg.tools, &tool_order);
                                    msg.media = o.media.clone();
                                    msg.tokens_in = o.tokens_in;
                                    msg.tokens_out = o.tokens_out;
                                    t_in = o.tokens_in;
                                    t_out = o.tokens_out;
                                    summary = truncate_str(
                                        msg.content.trim().lines().next().unwrap_or(msg.content.trim()),
                                        180,
                                    );
                                }
                                Err(err) => {
                                    if was_active {
                                        msg.error = Some(err.clone());
                                        if msg.content.is_empty() {
                                            msg.content = format!("Erro ao executar tarefa agendada: {}", err);
                                        }
                                    }
                                }
                            }
                            final_msg_opt = Some(msg.clone());
                        }
                        conv.updated_at = finished_secs;
                        Self::save_conversation(&base_dir, conv);
                    }

                    if !was_active {
                        ("stopped".to_string(), summary, None, t_in, t_out, final_msg_opt)
                    } else {
                        match &result {
                            Ok(_) => ("ok".to_string(), summary, None, t_in, t_out, final_msg_opt),
                            Err(e) => ("error".to_string(), summary, Some(e.clone()), t_in, t_out, final_msg_opt),
                        }
                    }
                };

                // Rotina de agente: resultado vai para a DM; "nada a dizer" não vira mensagem nem conversa.
                let answer = final_msg.as_ref().map(|m| m.content.clone()).unwrap_or_default();
                let mute = aid.is_some() && status_str == "ok" && autonomy::is_silent(&answer);
                // Deixou cartão para aprovar: o usuário precisa saber, mesmo que o agente não tenha dito nada.
                let cards = if mute { guard::waiting(&base_dir, &conv_id) } else { 0 };
                let silent = mute && cards == 0;
                let answer = if cards > 0 { "Deixei uma ação pronta, só falta o seu ok.".to_string() } else { answer };
                let redo = was_active && matches!(after, autonomy::After::Again(..));
                let summary_str = if silent { "Sem novidades".to_string() } else { summary_str };
                let rec = scheduler::ScheduledRunRecord {
                    id: new_id("run"),
                    started_at: started_secs,
                    finished_at: finished_secs,
                    duration_ms: elapsed,
                    status: status_str.clone(),
                    trigger: trigger_str.clone(),
                    conv_id: conv_id.clone(),
                    summary: summary_str.clone(),
                    error: err_opt.clone(),
                    provider: acc.provider.clone(),
                    model: chosen_model.clone(),
                    tokens_in,
                    tokens_out,
                };

                let mut notify_flag = task.notify_on_done;
                let mut task_name_cur = task.name.clone();
                if let Some(t) = st.schedules.iter_mut().find(|x| x.id == task_id) {
                    notify_flag = t.notify_on_done;
                    task_name_cur = t.name.clone();
                    t.last_run_at = Some(finished_secs);
                    t.last_status = status_str.clone();
                    t.last_error = err_opt.clone();
                    t.last_conv_id = Some(conv_id.clone());
                    t.run_count += 1;
                    t.runs.insert(0, rec);
                    t.runs.truncate(scheduler::MAX_RUN_HISTORY);
                }
                scheduler::save_schedules(&base_dir, &st.schedules);
                let (ctx_used, ctx_window) = st.conversations.get(&conv_id)
                    .map(|c| (c.ctx_used, c.ctx_window)).unwrap_or_default();
                let conv_list = Self::summaries_locked(&st);
                Self::emit_schedules_cb(&emit, &st);
                drop(st);

                Self::emit_ev_cb(
                    &emit,
                    "turnDone",
                    json!({
                        "convId": conv_id,
                        "msg": final_msg,
                        "ctxUsed": ctx_used,
                        "ctxWindow": ctx_window,
                        "error": err_opt,
                    }),
                );
                Self::emit_ev_cb(&emit, "conversations", json!({ "conversations": conv_list }));
                Self::emit_ev_cb(
                    &emit,
                    "scheduleRunDone",
                    json!({
                        "taskId": task_id,
                        "taskName": task_name_cur,
                        "convId": conv_id,
                        "status": status_str,
                        "summary": summary_str,
                        "error": err_opt,
                        "durationMs": elapsed,
                        "agentId": agent_id,
                        "silent": silent,
                        "notify": notify_flag && !redo,
                    }),
                );
                if redo {
                    if let autonomy::After::Again(t, o) = after { Self::execute_task(client, *t, &trigger_str, o); }
                    Self::refresh_quota_worker(state.clone(), base_dir, emit, acc.id, true);
                    return;
                }
                if status_str == "ok" {client.drain_next(&conv_id);}
                if aid.is_some() && status_str != "stopped" {
                    let review = match after { autonomy::After::Deliver(r) => r, _ => None };
                    let text = match &err_opt {
                        Some(e) => format!("Tentei rodar **{}**, mas falhou: {}", task_name_cur, e),
                        None => answer,
                    };
                    client.finish_agent_run(&agent_id, &conv_id, &task, &trigger_str, origin, text, silent,
                        err_opt.is_some(), review, final_msg.as_ref(), notify_flag);
                }
            }

            Self::refresh_quota_worker(state, base_dir, emit, acc.id, true);
        });
    }

    // ───────────────────────────── agentes especializados (equipe) ─────────────────────────────

    fn parse_str_vec(v: &Value, key: &str) -> Vec<String> {
        v[key]
            .as_array()
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn op_create_agent(&self, v: &Value) {
        let name = v["name"].as_str().unwrap_or("").trim().to_string();
        if name.is_empty() {
            self.emit_ev("error", json!({ "msg": "Dê um nome ao agente." }));
            return;
        }
        let now = now_secs();
        let created_agent = {
            let Ok(mut st) = self.state.lock() else { return };
            let is_first = st.agents.is_empty();
            let want_right_hand = if is_first {
                true
            } else {
                v["isRightHand"].as_bool().unwrap_or(false)
            };

            let req_acc = v["accountId"].as_str().unwrap_or("").trim();
            let acc_opt = if !req_acc.is_empty() {
                st.accounts.iter().find(|a| a.id == req_acc).cloned()
            } else {
                st.accounts.iter().find(|a| a.status == "connected").cloned()
            };
            let (account_id, provider, default_model) = match acc_opt {
                Some(a) => (
                    a.id.clone(),
                    a.provider.clone(),
                    a.models.first().map(|m| m.id.clone()).unwrap_or_default(),
                ),
                None => (String::new(), String::new(), String::new()),
            };
            let req_model = v["model"].as_str().unwrap_or("").trim();
            let model = if !req_model.is_empty() {
                req_model.to_string()
            } else {
                default_model
            };

            if want_right_hand {
                for a in &mut st.agents {
                    a.is_right_hand = false;
                }
            }

            let caps_v = &v["capabilities"];
            let default_caps = if want_right_hand {
                agents::AgentCapabilities::right_hand_defaults()
            } else {
                agents::AgentCapabilities::default()
            };
            let capabilities = agents::AgentCapabilities {
                can_self_config: caps_v["canSelfConfig"].as_bool().unwrap_or(default_caps.can_self_config),
                can_edit_soul: caps_v["canEditSoul"].as_bool().unwrap_or(default_caps.can_edit_soul),
                can_manage_team: caps_v["canManageTeam"].as_bool().unwrap_or(default_caps.can_manage_team),
                can_consult_team: caps_v["canConsultTeam"].as_bool().unwrap_or(default_caps.can_consult_team),
                can_write_team_memory: caps_v["canWriteTeamMemory"].as_bool().unwrap_or(default_caps.can_write_team_memory),
            };

            let project_ids = Self::parse_str_vec(v, "projectIds");
            let extra_folders = Self::parse_str_vec(v, "extraFolders");
            let perm_mode = if v["permMode"].as_str() == Some("readonly") {
                "readonly".to_string()
            } else {
                "agent".to_string()
            };
            let effort = v["effort"].as_str().unwrap_or("medium").trim().to_string();

            let dm_conv_id = new_id("conv");
            let agent = agents::AiAgent {
                id: new_id("agent"),
                name: name.clone(),
                role: v["role"].as_str().unwrap_or(if want_right_hand { "Braço Direito" } else { "Especialista" }).trim().to_string(),
                tagline: v["tagline"].as_str().unwrap_or("").trim().to_string(),
                icon: v["icon"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or(if want_right_hand { "crown" } else { "bot" }).trim().to_string(),
                color: v["color"].as_str().unwrap_or(if want_right_hand { "#eab308" } else { "#3b82f6" }).trim().to_string(),
                avatar_data: v["avatarData"].as_str().unwrap_or("").trim().to_string(),
                is_right_hand: want_right_hand,
                account_id: account_id.clone(),
                provider: provider.clone(),
                model: model.clone(),
                effort: effort.clone(),
                soul: v["soul"].as_str().unwrap_or("").trim().to_string(),
                skills: Vec::new(),
                project_ids: project_ids.clone(),
                home_project_id: v["homeProjectId"].as_str().filter(|id| st.projects.iter().any(|p| p.id == *id)).unwrap_or("").to_string(),
                extra_folders: extra_folders.clone(),
                perm_mode: perm_mode.clone(),
                allowed_apps: Self::parse_str_vec(v, "allowedApps"),
                capabilities,
                dm_conv_id: dm_conv_id.clone(),
                memory_enabled: v["memoryEnabled"].as_bool().unwrap_or(true),
                pinned: false,
                created_at: now,
                updated_at: now,
                last_active_at: now,
                dm_unread: 0,
            };

            // Cria conversa de DM privada imediatamente, já na pasta em que o agente trabalha
            let work_dir = agents::work_dir(&self.base_dir, &agent, &st.projects);

            let dm_conv = AiConversation {
                id: dm_conv_id.clone(),
                title: agent.name.clone(),
                title_pending: Some(false),
                project_id: String::new(),
                agent_id: agent.id.clone(),
                account_id,
                provider,
                model,
                cwd: work_dir,
                perm_mode,
                effort,
                cli_tab_contract: 0,
                cli_session_id: String::new(),
                cli_session_account_id: String::new(),
                cli_session_cwd: String::new(),
                ctx_used: 0,
                ctx_window: 0,
                pinned: false,
                created_at: now,
                updated_at: now,
                parent_id: String::new(),
                messages: Vec::new(), queue: Vec::new(),
            };
            Self::save_conversation(&self.base_dir, &dm_conv);
            st.conversations.insert(dm_conv_id, dm_conv);

            agents::sync_agent_markdown_files(&self.base_dir, &agent);
            st.agents.push(agent.clone());
            agents::sort_agents(&mut st.agents);
            agents::save_agents(&self.base_dir, &st.agents);
            Self::emit_agents_cb(&self.emit, &self.base_dir, &st);
            agent
        };

        self.emit_ev(
            "agentCreated",
            json!({ "agentId": created_agent.id, "agent": created_agent }),
        );
    }

    fn op_update_agent(&self, v: &Value) {
        let id = v["agentId"].as_str().unwrap_or("").trim();
        if id.is_empty() {
            return;
        }
        let now = now_secs();
        let updated_opt = {
            let Ok(mut st) = self.state.lock() else { return };
            let want_rh = v["isRightHand"].as_bool();
            if want_rh == Some(true) {
                for a in &mut st.agents {
                    a.is_right_hand = a.id == id;
                    if a.id == id {
                        a.capabilities.can_manage_team = true;
                        a.capabilities.can_write_team_memory = true;
                    }
                }
            }

            let acc_lookup: HashMap<String, String> = st
                .accounts
                .iter()
                .map(|a| (a.id.clone(), a.provider.clone()))
                .collect();

            let Some(pos) = st.agents.iter().position(|a| a.id == id) else {
                return;
            };
            let mut model_changed = false;
            {
                let a = &mut st.agents[pos];
                if let Some(n) = v["name"].as_str() {
                    if !n.trim().is_empty() {
                        a.name = n.trim().to_string();
                    }
                }
                if let Some(r) = v["role"].as_str() { a.role = r.trim().to_string(); }
                if let Some(tg) = v["tagline"].as_str() { a.tagline = tg.trim().to_string(); }
                if let Some(ic) = v["icon"].as_str() {
                    if !ic.trim().is_empty() { a.icon = ic.trim().to_string(); }
                }
                if let Some(c) = v["color"].as_str() { a.color = c.trim().to_string(); }
                if let Some(av) = v["avatarData"].as_str() { a.avatar_data = av.trim().to_string(); }
                if let Some(s) = v["soul"].as_str() { a.soul = s.trim().to_string(); }
                if let Some(aid) = v["accountId"].as_str() {
                    if a.account_id != aid {
                        a.account_id = aid.to_string();
                        if let Some(p) = acc_lookup.get(aid) {
                            a.provider = p.clone();
                        }
                        model_changed = true;
                    }
                }
                if let Some(m) = v["model"].as_str() {
                    if !m.trim().is_empty() && a.model != m.trim() {
                        a.model = m.trim().to_string();
                        model_changed = true;
                    }
                }
                if let Some(ef) = v["effort"].as_str() {
                    if !ef.trim().is_empty() { a.effort = ef.trim().to_string(); }
                }
                if let Some(pm) = v["permMode"].as_str() {
                    a.perm_mode = if pm == "readonly" { "readonly".into() } else { "agent".into() };
                }
                if v.get("projectIds").is_some() {
                    a.project_ids = Self::parse_str_vec(v, "projectIds");
                }
                if v.get("extraFolders").is_some() {
                    a.extra_folders = Self::parse_str_vec(v, "extraFolders");
                }
                if let Some(me) = v["memoryEnabled"].as_bool() { a.memory_enabled = me; }
                if let Some(pin) = v["pinned"].as_bool() { a.pinned = pin; }
                if let Some(caps) = v.get("capabilities").filter(|c| c.is_object()) {
                    if let Some(b) = caps["canSelfConfig"].as_bool() { a.capabilities.can_self_config = b; }
                    if let Some(b) = caps["canEditSoul"].as_bool() { a.capabilities.can_edit_soul = b; }
                    if let Some(b) = caps["canManageTeam"].as_bool() { a.capabilities.can_manage_team = b; }
                    if let Some(b) = caps["canConsultTeam"].as_bool() { a.capabilities.can_consult_team = b; }
                    if let Some(b) = caps["canWriteTeamMemory"].as_bool() { a.capabilities.can_write_team_memory = b; }
                }
                a.updated_at = now;
                agents::sync_agent_markdown_files(&self.base_dir, a);
            }

            if let Some(home) = v["homeProjectId"].as_str().filter(|h| *h != st.agents[pos].home_project_id) {
                if Self::set_home_locked(&self.base_dir, &mut st, id, home) {
                    self.announce_home(id);
                }
            }
            let ag_clone = st.agents[pos].clone();
            if let Some(conv) = st.conversations.get_mut(&ag_clone.dm_conv_id) {
                conv.title = ag_clone.name.clone();
                conv.account_id = ag_clone.account_id.clone();
                conv.provider = ag_clone.provider.clone();
                conv.model = ag_clone.model.clone();
                conv.effort = ag_clone.effort.clone();
                conv.perm_mode = ag_clone.perm_mode.clone();
                if model_changed {
                    conv.cli_session_id.clear();
                    conv.cli_session_account_id.clear();
                    conv.ctx_used = 0;
                }
                Self::save_conversation(&self.base_dir, conv);
            }

            agents::sort_agents(&mut st.agents);
            agents::save_agents(&self.base_dir, &st.agents);
            Self::emit_agents_cb(&self.emit, &self.base_dir, &st);
            Some(ag_clone)
        };

        if let Some(ag) = updated_opt {
            self.emit_ev("agentUpdated", json!({ "agentId": ag.id, "agent": ag }));
        }
    }

    fn op_delete_agent(&self, id: &str) {
        if id.is_empty() {
            return;
        }
        if let Ok(mut st) = self.state.lock() {
            let Some(pos) = st.agents.iter().position(|a| a.id == id) else {
                return;
            };
            let removed = st.agents.remove(pos);
            if !removed.dm_conv_id.is_empty() {
                if let Some(pid) = st.active_runs.remove(&removed.dm_conv_id) {
                    kill_process_tree(pid);
                }
                st.live.remove(&removed.dm_conv_id);
                st.questions.end(&removed.dm_conv_id, &self.emit);
                st.conversations.remove(&removed.dm_conv_id);
                Self::delete_conversation_file(&self.base_dir, &removed.dm_conv_id);
            }
            agents::delete_agent_files(&self.base_dir, &removed.id);
            // Se o Braço Direito foi removido e restaram outros agentes, promove o próximo
            if removed.is_right_hand && !st.agents.is_empty() {
                st.agents[0].is_right_hand = true;
                st.agents[0].capabilities.can_manage_team = true;
                st.agents[0].capabilities.can_write_team_memory = true;
            }
            agents::sort_agents(&mut st.agents);
            agents::save_agents(&self.base_dir, &st.agents);
            Self::emit_agents_cb(&self.emit, &self.base_dir, &st);
            let list = Self::summaries_locked(&st);
            drop(st);
            self.emit_ev("conversations", json!({ "conversations": list }));
        }
    }

    fn op_open_agent_dm(&self, id: &str) {
        if id.is_empty() {
            return;
        }
        if let Ok(mut st) = self.state.lock() {
            let Some(pos) = st.agents.iter().position(|a| a.id == id) else {
                return;
            };
            if st.agents[pos].dm_unread > 0 {
                st.agents[pos].dm_unread = 0;
                agents::save_agents(&self.base_dir, &st.agents);
                Self::emit_agents_cb(&self.emit, &self.base_dir, &st);
            }
            let cid = Self::ensure_dm_locked(&self.base_dir, &mut st, pos);
            let conv = st.conversations.get(&cid).cloned().unwrap();
            let running = st.active_runs.contains_key(&cid);
            drop(st);
            self.emit_ev("convDetail", json!({ "conv": conv, "running": running }));
        }
    }

    fn op_clear_agent_dm(&self, id: &str) {
        if id.is_empty() {
            return;
        }
        if let Ok(mut st) = self.state.lock() {
            let Some(ag) = st.agents.iter().find(|a| a.id == id).cloned() else {
                return;
            };
            let cid = ag.dm_conv_id.clone();
            if let Some(pid) = st.active_runs.remove(&cid) {
                kill_process_tree(pid);
            }
            st.live.remove(&cid);
            st.questions.end(&cid, &self.emit);
            if let Some(conv) = st.conversations.get_mut(&cid) {
                conv.queue.clear();
                turns::snapshot(conv, &self.emit);
                conv.messages.clear();
                conv.cli_session_id.clear();
                conv.cli_session_account_id.clear();
                conv.ctx_used = 0;
                conv.updated_at = now_secs();
                Self::save_conversation(&self.base_dir, conv);
                let conv_clone = conv.clone();
                Self::emit_agents_cb(&self.emit, &self.base_dir, &st);
                drop(st);
                self.emit_ev("convDetail", json!({ "conv": conv_clone, "running": false }));
            }
        }
    }

    fn op_get_agent_brain(&self, id: &str) {
        if id.is_empty() {
            return;
        }
        let agent_opt = self
            .state
            .lock()
            .ok()
            .and_then(|st| st.agents.iter().find(|a| a.id == id).cloned());
        let Some(agent) = agent_opt else { return };
        let memories = brain::memories(&self.base_dir, &agent.id);
        let team_memories = brain::memories(&self.base_dir, brain::TEAM);
        let inbox = agents::load_inbox(&self.base_dir, &agent.id);
        self.emit_ev(
            "agentBrain",
            json!({
                "agentId": agent.id,
                "agent": agent,
                "memories": memories,
                "teamMemories": team_memories,
                "inbox": inbox,
            }),
        );
    }

    fn op_add_agent_memory(&self, v: &Value) {
        let id = v["agentId"].as_str().unwrap_or("").trim();
        let content = v["content"].as_str().unwrap_or("").trim();
        if content.is_empty() {
            return;
        }
        let cat = v["category"].as_str().unwrap_or("fact");
        let imp = v["importance"].as_u64().unwrap_or(3).clamp(1, 5) as u8;
        let pinned = v["pinned"].as_bool().unwrap_or(false);
        let scope = v["scope"].as_str().unwrap_or("personal");
        let tags = Self::parse_str_vec(v, "tags");

        let owner = if scope == "team" { brain::TEAM } else { id };
        if !owner.is_empty() {
            brain::remember(&self.base_dir, brain::New { owner, text: content, category: cat, importance: imp, pinned, tags, source: "user", author: "Você", trust: 4,
                origin: String::new(), due: truncate_str(v["due"].as_str().unwrap_or("").trim(), 160), replaces: v["replaces"].as_str().unwrap_or("").trim() });
        }
        self.emit_agents();
        if !id.is_empty() {
            self.op_get_agent_brain(id);
        }
    }

    fn op_delete_agent_memory(&self, v: &Value) {
        let id = v["agentId"].as_str().unwrap_or("").trim();
        let mem_id = v["memoryId"].as_str().unwrap_or("").trim();
        let scope = v["scope"].as_str().unwrap_or("personal");
        if mem_id.is_empty() {
            return;
        }
        let owner = if scope == "team" { brain::TEAM } else { id };
        if !owner.is_empty() {
            brain::edit(&self.base_dir, owner, |list| list.retain(|m| m.id != mem_id));
        }
        self.emit_agents();
        if !id.is_empty() {
            self.op_get_agent_brain(id);
        }
    }

    fn op_toggle_pin_agent_memory(&self, v: &Value) {
        let id = v["agentId"].as_str().unwrap_or("").trim();
        let mem_id = v["memoryId"].as_str().unwrap_or("").trim();
        let scope = v["scope"].as_str().unwrap_or("personal");
        if mem_id.is_empty() {
            return;
        }
        let owner = if scope == "team" { brain::TEAM } else { id };
        if !owner.is_empty() {
            brain::edit(&self.base_dir, owner, |list| if let Some(m) = list.iter_mut().find(|x| x.id == mem_id) { m.pinned = !m.pinned; });
        }
        if !id.is_empty() {
            self.op_get_agent_brain(id);
        }
    }

    fn op_update_agent_soul(&self, v: &Value) {
        let id = v["agentId"].as_str().unwrap_or("").trim();
        let soul = v["soul"].as_str().unwrap_or("").trim().to_string();
        if id.is_empty() {
            return;
        }
        if let Ok(mut st) = self.state.lock() {
            if let Some(a) = st.agents.iter_mut().find(|x| x.id == id) {
                a.soul = soul;
                a.updated_at = now_secs();
                agents::sync_agent_markdown_files(&self.base_dir, a);
                agents::save_agents(&self.base_dir, &st.agents);
                Self::emit_agents_cb(&self.emit, &self.base_dir, &st);
            }
        }
        self.op_get_agent_brain(id);
    }

    fn op_add_agent_skill(&self, v: &Value) {
        let id = v["agentId"].as_str().unwrap_or("").trim();
        let name = v["name"].as_str().unwrap_or("").trim();
        let trigger = v["trigger"].as_str().unwrap_or("").trim();
        let instructions = v["instructions"].as_str().unwrap_or("").trim();
        if id.is_empty() || name.is_empty() || instructions.is_empty() {
            return;
        }
        let now = now_secs();
        if let Ok(mut st) = self.state.lock() {
            if let Some(a) = st.agents.iter_mut().find(|x| x.id == id) {
                a.skills.push(agents::AgentSkill {
                    id: new_id("sk"),
                    name: name.to_string(),
                    trigger: trigger.to_string(),
                    instructions: instructions.to_string(),
                    created_at: now,
                    updated_at: now,
                });
                a.updated_at = now;
                agents::sync_agent_markdown_files(&self.base_dir, a);
                agents::save_agents(&self.base_dir, &st.agents);
                Self::emit_agents_cb(&self.emit, &self.base_dir, &st);
            }
        }
        self.op_get_agent_brain(id);
    }

    fn op_delete_agent_skill(&self, v: &Value) {
        let id = v["agentId"].as_str().unwrap_or("").trim();
        let skill_id = v["skillId"].as_str().unwrap_or("").trim();
        if id.is_empty() || skill_id.is_empty() {
            return;
        }
        if let Ok(mut st) = self.state.lock() {
            if let Some(a) = st.agents.iter_mut().find(|x| x.id == id) {
                a.skills.retain(|s| s.id != skill_id);
                a.updated_at = now_secs();
                agents::sync_agent_markdown_files(&self.base_dir, a);
                agents::save_agents(&self.base_dir, &st.agents);
                Self::emit_agents_cb(&self.emit, &self.base_dir, &st);
            }
        }
        self.op_get_agent_brain(id);
    }

    // ───────────────────────────── execução Claude Code ─────────────────────────────

    #[allow(clippy::too_many_arguments)]
    /// Pastas onde procurar skills de projeto para uma conversa (mesma regra do envio:
    /// agente → pasta de trabalho dele + projetos/pastas extras; projeto → pastas dele; senão o cwd).
    fn project_skill_folders_locked(
        base_dir: &Path,
        st: &InnerState,
        conv_id: &str,
        project_id: &str,
        agent_id: &str,
        cwd: &str,
    ) -> Vec<String> {
        let conv = st.conversations.get(conv_id);
        let eff_agent = if !agent_id.is_empty() {
            agent_id.to_string()
        } else {
            conv.map(|c| c.agent_id.clone()).unwrap_or_default()
        };
        let eff_project = if !project_id.is_empty() {
            project_id.to_string()
        } else {
            conv.map(|c| c.project_id.clone()).unwrap_or_default()
        };
        let mut out: Vec<String> = Vec::new();
        let push = |f: &str, out: &mut Vec<String>| {
            if !f.trim().is_empty() && !out.iter().any(|x| x.eq_ignore_ascii_case(f)) {
                out.push(f.to_string());
            }
        };
        if let Some(ag) = st.agents.iter().find(|a| !eff_agent.is_empty() && a.id == eff_agent) {
            for f in agents::work_folders(base_dir, ag, &st.projects) {
                push(&f, &mut out);
            }
        } else if let Some(p) = st.projects.iter().find(|p| !eff_project.is_empty() && p.id == eff_project) {
            for f in &p.folders {
                push(f, &mut out);
            }
        } else if !cwd.trim().is_empty() {
            push(cwd, &mut out);
        } else if let Some(c) = conv {
            push(&c.cwd, &mut out);
        }
        out
    }

    fn op_list_project_skills(&self, conv_id: String, project_id: String, agent_id: String, cwd: String) {
        let folders = match self.state.lock() {
            Ok(st) => Self::project_skill_folders_locked(&self.base_dir, &st, &conv_id, &project_id, &agent_id, &cwd),
            Err(_) => return,
        };
        let emit = self.emit.clone();
        // Varredura de disco fora da thread de comandos
        std::thread::spawn(move || {
            let list: Vec<Value> = skills::detect_project_skills(&folders)
                .into_iter()
                .map(|s| {
                    json!({
                        "slug": s.slug,
                        "name": s.name,
                        "description": s.description,
                        "path": s.path,
                        "displayPath": s.display_path,
                        "location": s.source_label,
                    })
                })
                .collect();
            Self::emit_ev_cb(
                &emit,
                "projectSkills",
                json!({ "convId": conv_id, "projectId": project_id, "agentId": agent_id, "cwd": cwd, "skills": list }),
            );
        });
    }

    /// Teto efetivo de contexto desta conversa: o definido na assinatura, preso à janela
    /// real do modelo quando conhecida. 0 = sem teto do usuário (vale o padrão da CLI).
    fn effective_ctx_limit_for(state: &Arc<Mutex<InnerState>>, conv_id: &str, acc: &AiAccount) -> u64 {
        let window = state
            .lock()
            .ok()
            .and_then(|st| st.conversations.get(conv_id).map(|c| c.ctx_window))
            .unwrap_or(0);
        effective_ctx_limit(acc.ctx_limit, window)
    }

    fn emit_ctx_cb(emit: &EventCallback, conv_id: &str, used: u64, window: u64, limit: u64) {
        Self::emit_ev_cb(
            emit,
            "turnCtx",
            json!({ "convId": conv_id, "used": used, "window": window, "limit": limit }),
        );
    }

    /// Compacta uma sessão do Claude Code (`/compact`) antes do turno, quando a conversa
    /// passou do teto da assinatura. Devolve o id de sessão a usar em seguida.
    /// Err("stopped") se o usuário clicou em Parar durante a compactação.
    fn compact_claude_session(
        state: &Arc<Mutex<InnerState>>,
        base_dir: &Path,
        emit: &EventCallback,
        conv_id: &str,
        acc: &AiAccount,
        model: &str,
        cwd: &str,
        session_id: &str,
        pre_tokens: u64,
    ) -> Result<String, String> {
        let bin = find_cli("claude").ok_or_else(|| "Claude Code CLI não encontrado neste PC.".to_string())?;
        let profile_dir = Self::profile_dir_for(base_dir, acc);
        Self::emit_ev_cb(
            emit,
            "turnCompacting",
            json!({ "convId": conv_id, "preTokens": pre_tokens }),
        );
        let mut cmd = build_cli_cmd(&bin);
        cmd.args([
            "-p",
            "/compact",
            "--output-format",
            "stream-json",
            "--verbose",
            "--strict-mcp-config",
            "--model",
            model,
            "--resume",
            session_id,
        ]);
        if Path::new(cwd).is_dir() {
            cmd.current_dir(cwd);
        }
        cmd.env("CLAUDE_CONFIG_DIR", &profile_dir)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd.spawn().map_err(|e| format!("Falha ao compactar: {}", e))?;
        let pid = child.id();
        if let Ok(mut st) = state.lock() {
            st.active_runs.insert(conv_id.to_string(), pid);
        }
        let mut new_sid = session_id.to_string();
        let mut compacted = false;
        let mut err_msg: Option<String> = None;
        if let Some(stdout) = child.stdout.take() {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                let t = line.trim();
                if !t.starts_with('{') {
                    continue;
                }
                let Ok(ev) = serde_json::from_str::<Value>(t) else { continue };
                if let Some(sid) = ev["session_id"].as_str().filter(|s| !s.is_empty()) {
                    new_sid = sid.to_string();
                }
                match ev["type"].as_str().unwrap_or("") {
                    "system" if ev["subtype"].as_str() == Some("compact_boundary") => compacted = true,
                    "result" if ev["is_error"].as_bool().unwrap_or(false) => {
                        err_msg = Some(ev["result"].as_str().unwrap_or("falha na compactação").to_string());
                    }
                    _ => {}
                }
            }
        }
        let status = child.wait();
        let stopped = state
            .lock()
            .map(|st| st.active_runs.get(conv_id) != Some(&pid))
            .unwrap_or(false);
        if stopped {
            return Err("stopped".into());
        }
        // Um exit code 0 isolado não comprova que a janela mudou.
        let ok = compacted && err_msg.is_none() && status.is_ok_and(|s| s.success());
        Self::emit_ev_cb(
            emit,
            "turnCompacted",
            json!({ "convId": conv_id, "preTokens": pre_tokens, "auto": false, "ok": ok, "error": err_msg }),
        );
        if ok {
            Ok(new_sid)
        } else {
            Err(err_msg.unwrap_or_else(|| "a CLI não confirmou a compactação".into()))
        }
    }

    fn run_claude_turn(
        state: &Arc<Mutex<InnerState>>,
        base_dir: &Path,
        emit: &EventCallback,
        mcp: &mcp::McpManager,
        conv_id: &str,
        msg_id: &str,
        acc: &AiAccount,
        model: &str,
        cwd: &str,
        extra_dirs: &[String],
        perm_mode: &str,
        effort: &str,
        resume_id: Option<&str>,
        prompt: &str,
        attachments: &[AiAttachment],
        agent_id: Option<&str>,
        agent_sys: Option<&str>,
    ) -> Result<TurnOutcome, String> {
        let bin = find_cli("claude")
            .ok_or_else(|| "Claude Code CLI não encontrado neste PC.".to_string())?;
        let profile_dir = Self::profile_dir_for(base_dir, acc);
        let turn_started_secs = now_secs();

        let resolved = resolve_effort_for_model(acc, model, effort);
        // Skills invocadas via /slug entram na mensagem do turno (não no system prompt),
        // para o system prompt ficar idêntico entre turnos e o cache do Claude valer.
        let (skills_stable, skills_invoked) = skills::render_prompt_parts(base_dir, agent_id, context::current_request(prompt));
        let prompt_owned = with_turn_skills(prompt, &skills_invoked);
        let prompt: &str = &prompt_owned;
        let stream_json_stdin = media::build_claude_stream_json_input(prompt, attachments);
        let ctx_limit = Self::effective_ctx_limit_for(state, conv_id, acc);

        let mut cmd = build_cli_cmd(&bin);
        cmd.args([
            "-p",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            "--strict-mcp-config",
            "--model",
            model,
        ]);
        let channel = state.lock().ok().and_then(|st| st.questions.channel(conv_id, msg_id));
        if channel.is_some() || stream_json_stdin.is_some() {
            cmd.args(["--input-format", "stream-json"]);
        }
        if channel.is_some() { cmd.arg("--replay-user-messages"); }
        let mcp_cfg = mcp.build_claude_mcp_config_for(agent_id, Some(conv_id), channel.as_deref());
        if let Some(ref path) = mcp_cfg {
            cmd.arg("--mcp-config").arg(&path.0);
            if channel.is_some() {
                cmd.env("MCP_TOOL_TIMEOUT", "86400000");
            }
        }
        if let Some(ref eff) = resolved {
            cmd.args(["--effort", eff]);
        }

        // Pastas secundárias do projeto via flag nativa --add-dir (sem bloat de contexto)
        for d in extra_dirs {
            if Path::new(d).is_dir() {
                cmd.args(["--add-dir", d]);
            }
        }

        // Claude lê CLAUDE.md nativamente; se a pasta do projeto tiver apenas AGENTS.md,
        // avisa em 1 linha leve. Fica em TODO turno: o system prompt precisa ser estável
        // entre turnos, senão o cache de prompt é invalidado e a conversa inteira é reprocessada.
        let mut sys = instructions::render(base_dir, &mcp.apps_summary(), cwd, "Claude Code").unwrap_or_default();
        if channel.is_some() && mcp_cfg.is_some() { sys.push_str(&questions::instructions(state, conv_id)); }
        sys.push_str(&skills_stable);
        if let Some(asys) = agent_sys.filter(|s| !s.trim().is_empty()) {
            sys.push_str(asys);
        }
        if Path::new(cwd).is_dir() {
            let cwd_path = Path::new(cwd);
            if cwd_path.join("AGENTS.md").is_file() && !cwd_path.join("CLAUDE.md").is_file() {
                sys.push_str("\n\nThis project defines guidelines in AGENTS.md in the working directory; read it when relevant to the task.");
            }
        }
        // Instruções do Solas valem em todo turno (inclusive --resume), sempre atualizadas
        let _sys_file = if sys.trim().is_empty() { None } else {
            let file = PromptFile::new(base_dir, sys.trim())
                .map_err(|e| format!("Falha ao preparar as instruções do Claude: {}", e))?;
            cmd.arg("--append-system-prompt-file").arg(&file.0);
            Some(file)
        };

        match perm_mode {
            "readonly" => {
                cmd.args(["--permission-mode", "plan"]);
            }
            _ => {
                cmd.args(["--dangerously-skip-permissions"]);
            }
        }

        if let Some(sid) = resume_id {
            if !sid.is_empty() {
                cmd.args(["--resume", sid]);
            }
        }

        if Path::new(cwd).is_dir() {
            cmd.current_dir(cwd);
        }
        cmd.env("CLAUDE_CONFIG_DIR", &profile_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Teto de contexto da assinatura: a própria CLI auto-compacta ao se aproximar dele
        // (inclusive no meio de um turno longo com muitas ferramentas).
        if ctx_limit > 0 {
            cmd.env("CLAUDE_CODE_AUTO_COMPACT_WINDOW", ctx_limit.to_string());
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Falha ao iniciar claude: {}", e))?;

        turns::bind_pid(state, conv_id, msg_id, &mut child)?;

        if let Some(mut stdin) = child.stdin.take() {
            let sent = if let Some(ref ndjson) = stream_json_stdin {
                stdin.write_all(ndjson.as_bytes())
            } else if channel.is_some() {
                writeln!(stdin, "{}", json!({"type":"user","message":{"role":"user","content":prompt}}))
            } else {
                stdin.write_all(prompt.as_bytes())
            };
            if channel.is_some() && sent.is_ok() {
                turns::register(state, base_dir, emit, conv_id, turns::Live {
                    msg: msg_id.into(), input: Arc::new(Mutex::new(stdin)), codex: None,
                });
            }
        }

        let stderr_buf = Arc::new(Mutex::new(String::new()));
        let t_err = child.stderr.take().map(|s| {
            let buf = stderr_buf.clone();
            std::thread::spawn(move || {
                let r = BufReader::new(s);
                for line in r.lines().map_while(Result::ok) {
                    if let Ok(mut b) = buf.lock() {
                        if b.len() < 4000 {
                            b.push_str(&strip_ansi(&line));
                            b.push('\n');
                        }
                    }
                }
            })
        });

        let mut outcome = TurnOutcome::default();
        let mut ctx_in: u64 = 0;
        let mut streamed_text = String::new();
        let mut streamed_thinking = String::new();
        let mut last_promoted = String::new();
        let mut image_tool_origins: HashMap<String, String> = HashMap::new();

        let promote_to_thinking = |text: &mut String, thinking: &mut String, last_p: &mut String| {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                text.clear();
                return;
            }
            if !thinking.is_empty() {
                thinking.push_str("\n\n");
            }
            thinking.push_str(trimmed);
            *last_p = trimmed.to_string();
            text.clear();
            Self::emit_ev_cb(
                emit,
                "turnPromoteThinking",
                json!({ "convId": conv_id, "msgId": msg_id }),
            );
        };

        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                let t = line.trim();
                if t.is_empty() || !t.starts_with('{') {
                    continue;
                }
                let Ok(ev) = serde_json::from_str::<Value>(t) else {
                    continue;
                };
                let ty = ev["type"].as_str().unwrap_or("");
                match ty {
                    "system" => {
                        if let Some(sid) = ev["session_id"].as_str() {
                            outcome.session_id = sid.to_string();
                        }
                        if ev["parent_tool_use_id"].is_null() && ev["subtype"].as_str() == Some("compact_boundary") {
                            // Auto-compactação da CLI: a janela foi resumida; a próxima chamada mede de novo.
                            ctx_in = 0;
                            outcome.ctx_used = 0;
                            Self::emit_ev_cb(
                                emit,
                                "turnCompacted",
                                json!({
                                    "convId": conv_id,
                                    "preTokens": ev["compact_metadata"]["pre_tokens"].as_u64().unwrap_or(0),
                                    "auto": true,
                                }),
                            );
                        }
                    }
                    "stream_event" => {
                        let inner = &ev["event"];
                        let ity = inner["type"].as_str().unwrap_or("");
                        // Ocupação real da janela = entrada da ÚLTIMA chamada do agente principal
                        // (subagentes têm janela própria e ficam de fora).
                        let main_agent = ev["parent_tool_use_id"].is_null();
                        if main_agent && ity == "message_start" {
                            let u = claude_usage_in(&inner["message"]["usage"]);
                            if u > 0 {
                                ctx_in = u;
                                outcome.ctx_used = u;
                                Self::emit_ctx_cb(emit, conv_id, outcome.ctx_used, outcome.ctx_window, ctx_limit);
                            }
                        } else if main_agent && ity == "message_delta" {
                            let out = inner["usage"]["output_tokens"].as_u64().unwrap_or(0);
                            if ctx_in > 0 {
                                outcome.ctx_used = ctx_in + out;
                                Self::emit_ctx_cb(emit, conv_id, outcome.ctx_used, outcome.ctx_window, ctx_limit);
                            }
                        }
                        if ity == "content_block_delta" {
                            let delta = &inner["delta"];
                            let dty = delta["type"].as_str().unwrap_or("");
                            if dty == "text_delta" {
                                if let Some(txt) = delta["text"].as_str() {
                                    streamed_text.push_str(txt);
                                    Self::emit_ev_cb(
                                        emit,
                                        "turnDelta",
                                        json!({ "convId": conv_id, "msgId": msg_id, "text": txt }),
                                    );
                                }
                            } else if dty == "thinking_delta" {
                                if let Some(th) = delta["thinking"].as_str() {
                                    streamed_thinking.push_str(th);
                                    Self::emit_ev_cb(
                                        emit,
                                        "turnThinking",
                                        json!({ "convId": conv_id, "msgId": msg_id, "text": th }),
                                    );
                                }
                            }
                        } else if ity == "content_block_start" {
                            let cb = &inner["content_block"];
                            if cb["type"].as_str() == Some("tool_use") {
                                promote_to_thinking(&mut streamed_text, &mut streamed_thinking, &mut last_promoted);
                                let tid = cb["id"].as_str().unwrap_or("").to_string();
                                let raw_name = cb["name"].as_str().unwrap_or("Tool");
                                let (tname, _) = format_tool_display(raw_name, &Value::Null);
                                let tool = AiToolEvent {
                                    id: if tid.is_empty() { new_id("tool") } else { tid },
                                    name: tname,
                                    summary: String::new(),
                                    status: "running".into(),
                                    output: String::new(),
                                    at: None,
                                };
                                outcome.tools.push(tool.clone());
                                Self::emit_ev_cb(
                                    emit,
                                    "turnTool",
                                    json!({ "convId": conv_id, "msgId": msg_id, "tool": tool }),
                                );
                            }
                        }
                    }
                    "assistant" => {
                        if ev["parent_tool_use_id"].is_null() {
                            let u = claude_usage_in(&ev["message"]["usage"]);
                            if u > 0 {
                                ctx_in = u;
                                let out = ev["message"]["usage"]["output_tokens"].as_u64().unwrap_or(0);
                                outcome.ctx_used = u + out;
                            }
                        }
                        if let Some(arr) = ev["message"]["content"].as_array() {
                            for block in arr {
                                let bty = block["type"].as_str().unwrap_or("");
                                if bty == "tool_use" {
                                    let tid = block["id"].as_str().unwrap_or("");
                                    let raw_name = block["name"].as_str().unwrap_or("Tool");
                                    let (tname, summary) = format_tool_display(raw_name, &block["input"]);
                                    let effective_tid = if tid.is_empty() { new_id("tool") } else { tid.to_string() };
                                    if let Some(existing) = outcome.tools.iter_mut().find(|x| x.id == effective_tid) {
                                        existing.name = tname;
                                        existing.summary = summary;
                                        let cloned = existing.clone();
                                        Self::emit_ev_cb(
                                            emit,
                                            "turnTool",
                                            json!({ "convId": conv_id, "msgId": msg_id, "tool": cloned }),
                                        );
                                    } else {
                                        let tool = AiToolEvent {
                                            id: effective_tid.clone(),
                                            name: tname,
                                            summary,
                                            status: "running".into(),
                                            output: String::new(),
                                            at: None,
                                        };
                                        outcome.tools.push(tool.clone());
                                        Self::emit_ev_cb(
                                            emit,
                                            "turnTool",
                                            json!({ "convId": conv_id, "msgId": msg_id, "tool": tool }),
                                        );
                                    }
                                    if !image_tool_origins.contains_key(&effective_tid) {
                                        if let Some(spec) = media::detect_image_tool_start(raw_name, &block["input"]) {
                                            image_tool_origins.insert(effective_tid.clone(), spec.origin.clone());
                                            outcome.media.extend(media::make_generating_items(&effective_tid, &spec));
                                            Self::emit_ev_cb(
                                                emit,
                                                "turnMedia",
                                                json!({ "convId": conv_id, "msgId": msg_id, "media": outcome.media }),
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }
                    "user" => {
                        if ev["uuid"].as_str().is_some_and(|id| turns::claude_ack(state, base_dir, emit, conv_id, msg_id, id)) {
                            promote_to_thinking(&mut streamed_text, &mut streamed_thinking, &mut last_promoted);
                            continue;
                        }
                        if let Some(arr) = ev["message"]["content"].as_array() {
                            for block in arr {
                                if block["type"].as_str() == Some("tool_result") {
                                    let tid = block["tool_use_id"].as_str().unwrap_or("");
                                    let is_err = block["is_error"].as_bool().unwrap_or(false);
                                    let mut extra_saved_images: Vec<String> = Vec::new();
                                    let content_str = if let Some(s) = block["content"].as_str() {
                                        s.to_string()
                                    } else if let Some(a) = block["content"].as_array() {
                                        let mut texts = Vec::new();
                                        for x in a {
                                            if let Some(t) = x["text"].as_str() {
                                                texts.push(t);
                                            } else if x["type"].as_str() == Some("image") {
                                                let mime = x["source"]["media_type"]
                                                    .as_str()
                                                    .or_else(|| x["mimeType"].as_str())
                                                    .unwrap_or("image/png");
                                                let b64 = x["source"]["data"]
                                                    .as_str()
                                                    .or_else(|| x["data"].as_str())
                                                    .unwrap_or("");
                                                if let Some(saved) = media::save_generated_base64_image(base_dir, mime, b64, "claude") {
                                                    extra_saved_images.push(saved);
                                                }
                                            }
                                        }
                                        texts.join("\n")
                                    } else {
                                        String::new()
                                    };
                                    let origin_hint = image_tool_origins
                                        .get(tid)
                                        .map(String::as_str)
                                        .unwrap_or("Claude Code");
                                    let was_img_tool = image_tool_origins.contains_key(tid);
                                    if media::resolve_tool_media(
                                        &mut outcome.media,
                                        tid,
                                        was_img_tool,
                                        is_err,
                                        &content_str,
                                        &extra_saved_images,
                                        base_dir,
                                        cwd,
                                        turn_started_secs,
                                        origin_hint,
                                    ) {
                                        Self::emit_ev_cb(
                                            emit,
                                            "turnMedia",
                                            json!({ "convId": conv_id, "msgId": msg_id, "media": outcome.media }),
                                        );
                                    }
                                    if let Some(existing) = outcome.tools.iter_mut().find(|x| x.id == tid) {
                                        existing.status = if is_err { "error" } else { "done" }.into();
                                        existing.output = truncate_str(&content_str, 1600);
                                        let cloned = existing.clone();
                                        Self::emit_ev_cb(
                                            emit,
                                            "turnTool",
                                            json!({ "convId": conv_id, "msgId": msg_id, "tool": cloned }),
                                        );
                                    }
                                }
                            }
                        }
                    }
                    "result" => {
                        // EOF no stdin encerra o modo stream-json após processar o que já chegou.
                        turns::close(state, conv_id, msg_id);
                        if let Some(sid) = ev["session_id"].as_str() {
                            outcome.session_id = sid.to_string();
                        }
                        if let Some(res_text) = ev["result"].as_str() {
                            if streamed_text.is_empty() && !res_text.is_empty() {
                                streamed_text = res_text.to_string();
                                Self::emit_ev_cb(
                                    emit,
                                    "turnDelta",
                                    json!({ "convId": conv_id, "msgId": msg_id, "text": res_text }),
                                );
                            }
                        }
                        // Totais do turno (somam TODAS as chamadas do loop de ferramentas) — servem
                        // para consumo, não para o medidor de contexto.
                        outcome.tokens_in += claude_usage_in(&ev["usage"]);
                        outcome.tokens_out += ev["usage"]["output_tokens"].as_u64().unwrap_or(0);
                        if let Some(win) = claude_context_window(&ev["modelUsage"], model) {
                            outcome.ctx_window = win;
                        }
                        Self::emit_ctx_cb(emit, conv_id, outcome.ctx_used, outcome.ctx_window, ctx_limit);
                        if ev["is_error"].as_bool().unwrap_or(false) {
                            let err_m = ev["result"]
                                .as_str()
                                .unwrap_or("Claude retornou erro.")
                                .to_string();
                            let _ = child.wait();
                            if let Some(t) = t_err {
                                let _ = t.join();
                            }
                            return Err(err_m);
                        }
                    }
                    _ => {}
                }
            }
        }

        let status = child.wait().map_err(|e| format!("Erro aguardando claude: {}", e))?;
        if let Some(t) = t_err {
            let _ = t.join();
        }

        // Marca quaisquer tools ainda abertas como concluídas
        for tool in &mut outcome.tools {
            if tool.status == "running" {
                tool.status = "done".into();
            }
        }

        if streamed_text.trim().is_empty() && !last_promoted.is_empty() {
            streamed_text = last_promoted;
        }
        outcome.final_text = streamed_text;
        outcome.thinking = streamed_thinking;
        media::finalize_turn_media(
            &mut outcome.media,
            &mut outcome.final_text,
            base_dir,
            cwd,
            turn_started_secs,
        );

        if !status.success() {
            let err_text = stderr_buf.lock().map(|b| b.trim().to_string()).unwrap_or_default();
            if !outcome.final_text.is_empty() && !rotation::exhausted(&err_text) { return Ok(outcome); }
            return Err(if err_text.is_empty() {
                format!("Claude encerrou com código {:?}", status.code())
            } else {
                truncate_str(&err_text, 400)
            });
        }

        Ok(outcome)
    }

    // ───────────────────────────── Antigravity: login & execução ─────────────────────────────

    /// A CLI `agy` não tem subcomando de login: abre o Antigravity num console visível para o
    /// usuário entrar com a conta Google e detecta o login pelo log da CLI.
    fn antigravity_login_flow(
        state: &Arc<Mutex<InnerState>>,
        base_dir: &Path,
        emit: &EventCallback,
        acc_id: &str,
        bin: &Path,
        profile_dir: &Path,
    ) {
        let log = home_dir().join(".gemini").join("antigravity-cli").join("cli.log");
        let start_len = std::fs::metadata(&log).map(|m| m.len()).unwrap_or(0);

        let mut cmd = Command::new(bin);
        cmd.creation_flags(CREATE_NEW_CONSOLE).current_dir(home_dir());
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                let msg = format!("Erro ao abrir o Antigravity: {}", e);
                Self::emit_ev_cb(emit, "authError", json!({ "accountId": acc_id, "msg": msg }));
                return;
            }
        };
        let pid = child.id();
        if let Ok(mut st) = state.lock() {
            st.active_auths.insert(acc_id.to_string(), pid);
        }
        Self::emit_ev_cb(
            emit,
            "authProgress",
            json!({
                "accountId": acc_id,
                "provider": "antigravity",
                "stage": "waiting_browser",
                "msg": "Abrimos o Antigravity numa janela de terminal: entre com sua conta Google (digite /login se ele não pedir). O Solas detecta o login sozinho."
            }),
        );

        let deadline = std::time::Instant::now() + Duration::from_secs(10 * 60);
        let mut email: Option<String> = None;
        let mut exited = false;
        loop {
            std::thread::sleep(Duration::from_millis(1500));
            let cancelled = state
                .lock()
                .map(|st| !st.active_auths.contains_key(acc_id))
                .unwrap_or(true);
            if cancelled {
                return;
            }
            if let Ok(raw) = std::fs::read(&log) {
                let from = if (raw.len() as u64) < start_len { 0 } else { start_len as usize };
                if let Some(e) = agy_last_auth_email(&String::from_utf8_lossy(&raw[from..])) {
                    email = Some(e);
                    break;
                }
            }
            if exited || std::time::Instant::now() > deadline {
                break;
            }
            // Depois que a janela fecha, dá mais uma volta para o log ser gravado
            if let Ok(Some(_)) = child.try_wait() {
                exited = true;
            }
        }
        let still_ours = state
            .lock()
            .map(|mut st| st.active_auths.remove(acc_id).is_some())
            .unwrap_or(false);
        if !still_ours {
            return;
        }
        if !exited {
            kill_process_tree(pid);
        }

        let Some(email) = email else {
            let detail = "Login do Antigravity não detectado. Abra o Antigravity, entre com sua conta Google e tente de novo.";
            if let Ok(mut st) = state.lock() {
                if let Some(a) = st.accounts.iter_mut().find(|a| a.id == acc_id) {
                    a.status = "needs_auth".into();
                    a.status_detail = detail.into();
                    Self::save_accounts_locked(base_dir, &st.accounts);
                }
                Self::emit_ev_cb(emit, "accounts", json!({ "accounts": st.accounts }));
            }
            Self::emit_ev_cb(emit, "authError", json!({ "accountId": acc_id, "msg": detail }));
            return;
        };

        let models = refresh_antigravity_models(profile_dir);
        if let Ok(mut st) = state.lock() {
            if let Some(a) = st.accounts.iter_mut().find(|a| a.id == acc_id) {
                a.status = "connected".into();
                a.status_detail = "Conectado".into();
                a.email = email;
                a.plan = "Google".into();
                if let Some(m) = models {
                    a.models = m;
                }
                Self::save_accounts_locked(base_dir, &st.accounts);
            }
            Self::emit_ev_cb(emit, "accounts", json!({ "accounts": st.accounts }));
        }
        Self::emit_ev_cb(emit, "authDone", json!({ "accountId": acc_id, "provider": "antigravity" }));
    }

    #[allow(clippy::too_many_arguments)]
    fn run_antigravity_turn(
        state: &Arc<Mutex<InnerState>>,
        base_dir: &Path,
        emit: &EventCallback,
        mcp: &mcp::McpManager,
        conv_id: &str,
        msg_id: &str,
        acc: &AiAccount,
        model: &str,
        cwd: &str,
        extra_dirs: &[String],
        perm_mode: &str,
        effort: &str,
        resume_id: Option<&str>,
        prompt: &str,
        _attachments: &[AiAttachment],
        agent_id: Option<&str>,
        agent_sys: Option<&str>,
    ) -> Result<TurnOutcome, String> {
        let bin = find_cli("antigravity")
            .ok_or_else(|| "CLI do Antigravity (agy) não encontrada neste PC.".to_string())?;
        let turn_started_secs = now_secs();

        // Home isolado por agente (quando em DM de agente) ou compartilhado para chats comuns
        let agy_home = match agent_id.filter(|s| !s.is_empty()) {
            Some(aid) => base_dir.join("agy_home_agents").join(aid),
            None => base_dir.join("agy_home"),
        };
        let _ = std::fs::create_dir_all(&agy_home);
        // Solas MCP Hub → mcp_config.json do home isolado (única via suportada pela CLI)
        mcp.sync_antigravity_mcp_for(&agy_home, agent_id, Some(conv_id));
        let channel = state.lock().ok().and_then(|st| st.questions.channel(conv_id, msg_id));

        // Catálogo agrupado: o id real do agy é `<modelo>-<esforço>` (ex.: gemini-4-neon-high)
        let resolved = resolve_effort_for_model(acc, model, effort);
        let model_id = match resolved {
            Some(ref e) if !model.is_empty() && !model.ends_with(&format!("-{}", e)) => format!("{}-{}", model, e),
            _ => model.to_string(),
        };

        let resume = resume_id.filter(|s| {
            !s.is_empty()
                && agy_home
                    .join(".gemini")
                    .join("antigravity-cli")
                    .join("conversations")
                    .join(format!("{}.db", s))
                    .is_file()
        });
        // Se o banco local da sessão sumiu, a CLI iniciará uma conversa limpa.
        // Recupere as mensagens anteriores antes de enviar o pedido atual.
        let recovered = if resume_id.is_some() && resume.is_none() {
            state.lock().ok().and_then(|st| {
                let history = &st.conversations.get(conv_id)?.messages;
                let i = history.iter().position(|m| m.id == msg_id)?;
                Some(context::handoff(&history[..i.saturating_sub(1)], prompt))
            })
        } else { None };
        let prompt = recovered.as_deref().unwrap_or(prompt);
        let mut full_prompt = String::new();
        let ue_always = instructions::render_ultra_efficient(base_dir);
        let mut _sys_file = None;
        // O agy não tem system prompt: tudo vai na mensagem e fica no histórico. Por isso o
        // bloco completo (instruções + skills + identidade do agente) só entra no 1º turno da
        // conversa; nos seguintes, apenas o lembrete curto e as skills invocadas por /slug.
        // Reinjetar tudo a cada turno empilhava cópias no contexto e inflava o consumo.
        let (skills_stable, skills_invoked) = skills::render_prompt_parts(base_dir, agent_id, context::current_request(prompt));
        {
            let mut combined = String::new();
            if resume.is_none() {
                if let Some(sys) = instructions::render(base_dir, &mcp.apps_summary(), cwd, "Antigravity") {
                    combined.push_str(sys.trim());
                }
                combined.push_str(&skills_stable);
                if let Some(asys) = agent_sys.filter(|s| !s.trim().is_empty()) {
                    combined.push_str(asys);
                }
            } else if let Some(ref ue) = ue_always {
                combined.push_str(ue);
            }
            if channel.is_some() { combined.push_str(&questions::instructions(state, conv_id)); }
            if !skills_invoked.trim().is_empty() {
                combined.push_str(&skills_invoked);
            }
            // O agy só recebe texto por argumento: o que não cabe fica num arquivo que ele lê.
            const MAX_SYS: usize = 18_000;
            if combined.chars().count() > MAX_SYS {
                let file = PromptFile::new(base_dir, combined.trim())
                    .map_err(|e| format!("Falha ao preparar as instruções do Antigravity: {}", e))?;
                combined = combined.chars().take(MAX_SYS).collect();
                combined.push_str(&format!("…\n\nThese instructions were cut here. Read the full text now, before anything else: {}", file.0.display()));
                _sys_file = Some(file);
            }
            if !combined.trim().is_empty() {
                full_prompt.push_str("<solas_instructions>\n");
                full_prompt.push_str(combined.trim());
                full_prompt.push_str("\n</solas_instructions>\n\n");
            }
        }
        // Limite de linha de comando do Windows (~32k): preserva o fim da mensagem
        const MAX_PROMPT: usize = 28_000;
        let budget = MAX_PROMPT.saturating_sub(full_prompt.chars().count()).max(4_000);
        let n = prompt.chars().count();
        if n > budget {
            full_prompt.push_str("…");
            full_prompt.extend(prompt.chars().skip(n - budget));
        } else {
            full_prompt.push_str(prompt);
        }
        if full_prompt.starts_with('-') {
            full_prompt.insert(0, ' ');
        }

        let mut cmd = build_cli_cmd(&bin);
        if let Some(ch) = channel { cmd.env(questions::ENV, ch); }
        cmd.args(["--output-format", "stream-json"]);
        if !model_id.is_empty() {
            cmd.args(["--model", &model_id]);
        }
        if perm_mode == "readonly" {
            cmd.args(["--mode", "plan"]);
        } else {
            cmd.arg("--dangerously-skip-permissions");
        }
        if let Some(sid) = resume {
            cmd.args(["--conversation", sid]);
        }
        let mut trusted: Vec<String> = Vec::new();
        if Path::new(cwd).is_dir() {
            trusted.push(cwd.to_string());
        }
        for d in extra_dirs {
            if Path::new(d).is_dir() {
                cmd.args(["--add-dir", d]);
                trusted.push(d.clone());
            }
        }
        if !trusted.is_empty() {
            cmd.arg("--settings")
                .arg(json!({ "trustedWorkspaces": trusted }).to_string());
        }
        cmd.arg("-p").arg(&full_prompt);

        if Path::new(cwd).is_dir() {
            cmd.current_dir(cwd);
        }
        cmd.env("USERPROFILE", &agy_home)
            .env("HOME", &agy_home)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Falha ao iniciar o Antigravity: {}", e))?;
        turns::bind_pid(state, conv_id, msg_id, &mut child)?;

        let stderr_buf = Arc::new(Mutex::new(String::new()));
        let t_err = child.stderr.take().map(|s| {
            let buf = stderr_buf.clone();
            std::thread::spawn(move || {
                let r = BufReader::new(s);
                for line in r.lines().map_while(Result::ok) {
                    if let Ok(mut b) = buf.lock() {
                        if b.len() < 4000 {
                            b.push_str(&strip_ansi(&line));
                            b.push('\n');
                        }
                    }
                }
            })
        });

        let mut outcome = TurnOutcome::default();
        let mut full_text = String::new();
        let mut full_thinking = String::new();
        let mut last_promoted = String::new();
        let mut last_text_step: Option<u64> = None;
        let mut last_think_step: Option<u64> = None;
        let mut result_response = String::new();
        let mut failure: Option<String> = None;
        let mut image_tool_origins: HashMap<String, String> = HashMap::new();

        let delta = |ev: &str, text: &str| {
            Self::emit_ev_cb(emit, ev, json!({ "convId": conv_id, "msgId": msg_id, "text": text }));
        };

        if let Some(stdout) = child.stdout.take() {
            let reader = BufReader::new(stdout);
            for line in reader.lines().map_while(Result::ok) {
                let t = line.trim();
                if !t.starts_with('{') {
                    continue;
                }
                let Ok(ev) = serde_json::from_str::<Value>(t) else {
                    continue;
                };
                match ev["event"].as_str().unwrap_or("") {
                    "init" => {
                        if let Some(cid) = ev["conversation_id"].as_str().or_else(|| ev["init"]["conversation_id"].as_str()) {
                            outcome.session_id = cid.to_string();
                        }
                    }
                    "step_update" => {
                        let su = &ev["step_update"];
                        if outcome.session_id.is_empty() {
                            if let Some(cid) = su["conversation_id"].as_str() {
                                outcome.session_id = cid.to_string();
                            }
                        }
                        let idx = su["step_index"].as_u64().unwrap_or(0);
                        let state_s = su["state"].as_str().unwrap_or("");
                        match su["step_type"].as_str().unwrap_or("") {
                            "agent_response" | "planner_response" => {
                                let think = su["thinking_delta"].as_str().or_else(|| su["thought_delta"].as_str());
                                if let Some(th) = think.filter(|s| !s.is_empty()) {
                                    if last_think_step != Some(idx) && !full_thinking.is_empty() {
                                        full_thinking.push_str("\n\n");
                                        delta("turnThinking", "\n\n");
                                    }
                                    last_think_step = Some(idx);
                                    full_thinking.push_str(th);
                                    delta("turnThinking", th);
                                }
                                if let Some(td) = su["text_delta"].as_str().filter(|s| !s.is_empty()) {
                                    if last_text_step != Some(idx) && !full_text.trim().is_empty() {
                                        full_text.push_str("\n\n");
                                        delta("turnDelta", "\n\n");
                                    }
                                    last_text_step = Some(idx);
                                    full_text.push_str(td);
                                    delta("turnDelta", td);
                                }
                            }
                            "tool" => {
                                // Texto antes de uma ferramenta é narração: vira "pensamento" (como no Codex)
                                let trimmed = full_text.trim().to_string();
                                if !trimmed.is_empty() {
                                    if !full_thinking.is_empty() {
                                        full_thinking.push_str("\n\n");
                                    }
                                    full_thinking.push_str(&trimmed);
                                    last_promoted = trimmed;
                                    Self::emit_ev_cb(
                                        emit,
                                        "turnPromoteThinking",
                                        json!({ "convId": conv_id, "msgId": msg_id }),
                                    );
                                }
                                full_text.clear();
                                last_text_step = None;

                                let info = &su["tool_info"];
                                let raw_name = su["tool_name"].as_str().or_else(|| info["name"].as_str()).unwrap_or("tool");
                                let (tname, summary) = agy_tool_display(raw_name, &info["parameters"]);
                                let status = match state_s {
                                    "DONE" => "done",
                                    "ERROR" | "CANCELED" | "CANCELLED" => "error",
                                    _ => "running",
                                };
                                let out_str = info["output"]
                                    .as_str()
                                    .or_else(|| info["error"]["message"].as_str())
                                    .or_else(|| info["error"].as_str())
                                    .unwrap_or("");
                                let tool_id = format!("agy_{}", idx);
                                if status == "running" {
                                    if !image_tool_origins.contains_key(&tool_id) {
                                        if let Some(spec) = media::detect_image_tool_start(raw_name, &info["parameters"]) {
                                            image_tool_origins.insert(tool_id.clone(), spec.origin.clone());
                                            outcome.media.extend(media::make_generating_items(&tool_id, &spec));
                                            Self::emit_ev_cb(
                                                emit,
                                                "turnMedia",
                                                json!({ "convId": conv_id, "msgId": msg_id, "media": outcome.media }),
                                            );
                                        }
                                    }
                                } else {
                                    let was_img = image_tool_origins.contains_key(&tool_id)
                                        || media::detect_image_tool_start(raw_name, &info["parameters"]).is_some();
                                    let origin_hint = image_tool_origins
                                        .get(&tool_id)
                                        .map(String::as_str)
                                        .unwrap_or("Antigravity");
                                    if media::resolve_tool_media(
                                        &mut outcome.media,
                                        &tool_id,
                                        was_img,
                                        status == "error",
                                        out_str,
                                        &[],
                                        base_dir,
                                        cwd,
                                        turn_started_secs,
                                        origin_hint,
                                    ) {
                                        Self::emit_ev_cb(
                                            emit,
                                            "turnMedia",
                                            json!({ "convId": conv_id, "msgId": msg_id, "media": outcome.media }),
                                        );
                                    }
                                }
                                let tool = AiToolEvent {
                                    id: tool_id,
                                    name: tname,
                                    summary: truncate_str(&summary, 120),
                                    status: status.into(),
                                    output: truncate_str(out_str, 1600),
                                    at: None,
                                };
                                upsert_tool(&mut outcome.tools, tool.clone());
                                Self::emit_ev_cb(
                                    emit,
                                    "turnTool",
                                    json!({ "convId": conv_id, "msgId": msg_id, "tool": tool }),
                                );
                            }
                            _ => {}
                        }
                    }
                    "result" => {
                        let r = &ev["result"];
                        if outcome.session_id.is_empty() {
                            if let Some(cid) = r["conversation_id"].as_str() {
                                outcome.session_id = cid.to_string();
                            }
                        }
                        outcome.tokens_in = r["usage"]["input_tokens"].as_u64().unwrap_or(0);
                        outcome.tokens_out = r["usage"]["output_tokens"].as_u64().unwrap_or(0);
                        // O total de uma execução com várias chamadas não é a ocupação da janela.
                        outcome.ctx_used = r["usage"]["context_tokens"].as_u64()
                            .or_else(|| r["usage"]["last_token_usage"]["total_tokens"].as_u64())
                            .unwrap_or(0);
                        outcome.ctx_window = r["usage"]["context_window"]
                            .as_u64()
                            .or_else(|| r["context_window"].as_u64())
                            .unwrap_or(0);
                        Self::emit_ctx_cb(emit, conv_id, outcome.ctx_used, outcome.ctx_window,
                            effective_ctx_limit(acc.ctx_limit, outcome.ctx_window));
                        result_response = r["response"].as_str().unwrap_or("").to_string();
                        let status = r["status"].as_str().unwrap_or("SUCCESS");
                        if status != "SUCCESS" {
                            failure = Some(
                                r["error"]["message"]
                                    .as_str()
                                    .or_else(|| r["error"].as_str())
                                    .map(|s| s.to_string())
                                    .unwrap_or_else(|| format!("Antigravity terminou com status {}", status)),
                            );
                        }
                    }
                    "error" => {
                        failure = Some(
                            ev["error"]["message"]
                                .as_str()
                                .or_else(|| ev["error"].as_str())
                                .or_else(|| ev["message"].as_str())
                                .unwrap_or("Erro no Antigravity")
                                .to_string(),
                        );
                    }
                    _ => {}
                }
            }
        }

        let status = child.wait().map_err(|e| format!("Erro aguardando o Antigravity: {}", e))?;
        if let Some(t) = t_err {
            let _ = t.join();
        }

        for tool in &mut outcome.tools {
            if tool.status == "running" {
                tool.status = "done".into();
            }
        }
        if full_text.trim().is_empty() {
            full_text = if !result_response.trim().is_empty() {
                result_response
            } else {
                last_promoted
            };
        }
        outcome.final_text = full_text.trim_end().to_string();
        outcome.thinking = full_thinking;
        media::finalize_turn_media(
            &mut outcome.media,
            &mut outcome.final_text,
            base_dir,
            cwd,
            turn_started_secs,
        );

        if let Some(err) = failure {
            if outcome.final_text.is_empty() || rotation::exhausted(&err) {
                return Err(err);
            }
        }
        if !status.success() {
            let err_text = stderr_buf.lock().map(|b| b.trim().to_string()).unwrap_or_default();
            if !outcome.final_text.is_empty() && !rotation::exhausted(&err_text) { return Ok(outcome); }
            return Err(if err_text.is_empty() {
                format!("Antigravity encerrou com código {:?}", status.code())
            } else {
                truncate_str(&err_text, 400)
            });
        }
        Ok(outcome)
    }

    // ───────────────────────────── execução OpenAI Codex ─────────────────────────────

    #[allow(clippy::too_many_arguments)]
    fn run_codex_turn(
        state: &Arc<Mutex<InnerState>>,
        base_dir: &Path,
        emit: &EventCallback,
        mcp: &mcp::McpManager,
        conv_id: &str,
        msg_id: &str,
        acc: &AiAccount,
        model: &str,
        cwd: &str,
        extra_dirs: &[String],
        perm_mode: &str,
        effort: &str,
        resume_id: Option<&str>,
        prompt: &str,
        attachments: &[AiAttachment],
        agent_id: Option<&str>,
        agent_sys: Option<&str>,
    ) -> Result<TurnOutcome, String> {
        let bin = find_cli("codex")
            .ok_or_else(|| "Codex CLI não encontrado neste PC.".to_string())?;
        let profile_dir = Self::profile_dir_for(base_dir, acc);
        let turn_started_secs = now_secs();
        let codex_images = media::codex_image_paths(attachments);
        let initial_sid = resume_id
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string());
        let initial_rollout_offset = initial_sid
            .as_deref()
            .and_then(|sid| media::find_codex_rollout_file(&profile_dir, sid))
            .and_then(|p| std::fs::metadata(p).ok())
            .map(|m| m.len())
            .unwrap_or(0);

        let resolved = resolve_effort_for_model(acc, model, effort);
        let effort_cfg = resolved.map(|e| format!("model_reasoning_effort=\"{}\"", e));
        // Instruções do Solas + Skills Universais + identidade do Agente como developer_instructions
        // (estáveis entre turnos; skills invocadas por /slug vão na mensagem do turno)
        let (skills_stable, skills_invoked) = skills::render_prompt_parts(base_dir, agent_id, context::current_request(prompt));
        let prompt_owned = with_turn_skills(prompt, &skills_invoked);
        let prompt: &str = &prompt_owned;
        // Teto de contexto da assinatura → auto-compactação nativa do Codex (com folga de 10%
        // da janela real, que só conhecemos depois do primeiro turno).
        let user_limit = acc.ctx_limit;
        let compact_cfg = {
            let window = state
                .lock()
                .ok()
                .and_then(|st| st.conversations.get(conv_id).map(|c| c.ctx_window))
                .unwrap_or(0);
            let lim = effective_ctx_limit(acc.ctx_limit, window);
            let lim = if window > 0 { lim.min(window / 10 * 9) } else { lim };
            (lim > 0).then(|| format!("model_auto_compact_token_limit={}", lim))
        };
        let mut dev_text = instructions::render(base_dir, &mcp.apps_summary(), cwd, "Codex").unwrap_or_default();
        let channel = state.lock().ok().and_then(|st| st.questions.channel(conv_id, msg_id));
        if channel.is_some() { dev_text.push_str(&questions::instructions(state, conv_id)); }
        dev_text.push_str(&skills_stable);
        if let Some(asys) = agent_sys.filter(|s| !s.trim().is_empty()) {
            dev_text.push_str(asys);
        }
        // Só o `codex exec` recebe isto por argumento; se não couber na linha de comando, vai no stdin.
        let via_cmd = bin.extension().is_some_and(|e| e.eq_ignore_ascii_case("cmd"));
        let dev_in_prompt = dev_text.len() > if via_cmd { 3_000 } else { 16_000 };
        let dev_instr = if !dev_in_prompt && !dev_text.trim().is_empty() {
            Some(format!(
                "developer_instructions={}",
                serde_json::to_string(dev_text.trim()).unwrap_or_default()
            ))
        } else {
            None
        };

        // --ignore-user-config evita travamentos com MCPs exclusivos do Codex desktop,
        // mantendo auth.json de CODEX_HOME e descoberta nativa de AGENTS.md (e CLAUDE.md como fallback).
        let mut cmd = build_cli_cmd(&bin);
        if let Some(sid) = resume_id.filter(|s| !s.is_empty()) {
            cmd.args([
                "exec",
                "resume",
                sid,
                "--ignore-user-config",
                "--json",
                "--skip-git-repo-check",
                "-c",
                "approval_policy=\"never\"",
                "-c",
                "project_doc_fallback_filenames=[\"CLAUDE.md\"]",
            ]);
            if let Some(ref cfg) = effort_cfg {
                cmd.args(["-c", cfg]);
            }
            if let Some(ref cfg) = compact_cfg {
                cmd.args(["-c", cfg]);
            }
            if perm_mode == "readonly" {
                cmd.args(["-c", "sandbox_mode=\"read-only\""]);
            } else {
                cmd.arg("--dangerously-bypass-approvals-and-sandbox");
            }
            if !model.is_empty() {
                cmd.args(["--model", model]);
            }
            for img in &codex_images {
                cmd.args(["-i", img]);
            }
            if let Some(ref di) = dev_instr {
                cmd.args(["-c", di]);
            }
            mcp.apply_codex_mcp_args_for(&mut cmd, agent_id, Some(conv_id), channel.as_deref());
            cmd.arg("-");
        } else {
            cmd.args([
                "exec",
                "--ignore-user-config",
                "--json",
                "--skip-git-repo-check",
                "-c",
                "approval_policy=\"never\"",
                "-c",
                "project_doc_fallback_filenames=[\"CLAUDE.md\"]",
            ]);
            if let Some(ref cfg) = effort_cfg {
                cmd.args(["-c", cfg]);
            }
            if let Some(ref cfg) = compact_cfg {
                cmd.args(["-c", cfg]);
            }
            if !model.is_empty() {
                cmd.args(["--model", model]);
            }
            if perm_mode == "readonly" {
                cmd.args(["--sandbox", "read-only"]);
            } else {
                cmd.arg("--dangerously-bypass-approvals-and-sandbox");
            }
            if Path::new(cwd).is_dir() {
                cmd.args(["-C", cwd]);
            }
            for d in extra_dirs {
                if Path::new(d).is_dir() {
                    cmd.args(["--add-dir", d]);
                }
            }
            for img in &codex_images {
                cmd.args(["-i", img]);
            }
            if let Some(ref di) = dev_instr {
                cmd.args(["-c", di]);
            }
            mcp.apply_codex_mcp_args_for(&mut cmd, agent_id, Some(conv_id), channel.as_deref());
            cmd.arg("-");
        }

        if Path::new(cwd).is_dir() {
            cmd.current_dir(cwd);
        }
        cmd.env("CODEX_HOME", &profile_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let prepared = channel.as_deref().and_then(|ch| codex_live::start(
            &bin, &profile_dir, cwd, perm_mode, model, resume_id, &dev_text, mcp,
            agent_id, conv_id, ch, effort_cfg.as_deref(), compact_cfg.as_deref(),
        ));
        let (mut child, mut session) = match prepared {
            Some((child, live)) => (child, Some(live)),
            None => (cmd.spawn().map_err(|e| format!("Falha ao iniciar codex: {}", e))?, None),
        };
        turns::bind_pid(state, conv_id, msg_id, &mut child)?;
        if let Some(live) = &session {
            if !live.send(prompt, &codex_images) {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Não foi possível iniciar o turno do Codex.".into());
            }
        } else if let Some(mut stdin) = child.stdin.take() {
            if dev_in_prompt {
                let _ = write!(stdin, "<solas_instructions>\n{}\n</solas_instructions>\n\n", dev_text.trim());
            }
            let _ = stdin.write_all(prompt.as_bytes());
        }

        let stderr_buf = Arc::new(Mutex::new(String::new()));
        let t_err = child.stderr.take().map(|s| {
            let buf = stderr_buf.clone();
            std::thread::spawn(move || {
                let r = BufReader::new(s);
                for line in r.lines().map_while(Result::ok) {
                    if let Ok(mut b) = buf.lock() {
                        if b.len() < 4000 {
                            b.push_str(&strip_ansi(&line));
                            b.push('\n');
                        }
                    }
                }
            })
        });

        let mut outcome = TurnOutcome::default();
        let mut last_msg_len: HashMap<String, usize> = HashMap::new();
        let mut last_reason_len: HashMap<String, usize> = HashMap::new();
        let mut full_text = String::new();
        let mut full_thinking = String::new();
        let mut last_promoted = String::new();
        let mut image_tool_origins: HashMap<String, String> = HashMap::new();

        // Watcher em tempo real do rollout `.jsonl` do Codex:
        // `codex exec --json` omite `custom_tool_call` (`tools.image_gen__imagegen`) e
        // `Extension` (`image_gen.generation`) do stdout; lendo o rollout em tempo real,
        // exibimos o skeleton Aurora assim que a geração nativa começa e revelamos a imagem ao terminar.
        let shared_media: Arc<Mutex<Vec<AiMediaItem>>> = Arc::new(Mutex::new(Vec::new()));
        let shared_session_id: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(initial_sid.clone()));
        let watcher_stop = Arc::new(AtomicBool::new(false));
        let t_rollout = {
            let stop = watcher_stop.clone();
            let sid_ref = shared_session_id.clone();
            let media_ref = shared_media.clone();
            let profile_dir_w = profile_dir.clone();
            let base_dir_w = base_dir.to_path_buf();
            let emit_w = emit.clone();
            let conv_id_w = conv_id.to_string();
            let msg_id_w = msg_id.to_string();
            std::thread::spawn(move || {
                use std::io::{Read, Seek, SeekFrom};
                let mut rollout_path: Option<PathBuf> = None;
                let mut current_sid = initial_sid;
                let mut offset = initial_rollout_offset;
                let mut usage = (0u64, 0u64);
                let mut compacted = false;
                let mut pending = Vec::<u8>::new();
                let mut seen_calls = std::collections::HashSet::<String>::new();
                let mut final_pass = false;

                loop {
                    if stop.load(Ordering::Relaxed) {
                        if final_pass {
                            break;
                        }
                        final_pass = true;
                    }

                    let sid = sid_ref.lock().ok().and_then(|g| g.clone());
                    if sid != current_sid {
                        current_sid = sid.clone();
                        offset = 0;
                        pending.clear();
                        usage = (0, 0);
                        rollout_path = None;
                    }
                    if let Some(ref sid_s) = sid {
                        if rollout_path.is_none() {
                            rollout_path = media::find_codex_rollout_file(&profile_dir_w, sid_s);
                        }
                        if let Some(ref rp) = rollout_path {
                            if let Ok(mut f) = std::fs::File::open(rp) {
                                let len = f.metadata().map(|m| m.len()).unwrap_or(0);
                                if len < offset { offset = 0; pending.clear(); }
                                if len > offset && f.seek(SeekFrom::Start(offset)).is_ok() {
                                    let mut chunk = Vec::with_capacity((len - offset).min(4 * 1024 * 1024) as usize);
                                    if let Ok(n) = f.read_to_end(&mut chunk) {
                                        if n > 0 {
                                            offset += n as u64;
                                            pending.extend_from_slice(&chunk);
                                        }
                                    }
                                }
                            }
                            while let Some(nl) = pending.iter().position(|&b| b == b'\n') {
                                let line_bytes: Vec<u8> = pending.drain(..=nl).collect();
                                let line = String::from_utf8_lossy(&line_bytes);
                                // O mesmo leitor do rollout acompanha o medidor sem reler o arquivo.
                                if let Some(event) = context::codex_event(&line) {
                                    match event {
                                        context::CodexEvent::Usage(used, win) => {
                                            compacted = false;
                                            let next = (used, if win > 0 { win } else { usage.1 });
                                            if usage != next {
                                                usage = next;
                                                Self::emit_ctx_cb(&emit_w, &conv_id_w, used, usage.1,
                                                    effective_ctx_limit(user_limit, usage.1));
                                            }
                                        }
                                        context::CodexEvent::Compacted => {
                                            if compacted { continue; }
                                            compacted = true;
                                            Self::emit_ev_cb(&emit_w, "turnCompacted", json!({
                                                "convId":conv_id_w, "preTokens":usage.0, "auto":true, "ok":true,
                                            }));
                                            usage.0 = 0;
                                        }
                                    }
                                    continue;
                                }
                                let Some(ev) = media::parse_codex_rollout_line(&line) else {
                                    continue;
                                };
                                match ev {
                                    media::CodexRolloutImageEvent::Started { call_id, spec } => {
                                        if !seen_calls.insert(call_id.clone()) {
                                            continue;
                                        }
                                        let snap = if let Ok(mut m) = media_ref.lock() {
                                            if !m.iter().any(|x| x.tool_id == call_id && x.status == "generating") {
                                                m.extend(media::make_generating_items(&call_id, &spec));
                                                Some(m.clone())
                                            } else {
                                                None
                                            }
                                        } else {
                                            None
                                        };
                                        if let Some(snap) = snap {
                                            Self::emit_ev_cb(
                                                &emit_w,
                                                "turnMedia",
                                                json!({ "convId": conv_id_w, "msgId": msg_id_w, "media": snap }),
                                            );
                                        }
                                    }
                                    media::CodexRolloutImageEvent::Completed {
                                        item_id,
                                        revised_prompt,
                                        result_b64,
                                        is_error,
                                    } => {
                                        let mut resolved_path: Option<String> = None;
                                        if !is_error {
                                            for _ in 0..8 {
                                                if let Some(p) = media::resolve_codex_generated_image_path(
                                                    &profile_dir_w,
                                                    sid_s,
                                                    &item_id,
                                                ) {
                                                    resolved_path = Some(p);
                                                    break;
                                                }
                                                std::thread::sleep(Duration::from_millis(50));
                                            }
                                            if resolved_path.is_none() {
                                                if let Some(ref b64) = result_b64 {
                                                    resolved_path = media::save_generated_base64_image(
                                                        &base_dir_w,
                                                        "image/png",
                                                        b64,
                                                        "codex",
                                                    );
                                                }
                                            }
                                        }
                                        let snap = if let Ok(mut m) = media_ref.lock() {
                                            let skel_idx = m
                                                .iter()
                                                .position(|x| x.status == "generating" && x.origin == "Codex")
                                                .or_else(|| m.iter().position(|x| x.status == "generating"));
                                            if let Some(path) = resolved_path {
                                                let norm = path.replace('/', "\\").to_ascii_lowercase();
                                                let already = m.iter().any(|x| {
                                                    x.status == "ready"
                                                        && x.source == "local"
                                                        && x.src.replace('/', "\\").to_ascii_lowercase() == norm
                                                });
                                                let prev = skel_idx.map(|i| m.remove(i));
                                                if !already {
                                                    let (_, mime, _) = media::classify_file(&path, "");
                                                    let cap = if !revised_prompt.trim().is_empty() {
                                                        truncate_str(revised_prompt.trim(), 96)
                                                    } else {
                                                        prev.as_ref().map(|p| p.caption.clone()).unwrap_or_default()
                                                    };
                                                    let item = AiMediaItem {
                                                        id: format!(
                                                            "cx_{}",
                                                            if item_id.is_empty() { new_id("img") } else { item_id }
                                                        ),
                                                        kind: "image".into(),
                                                        source: "local".into(),
                                                        src: path,
                                                        caption: cap,
                                                        mime,
                                                        status: "ready".into(),
                                                        tool_id: prev
                                                            .as_ref()
                                                            .map(|p| p.tool_id.clone())
                                                            .unwrap_or_default(),
                                                        aspect: prev
                                                            .as_ref()
                                                            .map(|p| p.aspect.clone())
                                                            .unwrap_or_default(),
                                                        origin: "Codex".into(),
                                                        incidental: false,
                                                    };
                                                    let pos = skel_idx.unwrap_or(m.len()).min(m.len());
                                                    m.insert(pos, item);
                                                }
                                                Some(m.clone())
                                            } else if let Some(idx) = skel_idx {
                                                m.remove(idx);
                                                Some(m.clone())
                                            } else {
                                                None
                                            }
                                        } else {
                                            None
                                        };
                                        if let Some(snap) = snap {
                                            Self::emit_ev_cb(
                                                &emit_w,
                                                "turnMedia",
                                                json!({ "convId": conv_id_w, "msgId": msg_id_w, "media": snap }),
                                            );
                                        }
                                    }
                                    media::CodexRolloutImageEvent::CallFinished { call_id } => {
                                        let snap = if let Ok(mut m) = media_ref.lock() {
                                            let before = m.len();
                                            m.retain(|x| !(x.tool_id == call_id && x.status == "generating"));
                                            if m.len() != before { Some(m.clone()) } else { None }
                                        } else {
                                            None
                                        };
                                        if let Some(snap) = snap {
                                            Self::emit_ev_cb(
                                                &emit_w,
                                                "turnMedia",
                                                json!({ "convId": conv_id_w, "msgId": msg_id_w, "media": snap }),
                                            );
                                        }
                                    }
                                }
                            }
                        }
                    }

                    if final_pass {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(120));
                }
                (usage.0, usage.1, compacted)
            })
        };

        let promote_to_thinking = |text: &mut String, thinking: &mut String, last_p: &mut String| {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                text.clear();
                return;
            }
            if !thinking.is_empty() {
                thinking.push_str("\n\n");
            }
            thinking.push_str(trimmed);
            *last_p = trimmed.to_string();
            text.clear();
            Self::emit_ev_cb(
                emit,
                "turnPromoteThinking",
                json!({ "convId": conv_id, "msgId": msg_id }),
            );
        };

        {
            let mut lines = child.stdout.take().map(|out| BufReader::new(out).lines());
            loop {
                let ev = if let Some(live) = session.as_mut() {
                    live.next(state, base_dir, emit, conv_id, msg_id)
                } else {
                    let Some(Ok(line)) = lines.as_mut().and_then(|lines| lines.next()) else { break };
                    let Ok(ev) = serde_json::from_str::<Value>(&line) else {continue};
                    ev
                };
                let ty = ev["type"].as_str().unwrap_or("");
                if session.is_some() && matches!(ty, "turn.completed" | "turn.failed") {
                    turns::close(state, conv_id, msg_id);
                    session.take();
                }
                match ty {
                    "turn.usage" => {
                        let usage = &ev["usage"];
                        if let Some(tokens) = usage["last"]["totalTokens"].as_u64() {
                            outcome.ctx_used = tokens;
                            outcome.ctx_window = usage["modelContextWindow"].as_u64().unwrap_or(outcome.ctx_window);
                            Self::emit_ctx_cb(emit, conv_id, tokens, outcome.ctx_window, effective_ctx_limit(user_limit, outcome.ctx_window));
                        }
                    }
                    "thread.started" => {
                        if let Some(tid) = ev["thread_id"].as_str() {
                            outcome.session_id = tid.to_string();
                            if let Ok(mut g) = shared_session_id.lock() {
                                *g = Some(tid.to_string());
                            }
                        }
                    }
                    "item.started" | "item.updated" | "item.completed" => {
                        let item = &ev["item"];
                        let ity = item["type"].as_str().unwrap_or("");
                        let iid = item["id"].as_str().unwrap_or("").to_string();
                        match ity {
                            "agent_message" => {
                                let is_commentary = item["phase"].as_str() == Some("commentary");
                                if let Some(txt) = item["text"].as_str() {
                                    let prev = *last_msg_len.get(&iid).unwrap_or(&0);
                                    if txt.len() > prev && txt.is_char_boundary(prev) {
                                        let delta = &txt[prev..];
                                        if is_commentary {
                                            if prev == 0 && !full_thinking.is_empty() {
                                                full_thinking.push_str("\n\n");
                                                Self::emit_ev_cb(
                                                    emit,
                                                    "turnThinking",
                                                    json!({ "convId": conv_id, "msgId": msg_id, "text": "\n\n" }),
                                                );
                                            }
                                            full_thinking.push_str(delta);
                                            Self::emit_ev_cb(
                                                emit,
                                                "turnThinking",
                                                json!({ "convId": conv_id, "msgId": msg_id, "text": delta }),
                                            );
                                        } else {
                                            if prev == 0 && !full_text.is_empty() {
                                                full_text.push_str("\n\n");
                                                Self::emit_ev_cb(
                                                    emit,
                                                    "turnDelta",
                                                    json!({ "convId": conv_id, "msgId": msg_id, "text": "\n\n" }),
                                                );
                                            }
                                            full_text.push_str(delta);
                                            Self::emit_ev_cb(
                                                emit,
                                                "turnDelta",
                                                json!({ "convId": conv_id, "msgId": msg_id, "text": delta }),
                                            );
                                        }
                                        last_msg_len.insert(iid, txt.len());
                                    }
                                }
                            }
                            "reasoning" => {
                                if let Some(txt) = item["text"].as_str() {
                                    let prev = *last_reason_len.get(&iid).unwrap_or(&0);
                                    if txt.len() > prev && txt.is_char_boundary(prev) {
                                        let delta = &txt[prev..];
                                        if prev == 0 && !full_thinking.is_empty() {
                                            full_thinking.push_str("\n\n");
                                            Self::emit_ev_cb(
                                                emit,
                                                "turnThinking",
                                                json!({ "convId": conv_id, "msgId": msg_id, "text": "\n\n" }),
                                            );
                                        }
                                        full_thinking.push_str(delta);
                                        Self::emit_ev_cb(
                                            emit,
                                            "turnThinking",
                                            json!({ "convId": conv_id, "msgId": msg_id, "text": delta }),
                                        );
                                        last_reason_len.insert(iid, txt.len());
                                    }
                                }
                            }
                            "command_execution" => {
                                promote_to_thinking(&mut full_text, &mut full_thinking, &mut last_promoted);
                                let command_str = item["command"].as_str().unwrap_or("");
                                let st_str = if ty == "item.completed" {
                                    let exit_ok = item["exit_code"].as_i64().unwrap_or(0) == 0;
                                    if exit_ok { "done" } else { "error" }
                                } else {
                                    "running"
                                };
                                let out_str = item["aggregated_output"]
                                    .as_str()
                                    .unwrap_or("");
                                let tool_id = if iid.is_empty() { new_id("tool") } else { iid.clone() };
                                if ty == "item.completed" && st_str == "done" && !out_str.is_empty() {
                                    let snap = shared_media.lock().ok().and_then(|mut m| {
                                        if media::resolve_tool_media(
                                            &mut m,
                                            &tool_id,
                                            false,
                                            false,
                                            out_str,
                                            &[],
                                            base_dir,
                                            cwd,
                                            turn_started_secs,
                                            "Codex",
                                        ) {
                                            Some(m.clone())
                                        } else {
                                            None
                                        }
                                    });
                                    if let Some(snap) = snap {
                                        Self::emit_ev_cb(
                                            emit,
                                            "turnMedia",
                                            json!({ "convId": conv_id, "msgId": msg_id, "media": snap }),
                                        );
                                    }
                                }
                                let tool = AiToolEvent {
                                    id: tool_id,
                                    name: "Terminal".into(),
                                    summary: truncate_str(&clean_command_display(command_str), 110),
                                    status: st_str.into(),
                                    output: truncate_str(out_str, 1600),
                                    at: None,
                                };
                                upsert_tool(&mut outcome.tools, tool.clone());
                                Self::emit_ev_cb(
                                    emit,
                                    "turnTool",
                                    json!({ "convId": conv_id, "msgId": msg_id, "tool": tool }),
                                );
                            }
                            "image_generation_call" | "image_generation" => {
                                promote_to_thinking(&mut full_text, &mut full_thinking, &mut last_promoted);
                                let tool_id = if iid.is_empty() { new_id("imgtool") } else { iid.clone() };
                                let is_done = ty == "item.completed" || item["status"].as_str() == Some("completed");
                                let is_err = item["status"].as_str() == Some("failed")
                                    || item.get("error").map(|e| !e.is_null()).unwrap_or(false);
                                if !is_done {
                                    if !image_tool_origins.contains_key(&tool_id) {
                                        let spec = media::detect_image_tool_start(ity, item).unwrap_or(media::ImageGenSpec {
                                            count: 1,
                                            aspect: "1:1".into(),
                                            caption: item["revised_prompt"]
                                                .as_str()
                                                .or_else(|| item["prompt"].as_str())
                                                .unwrap_or("")
                                                .to_string(),
                                            origin: "Codex".into(),
                                            verb: "Gerando imagem".into(),
                                        });
                                        image_tool_origins.insert(tool_id.clone(), spec.origin.clone());
                                        let snap = shared_media.lock().ok().map(|mut m| {
                                            m.extend(media::make_generating_items(&tool_id, &spec));
                                            m.clone()
                                        });
                                        if let Some(snap) = snap {
                                            Self::emit_ev_cb(
                                                emit,
                                                "turnMedia",
                                                json!({ "convId": conv_id, "msgId": msg_id, "media": snap }),
                                            );
                                        }
                                    }
                                } else {
                                    let mut saved_paths = Vec::new();
                                    if let Some(res_b64) = item["result"].as_str().filter(|s| s.len() > 64) {
                                        let mime = item["mime_type"]
                                            .as_str()
                                            .or_else(|| item["output_format"].as_str().map(|f| match f {
                                                "jpeg" | "jpg" => "image/jpeg",
                                                "webp" => "image/webp",
                                                _ => "image/png",
                                            }))
                                            .unwrap_or("image/png");
                                        if let Some(p) = media::save_generated_base64_image(base_dir, mime, res_b64, "codex") {
                                            saved_paths.push(p);
                                        }
                                    }
                                    let raw_hint = item["image_url"]
                                        .as_str()
                                        .or_else(|| item["url"].as_str())
                                        .or_else(|| item["path"].as_str())
                                        .unwrap_or("");
                                    let snap = shared_media.lock().ok().and_then(|mut m| {
                                        if media::resolve_tool_media(
                                            &mut m,
                                            &tool_id,
                                            true,
                                            is_err,
                                            raw_hint,
                                            &saved_paths,
                                            base_dir,
                                            cwd,
                                            turn_started_secs,
                                            "Codex",
                                        ) {
                                            Some(m.clone())
                                        } else {
                                            None
                                        }
                                    });
                                    if let Some(snap) = snap {
                                        Self::emit_ev_cb(
                                            emit,
                                            "turnMedia",
                                            json!({ "convId": conv_id, "msgId": msg_id, "media": snap }),
                                        );
                                    }
                                }
                                let tool = AiToolEvent {
                                    id: tool_id,
                                    name: "Gerar imagem".into(),
                                    summary: truncate_str(
                                        item["revised_prompt"].as_str().or_else(|| item["prompt"].as_str()).unwrap_or("Imagem"),
                                        110,
                                    ),
                                    status: if is_done { if is_err { "error" } else { "done" } } else { "running" }.into(),
                                    output: String::new(),
                                    at: None,
                                };
                                upsert_tool(&mut outcome.tools, tool.clone());
                                Self::emit_ev_cb(
                                    emit,
                                    "turnTool",
                                    json!({ "convId": conv_id, "msgId": msg_id, "tool": tool }),
                                );
                            }
                            "file_change" => {
                                promote_to_thinking(&mut full_text, &mut full_thinking, &mut last_promoted);
                                let summary = item["changes"]
                                    .as_array()
                                    .map(|a| {
                                        a.iter()
                                            .filter_map(|c| c["path"].as_str())
                                            .collect::<Vec<_>>()
                                            .join(", ")
                                    })
                                    .unwrap_or_else(|| "Alteração de arquivo".into());
                                let st_str = if ty == "item.completed" { "done" } else { "running" };
                                let tool = AiToolEvent {
                                    id: if iid.is_empty() { new_id("tool") } else { iid.clone() },
                                    name: "Arquivos".into(),
                                    summary: truncate_str(&summary, 120),
                                    status: st_str.into(),
                                    output: String::new(),
                                    at: None,
                                };
                                upsert_tool(&mut outcome.tools, tool.clone());
                                Self::emit_ev_cb(
                                    emit,
                                    "turnTool",
                                    json!({ "convId": conv_id, "msgId": msg_id, "tool": tool }),
                                );
                            }
                            "mcp_tool_call" | "web_search" => {
                                promote_to_thinking(&mut full_text, &mut full_thinking, &mut last_promoted);
                                let raw_name = item["tool"]
                                    .as_str()
                                    .unwrap_or(if ity == "web_search" { "Busca Web" } else { "MCP" });
                                let args_val = item.get("arguments").cloned().unwrap_or(Value::Null);
                                let (tname, mut summary) = format_tool_display(raw_name, &args_val);
                                if summary.is_empty() || summary == raw_name {
                                    summary = item["query"]
                                        .as_str()
                                        .or_else(|| item["server"].as_str())
                                        .unwrap_or("")
                                        .to_string();
                                }
                                let is_err = item.get("error").map(|e| !e.is_null()).unwrap_or(false)
                                    || item["status"].as_str() == Some("failed");
                                let st_str = if ty == "item.completed" {
                                    if is_err { "error" } else { "done" }
                                } else {
                                    "running"
                                };
                                let mut extra_saved_images: Vec<String> = Vec::new();
                                let out_owned = if let Some(arr) = item["result"]["content"].as_array() {
                                    let mut parts = Vec::new();
                                    for c in arr {
                                        if let Some(t) = c["text"].as_str() {
                                            parts.push(t);
                                        } else if c["type"].as_str() == Some("image") {
                                            let mime = c["mimeType"].as_str().unwrap_or("image/png");
                                            let b64 = c["data"].as_str().unwrap_or("");
                                            if let Some(saved) = media::save_generated_base64_image(base_dir, mime, b64, "mcp") {
                                                extra_saved_images.push(saved);
                                            }
                                        }
                                    }
                                    parts.join("\n")
                                } else {
                                    item["error"]["message"].as_str().unwrap_or("").to_string()
                                };
                                let tool_id = if iid.is_empty() { new_id("tool") } else { iid.clone() };
                                if st_str == "running" {
                                    if !image_tool_origins.contains_key(&tool_id) {
                                        if let Some(spec) = media::detect_image_tool_start(raw_name, &args_val) {
                                            image_tool_origins.insert(tool_id.clone(), spec.origin.clone());
                                            let snap = shared_media.lock().ok().map(|mut m| {
                                                m.extend(media::make_generating_items(&tool_id, &spec));
                                                m.clone()
                                            });
                                            if let Some(snap) = snap {
                                                Self::emit_ev_cb(
                                                    emit,
                                                    "turnMedia",
                                                    json!({ "convId": conv_id, "msgId": msg_id, "media": snap }),
                                                );
                                            }
                                        }
                                    }
                                } else {
                                    let was_img = image_tool_origins.contains_key(&tool_id)
                                        || media::detect_image_tool_start(raw_name, &args_val).is_some();
                                    let origin_hint = image_tool_origins
                                        .get(&tool_id)
                                        .map(String::as_str)
                                        .unwrap_or("MCP");
                                    let snap = shared_media.lock().ok().and_then(|mut m| {
                                        if media::resolve_tool_media(
                                            &mut m,
                                            &tool_id,
                                            was_img,
                                            is_err,
                                            &out_owned,
                                            &extra_saved_images,
                                            base_dir,
                                            cwd,
                                            turn_started_secs,
                                            origin_hint,
                                        ) {
                                            Some(m.clone())
                                        } else {
                                            None
                                        }
                                    });
                                    if let Some(snap) = snap {
                                        Self::emit_ev_cb(
                                            emit,
                                            "turnMedia",
                                            json!({ "convId": conv_id, "msgId": msg_id, "media": snap }),
                                        );
                                    }
                                }
                                let tool = AiToolEvent {
                                    id: tool_id,
                                    name: tname,
                                    summary: truncate_str(&summary, 120),
                                    status: st_str.into(),
                                    output: truncate_str(&out_owned, 1600),
                                    at: None,
                                };
                                upsert_tool(&mut outcome.tools, tool.clone());
                                Self::emit_ev_cb(
                                    emit,
                                    "turnTool",
                                    json!({ "convId": conv_id, "msgId": msg_id, "tool": tool }),
                                );
                            }
                            _ => {}
                        }
                    }
                    "turn.completed" => {
                        outcome.tokens_in = ev["usage"]["input_tokens"].as_u64().unwrap_or(0);
                        outcome.tokens_out = ev["usage"]["output_tokens"].as_u64().unwrap_or(0);
                    }
                    "turn.failed" | "error" => {
                        let em = ev["error"]["message"]
                            .as_str()
                            .or_else(|| ev["message"].as_str())
                            .unwrap_or("Erro no Codex");
                        watcher_stop.store(true, Ordering::Relaxed);
                        let fallback = if ev["disconnected"] == true {
                            state.lock().ok().and_then(|mut st| {
                                if st.active_runs.get(conv_id) != Some(&child.id()) { return None; }
                                st.active_runs.insert(conv_id.into(), 0);
                                st.questions.await_child(conv_id, msg_id)
                            })
                        } else { None };
                        let exit = child.wait();
                        let _ = t_rollout.join();
                        if let Some(t) = t_err {
                            let _ = t.join();
                        }
                        if let Some(rx) = fallback {
                            // Nunca repetir o prompt ou iniciar outra thread após perder o canal.
                            let reply = rx.recv().map_err(|_| "Espera pela thread encerrada.".to_string())?
                                .map_err(|_| "A thread não foi concluída. Veja os detalhes na conversa da thread.".to_string())?;
                            outcome.final_text = format!("A conexão principal caiu. A thread concluiu o trabalho e respondeu diretamente.\n\n{reply}");
                            for tool in &mut outcome.tools {
                                if tool.status == "running" { tool.status = "done".into(); }
                            }
                            return Ok(outcome);
                        }
                        if ev["disconnected"] == true {
                            if let Ok(status) = exit { return Err(format!("{em} ({status})")); }
                        }
                        return Err(rotation::codex_error(&ev["error"], em));
                    }
                    _ => {}
                }
            }
        }

        let status = child.wait().map_err(|e| {
            watcher_stop.store(true, Ordering::Relaxed);
            format!("Erro aguardando codex: {}", e)
        })?;
        watcher_stop.store(true, Ordering::Relaxed);
        let (rollout_used, rollout_window, compacted) = t_rollout.join().unwrap_or_default();
        // Uma compactação no fim do turno invalida a última amostra do app-server.
        if compacted || outcome.ctx_used == 0 { outcome.ctx_used = rollout_used; }
        if outcome.ctx_window == 0 { outcome.ctx_window = rollout_window; }
        if let Some(t) = t_err {
            let _ = t.join();
        }

        for tool in &mut outcome.tools {
            if tool.status == "running" {
                tool.status = "done".into();
            }
        }

        if full_text.trim().is_empty() && !last_promoted.is_empty() {
            full_text = last_promoted;
        }
        outcome.final_text = full_text;
        outcome.thinking = full_thinking;
        if let Ok(mut m) = shared_media.lock() {
            outcome.media = std::mem::take(&mut *m);
        }
        media::finalize_turn_media(
            &mut outcome.media,
            &mut outcome.final_text,
            base_dir,
            cwd,
            turn_started_secs,
        );

        if !status.success() {
            let err_text = stderr_buf.lock().map(|b| b.trim().to_string()).unwrap_or_default();
            if !outcome.final_text.is_empty() && !rotation::exhausted(&err_text) { return Ok(outcome); }
            return Err(if err_text.is_empty() {
                format!("Codex encerrou com código {:?}", status.code())
            } else {
                truncate_str(&err_text, 400)
            });
        }

        Ok(outcome)
    }
}

/// Soma de entrada de uma chamada Anthropic (não cacheada + lida do cache + escrita no cache).
fn claude_usage_in(u: &Value) -> u64 {
    u["input_tokens"].as_u64().unwrap_or(0)
        + u["cache_read_input_tokens"].as_u64().unwrap_or(0)
        + u["cache_creation_input_tokens"].as_u64().unwrap_or(0)
}

/// Janela do modelo principal a partir de `result.modelUsage` (o de maior entrada; o Haiku
/// de tarefas de fundo fica de fora).
fn claude_context_window(model_usage: &Value, model: &str) -> Option<u64> {
    let obj = model_usage.as_object()?;
    if let Some(win) = obj.get(model).and_then(|v| v["contextWindow"].as_u64()).filter(|w| *w > 0) {
        return Some(win);
    }
    obj.values()
        .filter_map(|m| {
            let win = m["contextWindow"].as_u64().filter(|w| *w > 0)?;
            let weight = m["inputTokens"].as_u64().unwrap_or(0)
                + m["cacheReadInputTokens"].as_u64().unwrap_or(0)
                + m["cacheCreationInputTokens"].as_u64().unwrap_or(0);
            Some((weight, win))
        })
        .max_by_key(|(w, _)| *w)
        .map(|(_, win)| win)
}

/// Skills ativadas por `/slug` vão no início da mensagem do turno (não no system prompt).
fn with_turn_skills(prompt: &str, invoked: &str) -> String {
    if invoked.trim().is_empty() {
        prompt.to_string()
    } else {
        format!(
            "<solas_skills_this_turn>{}\n</solas_skills_this_turn>\n\n{}",
            invoked.trim_end(),
            prompt
        )
    }
}

#[derive(Default)]
struct TurnOutcome {
    final_text: String,
    thinking: String,
    tools: Vec<AiToolEvent>,
    media: Vec<AiMediaItem>,
    session_id: String,
    tokens_in: u64,
    tokens_out: u64,
    /// Tokens ocupando a janela na última chamada do agente principal.
    ctx_used: u64,
    /// Janela do modelo reportada pela CLI (0 = desconhecida).
    ctx_window: u64,
}

/// Teto do usuário preso à janela do modelo (quando conhecida). 0 = sem teto do usuário.
fn effective_ctx_limit(user_limit: u64, window: u64) -> u64 {
    match (user_limit, window) {
        (0, _) => 0,
        (l, 0) => l,
        (l, w) => l.min(w),
    }
}

fn upsert_tool(list: &mut Vec<AiToolEvent>, tool: AiToolEvent) {
    if let Some(existing) = list.iter_mut().find(|t| t.id == tool.id) {
        *existing = tool;
    } else {
        list.push(tool);
    }
}

fn clean_command_display(raw: &str) -> String {
    let s = raw.trim();
    // Remove wrappers longos de shell do Windows: "C:\...\powershell.exe" -NoProfile -Command "..."
    let lower = s.to_lowercase();
    for marker in ["-command ", "-c ", "/c "] {
        if let Some(pos) = lower.find(marker) {
            let head = &lower[..pos];
            if head.contains("powershell") || head.contains("pwsh") || head.contains("cmd") || head.contains("bash") {
                let inner = s[pos + marker.len()..].trim();
                let unwrapped = inner
                    .strip_prefix('"')
                    .and_then(|x| x.strip_suffix('"'))
                    .or_else(|| inner.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')))
                    .unwrap_or(inner);
                return unwrapped.replace("\\\"", "\"").trim().to_string();
            }
        }
    }
    s.to_string()
}

fn format_tool_display(raw_name: &str, input: &Value) -> (String, String) {
    if raw_name.ends_with("solas_browser") {
        let action = input["action"].as_str().unwrap_or_default();
        let title = if action == "eval" { "Rodar código na página" } else if crate::browser::dev_action(action) { "DevTools IA" } else { "Navegar no Solas" };
        return (title.into(), action.into());
    }
    // O link do som é temporário e assinado: só a pasta aparece e fica gravada.
    if raw_name.ends_with("solas_save_sound") {
        return ("Salvar som".into(), input["dir"].as_str().unwrap_or_default().into());
    }
    if raw_name.ends_with("solas_pc") {
        return ("Usar o Windows".into(), input["action"].as_str().unwrap_or_default().into());
    }
    if raw_name == "solas_title" || raw_name.ends_with("__solas_title") {
        return ("Nomear conversa".into(), input["title"].as_str().unwrap_or_default().into());
    }
    if raw_name == "solas_thread" || raw_name.ends_with("__solas_thread") {
        let label = match input["action"].as_str() {
            Some("list") => "Listar threads",
            Some("read") => "Ler thread",
            Some("send") => "Continuar thread",
            _ => "Thread",
        };
        return (label.into(), input["title"].as_str().unwrap_or_default().into());
    }
    if raw_name == "solas_ask" || raw_name.ends_with("__solas_ask") {
        return ("Pergunta ao usuário".into(), input["question"].as_str().unwrap_or_default().into());
    }
    if raw_name == "solas_call" || raw_name.ends_with("__solas_call") {
        let app = input["app"].as_str().unwrap_or("MCP").trim();
        let tool = input["tool"].as_str().unwrap_or("").trim();
        let cap_app = {
            let mut ch = app.chars();
            match ch.next() {
                Some(f) => format!("{}{}", f.to_uppercase(), ch.as_str()),
                None => "MCP".into(),
            }
        };
        let label = if tool.is_empty() {
            cap_app
        } else {
            format!("{} · {}", cap_app, tool)
        };
        let inner = input.get("arguments").unwrap_or(&Value::Null);
        return (label, summarize_tool_input(tool, inner));
    }
    if raw_name == "solas_tools" || raw_name.ends_with("__solas_tools") {
        let app = input["app"].as_str().unwrap_or("").trim();
        let q = input["query"].as_str().unwrap_or("").trim();
        let summary = match (app.is_empty(), q.is_empty()) {
            (false, false) => format!("{} ({})", app, q),
            (false, true) => app.to_string(),
            (true, _) => "listar apps conectados".into(),
        };
        return ("Conexões".into(), summary);
    }
    if raw_name == "solas_server" || raw_name.ends_with("__solas_server") {
        let act = input["action"].as_str().unwrap_or("status");
        let host = input["host"].as_str().unwrap_or("");
        let lbl = match act {
            "status" => "status", "configure" => "configurar", "test" => "testar conexão", "connect" => "conectar e instalar Hub",
            "sync" => "enviar credenciais", "submit" => "tarefa no servidor", "run_schedules" => "agendados no servidor", "remove" => "remover", x => x,
        };
        return ("Servidor".into(), if host.is_empty() { lbl.to_string() } else { format!("{lbl} · {host}") });
    }
    if raw_name == "solas_skill_read" || raw_name.ends_with("__solas_skill_read") {
        let sk = input["skill"].as_str().unwrap_or("").trim();
        return (
            "Skill".into(),
            if sk.is_empty() { "listar skills".into() } else { format!("/{}", sk.trim_start_matches('/')) },
        );
    }
    if raw_name == "solas_doc" || raw_name.ends_with("__solas_doc") {
        let verb = match input["action"].as_str().unwrap_or("") { "create" => "Criar documento", "edit" => "Editar documento", "read" => "Ler documento", "delete" => "Apagar documento", _ => "Procurar documentos" };
        return (verb.into(), truncate_str(input["title"].as_str().or_else(|| input["query"].as_str()).unwrap_or(""), 90));
    }
    if raw_name == "solas_skill_manage" || raw_name.ends_with("__solas_skill_manage") {
        let act = input["action"].as_str().unwrap_or("").trim();
        let nm = input["name"]
            .as_str()
            .or_else(|| input["skill"].as_str())
            .or_else(|| input["slug"].as_str())
            .unwrap_or("")
            .trim();
        let verb = match act {
            "create" => "Criar",
            "update" => "Atualizar",
            "toggle" => "Alternar",
            "delete" => "Remover",
            "list" => "Listar",
            _ => act,
        };
        let summary = if nm.is_empty() { verb.to_string() } else { format!("{} · {}", verb, nm) };
        return ("Skills".into(), summary);
    }
    (raw_name.to_string(), summarize_tool_input(raw_name, input))
}

fn summarize_tool_input(name: &str, input: &Value) -> String {
    if let Some(cmd) = input["command"].as_str() {
        return truncate_str(&clean_command_display(cmd), 110);
    }
    if let Some(path) = input["file_path"]
        .as_str()
        .or_else(|| input["path"].as_str())
    {
        return truncate_str(path, 110);
    }
    if let Some(pat) = input["pattern"].as_str().or_else(|| input["query"].as_str()) {
        return truncate_str(pat, 110);
    }
    let raw = input.to_string();
    if raw == "{}" || raw == "null" {
        name.to_string()
    } else {
        truncate_str(&raw, 100)
    }
}

/// Nome/resumo amigáveis para as ferramentas nativas do Antigravity (parâmetros em PascalCase).
fn agy_tool_display(raw_name: &str, params: &Value) -> (String, String) {
    let pick = |keys: &[&str]| -> String {
        for k in keys {
            if let Some(v) = params[*k].as_str().filter(|s| !s.trim().is_empty()) {
                return v.to_string();
            }
        }
        String::new()
    };
    let generic = || -> String {
        params
            .as_object()
            .and_then(|o| o.values().find_map(|v| v.as_str().filter(|s| !s.trim().is_empty())))
            .map(|s| truncate_str(s, 110))
            .unwrap_or_else(|| raw_name.to_string())
    };
    let or_generic = |s: String| if s.is_empty() { generic() } else { s };
    match raw_name {
        "run_command" | "send_command_input" | "command_status" => (
            "Terminal".into(),
            or_generic(clean_command_display(&pick(&["CommandLine", "Command", "Input", "CommandId"]))),
        ),
        "view_file" | "read_file" | "list_dir" | "read_resource" => (
            "Ler".into(),
            or_generic(pick(&["AbsolutePath", "Path", "File", "DirectoryPath", "Uri"])),
        ),
        "write_to_file" | "write_file" | "edit_file" | "replace_file_content" | "multi_replace_file_content" | "sed_file" | "notebook_edit" => (
            "Arquivos".into(),
            or_generic(pick(&["TargetFile", "AbsolutePath", "Path", "File"])),
        ),
        "invoke_subagent" | "define_subagent" | "manage_subagents" | "send_message" => {
            let role = pick(&["Role", "Name", "TypeName", "Action", "Recipient"]);
            let ty = pick(&["TypeName"]);
            let desc = if !role.is_empty() && !ty.is_empty() && role != ty {
                format!("{} ({})", role, ty)
            } else {
                or_generic(role)
            };
            ("Subagente".into(), desc)
        }
        "update_steps" => {
            let summary = params["steps"]
                .as_array()
                .map(|arr| {
                    let done = arr.iter().filter(|s| s["status"].as_str() == Some("done")).count();
                    let cur = arr
                        .iter()
                        .find(|s| s["status"].as_str() == Some("in_progress"))
                        .and_then(|s| s["title"].as_str())
                        .unwrap_or("");
                    if !cur.is_empty() {
                        format!("{}/{} · {}", done, arr.len(), cur)
                    } else {
                        format!("{}/{} concluídos", done, arr.len())
                    }
                })
                .unwrap_or_else(|| "Atualizando etapas".into());
            ("Plano".into(), summary)
        }
        "manage_task" | "schedule" => (
            "Tarefa".into(),
            or_generic(pick(&["Action", "Prompt", "TaskId"])),
        ),
        "run_workflow" => (
            "Workflow".into(),
            or_generic(pick(&["Description", "ScriptPath"])),
        ),
        "grep_search" | "find_by_name" => (
            "Buscar".into(),
            or_generic(pick(&["Query", "Pattern", "SearchPattern", "SearchPath", "SearchDirectory"])),
        ),
        "search_web" | "read_url_content" | "open_browser_url" | "read_browser_page" => (
            "Web".into(),
            or_generic(pick(&["Query", "query", "Url", "URL", "url"])),
        ),
        "call_mcp_tool" => {
            let inner = pick(&["ToolName", "tool_name", "Tool", "Name", "name"]);
            let args = ["Arguments", "arguments", "Args", "Input"]
                .iter()
                .map(|k| &params[*k])
                .find(|v| !v.is_null())
                .cloned()
                .unwrap_or(Value::Null);
            let args = match args {
                Value::String(ref s) => serde_json::from_str::<Value>(s).unwrap_or(args),
                other => other,
            };
            if inner.is_empty() {
                ("MCP".into(), generic())
            } else {
                format_tool_display(&inner, &args)
            }
        }
        _ => {
            if raw_name.ends_with("solas_browser") || raw_name.ends_with("solas_pc") || raw_name.ends_with("solas_save_sound") || raw_name == "solas_title" || raw_name.ends_with("__solas_title")
                || raw_name == "solas_thread" || raw_name.ends_with("__solas_thread")
                || raw_name == "solas_ask" || raw_name.ends_with("__solas_ask")
                || raw_name == "solas_skill_read"
                || raw_name.ends_with("__solas_skill_read")
                || raw_name == "solas_server"
                || raw_name.ends_with("__solas_server")
                || raw_name == "solas_doc"
                || raw_name.ends_with("__solas_doc")
                || raw_name == "solas_skill_manage"
                || raw_name.ends_with("__solas_skill_manage")
            {
                format_tool_display(raw_name, params)
            } else {
                (raw_name.to_string(), generic())
            }
        }
    }
}

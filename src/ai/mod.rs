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
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub mod agents;
pub mod instructions;
pub mod mcp;
pub mod media;
pub mod scheduler;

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
    pub created_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiToolEvent {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    /// "running" | "done" | "error"
    pub status: String,
    #[serde(default)]
    pub output: String,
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
    #[serde(default)]
    pub pinned: bool,
    pub created_at: u64,
    pub updated_at: u64,
    #[serde(default)]
    pub messages: Vec<AiMessage>,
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
    pub created_at: u64,
    pub updated_at: u64,
    pub message_count: usize,
    pub preview: String,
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
            id: "claude-opus-5-5".into(),
            name: "Claude Opus 5.5".into(),
            description: "Máxima capacidade para engenharia, arquitetura e raciocínio complexo.".into(),
            badge: "Padrão".into(),
            section: "main".into(),
            effort_levels: eff.clone(),
            default_effort: "medium".into(),
        },
        AiModelInfo {
            id: "claude-sonnet-5-5".into(),
            name: "Claude Sonnet 5.5".into(),
            description: "Equilíbrio ideal entre velocidade, código e raciocínio diário.".into(),
            badge: String::new(),
            section: "main".into(),
            effort_levels: eff.clone(),
            default_effort: "medium".into(),
        },
        AiModelInfo {
            id: "claude-fable-5-2".into(),
            name: "Claude Fable 5.2".into(),
            description: "Modelo especializado executado sob créditos de uso.".into(),
            badge: "Créditos".into(),
            section: "main".into(),
            effort_levels: eff.clone(),
            default_effort: "medium".into(),
        },
        AiModelInfo {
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
            id: "gpt-6.2-sol".into(),
            name: "GPT-6.2-Sol".into(),
            description: "Fast, go-to model for coding and everyday work.".into(),
            badge: "Padrão".into(),
            section: "main".into(),
            effort_levels: default_codex_effort_levels(true),
            default_effort: "low".into(),
        },
        AiModelInfo {
            id: "gpt-6.2-astra".into(),
            name: "GPT-6.2-Astra".into(),
            description: "Most capable model for complex coding and professional work.".into(),
            badge: "Pro".into(),
            section: "main".into(),
            effort_levels: default_codex_effort_levels(true),
            default_effort: "low".into(),
        },
        AiModelInfo {
            id: "gpt-6.1-terra".into(),
            name: "GPT-6.1 Terra".into(),
            description: "Efficient model for visual understanding and agentic work.".into(),
            badge: String::new(),
            section: "main".into(),
            effort_levels: default_codex_effort_levels(true),
            default_effort: "low".into(),
        },
        AiModelInfo {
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
    let sys_dir = home_dir().join(".claude\\cache\\model-catalog");
    if sys_dir != dirs[0] {
        dirs.push(sys_dir);
    }

    for dir in dirs {
        let Some(file) = newest_claude_catalog_file(&dir) else {
            continue;
        };
        let Ok(raw) = std::fs::read_to_string(&file) else {
            continue;
        };
        let Ok(val) = serde_json::from_str::<Value>(&raw) else {
            continue;
        };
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

/// `loadCodeAssist` (projeto + plano) → `fetchAvailableModels` (`quotaInfo` por modelo).
/// Modelos do mesmo provedor compartilham o pool: uma barra por grupo (Gemini, Claude…).
fn fetch_antigravity_quota(token: &str) -> Result<(QuotaSnapshot, Option<String>), String> {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .build();
    let lca = agy_post(
        &agent,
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

    let pct = |f: f64| (f * 1000.0).round() / 10.0;
    let win_label = |w: &str| match w {
        "5h" => "5 horas".to_string(),
        "weekly" => "Semanal".to_string(),
        "daily" => "Diário".to_string(),
        other => other.to_string(),
    };
    let mut buckets: Vec<QuotaBucket> = Vec::new();
    for (name, frac, reset) in &groups {
        if let Some((_, wins)) = sum_groups.iter().find(|(l, _)| l == name) {
            let mut wins = wins.clone();
            wins.sort_by_key(|w| match w.0.as_str() { "5h" => 0, "weekly" => 1, _ => 2 });
            for (w, f, r) in wins {
                let r = if r.is_none() && w == "5h" { reset.clone() } else { r };
                buckets.push(QuotaBucket { label: format!("{} · {}", name, win_label(&w)), remaining: pct(f), resets_at: r });
            }
        } else {
            // Sem resumo para o grupo: só a janela por modelo (a de 5h)
            buckets.push(QuotaBucket { label: format!("{} · 5 horas", name), remaining: pct(*frac), resets_at: reset.clone() });
        }
    }
    // Grupos que só aparecem no resumo
    for (name, wins) in &sum_groups {
        if groups.iter().any(|g| &g.0 == name) {
            continue;
        }
        for (w, f, r) in wins {
            buckets.push(QuotaBucket { label: format!("{} · {}", name, win_label(w)), remaining: pct(*f), resets_at: r.clone() });
        }
    }

    let effective = buckets.iter().map(|b| b.remaining).fold(100.0_f64, f64::min);
    let first = buckets[0].clone();
    let second = buckets.get(1).cloned();
    Ok((
        QuotaSnapshot {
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
        },
        plan,
    ))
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

fn fetch_claude_quota(access_token: &str) -> Result<QuotaSnapshot, String> {
    if access_token.is_empty() {
        return Err("Token OAuth não encontrado localmente".into());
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
            let body = r.into_string().map_err(|e| format!("Falha ao ler resposta: {}", e))?;
            let val: Value = serde_json::from_str(&body).map_err(|e| format!("JSON inválido: {}", e))?;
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
        Err(ureq::Error::Status(429, _)) => Err("Rate limit na API de quota (aguarde alguns minutos)".into()),
        Err(ureq::Error::Status(401, _)) => Err("Sessão expirada — clique em Reconectar".into()),
        Err(e) => Err(format!("Falha ao consultar quota Claude: {}", e)),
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

fn pick_folder_native(initial: &str) -> Option<String> {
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

struct InnerState {
    accounts: Vec<AiAccount>,
    projects: Vec<AiProject>,
    agents: Vec<agents::AiAgent>,
    conversations: HashMap<String, AiConversation>,
    schedules: Vec<scheduler::ScheduledTask>,
    last_agent_sync_seq: u64,
    /// task_id -> conv_id da execução agendada ativa
    active_schedule_runs: HashMap<String, String>,
    /// conv_id -> PID do processo CLI ativo
    active_runs: HashMap<String, u32>,
    /// account_id -> PID do processo de login OAuth ativo
    active_auths: HashMap<String, u32>,
}

pub struct AiClient {
    base_dir: PathBuf,
    emit: EventCallback,
    state: Arc<Mutex<InnerState>>,
    mcp: Arc<mcp::McpManager>,
    shutdown_flag: Arc<AtomicBool>,
}

impl AiClient {
    pub fn new(data_dir: &Path, emit: impl Fn(Value) + Send + Sync + 'static) -> Self {
        let base_dir = data_dir.join("ai");
        let _ = std::fs::create_dir_all(base_dir.join("profiles"));
        let _ = std::fs::create_dir_all(base_dir.join("convs"));
        let _ = std::fs::create_dir_all(base_dir.join("attachments"));
        let _ = std::fs::create_dir_all(base_dir.join("files").join("generated"));

        let accounts = Self::load_accounts(&base_dir);
        let projects = Self::load_projects(&base_dir);
        let agents_list = agents::load_agents(&base_dir);
        let conversations = Self::load_conversations(&base_dir);
        let schedules = scheduler::load_schedules(&base_dir);
        let last_agent_sync_seq = agents::read_sync_signal(&base_dir).map(|s| s.seq).unwrap_or(0);
        let emit_cb: EventCallback = Arc::new(emit);
        let mcp = Arc::new(mcp::McpManager::new(base_dir.clone(), emit_cb.clone()));
        let shutdown_flag = Arc::new(AtomicBool::new(false));

        let state = Arc::new(Mutex::new(InnerState {
            accounts,
            projects,
            agents: agents_list,
            conversations,
            schedules,
            last_agent_sync_seq,
            active_schedule_runs: HashMap::new(),
            active_runs: HashMap::new(),
            active_auths: HashMap::new(),
        }));

        // Inicia loop em segundo plano do agendador de tarefas
        Self::spawn_scheduler_loop(
            state.clone(),
            base_dir.clone(),
            emit_cb.clone(),
            mcp.clone(),
            shutdown_flag.clone(),
        );

        Self {
            base_dir,
            emit: emit_cb,
            state,
            mcp,
            shutdown_flag,
        }
    }

    pub fn has_accounts(&self) -> bool {
        self.state
            .lock()
            .map(|s| !s.accounts.is_empty())
            .unwrap_or(false)
    }

    /// Retorna um handler nativo (<1ms) para arquivos locais soltos (`CF_HDROP`) na Área de IA:
    /// dispara o ripple WebGL + som imediatamente e faz o staging em paralelo sem Base64/FileReader.
    pub fn native_file_drop_handler(&self) -> impl Fn(f64, f64, Vec<String>) + 'static {
        let emit = self.emit.clone();
        let base_dir = self.base_dir.clone();
        move |x: f64, y: f64, paths: Vec<String>| {
            if paths.is_empty() {
                return;
            }
            Self::emit_ev_cb(
                &emit,
                "nativeDrop",
                json!({ "x": x, "y": y, "count": paths.len() }),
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
                    json!({ "attachments": staged, "errors": errors, "fromDrop": true }),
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
        let Ok(raw) = std::fs::read_to_string(&p) else {
            return Vec::new();
        };
        let mut list: Vec<AiAccount> = serde_json::from_str(&raw).unwrap_or_default();
        for acc in &mut list {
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
            let _ = std::fs::write(p, s);
        }
    }

    fn load_projects(base_dir: &Path) -> Vec<AiProject> {
        let p = base_dir.join("projects.json");
        let Ok(raw) = std::fs::read_to_string(&p) else {
            return Vec::new();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    fn save_projects_locked(base_dir: &Path, projects: &[AiProject]) {
        let p = base_dir.join("projects.json");
        if let Ok(s) = serde_json::to_string_pretty(projects) {
            let _ = std::fs::write(p, s);
        }
    }

    fn load_conversations(base_dir: &Path) -> HashMap<String, AiConversation> {
        let mut map = HashMap::new();
        let dir = base_dir.join("convs");
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for ent in rd.flatten() {
                let p = ent.path();
                if p.extension().and_then(|e| e.to_str()) == Some("json") {
                    if let Ok(raw) = std::fs::read_to_string(&p) {
                        if let Ok(c) = serde_json::from_str::<AiConversation>(&raw) {
                            map.insert(c.id.clone(), c);
                        }
                    }
                }
            }
        }
        map
    }

    fn save_conversation(base_dir: &Path, conv: &AiConversation) {
        let p = base_dir.join("convs").join(format!("{}.json", conv.id));
        if let Ok(s) = serde_json::to_string_pretty(conv) {
            let _ = std::fs::write(p, s);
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
            self.emit_ev("accounts", json!({ "accounts": st.accounts }));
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
        let team_mem_count = agents::load_team_memory(base_dir).len();
        let list: Vec<Value> = st
            .agents
            .iter()
            .map(|a| {
                let mut v = serde_json::to_value(a).unwrap_or_else(|_| json!({}));
                let mem_count = agents::load_memory(base_dir, &a.id).len();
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
                self.op_connect_account(provider, label, device_auth);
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
                        self.emit_ev("convDetail", json!({ "conv": c, "running": running }));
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
                    if let Some(c) = st.conversations.get_mut(id) {
                        if let Some(t) = v["title"].as_str() {
                            if !t.trim().is_empty() {
                                c.title = t.trim().to_string();
                            }
                        }
                        if let Some(pid) = v["projectId"].as_str() {
                            c.project_id = pid.to_string();
                            if let Some(pcwd) = target_proj_cwd {
                                c.cwd = pcwd;
                            }
                        }
                        if let Some(p) = v["pinned"].as_bool() {
                            c.pinned = p;
                        }
                        if let Some(cwd) = v["cwd"].as_str() {
                            c.cwd = cwd.to_string();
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
                }
                self.emit_conversations();
            }
            "deleteConv" => {
                let id = v["convId"].as_str().unwrap_or("").to_string();
                if let Ok(mut st) = self.state.lock() {
                    if let Some(pid) = st.active_runs.remove(&id) {
                        kill_process_tree(pid);
                    }
                    st.conversations.remove(&id);
                    Self::delete_conversation_file(&self.base_dir, &id);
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
                                    c.cwd = path.clone();
                                    Self::save_conversation(&base_dir, c);
                                }
                            }
                        }
                        Self::emit_ev_cb(&emit, "folderPicked", json!({ "convId": conv_id, "path": path }));
                    }
                });
            }
            "pickFiles" => {
                let current = v["current"].as_str().unwrap_or("").to_string();
                let emit = self.emit.clone();
                let base_dir = self.base_dir.clone();
                std::thread::spawn(move || {
                    let paths = media::pick_files_native(&current);
                    if paths.is_empty() {
                        return;
                    }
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
                        json!({ "attachments": staged, "errors": errors }),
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
            "sendMessage" => {
                let conv_id = v["convId"].as_str().unwrap_or("").to_string();
                let project_id = v["projectId"].as_str().unwrap_or("").to_string();
                let agent_id = v["agentId"].as_str().unwrap_or("").to_string();
                let text = v["text"].as_str().unwrap_or("").to_string();
                let account_id = v["accountId"].as_str().unwrap_or("").to_string();
                let model = v["model"].as_str().unwrap_or("").to_string();
                let cwd = v["cwd"].as_str().unwrap_or("").to_string();
                let perm_mode = v["permMode"].as_str().unwrap_or("agent").to_string();
                let effort = v["effort"].as_str().unwrap_or("medium").to_string();
                let attachments: Vec<AiAttachment> = v
                    .get("attachments")
                    .and_then(|a| serde_json::from_value(a.clone()).ok())
                    .unwrap_or_default();
                self.op_send_message(
                    conv_id,
                    project_id,
                    agent_id,
                    text,
                    account_id,
                    model,
                    cwd,
                    perm_mode,
                    effort,
                    attachments,
                );
            }
            "stopTurn" => {
                let conv_id = v["convId"].as_str().unwrap_or("").to_string();
                if let Ok(mut st) = self.state.lock() {
                    if let Some(pid) = st.active_runs.remove(&conv_id) {
                        kill_process_tree(pid);
                    }
                }
                self.emit_ev("turnStopped", json!({ "convId": conv_id }));
            }
            "listSchedules" => {
                self.emit_schedules();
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
                    Self::execute_scheduled_task_static(
                        self.state.clone(),
                        self.base_dir.clone(),
                        self.emit.clone(),
                        self.mcp.clone(),
                        id,
                        "manual",
                    );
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
            "deleteAgent" => {
                let id = v["agentId"].as_str().unwrap_or("");
                self.op_delete_agent(id);
            }
            "openAgentDm" => {
                let id = v["agentId"].as_str().unwrap_or("");
                self.op_open_agent_dm(id);
            }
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
            _ => {}
        }
    }

    // ───────────────────────────── operações ─────────────────────────────

    fn op_init(&self) {
        self.emit_accounts();
        self.emit_projects();
        self.emit_agents();
        self.emit_conversations();
        self.emit_schedules();
        self.mcp.emit_connections();
        let apps = self.mcp.apps_summary();
        self.emit_ev("instructions", instructions::view(&self.base_dir, &apps));
        self.emit_ev(
            "defaultCwd",
            json!({ "cwd": home_dir().to_string_lossy() }),
        );
        self.op_detect_system();
        self.op_refresh_all_quotas(false);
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

    fn op_connect_account(&self, provider: String, label: String, device_auth: bool) {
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
            created_at: now_secs(),
        };

        if let Ok(mut st) = self.state.lock() {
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
                Self::save_accounts_locked(&self.base_dir, &st.accounts);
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
            cmd.stdin(Stdio::null())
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
                    .filter(|a| a.status == "connected")
                    .map(|a| a.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        for id in ids {
            self.op_refresh_quota(id, force);
        }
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
        if acc.status != "connected" {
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
            // Quota real via Google Cloud Code (mesmas chamadas de leitura que o Antigravity faz)
            let auth = read_antigravity_auth();
            // `agy models` vai à rede: no máximo a cada 6h (ou se ainda não há cache)
            let stale = std::fs::metadata(profile_dir.join("agy_models.txt"))
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .map(|age| age > Duration::from_secs(6 * 3600))
                .unwrap_or(true);
            let mut models = if stale { refresh_antigravity_models(&profile_dir) } else { None };
            let mut quota = match read_agy_access_token() {
                Some(tok) => fetch_antigravity_quota(&tok),
                None => Err(AGY_UNAUTH.to_string()),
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

        let (res, updated_plan, updated_email, updated_models) = if acc.provider == "claude" {
            let cli_bin = find_cli("claude");
            let auth = read_claude_auth(&profile_dir, cli_bin.as_deref());
            let mdls = load_claude_models(&profile_dir);
            let q = fetch_claude_quota(&auth.access_token);
            (
                q,
                (!auth.plan.is_empty()).then_some(auth.plan),
                (!auth.email.is_empty()).then_some(auth.email),
                Some(mdls),
            )
        } else {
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
                    .or_else(|| st.accounts.iter().find(|a| a.status == "connected"))?;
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
            project_id: String::new(),
            agent_id: String::new(),
            account_id: aid,
            provider: prov,
            model: mdl,
            cwd: work_dir,
            perm_mode,
            effort: default_effort(),
            cli_session_id: String::new(),
            cli_session_account_id: String::new(),
            pinned: false,
            created_at: now,
            updated_at: now,
            messages: Vec::new(),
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
        project_id: String,
        agent_id: String,
        text: String,
        account_id: String,
        model: String,
        cwd: String,
        perm_mode: String,
        effort: String,
        attachments: Vec<AiAttachment>,
    ) {
        let trimmed = text.trim();
        let attachments: Vec<AiAttachment> = attachments
            .into_iter()
            .filter(|a| !a.path.trim().is_empty() && Path::new(&a.path).is_file())
            .collect();
        if trimmed.is_empty() && attachments.is_empty() {
            return;
        }

        // Busca conta selecionada
        let acc_opt = self.state.lock().ok().and_then(|st| {
            st.accounts
                .iter()
                .find(|a| a.id == account_id && a.status == "connected")
                .cloned()
        });
        let Some(acc) = acc_opt else {
            self.emit_ev(
                "error",
                json!({ "msg": "Conecte e selecione uma assinatura de IA antes de enviar." }),
            );
            return;
        };

        let chosen_model = if !model.trim().is_empty() {
            model.trim().to_string()
        } else {
            acc.models
                .first()
                .map(|m| m.id.clone())
                .unwrap_or_else(|| {
                    if acc.provider == "claude" {
                        "claude-opus-5-5".into()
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

        let now = now_secs();
        let user_msg = AiMessage {
            id: new_id("msg"),
            role: "user".into(),
            content: trimmed.to_string(),
            thinking: String::new(),
            tools: Vec::new(),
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
        let assistant_placeholder = AiMessage {
            id: assistant_msg_id.clone(),
            role: "assistant".into(),
            content: String::new(),
            thinking: String::new(),
            tools: Vec::new(),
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

        let (work_dir, mut extra_dirs, resume_session_id, history_context, eff_agent_id_opt, agent_sys_opt) = {
            let Ok(mut st) = self.state.lock() else { return };
            if st.active_runs.contains_key(&conv_id) {
                self.emit_ev(
                    "error",
                    json!({ "msg": "Aguarde a resposta atual terminar ou clique em Parar." }),
                );
                return;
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
                // Cada agente trabalha em sua própria pasta dedicada; projetos/pastas extras entram via --add-dir!
                agent_ws = Some(agents::ensure_agent_workspace(&self.base_dir, &ag.id));
                for pid in &ag.project_ids {
                    if let Some(p) = st.projects.iter().find(|p| p.id == *pid) {
                        for f in &p.folders {
                            if !proj_folders.iter().any(|x| x.eq_ignore_ascii_case(f)) {
                                proj_folders.push(f.clone());
                            }
                        }
                    }
                }
                for f in &ag.extra_folders {
                    if !f.trim().is_empty() && !proj_folders.iter().any(|x| x.eq_ignore_ascii_case(f)) {
                        proj_folders.push(f.clone());
                    }
                }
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
                let prompt = agents::build_agent_system_prompt(&self.base_dir, ag, &st.agents, &st.projects);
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
                    agents::save_agents(&self.base_dir, &st.agents);
                }
            }

            if conv_id.is_empty() || !st.conversations.contains_key(&conv_id) {
                conv_id = agent_opt
                    .as_ref()
                    .filter(|a| !a.dm_conv_id.is_empty())
                    .map(|a| a.dm_conv_id.clone())
                    .unwrap_or_else(|| new_id("conv"));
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
                        .unwrap_or_else(|| truncate_str(&title_source, 48)),
                    project_id: eff_project_id.clone(),
                    agent_id: eff_agent_id.clone(),
                    account_id: acc.id.clone(),
                    provider: acc.provider.clone(),
                    model: chosen_model.clone(),
                    cwd: wd,
                    perm_mode: perm_mode.clone(),
                    effort: effort_str.clone(),
                    cli_session_id: String::new(),
                    cli_session_account_id: String::new(),
                    pinned: false,
                    created_at: now,
                    updated_at: now,
                    messages: Vec::new(),
                };
                st.conversations.insert(conv_id.clone(), c);
            }

            let conv = st.conversations.get_mut(&conv_id).unwrap();
            if conv.agent_id.is_empty() && !eff_agent_id.is_empty() {
                conv.agent_id = eff_agent_id.clone();
            }
            if conv.agent_id.is_empty() && (conv.messages.is_empty() || conv.title == "Nova conversa") {
                conv.title = truncate_str(&title_source, 48);
            } else if let Some(ref ag) = agent_opt {
                conv.title = ag.name.clone();
            }
            if !eff_project_id.is_empty() && conv.project_id.is_empty() {
                conv.project_id = eff_project_id.clone();
            }
            if !proj_primary.is_empty() {
                conv.cwd = proj_primary.clone();
            } else if !cwd.trim().is_empty() {
                conv.cwd = cwd.clone();
            }
            conv.account_id = acc.id.clone();
            conv.provider = acc.provider.clone();
            conv.model = chosen_model.clone();
            conv.perm_mode = perm_mode.clone();
            conv.effort = effort_str.clone();
            conv.updated_at = now;

            // Se estamos na mesma conta com sessão CLI válida, fazemos resume nativo!
            // Se o usuário trocou de assinatura/provedor no meio da conversa, montamos um contexto limpo.
            let same_session = !conv.cli_session_id.is_empty()
                && conv.cli_session_account_id == acc.id;

            let resume = if same_session {
                Some(conv.cli_session_id.clone())
            } else {
                None
            };

            let user_turn_text = {
                let att_block = media::format_attachments_prompt(&attachments, &acc.provider);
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

            let ctx = if !same_session && !conv.messages.is_empty() {
                let mut buf = String::from(
                    "Contexto anterior desta conversa (o usuário trocou de modelo/assinatura agora):\n\n",
                );
                let start = conv.messages.len().saturating_sub(10);
                for m in &conv.messages[start..] {
                    let who = if m.role == "user" { "Usuário" } else { "Assistente" };
                    let att_note = if !m.attachments.is_empty() {
                        let names = m
                            .attachments
                            .iter()
                            .map(|a| format!("{} ({})", a.name, a.path))
                            .collect::<Vec<_>>()
                            .join(", ");
                        format!("[Anexos: {}]\n", names)
                    } else {
                        String::new()
                    };
                    buf.push_str(&format!("{}: {}{}\n\n", who, att_note, truncate_str(&m.content, 1800)));
                }
                buf.push_str("Nova mensagem do usuário:\n");
                buf.push_str(&user_turn_text);
                buf
            } else {
                user_turn_text
            };

            conv.messages.push(user_msg.clone());
            conv.messages.push(assistant_placeholder.clone());
            Self::save_conversation(&self.base_dir, conv);

            let wd = if conv.cwd.is_empty() {
                home_dir().to_string_lossy().to_string()
            } else {
                conv.cwd.clone()
            };

            let conv_clone = conv.clone();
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
                }),
            );
            (
                wd,
                proj_extras,
                resume,
                ctx,
                agent_opt.map(|a| a.id),
                agent_sys_opt,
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

        std::thread::spawn(move || {
            let started_at = now_millis();
            let result = if acc.provider == "antigravity" {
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
                    &perm_mode,
                    &effort,
                    resume_session_id.as_deref(),
                    &history_context,
                    &attachments,
                    eff_agent_id_opt.as_deref(),
                    agent_sys_opt.as_deref(),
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
                    &perm_mode,
                    &effort,
                    resume_session_id.as_deref(),
                    &history_context,
                    &attachments,
                    eff_agent_id_opt.as_deref(),
                    agent_sys_opt.as_deref(),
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
                    &perm_mode,
                    &effort,
                    resume_session_id.as_deref(),
                    &history_context,
                    &attachments,
                    eff_agent_id_opt.as_deref(),
                    agent_sys_opt.as_deref(),
                )
            };

            let elapsed = now_millis().saturating_sub(started_at);

            if let Ok(mut st) = state.lock() {
                st.active_runs.remove(&conv_id);
                if let Some(conv) = st.conversations.get_mut(&conv_id) {
                    if let Ok(ref outcome) = result {
                        if !outcome.session_id.is_empty() {
                            conv.cli_session_id = outcome.session_id.clone();
                            conv.cli_session_account_id = acc.id.clone();
                        }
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
                    conv.updated_at = now_secs();
                    Self::save_conversation(&base_dir, conv);
                    let final_msg = conv
                        .messages
                        .iter()
                        .find(|m| m.id == assistant_msg_id)
                        .cloned();
                    let list = Self::summaries_locked(&st);
                    drop(st);
                    Self::emit_ev_cb(
                        &emit,
                        "turnDone",
                        json!({
                            "convId": conv_id,
                            "msg": final_msg,
                            "error": result.err(),
                        }),
                    );
                    Self::emit_ev_cb(&emit, "conversations", json!({ "conversations": list }));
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
        });
    }

    // ───────────────────────────── agendamentos (automações) ─────────────────────────────

    fn parse_schedule_spec(v: &Value) -> scheduler::ScheduleSpec {
        let s = &v["schedule"];
        let kind = s["kind"].as_str().unwrap_or("daily").trim().to_string();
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
            Self::execute_scheduled_task_static(
                self.state.clone(),
                self.base_dir.clone(),
                self.emit.clone(),
                self.mcp.clone(),
                task_id,
                "manual",
            );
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
                Self::execute_scheduled_task_static(
                    self.state.clone(),
                    self.base_dir.clone(),
                    self.emit.clone(),
                    self.mcp.clone(),
                    id,
                    "manual",
                );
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
                    let now = now_secs();
                    let due_ids: Vec<String> = {
                        let Ok(mut st) = state.lock() else { continue };
                        let mut due = Vec::new();
                        let mut changed = false;
                        let InnerState {
                            schedules,
                            active_schedule_runs,
                            ..
                        } = &mut *st;
                        for t in schedules.iter_mut() {
                            if !t.enabled {
                                continue;
                            }
                            if active_schedule_runs.contains_key(&t.id) {
                                continue;
                            }
                            if let Some(next_at) = t.next_run_at {
                                if next_at <= now {
                                    due.push(t.id.clone());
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

                    for id in due_ids {
                        Self::execute_scheduled_task_static(
                            state.clone(),
                            base_dir.clone(),
                            emit.clone(),
                            mcp.clone(),
                            id,
                            "schedule",
                        );
                    }
                }
            });
    }

    fn execute_scheduled_task_static(
        state: Arc<Mutex<InnerState>>,
        base_dir: PathBuf,
        emit: EventCallback,
        mcp: Arc<mcp::McpManager>,
        task_id: String,
        trigger: &str,
    ) {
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
            let Some(task_idx) = st.schedules.iter().position(|x| x.id == task_id) else {
                return;
            };
            let task = st.schedules[task_idx].clone();

            // Resolve assinatura (escolhida ou primeira conectada)
            let acc_opt = if !task.account_id.is_empty() {
                st.accounts
                    .iter()
                    .find(|a| a.id == task.account_id && a.status == "connected")
                    .cloned()
                    .or_else(|| {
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
                let err_msg = "Nenhuma assinatura de IA conectada para executar a tarefa agendada.".to_string();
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
                if let Some(t) = st.schedules.get_mut(task_idx) {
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
                            "claude-opus-5-5".into()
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
                let cid = new_id("conv");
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
                    project_id: task.project_id.clone(),
                    agent_id: String::new(),
                    account_id: acc.id.clone(),
                    provider: acc.provider.clone(),
                    model: chosen_model.clone(),
                    cwd: work_dir.clone(),
                    perm_mode: task.perm_mode.clone(),
                    effort: effort_str.clone(),
                    cli_session_id: String::new(),
                    cli_session_account_id: String::new(),
                    pinned: false,
                    created_at: started_secs,
                    updated_at: started_secs,
                    messages: Vec::new(),
                };
                st.conversations.insert(cid.clone(), c);
                cid
            };

            let user_msg = AiMessage {
                id: new_id("msg"),
                role: "user".into(),
                content: task.prompt.clone(),
                thinking: String::new(),
                tools: Vec::new(),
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
                tools: Vec::new(),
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
            let same_session = !conv.cli_session_id.is_empty() && conv.cli_session_account_id == acc.id;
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

            conv.account_id = acc.id.clone();
            conv.provider = acc.provider.clone();
            conv.model = chosen_model.clone();
            conv.perm_mode = task.perm_mode.clone();
            conv.effort = effort_str.clone();
            conv.cwd = work_dir.clone();
            conv.updated_at = started_secs;
            conv.messages.push(user_msg.clone());
            conv.messages.push(assistant_placeholder.clone());
            Self::save_conversation(&base_dir, conv);
            let conv_clone = conv.clone();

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
        ) = prepared;

        std::thread::spawn(move || {
            let started_ms = now_millis();
            let result = if acc.provider == "antigravity" {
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
                    None,
                    None,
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
                    None,
                    None,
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
                    None,
                    None,
                )
            };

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
                            if !outcome.session_id.is_empty() {
                                conv.cli_session_id = outcome.session_id.clone();
                                conv.cli_session_account_id = acc.id.clone();
                            }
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
                let conv_list = Self::summaries_locked(&st);
                Self::emit_schedules_cb(&emit, &st);
                drop(st);

                Self::emit_ev_cb(
                    &emit,
                    "turnDone",
                    json!({
                        "convId": conv_id,
                        "msg": final_msg,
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
                        "notify": notify_flag,
                    }),
                );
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
            };

            // Cria conversa de DM privada imediatamente usando a pasta própria de trabalho do agente
            let work_dir = agents::ensure_agent_workspace(&self.base_dir, &agent.id);

            let dm_conv = AiConversation {
                id: dm_conv_id.clone(),
                title: agent.name.clone(),
                project_id: String::new(),
                agent_id: agent.id.clone(),
                account_id,
                provider,
                model,
                cwd: work_dir,
                perm_mode,
                effort,
                cli_session_id: String::new(),
                cli_session_account_id: String::new(),
                pinned: false,
                created_at: now,
                updated_at: now,
                messages: Vec::new(),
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
            if st.agents[pos].dm_conv_id.is_empty() {
                st.agents[pos].dm_conv_id = new_id("conv");
                agents::save_agents(&self.base_dir, &st.agents);
            }
            let ag = st.agents[pos].clone();
            let cid = ag.dm_conv_id.clone();

            let work_dir = agents::ensure_agent_workspace(&self.base_dir, &ag.id);
            if !st.conversations.contains_key(&cid) {
                let now = now_secs();
                let conv = AiConversation {
                    id: cid.clone(),
                    title: ag.name.clone(),
                    project_id: String::new(),
                    agent_id: ag.id.clone(),
                    account_id: ag.account_id.clone(),
                    provider: ag.provider.clone(),
                    model: ag.model.clone(),
                    cwd: work_dir,
                    perm_mode: ag.perm_mode.clone(),
                    effort: ag.effort.clone(),
                    cli_session_id: String::new(),
                    cli_session_account_id: String::new(),
                    pinned: false,
                    created_at: now,
                    updated_at: now,
                    messages: Vec::new(),
                };
                Self::save_conversation(&self.base_dir, &conv);
                st.conversations.insert(cid.clone(), conv);
            } else if let Some(conv) = st.conversations.get_mut(&cid) {
                if conv.cwd != work_dir {
                    conv.cwd = work_dir;
                    Self::save_conversation(&self.base_dir, conv);
                }
            }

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
            if let Some(conv) = st.conversations.get_mut(&cid) {
                conv.messages.clear();
                conv.cli_session_id.clear();
                conv.cli_session_account_id.clear();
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
        let memories = agents::load_memory(&self.base_dir, &agent.id);
        let team_memories = agents::load_team_memory(&self.base_dir);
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

        if scope == "team" {
            let mut list = agents::load_team_memory(&self.base_dir);
            agents::add_memory_entry(&mut list, cat, content, tags, imp, pinned, "user", "Você", agents::MAX_TEAM_MEMORIES);
            agents::save_team_memory(&self.base_dir, &list);
        } else if !id.is_empty() {
            let mut list = agents::load_memory(&self.base_dir, id);
            agents::add_memory_entry(&mut list, cat, content, tags, imp, pinned, "user", "Você", agents::MAX_AGENT_MEMORIES);
            agents::save_memory(&self.base_dir, id, &list);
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
        if scope == "team" {
            let mut list = agents::load_team_memory(&self.base_dir);
            list.retain(|m| m.id != mem_id);
            agents::save_team_memory(&self.base_dir, &list);
        } else if !id.is_empty() {
            let mut list = agents::load_memory(&self.base_dir, id);
            list.retain(|m| m.id != mem_id);
            agents::save_memory(&self.base_dir, id, &list);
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
        if scope == "team" {
            let mut list = agents::load_team_memory(&self.base_dir);
            if let Some(m) = list.iter_mut().find(|x| x.id == mem_id) {
                m.pinned = !m.pinned;
            }
            agents::save_team_memory(&self.base_dir, &list);
        } else if !id.is_empty() {
            let mut list = agents::load_memory(&self.base_dir, id);
            if let Some(m) = list.iter_mut().find(|x| x.id == mem_id) {
                m.pinned = !m.pinned;
            }
            agents::save_memory(&self.base_dir, id, &list);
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
        let stream_json_stdin = media::build_claude_stream_json_input(prompt, attachments);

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
        if stream_json_stdin.is_some() {
            cmd.args(["--input-format", "stream-json"]);
        }
        if let Some(mcp_cfg) = mcp.build_claude_mcp_config_for(agent_id) {
            cmd.arg("--mcp-config").arg(mcp_cfg);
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
        // avisa em 1 linha leve apenas no primeiro turno da sessão (zero bloat).
        let is_new_session = resume_id.map(|s| s.is_empty()).unwrap_or(true);
        let mut sys = instructions::render(base_dir, &mcp.apps_summary(), cwd, "Claude Code").unwrap_or_default();
        if let Some(asys) = agent_sys.filter(|s| !s.trim().is_empty()) {
            sys.push_str(asys);
        }
        if is_new_session && Path::new(cwd).is_dir() {
            let cwd_path = Path::new(cwd);
            if cwd_path.join("AGENTS.md").is_file() && !cwd_path.join("CLAUDE.md").is_file() {
                sys.push_str("\n\nThis project defines guidelines in AGENTS.md in the working directory; read it when relevant to the task.");
            }
        }
        // Instruções do Solas valem em todo turno (inclusive --resume), sempre atualizadas
        if !sys.trim().is_empty() {
            // via cmd.exe (claude.cmd do npm) quebras de linha cortariam o argumento
            let via_cmd = bin.extension().map_or(false, |e| e.eq_ignore_ascii_case("cmd"));
            let sys = if via_cmd { sys.replace(['\r', '\n'], " ") } else { sys };
            cmd.args(["--append-system-prompt", sys.trim()]);
        }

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

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Falha ao iniciar claude: {}", e))?;

        let pid = child.id();
        if let Ok(mut st) = state.lock() {
            st.active_runs.insert(conv_id.to_string(), pid);
        }

        if let Some(mut stdin) = child.stdin.take() {
            if let Some(ref ndjson) = stream_json_stdin {
                let _ = stdin.write_all(ndjson.as_bytes());
            } else {
                let _ = stdin.write_all(prompt.as_bytes());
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
                    }
                    "stream_event" => {
                        let inner = &ev["event"];
                        let ity = inner["type"].as_str().unwrap_or("");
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
                        outcome.tokens_in = ev["usage"]["input_tokens"].as_u64().unwrap_or(0)
                            + ev["usage"]["cache_read_input_tokens"].as_u64().unwrap_or(0)
                            + ev["usage"]["cache_creation_input_tokens"].as_u64().unwrap_or(0);
                        outcome.tokens_out = ev["usage"]["output_tokens"].as_u64().unwrap_or(0);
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

        if !status.success() && outcome.final_text.is_empty() {
            let err_text = stderr_buf.lock().map(|b| b.trim().to_string()).unwrap_or_default();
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
        mcp.sync_antigravity_mcp_for(&agy_home, agent_id);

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
        let mut full_prompt = String::new();
        let ue_always = instructions::render_ultra_efficient(base_dir);
        if resume.is_none() || agent_sys.is_some() || ue_always.is_some() {
            let mut combined = String::new();
            if resume.is_none() {
                if let Some(sys) = instructions::render(base_dir, &mcp.apps_summary(), cwd, "Antigravity") {
                    combined.push_str(sys.trim());
                }
            } else if let Some(ref ue) = ue_always {
                combined.push_str(ue);
            }
            if let Some(asys) = agent_sys.filter(|s| !s.trim().is_empty()) {
                combined.push_str(asys);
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
        let pid = child.id();
        if let Ok(mut st) = state.lock() {
            st.active_runs.insert(conv_id.to_string(), pid);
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
            if outcome.final_text.is_empty() {
                return Err(err);
            }
        }
        if !status.success() && outcome.final_text.is_empty() {
            let err_text = stderr_buf.lock().map(|b| b.trim().to_string()).unwrap_or_default();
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
        // Instruções do Solas + identidade do Agente como developer_instructions
        let mut dev_text = instructions::render(base_dir, &mcp.apps_summary(), cwd, "Codex").unwrap_or_default();
        if let Some(asys) = agent_sys.filter(|s| !s.trim().is_empty()) {
            dev_text.push_str(asys);
        }
        let dev_instr = if !dev_text.trim().is_empty() {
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
            mcp.apply_codex_mcp_args_for(&mut cmd, agent_id);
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
            mcp.apply_codex_mcp_args_for(&mut cmd, agent_id);
            cmd.arg("-");
        }

        if Path::new(cwd).is_dir() {
            cmd.current_dir(cwd);
        }
        cmd.env("CODEX_HOME", &profile_dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Falha ao iniciar codex: {}", e))?;

        let pid = child.id();
        if let Ok(mut st) = state.lock() {
            st.active_runs.insert(conv_id.to_string(), pid);
        }

        if let Some(mut stdin) = child.stdin.take() {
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
        let shared_session_id: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(initial_sid));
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
                let mut offset = initial_rollout_offset;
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
                    if let Some(ref sid_s) = sid {
                        if rollout_path.is_none() {
                            rollout_path = media::find_codex_rollout_file(&profile_dir_w, sid_s);
                        }
                        if let Some(ref rp) = rollout_path {
                            if let Ok(mut f) = std::fs::File::open(rp) {
                                let len = f.metadata().map(|m| m.len()).unwrap_or(0);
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
                        let _ = child.wait();
                        let _ = t_rollout.join();
                        if let Some(t) = t_err {
                            let _ = t.join();
                        }
                        return Err(em.to_string());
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
        let _ = t_rollout.join();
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

        if !status.success() && outcome.final_text.is_empty() {
            let err_text = stderr_buf.lock().map(|b| b.trim().to_string()).unwrap_or_default();
            return Err(if err_text.is_empty() {
                format!("Codex encerrou com código {:?}", status.code())
            } else {
                truncate_str(&err_text, 400)
            });
        }

        Ok(outcome)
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
        "write_to_file" | "replace_file_content" | "multi_replace_file_content" | "sed_file" | "notebook_edit" => (
            "Arquivos".into(),
            or_generic(pick(&["TargetFile", "AbsolutePath", "Path", "File"])),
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
        _ => (raw_name.to_string(), generic()),
    }
}

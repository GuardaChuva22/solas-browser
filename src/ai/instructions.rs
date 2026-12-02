//! Instruções de sistema que o Solas injeta nos agentes (Claude Code: `--append-system-prompt`;
//! Codex: `-c developer_instructions=…`; Antigravity: bloco `<solas_instructions>`). Editáveis na página
//! Configurações da Área de IA e guardadas em `<data>/ai/instructions.json`. `{apps}`, `{date}`, `{cwd}`,
//! `{location}` e `{agent}` são trocados a cada turno.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

pub const DEFAULT: &str = r#"You are an agent running inside the AI Area of Solas, the user's desktop browser, on their Windows PC. Today is {date}. Working folder: {cwd}.
User's location (use it for anything location-based — delivery, rides, weather, places): {location}.

## Apps connected in Solas
{apps}

Connected apps are reached ONLY through the Solas connector tools (`solas_tools` to look up a tool's name and parameters, `solas_call` to run it). They are already logged in with the user's accounts.
- When the user names a connected app or service (e.g. "my Tinder", "my Gmail", "my Instagram"), go straight to `solas_call` (use `solas_tools` first only if you don't know the exact tool name or arguments). This is the first and only path.
- Never reach those apps another way: no opening the browser or URLs, no reading cookies, browser profiles or config files, no UI automation, no raw HTTP/API calls through the shell.
- If an app isn't in the list above, say it isn't connected and that it can be connected in AI Area › Connections.
- Apps with several accounts accept a `conta` argument (account label or e-mail) to choose one.

## How to work
- Do what was asked with the fewest steps. Don't explore the PC, home folder or agent config files unless the task needs it.
- Actions that act on the user's behalf in an app (send a message, like/match, post, buy, pay, delete) need their explicit OK first, unless they already asked for exactly that.
- Answer in the user's language, short and direct."#;

pub const DEFAULT_ULTRA_EFFICIENT: &str = r#"## ULTRA-EFFICIENT MODE (ACTIVE — MANDATORY — NEVER IGNORE)
The user enabled Ultra-Efficient Mode. Optimize strictly for minimum tokens, minimum tool calls, and maximum speed without sacrificing accuracy:
- Be concise and direct. Zero filler, zero preamble, zero repetition, zero unnecessary summaries.
- Batch independent tool calls in parallel whenever possible. Never run redundant searches or re-read files/context you already have.
- Read only the exact lines/sections needed instead of whole large files.
- Prefer the shortest, cleanest working path; avoid over-engineering, speculative abstractions, or unrequested refactors.
- Deliver the exact result, fix, or decision immediately in tight bullet points or code."#;

#[derive(Serialize, Deserialize)]
pub struct Instructions {
    /// liga/desliga a injeção
    #[serde(default = "yes")]
    pub enabled: bool,
    /// texto personalizado; None = padrão do Solas (acompanha as atualizações)
    #[serde(default)]
    pub custom: Option<String>,
    /// cidade/endereço do usuário (variável {location})
    #[serde(default)]
    pub location: String,
    /// liga/desliga o modo Ultra Eficiente (injetado em toda mensagem e em todos os agentes)
    #[serde(default)]
    pub ultra_efficient: bool,
    /// texto personalizado do modo Ultra Eficiente; None = padrão do Solas
    #[serde(default)]
    pub custom_ultra_efficient: Option<String>,
}

fn yes() -> bool {
    true
}

impl Default for Instructions {
    fn default() -> Self {
        Instructions {
            enabled: true,
            custom: None,
            location: String::new(),
            ultra_efficient: false,
            custom_ultra_efficient: None,
        }
    }
}

pub fn load(base_dir: &Path) -> Instructions {
    std::fs::read_to_string(base_dir.join("instructions.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(base_dir: &Path, i: &Instructions) {
    if let Ok(s) = serde_json::to_string_pretty(i) {
        let _ = std::fs::write(base_dir.join("instructions.json"), s);
    }
}

/// Estado para a página de configurações e o switch do composer.
pub fn view(base_dir: &Path, apps_preview: &str) -> Value {
    let i = load(base_dir);
    json!({
        "enabled": i.enabled,
        "text": i.custom.clone().unwrap_or_else(|| DEFAULT.to_string()),
        "isDefault": i.custom.is_none(),
        "default": DEFAULT,
        "apps": apps_preview,
        "location": i.location,
        "ultraEfficient": i.ultra_efficient,
        "ultraEfficientText": i.custom_ultra_efficient.clone().unwrap_or_else(|| DEFAULT_ULTRA_EFFICIENT.to_string()),
        "ultraEfficientIsDefault": i.custom_ultra_efficient.is_none(),
        "ultraEfficientDefault": DEFAULT_ULTRA_EFFICIENT,
    })
}

pub fn render_ultra_efficient(base_dir: &Path) -> Option<String> {
    let i = load(base_dir);
    if !i.ultra_efficient {
        return None;
    }
    let txt = i.custom_ultra_efficient.unwrap_or_else(|| DEFAULT_ULTRA_EFFICIENT.to_string());
    if txt.trim().is_empty() {
        None
    } else {
        Some(txt.trim().to_string())
    }
}

/// Texto final do turno, ou None se a injeção estiver desligada (e modo Ultra Eficiente também).
pub fn render(base_dir: &Path, apps: &str, cwd: &str, agent: &str) -> Option<String> {
    let i = load(base_dir);
    let mut out = String::new();
    if i.enabled {
        let tpl = i.custom.unwrap_or_else(|| DEFAULT.to_string());
        if !tpl.trim().is_empty() {
            let date = today();
            let loc = i.location.trim().to_string();
            let tpl = if !loc.is_empty() && !tpl.contains("{location}") {
                format!("{}\nUser's location: {{location}}.", tpl)
            } else {
                tpl
            };
            out.push_str(
                &tpl.replace("{location}", if loc.is_empty() { "not set — use the address saved in the app itself, or ask" } else { &loc })
                    .replace("{apps}", if apps.is_empty() { "(none connected right now)" } else { apps })
                    .replace("{date}", &date)
                    .replace("{cwd}", if cwd.is_empty() { "(none)" } else { cwd })
                    .replace("{agent}", agent),
            );
        }
    }
    if i.ultra_efficient {
        let ue = i.custom_ultra_efficient.unwrap_or_else(|| DEFAULT_ULTRA_EFFICIENT.to_string());
        if !ue.trim().is_empty() {
            if !out.trim().is_empty() {
                out.push_str("\n\n");
            }
            out.push_str(ue.trim());
        }
    }
    if out.trim().is_empty() {
        None
    } else {
        Some(out)
    }
}

/// AAAA-MM-DD (UTC-3; basta para o agente saber o dia).
fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
        - 3 * 3600;
    let z = secs.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{:04}-{:02}-{:02}", y, m, d)
}

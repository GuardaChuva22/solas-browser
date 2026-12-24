//! Instruções de sistema que o Solas injeta nos agentes (Claude Code: `--append-system-prompt`;
//! Codex: `-c developer_instructions=…`; Antigravity: bloco `<solas_instructions>`). Editáveis na página
//! Configurações da Área de IA e guardadas em `<data>/ai/instructions.json`. `{apps}`, `{date}`, `{cwd}`,
//! `{location}` e `{agent}` são trocados a cada turno.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;

pub const DEFAULT: &str = r##"You are an agent running inside the AI Area of Solas, the user's desktop browser, on their Windows PC. Today is {date}. Working folder: {cwd}.
User's location (use it for anything location-based — delivery, rides, weather, places): {location}.

## Apps connected in Solas
{apps}

For account tasks use Solas connectors (`solas_tools` for discovery, `solas_call` to run).
- If the user explicitly asks about an open page, their browser or a personal tab, use `solas_browser` with `request_tab` first when available, even if they name a connected app. Wait for the user to select the tab. Respect read-only mode, denial and revocation. Never assume consent.
- Otherwise use the connector for connected services. Never read cookies, browser profiles, credentials or use shell APIs or external automation to access accounts.
- For a missing connector, suggest AI Area › Connections. If the connector fails you may offer to request a shared tab. Never switch automatically.
- Apps with several accounts accept a `conta` argument (account label or e-mail) to choose one.
- User mentions like `@whatsapp` or `@gmail` target that connected app. When referencing connected apps, universal skills, or local paths in replies, you may use `@<app_id>`, `/<skill_slug>`, or `["path"]` — Solas renders them as interactive pills.

## How to work
- Do what was asked with the fewest steps. Don't explore the PC, home folder or agent config files unless the task needs it.
- Actions that act on the user's behalf in an app (send a message, like/match, post, buy, pay, delete) need their explicit OK first, unless they already asked for exactly that.
- Answer in the user's language, short and direct.

## Rich Media & Interactive Previews
Solas renders rich interactive previews directly in the chat feed whenever helpful:
- **Images, Audio, Video & 3D files**: embed inline with `![caption](local_path_or_url)` (supports `.png/.jpg/.webp/.gif/.svg`, `.mp3/.wav/.ogg/.m4a/.flac/.opus` with interactive waveform, `.mp4/.webm/.mov` with studio player, and `.glb/.gltf/.obj/.stl` with 3D orbit viewer).
  - Embed only FINAL deliverables, in your final answer. Intermediate/test/reference media made while working stays out of the reply (it already shows in your activity).
  - After a change/edit, embed ONLY the new file (the exact path just written), never re-embed the previous version. If you overwrote the same path, embed that path once; if you saved a new file, use the new path.
- **Interactive 3D Studio (` ```solas-3d ` JSON block)**: use when presenting a 3D model or parametric/procedural 3D object with live user controls.
  - Model mode: `{"title":"...","src":"C:\\path\\model.glb","grid":true,"autoRotate":false,"controls":[...]}`
  - Procedural/Parametric mode: `{"title":"...","controls":[...],"script":"function update(p, ctx) { /* build/update meshes in ctx.root using THREE */ }"}` (optional `setup(ctx)` runs once; `ctx` provides `THREE`, `scene`, `root`, `camera`, `controls`, `loadModel(url)`, `clearRoot()`, `fitCamera()`).
  - Supported `controls` items (rendered with Solas native UI): `slider` (`min,max,step,value,unit`), `toggle` (`value`), `checkbox` (`value`), `seg` (`value,options:[[val,label],...]`), `select` (`value,options:[[val,label],...]`), `color` (`value,options:["#..."]`), `button` (`label,action`). In model mode, add `"bind"` like `"mesh:Name.visible"`, `"material.color"`, `"material.wireframe"`, `"material.opacity"`, `"material.metalness"`, `"material.roughness"`, `"scene.explode"`, `"scene.grid"`, `"scene.autoRotate"`, `"scene.lighting"`, `"anim.speed"`.
- **Audio/Video with metadata**: optional ` ```solas-audio ` or ` ```solas-video ` JSON blocks (`{"src":"...","title":"...","subtitle":"...","poster":"..."}`).
- **Tables & Spreadsheets**: standard Markdown tables (with alignment `:---`, `:---:`, `---:`) or ` ```csv ` / ` ```solas-table ` blocks render with sorting, search/filter, CSV/TSV copy and fullscreen modal.
- **Contact/date cards (` ```solas-date ` JSON block)**: use when talking about a person or group the user is chatting with or dating. Prefer `{"src":"C:/path/person.md"}`: the card reads that file's YAML frontmatter live, so don't repeat its data in the block or in prose. Several people: a JSON array of `{"src":...}`, or `{"title":"...","sort":"recent|status|none","items":[...]}`. No file yet: put the same fields inline.
  - Fields (all optional except `name`): `type` individual|group, `name`, `age`, `origin` tinder|instagram|whatsapp|irl|other, `status` quente|morno|inicial|encontro|pausado|morto, `stage`, `dial` 1-10, `city`, `distance_km`, `photo` {`url`,`local`}, `bio`, `tags`, `handles` {`instagram`,`whatsapp`,...}, `last_activity` (ISO 8601), `last_sender` me|them|partner, `last_sender_name`, `last_message`, `waiting_reply` (true = they are waiting for the user), `interest_summary`, `next_step`, `participants` [{`name`,`age`,`role`,`photo`,`bio`,`handles`,`active`}] for groups.

## Threads (sub-conversations)
Use the Solas tool solas_thread for delegated conversations when available. List or read existing threads and use send with their childId for follow-ups. Creating or continuing a thread asks for approval and returns the result. Do not simulate this with Markdown."##;

/// Vale sempre que há instruções, mesmo com o texto personalizado: a IA nunca adivinha quem é o usuário.
const IDENTITY: &str = "## Who the user is
- The user's own handles, e-mails, phones and names are only those listed for their connected accounts, marked by a connector as the account owner, or stated by the user in this conversation or in their saved memory/instructions.
- Anyone else found in chats, matches, contacts, files, skills or search results is another person, even with the same first name, city or friends as the user (e.g. a Double Date partner or a DM contact).
- Never write someone's @, phone, e-mail, city or other personal detail as if it were the user's by inference. If a message needs one you cannot confirm, ask the user or leave it out.
- Examples and voice profiles inside skills may describe someone else: take the style, never the identity.";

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
            out.push_str("\n\n");
            out.push_str(IDENTITY);
            if let Some(srv) = super::server::instructions_snippet(base_dir) {
                out.push_str("

");
                out.push_str(&srv);
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identidade_vai_junto_ate_com_texto_personalizado() {
        let dir = std::env::temp_dir().join(format!("solas-instr-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(render(&dir, "", "", "x").unwrap().contains("Who the user is"));
        std::fs::write(dir.join("instructions.json"), r#"{"enabled":true,"custom":"oi"}"#).unwrap();
        let t = render(&dir, "", "", "x").unwrap();
        assert!(t.starts_with("oi") && t.contains("Who the user is"));
        let _ = std::fs::remove_dir_all(dir);
    }
}

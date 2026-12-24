//! Skills Universais do Solas Browser.
//!
//! Sistema universal de habilidades reutilizáveis que funciona em TODOS os provedores
//! (Claude Code, OpenAI Codex e Antigravity), em TODAS as conversas e em TODOS os agentes:
//! - Persistência em `<data>/ai/skills.json` + espelho padrão `<data>/ai/skills/<slug>/SKILL.md`
//! - Progressive Disclosure: índice leve no prompt + leitura sob demanda via `solas_skill_read`
//!   + suporte a ativação `always` (sempre injetada) e invocação direta `/slug`
//! - Criação e gestão nativa de skills por agentes e conversas via `solas_skill_manage`
//!   com atribuição automática de autoria (`createdBy`, `createdByName`, `createdByProvider`)
//! - Detecção automática e migração 1-clique de skills do Claude Code, Codex e Antigravity

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::agents;

fn default_true() -> bool {
    true
}
fn default_activation() -> String {
    "auto".to_string()
}
fn default_scope() -> String {
    "global".to_string()
}
fn default_category() -> String {
    "custom".to_string()
}
fn default_icon() -> String {
    "sparkles".to_string()
}
fn default_created_by() -> String {
    "user".to_string()
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn new_skill_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u128;
    format!("skill_{:x}{:x}", nanos, pid)
}

fn home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("C:\\"))
}

pub fn slugify(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.trim().chars() {
        let lower = match ch {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'É' | 'È' | 'Ê' | 'Ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'Í' | 'Ì' | 'Î' | 'Ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'Ú' | 'Ù' | 'Û' | 'Ü' => 'u',
            'ç' | 'Ç' => 'c',
            'ñ' | 'Ñ' => 'n',
            _ => ch.to_ascii_lowercase(),
        };
        if lower.is_ascii_alphanumeric() {
            out.push(lower);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "skill".to_string()
    } else if trimmed.len() > 64 {
        trimmed[..64].trim_matches('-').to_string()
    } else {
        trimmed
    }
}

pub fn unique_slug(existing: &[SolasSkill], desired: &str, ignore_id: Option<&str>) -> String {
    let base = slugify(desired);
    let taken = |cand: &str| {
        existing.iter().any(|s| {
            ignore_id.map_or(true, |ig| s.id != ig) && s.slug.eq_ignore_ascii_case(cand)
        })
    };
    if !taken(&base) {
        return base;
    }
    for n in 2..=999 {
        let cand = format!("{}-{}", base, n);
        if !taken(&cand) {
            return cand;
        }
    }
    format!("{}-{}", base, now_secs() % 10_000)
}

fn provider_display_name(p: &str) -> &'static str {
    match p.to_ascii_lowercase().as_str() {
        "claude" | "claude-code" | "claude code" => "Claude Code",
        "codex" | "openai" => "Codex",
        "antigravity" | "agy" => "Antigravity",
        _ => "Assistente IA",
    }
}

// ───────────────────────────── modelos de dados ─────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SolasSkill {
    pub id: String,
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_category")]
    pub category: String,
    #[serde(default)]
    pub trigger: String,
    pub instructions: String,
    #[serde(default)]
    pub examples: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_icon")]
    pub icon: String,
    #[serde(default)]
    pub color: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// "auto" (índice + leitura sob demanda) | "always" (injetada sempre) | "manual" (apenas /slug ou leitura explícita)
    #[serde(default = "default_activation")]
    pub activation: String,
    /// "global" (todos os chats e agentes) | "agents" (apenas agent_ids listados)
    #[serde(default = "default_scope")]
    pub scope: String,
    #[serde(default)]
    pub agent_ids: Vec<String>,
    /// "user" | "agent" | "chat" | "migrated"
    #[serde(default = "default_created_by")]
    pub created_by: String,
    /// Nome legível do criador (ex.: "Nova", "Claude Code", "Codex", "Antigravity")
    #[serde(default)]
    pub created_by_name: String,
    #[serde(default)]
    pub created_by_agent_id: String,
    /// "claude" | "codex" | "antigravity" | ""
    #[serde(default)]
    pub created_by_provider: String,
    /// "claude" | "codex" | "antigravity" | ""
    #[serde(default)]
    pub migrated_from: String,
    #[serde(default)]
    pub source_path: String,
    #[serde(default)]
    pub companion_files: Vec<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub use_count: u64,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedExternalSkill {
    /// "claude" | "codex" | "antigravity"
    pub source: String,
    pub source_label: String,
    pub origin_kind: String, // "user" | "solas-profile" | "project"
    pub slug: String,
    pub name: String,
    pub description: String,
    pub trigger: String,
    pub category: String,
    pub tags: Vec<String>,
    pub instructions: String,
    pub path: String,
    pub display_path: String,
    pub companion_files: Vec<String>,
    pub already_migrated: bool,
}

#[derive(Clone, Debug, Default)]
pub struct SkillActor {
    pub agent_id: Option<String>,
    pub provider: Option<String>,
    pub conv_id: Option<String>,
}

// ───────────────────────────── persistência & espelho SKILL.md ─────────────────────────────

pub fn skills_dir(base_dir: &Path) -> PathBuf {
    base_dir.join("skills")
}

pub fn skill_folder(base_dir: &Path, slug: &str) -> PathBuf {
    skills_dir(base_dir).join(slugify(slug))
}

pub fn load_skills(base_dir: &Path) -> Vec<SolasSkill> {
    let p = base_dir.join("skills.json");
    let Some(raw) = crate::store::read(&p) else {
        return Vec::new();
    };
    let mut list: Vec<SolasSkill> = serde_json::from_str(&raw).unwrap_or_default();
    sort_skills(&mut list);
    list
}

pub fn sort_skills(list: &mut [SolasSkill]) {
    list.sort_by(|a, b| {
        b.pinned
            .cmp(&a.pinned)
            .then_with(|| b.enabled.cmp(&a.enabled))
            .then_with(|| b.updated_at.cmp(&a.updated_at))
    });
}

pub fn save_skills(base_dir: &Path, list: &[SolasSkill]) {
    let _ = std::fs::create_dir_all(skills_dir(base_dir));
    let p = base_dir.join("skills.json");
    if let Ok(s) = serde_json::to_string_pretty(list) {
        let _ = crate::store::save(&p, s);
    }
}

pub fn sync_skill_markdown(base_dir: &Path, skill: &SolasSkill) {
    let dir = skill_folder(base_dir, &skill.slug);
    let _ = std::fs::create_dir_all(&dir);
    let esc = |s: &str| s.replace('"', "'").replace(['\r', '\n'], " ");
    let mut md = String::from("---\n");
    md.push_str(&format!("name: \"{}\"\n", esc(&skill.name)));
    md.push_str(&format!("slug: \"{}\"\n", esc(&skill.slug)));
    if !skill.description.trim().is_empty() {
        md.push_str(&format!("description: \"{}\"\n", esc(skill.description.trim())));
    }
    if !skill.trigger.trim().is_empty() {
        md.push_str(&format!("trigger: \"{}\"\n", esc(skill.trigger.trim())));
    }
    md.push_str(&format!("category: \"{}\"\n", esc(&skill.category)));
    md.push_str(&format!("activation: \"{}\"\n", esc(&skill.activation)));
    if !skill.tags.is_empty() {
        let tags_s = skill
            .tags
            .iter()
            .map(|t| format!("\"{}\"", esc(t)))
            .collect::<Vec<_>>()
            .join(", ");
        md.push_str(&format!("tags: [{}]\n", tags_s));
    }
    if !skill.created_by.is_empty() {
        md.push_str(&format!("created_by: \"{}\"\n", esc(&skill.created_by)));
    }
    if !skill.created_by_name.is_empty() {
        md.push_str(&format!("created_by_name: \"{}\"\n", esc(&skill.created_by_name)));
    }
    md.push_str("---\n\n");
    md.push_str(skill.instructions.trim());
    md.push('\n');
    let _ = std::fs::write(dir.join("SKILL.md"), md);
}

pub fn delete_skill_folder(base_dir: &Path, slug: &str) {
    let dir = skill_folder(base_dir, slug);
    if dir.exists() {
        let _ = std::fs::remove_dir_all(dir);
    }
}

// ───────────────────────────── injeção universal nos provedores ─────────────────────────────

fn skill_applies_to(skill: &SolasSkill, agent_id: Option<&str>) -> bool {
    if !skill.enabled {
        return false;
    }
    if skill.scope != "agents" || skill.agent_ids.is_empty() {
        return true;
    }
    match agent_id.filter(|s| !s.is_empty()) {
        Some(aid) => skill.agent_ids.iter().any(|x| x == aid),
        None => false,
    }
}

/// Detecta invocações explícitas `/slug` na mensagem do usuário.
fn find_invoked_slugs(prompt: &str, skills: &[&SolasSkill]) -> Vec<String> {
    let mut matched = Vec::new();
    let lower = prompt.to_ascii_lowercase();
    for sk in skills {
        let token = format!("/{}", sk.slug.to_ascii_lowercase());
        if let Some(pos) = lower.find(&token) {
            let before_ok = pos == 0
                || lower[..pos]
                    .chars()
                    .next_back()
                    .map(|c| c.is_whitespace() || matches!(c, '(' | '[' | '"' | '\'' | ',' | ';'))
                    .unwrap_or(true);
            let after_idx = pos + token.len();
            let after_ok = after_idx >= lower.len()
                || lower[after_idx..]
                    .chars()
                    .next()
                    .map(|c| c.is_whitespace() || matches!(c, '.' | ',' | ':' | ';' | ')' | ']' | '!' | '?'))
                    .unwrap_or(true);
            if before_ok && after_ok {
                matched.push(sk.slug.clone());
            }
        }
    }
    matched
}

/// Renderiza o bloco universal de Skills do Solas para injeção no system prompt
/// (Claude Code `--append-system-prompt`, Codex `developer_instructions`, Antigravity `<solas_instructions>`).
/// Separa o bloco de Skills em (estável, invocado-neste-turno).
/// O estável vai no system prompt e só muda quando o usuário edita skills — assim o
/// cache de prompt do provedor não é invalidado a cada `/slug` (o que re-processava
/// a conversa inteira e queimava o limite da assinatura). O invocado vai na mensagem do turno.
pub fn render_prompt_parts(base_dir: &Path, agent_id: Option<&str>, user_prompt: &str) -> (String, String) {
    let mut all = load_skills(base_dir);
    let applicable_idx: Vec<usize> = all
        .iter()
        .enumerate()
        .filter(|(_, s)| skill_applies_to(s, agent_id))
        .map(|(i, _)| i)
        .collect();

    let applicable_refs: Vec<&SolasSkill> = applicable_idx.iter().map(|&i| &all[i]).collect();
    let invoked_slugs = find_invoked_slugs(user_prompt, &applicable_refs);

    // Incrementa use_count para skills invocadas explicitamente via /slug
    if !invoked_slugs.is_empty() {
        let mut touched = false;
        for &idx in &applicable_idx {
            if invoked_slugs.iter().any(|sl| sl.eq_ignore_ascii_case(&all[idx].slug)) {
                all[idx].use_count = all[idx].use_count.saturating_add(1);
                touched = true;
            }
        }
        if touched {
            save_skills(base_dir, &all);
        }
    }

    let mut out = String::from("\n\n## Solas Universal Skills\n");
    out.push_str(
        "Solas provides universal Skills shared across Claude Code, Codex, Antigravity, and all agents. \
You can read any skill with `solas_skill_read(skill=\"<slug>\")` and create, update, toggle, or delete universal skills whenever the user asks (or asks to save a reusable workflow as a skill) using `solas_skill_manage`.\n",
    );

    if applicable_idx.is_empty() {
        return (out, String::new());
    }

    let mut always_full: Vec<&SolasSkill> = Vec::new();
    let mut invoked_full: Vec<&SolasSkill> = Vec::new();
    let mut auto_index: Vec<&SolasSkill> = Vec::new();
    let mut manual_index: Vec<&SolasSkill> = Vec::new();

    for &idx in &applicable_idx {
        let sk = &all[idx];
        let is_invoked = invoked_slugs.iter().any(|sl| sl.eq_ignore_ascii_case(&sk.slug));
        if is_invoked {
            invoked_full.push(sk);
        }
        if sk.activation == "always" {
            always_full.push(sk);
        } else if sk.activation == "manual" {
            manual_index.push(sk);
        } else {
            auto_index.push(sk);
        }
    }

    let mut invoked_out = String::new();
    if !invoked_full.is_empty() {
        invoked_out.push_str("\n### Explicitly Activated Skills (FOLLOW STRICTLY THIS TURN)\n");
        for sk in invoked_full {
            append_full_skill(&mut invoked_out, base_dir, sk);
        }
    }

    if !always_full.is_empty() {
        out.push_str("\n### Always-Active Skills (APPLY WHENEVER RELEVANT)\n");
        for sk in always_full {
            append_full_skill(&mut out, base_dir, sk);
        }
    }

    if !auto_index.is_empty() {
        out.push_str(
            "\n### Available On-Demand Skills (Progressive Disclosure)\n\
When the user's task matches a skill below, you MUST call `solas_skill_read(skill=\"<slug>\")` BEFORE proceeding and follow its instructions faithfully:\n",
        );
        for sk in auto_index {
            let mut line = format!("- `/{}` — **{}**", sk.slug, sk.name);
            if !sk.description.trim().is_empty() {
                line.push_str(&format!(": {}", one_line(sk.description.trim(), 160)));
            }
            if !sk.trigger.trim().is_empty() {
                line.push_str(&format!(" _(when: {})_", one_line(sk.trigger.trim(), 120)));
            }
            out.push_str(&line);
            out.push('\n');
        }
    }

    if !manual_index.is_empty() {
        let slugs: Vec<String> = manual_index
            .iter()
            .map(|s| format!("`/{}` ({})", s.slug, s.name))
            .collect();
        out.push_str(&format!(
            "\nManual skills (load via `solas_skill_read` only if explicitly requested): {}.\n",
            slugs.join(", ")
        ));
    }

    (out, invoked_out)
}

fn append_full_skill(out: &mut String, base_dir: &Path, sk: &SolasSkill) {
    out.push_str(&format!("\n#### {} (`/{}`)\n", sk.name, sk.slug));
    if !sk.trigger.trim().is_empty() {
        out.push_str(&format!("_When to apply:_ {}\n", sk.trigger.trim()));
    }
    let body = sk.instructions.trim();
    if body.chars().count() > 6000 {
        let cut: String = body.chars().take(6000).collect();
        out.push_str(&cut);
        out.push_str(&format!(
            "\n… _(truncated; call `solas_skill_read(skill=\"{}\")` for full text)_\n",
            sk.slug
        ));
    } else {
        out.push_str(body);
        out.push('\n');
    }
    if !sk.companion_files.is_empty() {
        let folder = skill_folder(base_dir, &sk.slug);
        out.push_str(&format!(
            "_Companion files in `{}`:_ {}\n",
            folder.display(),
            sk.companion_files.join(", ")
        ));
    }
}

fn one_line(s: &str, max_chars: usize) -> String {
    let flat = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= max_chars {
        flat
    } else {
        let mut t: String = flat.chars().take(max_chars).collect();
        t.push('…');
        t
    }
}

// ───────────────────────────── skills de projeto (detectadas nas pastas, ativadas por /slug) ─────────────────────────────
//
// Não entram na lista de Skills Universais nem no system prompt: o Solas só as detecta nas
// pastas do projeto da conversa e injeta a skill inteira na mensagem quando o usuário a chama
// com `/slug`. Cada projeto guarda as suas num lugar diferente, então varremos os locais
// conhecidos das CLIs + qualquer pasta `skills` rasa dentro do projeto.

/// Pastas pesadas/geradas que nunca contêm skills do projeto.
const PROJECT_SKIP_DIRS: &[&str] = &[
    "node_modules", "target", ".git", "dist", "build", "out", "vendor", "venv", ".venv", "__pycache__",
    ".next", ".nuxt", ".svelte-kit", ".turbo", ".cache", "coverage", "bin", "obj", ".idea", ".vscode",
    "packages-cache", "Pods", "DerivedData",
];

/// Uma pasta só é varrida se for de um projeto de verdade (nunca a home inteira ou a raiz do disco).
fn is_scannable_project_root(root: &Path) -> bool {
    if !root.is_dir() || root.parent().is_none() {
        return false;
    }
    let home = home_dir();
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    canon(root) != canon(&home)
}

/// Procura pastas chamadas `skills` (qualquer caixa) até 3 níveis abaixo da raiz.
fn find_nested_skill_dirs(root: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 3 || out.len() >= 24 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(root) else { return };
    for ent in rd.flatten() {
        let Ok(ft) = ent.file_type() else { continue };
        if !ft.is_dir() {
            continue;
        }
        let name = ent.file_name().to_string_lossy().to_string();
        if PROJECT_SKIP_DIRS.iter().any(|d| d.eq_ignore_ascii_case(&name)) {
            continue;
        }
        let path = ent.path();
        if name.eq_ignore_ascii_case("skills") {
            out.push(path);
            continue;
        }
        find_nested_skill_dirs(&path, depth + 1, out);
    }
}

/// Skills encontradas nas pastas do projeto (primeira ocorrência de cada slug vence).
pub fn detect_project_skills(folders: &[String]) -> Vec<DetectedExternalSkill> {
    let mut found: Vec<DetectedExternalSkill> = Vec::new();
    let mut seen_paths: HashSet<String> = HashSet::new();
    let mut seen_roots: HashSet<String> = HashSet::new();
    for pf in folders {
        let root = PathBuf::from(pf);
        if !is_scannable_project_root(&root) {
            continue;
        }
        // Locais conhecidos primeiro (definem a prioridade em caso de slug repetido)
        let mut roots: Vec<(&str, &str, PathBuf, &str)> = vec![
            ("claude", ".claude/skills", root.join(".claude").join("skills"), "skills"),
            ("claude", ".claude/commands", root.join(".claude").join("commands"), "commands"),
            ("codex", ".codex/skills", root.join(".codex").join("skills"), "skills"),
            ("codex", ".agents/skills", root.join(".agents").join("skills"), "skills"),
            ("antigravity", ".agent/skills", root.join(".agent").join("skills"), "skills"),
            ("antigravity", ".gemini/skills", root.join(".gemini").join("skills"), "skills"),
            ("project", ".cursor/skills", root.join(".cursor").join("skills"), "skills"),
            ("project", ".github/skills", root.join(".github").join("skills"), "skills"),
            ("project", ".solas/skills", root.join(".solas").join("skills"), "skills"),
            ("project", ".skills", root.join(".skills"), "skills"),
        ];
        let mut nested = Vec::new();
        find_nested_skill_dirs(&root, 0, &mut nested);
        nested.sort();
        for d in nested {
            roots.push(("project", "skills", d, "skills"));
        }
        for (src, _label, dir, mode) in roots {
            if !dir.is_dir() {
                continue;
            }
            let key = std::fs::canonicalize(&dir)
                .unwrap_or_else(|_| dir.clone())
                .to_string_lossy()
                .to_ascii_lowercase();
            if !seen_roots.insert(key) {
                continue;
            }
            let rel = dir
                .strip_prefix(&root)
                .map(|r| r.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| dir.to_string_lossy().to_string());
            let before = found.len();
            scan_external_root(src, &rel, "project", &dir, mode, &root, &[], &mut seen_paths, &mut found);
            // Caminho legível relativo à raiz do projeto
            let proj_name = root.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            for sk in &mut found[before..] {
                if let Ok(r) = Path::new(&sk.path).strip_prefix(&root) {
                    sk.display_path = format!("{}/{}", proj_name, r.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
    let mut seen_slugs: HashSet<String> = HashSet::new();
    found.retain(|s| !s.slug.is_empty() && seen_slugs.insert(s.slug.to_ascii_lowercase()));
    found
}

/// `/slug` aparece como token isolado na mensagem?
fn slug_invoked(lower_prompt: &str, slug: &str) -> bool {
    let token = format!("/{}", slug.to_ascii_lowercase());
    let mut from = 0;
    while let Some(rel) = lower_prompt[from..].find(&token) {
        let pos = from + rel;
        let before_ok = pos == 0
            || lower_prompt[..pos]
                .chars()
                .next_back()
                .map(|c| c.is_whitespace() || matches!(c, '(' | '[' | '"' | '\'' | ',' | ';'))
                .unwrap_or(true);
        let after_idx = pos + token.len();
        let after_ok = after_idx >= lower_prompt.len()
            || lower_prompt[after_idx..]
                .chars()
                .next()
                .map(|c| c.is_whitespace() || matches!(c, '.' | ',' | ':' | ';' | ')' | ']' | '!' | '?'))
                .unwrap_or(true);
        if before_ok && after_ok {
            return true;
        }
        from = after_idx;
    }
    false
}

/// Bloco com as skills de projeto chamadas por `/slug` nesta mensagem (vazio se nenhuma).
/// Vai na mensagem do turno (não no system prompt), então não invalida o cache de prompt.
pub fn render_project_invoked(folders: &[String], prompt: &str) -> String {
    if !prompt.contains('/') {
        return String::new();
    }
    let lower = prompt.to_ascii_lowercase();
    let invoked: Vec<DetectedExternalSkill> = detect_project_skills(folders)
        .into_iter()
        .filter(|s| slug_invoked(&lower, &s.slug))
        .collect();
    if invoked.is_empty() {
        return String::new();
    }
    let mut out = String::from(
        "<solas_project_skills>\nThe user activated these skills from the current project's folder. FOLLOW THEM STRICTLY for this message.\n",
    );
    for sk in invoked {
        out.push_str(&format!("\n## {} (`/{}`)\nSource: {}\n", sk.name, sk.slug, sk.path));
        if !sk.trigger.trim().is_empty() {
            out.push_str(&format!("When to apply: {}\n", sk.trigger.trim()));
        }
        let body = sk.instructions.trim();
        if body.chars().count() > 16_000 {
            out.push_str(&body.chars().take(16_000).collect::<String>());
            out.push_str(&format!("\n… (truncated; read the full file at {})\n", sk.path));
        } else {
            out.push_str(body);
            out.push('\n');
        }
        if !sk.companion_files.is_empty() {
            let dir = Path::new(&sk.path).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            out.push_str(&format!(
                "Companion files of this skill (relative to {}; read them when the instructions reference them): {}\n",
                dir,
                sk.companion_files.join(", ")
            ));
        }
    }
    out.push_str("</solas_project_skills>");
    out
}

// ───────────────────────────── detecção automática (Claude / Codex / Antigravity) ─────────────────────────────

pub fn detect_external_skills(base_dir: &Path, project_folders: &[String]) -> Vec<DetectedExternalSkill> {
    let existing = load_skills(base_dir);
    let home = home_dir();
    let mut found: Vec<DetectedExternalSkill> = Vec::new();
    let mut seen_paths: HashSet<String> = HashSet::new();

    // Lista de diretórios raízes a escanear: (source, label, origin_kind, dir, mode)
    // mode: "skills" = busca subpastas com SKILL.md e arquivos *.md; "commands" = busca *.md recursivamente
    let mut roots: Vec<(&str, &str, &str, PathBuf, &str)> = vec![
        // Claude Code (usuário)
        ("claude", "Claude Code", "user", home.join(".claude").join("skills"), "skills"),
        ("claude", "Claude Code", "user", home.join(".claude").join("commands"), "commands"),
        // OpenAI Codex (usuário)
        ("codex", "Codex", "user", home.join(".codex").join("skills"), "skills"),
        ("codex", "Codex", "user", home.join(".agents").join("skills"), "skills"),
        // Antigravity (usuário)
        ("antigravity", "Antigravity", "user", home.join(".gemini").join("antigravity").join("skills"), "skills"),
        ("antigravity", "Antigravity", "user", home.join(".gemini").join("antigravity").join("global_skills"), "skills"),
        ("antigravity", "Antigravity", "user", home.join(".gemini").join("antigravity-cli").join("skills"), "skills"),
        ("antigravity", "Antigravity", "user", home.join(".gemini").join("skills"), "skills"),
        ("antigravity", "Antigravity", "user", home.join(".agent").join("skills"), "skills"),
    ];

    // Perfis isolados do próprio Solas (caso usuário/CLI tenha instalado skills dentro do perfil)
    let profiles_dir = base_dir.join("profiles");
    if let Ok(rd) = std::fs::read_dir(&profiles_dir) {
        for ent in rd.flatten() {
            let p = ent.path();
            if !p.is_dir() {
                continue;
            }
            let fname = ent.file_name().to_string_lossy().to_ascii_lowercase();
            if fname.starts_with("claude") {
                roots.push(("claude", "Claude Code", "solas-profile", p.join("skills"), "skills"));
                roots.push(("claude", "Claude Code", "solas-profile", p.join("commands"), "commands"));
            } else if fname.starts_with("codex") {
                roots.push(("codex", "Codex", "solas-profile", p.join("skills"), "skills"));
            }
        }
    }
    let agy_home = base_dir.join("agy_home");
    roots.push(("antigravity", "Antigravity", "solas-profile", agy_home.join(".gemini").join("antigravity").join("skills"), "skills"));
    roots.push(("antigravity", "Antigravity", "solas-profile", agy_home.join(".gemini").join("antigravity").join("global_skills"), "skills"));
    roots.push(("antigravity", "Antigravity", "solas-profile", agy_home.join(".gemini").join("antigravity-cli").join("skills"), "skills"));

    // Pastas de projetos vinculados no Solas
    for pf in project_folders {
        let root = PathBuf::from(pf);
        if !root.is_dir() {
            continue;
        }
        roots.push(("claude", "Claude Code", "project", root.join(".claude").join("skills"), "skills"));
        roots.push(("claude", "Claude Code", "project", root.join(".claude").join("commands"), "commands"));
        roots.push(("codex", "Codex", "project", root.join(".codex").join("skills"), "skills"));
        roots.push(("codex", "Codex", "project", root.join(".agents").join("skills"), "skills"));
        roots.push(("antigravity", "Antigravity", "project", root.join(".agent").join("skills"), "skills"));
        roots.push(("antigravity", "Antigravity", "project", root.join(".gemini").join("skills"), "skills"));
    }

    for (src, label, origin_kind, dir, mode) in roots {
        if !dir.is_dir() {
            continue;
        }
        scan_external_root(
            src,
            label,
            origin_kind,
            &dir,
            mode,
            &home,
            &existing,
            &mut seen_paths,
            &mut found,
        );
    }

    found.sort_by(|a, b| {
        a.already_migrated
            .cmp(&b.already_migrated)
            .then_with(|| a.source.cmp(&b.source))
            .then_with(|| a.name.to_ascii_lowercase().cmp(&b.name.to_ascii_lowercase()))
    });
    found
}

#[allow(clippy::too_many_arguments)]
fn scan_external_root(
    source: &str,
    source_label: &str,
    origin_kind: &str,
    root: &Path,
    mode: &str,
    home: &Path,
    existing: &[SolasSkill],
    seen_paths: &mut HashSet<String>,
    out: &mut Vec<DetectedExternalSkill>,
) {
    let Ok(rd) = std::fs::read_dir(root) else {
        return;
    };
    for ent in rd.flatten() {
        let path = ent.path();
        let fname = ent.file_name().to_string_lossy().to_string();
        // Pula pastas internas/ocultas (ex.: .system, builtin, node_modules)
        if fname.starts_with('.') || fname.eq_ignore_ascii_case("builtin") || fname.eq_ignore_ascii_case("node_modules") {
            continue;
        }
        if path.is_dir() {
            if mode == "skills" {
                // Padrão SKILL.md dentro de subpasta
                let skill_md = find_skill_md_in_dir(&path);
                if let Some(md_path) = skill_md {
                    let companions = collect_companion_files(&path, &md_path);
                    push_detected_file(
                        source,
                        source_label,
                        origin_kind,
                        &md_path,
                        Some(&fname),
                        companions,
                        home,
                        existing,
                        seen_paths,
                        out,
                    );
                } else {
                    // Tenta 1 nível adicional (ex.: skills/categoria/minha-skill/SKILL.md)
                    if let Ok(sub_rd) = std::fs::read_dir(&path) {
                        for sub in sub_rd.flatten() {
                            let sp = sub.path();
                            let sname = sub.file_name().to_string_lossy().to_string();
                            if sname.starts_with('.') {
                                continue;
                            }
                            if sp.is_dir() {
                                if let Some(md_path) = find_skill_md_in_dir(&sp) {
                                    let companions = collect_companion_files(&sp, &md_path);
                                    push_detected_file(
                                        source,
                                        source_label,
                                        origin_kind,
                                        &md_path,
                                        Some(&sname),
                                        companions,
                                        home,
                                        existing,
                                        seen_paths,
                                        out,
                                    );
                                }
                            } else if is_markdown_file(&sp) {
                                let stem = sp.file_stem().and_then(|s| s.to_str()).unwrap_or(&sname);
                                push_detected_file(
                                    source,
                                    source_label,
                                    origin_kind,
                                    &sp,
                                    Some(stem),
                                    Vec::new(),
                                    home,
                                    existing,
                                    seen_paths,
                                    out,
                                );
                            }
                        }
                    }
                }
            } else {
                // commands: busca *.md dentro da subpasta
                if let Ok(sub_rd) = std::fs::read_dir(&path) {
                    for sub in sub_rd.flatten() {
                        let sp = sub.path();
                        if sp.is_file() && is_markdown_file(&sp) {
                            let stem = sp.file_stem().and_then(|s| s.to_str()).unwrap_or("command");
                            let fallback = format!("{}-{}", fname, stem);
                            push_detected_file(
                                source,
                                source_label,
                                origin_kind,
                                &sp,
                                Some(&fallback),
                                Vec::new(),
                                home,
                                existing,
                                seen_paths,
                                out,
                            );
                        }
                    }
                }
            }
        } else if path.is_file() && is_markdown_file(&path) {
            let lower = fname.to_ascii_lowercase();
            if lower == "readme.md" || lower == "license.md" {
                continue;
            }
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("skill");
            push_detected_file(
                source,
                source_label,
                origin_kind,
                &path,
                Some(stem),
                Vec::new(),
                home,
                existing,
                seen_paths,
                out,
            );
        }
    }
}

fn find_skill_md_in_dir(dir: &Path) -> Option<PathBuf> {
    for cand in ["SKILL.md", "skill.md", "Skill.md"] {
        let p = dir.join(cand);
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn is_markdown_file(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("mdx"))
        .unwrap_or(false)
}

fn collect_companion_files(skill_dir: &Path, main_file: &Path) -> Vec<String> {
    let mut files = Vec::new();
    collect_files_rec(skill_dir, skill_dir, main_file, 0, &mut files);
    files.sort();
    files
}

fn collect_files_rec(base: &Path, cur: &Path, skip_file: &Path, depth: usize, out: &mut Vec<String>) {
    if depth > 3 || out.len() >= 40 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(cur) else {
        return;
    };
    for ent in rd.flatten() {
        let p = ent.path();
        let name = ent.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.eq_ignore_ascii_case("node_modules") {
            continue;
        }
        if p == skip_file {
            continue;
        }
        if p.is_dir() {
            collect_files_rec(base, &p, skip_file, depth + 1, out);
        } else if p.is_file() {
            if let Ok(rel) = p.strip_prefix(base) {
                out.push(rel.to_string_lossy().replace('\\', "/"));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn push_detected_file(
    source: &str,
    source_label: &str,
    origin_kind: &str,
    path: &Path,
    fallback_name: Option<&str>,
    companion_files: Vec<String>,
    home: &Path,
    existing: &[SolasSkill],
    seen_paths: &mut HashSet<String>,
    out: &mut Vec<DetectedExternalSkill>,
) {
    let canon = std::fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .to_ascii_lowercase();
    if !seen_paths.insert(canon) {
        return;
    }
    let Ok(raw) = std::fs::read_to_string(path) else {
        return;
    };
    if raw.trim().is_empty() {
        return;
    }
    let parsed = parse_skill_markdown(&raw, fallback_name.unwrap_or("skill"));
    let path_str = path.to_string_lossy().to_string();
    let display_path = if let Ok(rel) = path.strip_prefix(home) {
        format!("~\\{}", rel.to_string_lossy())
    } else {
        path_str.clone()
    };

    let already_migrated = existing.iter().any(|s| {
        (!s.source_path.is_empty() && s.source_path.eq_ignore_ascii_case(&path_str))
            || (s.migrated_from.eq_ignore_ascii_case(source)
                && s.slug.eq_ignore_ascii_case(&parsed.slug))
    });

    out.push(DetectedExternalSkill {
        source: source.to_string(),
        source_label: source_label.to_string(),
        origin_kind: origin_kind.to_string(),
        slug: parsed.slug,
        name: parsed.name,
        description: parsed.description,
        trigger: parsed.trigger,
        category: parsed.category,
        tags: parsed.tags,
        instructions: parsed.instructions,
        path: path_str,
        display_path,
        companion_files,
        already_migrated,
    });
}

struct ParsedSkillMd {
    slug: String,
    name: String,
    description: String,
    trigger: String,
    category: String,
    tags: Vec<String>,
    activation: String,
    instructions: String,
}

fn parse_skill_markdown(raw: &str, fallback_slug: &str) -> ParsedSkillMd {
    let text = raw.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let mut fm_name = String::new();
    let mut fm_slug = String::new();
    let mut fm_desc = String::new();
    let mut fm_trigger = String::new();
    let mut fm_cat = String::new();
    let mut fm_tags: Vec<String> = Vec::new();
    let mut fm_always = false;
    let mut body = text.as_str();

    if let Some(rest) = text.strip_prefix("---\n") {
        if let Some(end) = rest.find("\n---") {
            let yaml = &rest[..end];
            let after = &rest[end + 4..];
            body = after.trim_start_matches('\n');
            let mut in_tags_list = false;
            let mut multiline_key: Option<&str> = None;
            for line in yaml.lines() {
                let t = line.trim();
                if t.is_empty() || t.starts_with('#') {
                    continue;
                }
                if (line.starts_with(' ') || line.starts_with('\t')) && in_tags_list {
                    if let Some(item) = t.strip_prefix('-') {
                        let v = unquote(item.trim());
                        if !v.is_empty() {
                            fm_tags.push(v);
                        }
                    }
                    continue;
                }
                if (line.starts_with(' ') || line.starts_with('\t')) && multiline_key.is_some() {
                    match multiline_key {
                        Some("description") => {
                            if !fm_desc.is_empty() {
                                fm_desc.push(' ');
                            }
                            fm_desc.push_str(t);
                        }
                        Some("trigger") => {
                            if !fm_trigger.is_empty() {
                                fm_trigger.push(' ');
                            }
                            fm_trigger.push_str(t);
                        }
                        _ => {}
                    }
                    continue;
                }
                in_tags_list = false;
                multiline_key = None;
                let Some((k, v)) = t.split_once(':') else {
                    continue;
                };
                let key = k.trim().to_ascii_lowercase();
                let val_raw = v.trim();
                if val_raw == "|" || val_raw == ">" || val_raw == "|-" || val_raw == ">-" {
                    if key == "description" {
                        multiline_key = Some("description");
                    } else if key == "trigger" || key == "when" || key == "triggers" {
                        multiline_key = Some("trigger");
                    }
                    continue;
                }
                match key.as_str() {
                    "name" | "title" => fm_name = unquote(val_raw),
                    "slug" | "id" => fm_slug = unquote(val_raw),
                    "description" | "summary" => fm_desc = unquote(val_raw),
                    "trigger" | "triggers" | "when" | "globs" => fm_trigger = unquote(val_raw),
                    "category" => fm_cat = unquote(val_raw),
                    "alwaysapply" | "always_apply" | "always" => {
                        fm_always = val_raw.eq_ignore_ascii_case("true");
                    }
                    "tags" | "keywords" => {
                        if val_raw.is_empty() {
                            in_tags_list = true;
                        } else if val_raw.starts_with('[') && val_raw.ends_with(']') {
                            for item in val_raw[1..val_raw.len() - 1].split(',') {
                                let clean = unquote(item.trim());
                                if !clean.is_empty() {
                                    fm_tags.push(clean);
                                }
                            }
                        } else {
                            for item in val_raw.split(',') {
                                let clean = unquote(item.trim());
                                if !clean.is_empty() {
                                    fm_tags.push(clean);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    // Extrai título do primeiro # Heading se frontmatter não trouxe name
    if fm_name.is_empty() {
        for line in body.lines().take(12) {
            let t = line.trim();
            if let Some(h) = t.strip_prefix("# ") {
                let clean = h.trim();
                if !clean.is_empty() {
                    fm_name = clean.to_string();
                    break;
                }
            }
        }
    }
    if fm_name.is_empty() {
        fm_name = prettify_slug(fallback_slug);
    }

    // Extrai primeira frase/parágrafo como descrição se ausente
    if fm_desc.is_empty() {
        for line in body.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') || t.starts_with("```") || t.starts_with("---") {
                continue;
            }
            let cleaned = t.trim_start_matches(|c| matches!(c, '-' | '*' | '>' | ' '));
            if cleaned.len() >= 8 {
                fm_desc = one_line(cleaned, 220);
                break;
            }
        }
    }

    let slug = if !fm_slug.is_empty() {
        slugify(&fm_slug)
    } else {
        slugify(fallback_slug)
    };
    let category = normalize_category(&fm_cat);
    let activation = if fm_always { "always".into() } else { "auto".into() };

    ParsedSkillMd {
        slug,
        name: fm_name,
        description: fm_desc,
        trigger: fm_trigger,
        category,
        tags: fm_tags,
        activation,
        instructions: body.trim().to_string(),
    }
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    if (t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')) {
        if t.len() >= 2 {
            return t[1..t.len() - 1].trim().to_string();
        }
    }
    t.to_string()
}

fn prettify_slug(s: &str) -> String {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut ch = w.chars();
            match ch.next() {
                Some(f) => format!("{}{}", f.to_uppercase(), ch.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn normalize_category(raw: &str) -> String {
    match raw.trim().to_ascii_lowercase().as_str() {
        "dev" | "code" | "coding" | "engineering" | "desenvolvimento" => "desenvolvimento".into(),
        "writing" | "write" | "copy" | "content" | "escrita" => "escrita".into(),
        "research" | "analysis" | "pesquisa" => "pesquisa".into(),
        "automation" | "workflow" | "ops" | "automacao" | "automação" => "automacao".into(),
        "design" | "ui" | "ux" | "frontend" => "design".into(),
        "productivity" | "produtividade" => "produtividade".into(),
        _ => "custom".into(),
    }
}

fn default_icon_for_category(cat: &str) -> String {
    match cat {
        "desenvolvimento" => "code",
        "escrita" => "penLine",
        "pesquisa" => "compass",
        "automacao" => "zap",
        "design" => "palette",
        "produtividade" => "layers",
        _ => "sparkles",
    }
    .to_string()
}

/// Migra uma skill externa (Claude Code / Codex / Antigravity) para uma Skill Universal do Solas,
/// copiando também arquivos auxiliares da pasta (scripts/, references/, etc.) quando existirem.
pub fn migrate_external_skill(
    base_dir: &Path,
    source_path: &str,
    source: &str,
) -> Result<SolasSkill, String> {
    let src_path = PathBuf::from(source_path);
    if !src_path.is_file() {
        return Err(format!("Arquivo de skill não encontrado: {}", source_path));
    }
    let raw = std::fs::read_to_string(&src_path)
        .map_err(|e| format!("Falha ao ler arquivo da skill: {}", e))?;
    if raw.trim().is_empty() {
        return Err("O arquivo da skill está vazio.".into());
    }

    let is_folder_skill = src_path
        .file_name()
        .and_then(|n| n.to_str())
        .map(|n| n.eq_ignore_ascii_case("skill.md"))
        .unwrap_or(false);
    let fallback_slug = if is_folder_skill {
        src_path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("skill")
    } else {
        src_path
            .file_stem()
            .and_then(|n| n.to_str())
            .unwrap_or("skill")
    };

    let parsed = parse_skill_markdown(&raw, fallback_slug);
    let mut skills = load_skills(base_dir);
    let slug = unique_slug(&skills, &parsed.slug, None);

    // Copia arquivos auxiliares se for skill em diretório (SKILL.md + references/scripts/etc.)
    let mut companion_files = Vec::new();
    if is_folder_skill {
        if let Some(src_dir) = src_path.parent() {
            let companions = collect_companion_files(src_dir, &src_path);
            let dst_dir = skill_folder(base_dir, &slug);
            for rel in companions {
                let from = src_dir.join(&rel);
                let to = dst_dir.join(&rel);
                if let Some(parent) = to.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if std::fs::copy(&from, &to).is_ok() {
                    companion_files.push(rel);
                }
            }
        }
    }

    let now = now_secs();
    let src_norm = match source.to_ascii_lowercase().as_str() {
        "claude" | "claude code" => "claude",
        "codex" => "codex",
        "antigravity" | "agy" => "antigravity",
        _ => "external",
    };
    let src_label = provider_display_name(src_norm);

    let skill = SolasSkill {
        id: new_skill_id(),
        slug: slug.clone(),
        name: parsed.name,
        description: parsed.description,
        category: parsed.category.clone(),
        trigger: parsed.trigger,
        instructions: parsed.instructions,
        examples: Vec::new(),
        tags: parsed.tags,
        icon: default_icon_for_category(&parsed.category),
        color: String::new(),
        enabled: true,
        activation: parsed.activation,
        scope: "global".into(),
        agent_ids: Vec::new(),
        created_by: "migrated".into(),
        created_by_name: src_label.into(),
        created_by_agent_id: String::new(),
        created_by_provider: src_norm.into(),
        migrated_from: src_norm.into(),
        source_path: source_path.to_string(),
        companion_files,
        pinned: false,
        use_count: 0,
        created_at: now,
        updated_at: now,
    };

    sync_skill_markdown(base_dir, &skill);
    skills.insert(0, skill.clone());
    sort_skills(&mut skills);
    save_skills(base_dir, &skills);
    Ok(skill)
}

// ───────────────────────────── ferramentas MCP universais (todos chats e agentes) ─────────────────────────────

pub fn mcp_skill_tools() -> Vec<Value> {
    vec![
        json!({
            "name": "solas_skill_read",
            "title": "Read Solas Universal Skill",
            "description": "Load the full instructions, triggers, examples, and companion files of a Solas Universal Skill by slug or name. Omit `skill` to list all universal skills available in Solas.",
            "annotations": { "readOnlyHint": true, "destructiveHint": false },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "skill": {
                        "type": "string",
                        "description": "Skill slug, ID, or name (e.g. 'code-review-pro'). Omit to list all skills."
                    }
                }
            }
        }),
        json!({
            "name": "solas_skill_manage",
            "title": "Manage Solas Universal Skills",
            "description": "Create, update, toggle, delete, or list universal Solas Skills usable across Claude Code, Codex, Antigravity, and every Solas agent. Skills you create appear immediately in AI Area › Skills tagged with your identity.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": {
                        "type": "string",
                        "enum": ["list", "create", "update", "toggle", "delete"],
                        "description": "Operation to perform."
                    },
                    "skill": {
                        "type": "string",
                        "description": "Target skill ID, slug, or name (required for update, toggle, delete)."
                    },
                    "name": {
                        "type": "string",
                        "description": "Clear human-friendly skill title (required for create)."
                    },
                    "slug": {
                        "type": "string",
                        "description": "Optional kebab-case slug (e.g. 'pr-reviewer'); auto-generated from name if omitted."
                    },
                    "description": {
                        "type": "string",
                        "description": "Concise 1-2 sentence summary of what the skill does and its value."
                    },
                    "trigger": {
                        "type": "string",
                        "description": "When the AI should activate this skill (keywords, user intents, task types)."
                    },
                    "instructions": {
                        "type": "string",
                        "description": "Full Markdown procedure: step-by-step workflow, rules, checklists, edge cases, and expected output format (required for create)."
                    },
                    "category": {
                        "type": "string",
                        "enum": ["desenvolvimento", "escrita", "pesquisa", "automacao", "design", "produtividade", "custom"],
                        "description": "Skill category."
                    },
                    "activation": {
                        "type": "string",
                        "enum": ["auto", "always", "manual"],
                        "description": "auto (default: indexed and loaded on demand), always (injected every turn), or manual (only on /slug)."
                    },
                    "tags": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional searchable tags."
                    },
                    "examples": {
                        "type": "array",
                        "items": { "type": "string" },
                        "description": "Optional example user prompts showing how to invoke the skill."
                    },
                    "icon": {
                        "type": "string",
                        "description": "Optional icon name: sparkles, code, penLine, compass, zap, palette, layers, brain, rocket, terminal, book, shield, wrench."
                    },
                    "enabled": {
                        "type": "boolean",
                        "description": "Enable or pause the skill."
                    },
                    "pinned": {
                        "type": "boolean",
                        "description": "Pin skill to the top of the Skills page."
                    }
                },
                "required": ["action"]
            }
        }),
    ]
}

fn resolve_actor_identity(base_dir: &Path, actor: &SkillActor) -> (String, String, String, String) {
    // Retorna (created_by, created_by_name, created_by_agent_id, created_by_provider)
    if let Some(ref aid) = actor.agent_id.as_deref().filter(|s| !s.is_empty()) {
        let all_agents = agents::load_agents(base_dir);
        if let Some(ag) = all_agents.iter().find(|a| a.id == *aid) {
            return (
                "agent".to_string(),
                ag.name.clone(),
                ag.id.clone(),
                ag.provider.clone(),
            );
        }
    }
    let prov_norm = actor
        .provider
        .as_deref()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let prov_lbl = provider_display_name(&prov_norm).to_string();
    ("chat".to_string(), prov_lbl, String::new(), prov_norm)
}

fn find_skill_pos(skills: &[SolasSkill], q: &str) -> Option<usize> {
    let ql = q.trim().trim_start_matches('/').to_ascii_lowercase();
    if ql.is_empty() {
        return None;
    }
    skills
        .iter()
        .position(|s| s.id.eq_ignore_ascii_case(&ql) || s.slug.eq_ignore_ascii_case(&ql))
        .or_else(|| skills.iter().position(|s| s.name.eq_ignore_ascii_case(&ql)))
        .or_else(|| {
            skills
                .iter()
                .position(|s| s.slug.to_ascii_lowercase().contains(&ql) || s.name.to_ascii_lowercase().contains(&ql))
        })
}

pub fn handle_mcp_skill_tool(
    base_dir: &Path,
    actor: &SkillActor,
    tool_name: &str,
    args: &Value,
) -> Option<(String, bool)> {
    match tool_name {
        "solas_skill_read" => {
            let mut skills = load_skills(base_dir);
            let q = args["skill"].as_str().unwrap_or("").trim();
            if q.is_empty() {
                if skills.is_empty() {
                    return Some(("Nenhuma Solas Skill criada ainda. Você pode criar uma com `solas_skill_manage(action=\"create\", ...)`.".into(), false));
                }
                let mut lines = vec![format!("## Solas Universal Skills ({})", skills.len())];
                for s in &skills {
                    let st = if s.enabled { "ativa" } else { "pausada" };
                    lines.push(format!(
                        "- `/{}` — **{}** [{} · {} · {}] — {}",
                        s.slug,
                        s.name,
                        st,
                        s.activation,
                        s.category,
                        one_line(&s.description, 140)
                    ));
                }
                return Some((lines.join("\n"), false));
            }

            let Some(pos) = find_skill_pos(&skills, q) else {
                return Some((format!("Skill '{}' não encontrada. Chame `solas_skill_read()` sem argumentos para listar todas.", q), true));
            };

            skills[pos].use_count = skills[pos].use_count.saturating_add(1);
            let sk = skills[pos].clone();
            save_skills(base_dir, &skills);
            let actor_id = actor.agent_id.as_deref().unwrap_or("");
            agents::write_sync_signal(base_dir, actor_id, "skill_use", "");

            let mut out = format!("# Skill: {} (`/{}`)\n", sk.name, sk.slug);
            if !sk.description.trim().is_empty() {
                out.push_str(&format!("**Descrição:** {}\n", sk.description.trim()));
            }
            if !sk.trigger.trim().is_empty() {
                out.push_str(&format!("**Quando ativar:** {}\n", sk.trigger.trim()));
            }
            out.push_str(&format!(
                "**Categoria:** {} · **Modo:** {} · **Origem:** {}\n\n",
                sk.category,
                sk.activation,
                if sk.created_by_name.is_empty() { &sk.created_by } else { &sk.created_by_name }
            ));
            out.push_str(sk.instructions.trim());
            out.push('\n');
            if !sk.examples.is_empty() {
                out.push_str("\n## Exemplos\n");
                for ex in &sk.examples {
                    out.push_str(&format!("- {}\n", ex));
                }
            }
            if !sk.companion_files.is_empty() {
                let folder = skill_folder(base_dir, &sk.slug);
                out.push_str(&format!(
                    "\n## Arquivos auxiliares (`{}`)\n{}\n",
                    folder.display(),
                    sk.companion_files
                        .iter()
                        .map(|f| format!("- `{}`", f))
                        .collect::<Vec<_>>()
                        .join("\n")
                ));
            }
            Some((out, false))
        }

        "solas_skill_manage" => {
            let action = args["action"].as_str().unwrap_or("").trim();
            let (created_by, created_by_name, created_by_agent_id, created_by_provider) =
                resolve_actor_identity(base_dir, actor);
            let actor_id_sig = if created_by_agent_id.is_empty() {
                actor.conv_id.clone().unwrap_or_default()
            } else {
                created_by_agent_id.clone()
            };
            let mut skills = load_skills(base_dir);
            let now = now_secs();

            match action {
                "list" => {
                    if skills.is_empty() {
                        return Some(("Nenhuma Solas Skill criada ainda.".into(), false));
                    }
                    let mut lines = vec![format!("## Solas Universal Skills ({})", skills.len())];
                    for s in &skills {
                        let author = match s.created_by.as_str() {
                            "agent" => format!("Agente {}", s.created_by_name),
                            "chat" => format!("Chat {}", s.created_by_name),
                            "migrated" => format!("Migrada de {}", s.created_by_name),
                            _ => "Usuário".into(),
                        };
                        lines.push(format!(
                            "- `{}` (`/{}`) — **{}** | ativa: {} | modo: `{}` | origem: {} | usos: {}",
                            s.id, s.slug, s.name, s.enabled, s.activation, author, s.use_count
                        ));
                    }
                    Some((lines.join("\n"), false))
                }

                "create" => {
                    let name = args["name"].as_str().unwrap_or("").trim().to_string();
                    let instructions = args["instructions"].as_str().unwrap_or("").trim().to_string();
                    if name.is_empty() || instructions.is_empty() {
                        return Some(("`name` e `instructions` são obrigatórios para criar uma skill.".into(), true));
                    }
                    let desired_slug = args["slug"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or(&name);
                    let slug = unique_slug(&skills, desired_slug, None);
                    let description = args["description"]
                        .as_str()
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| one_line(&instructions, 160));
                    let trigger = args["trigger"].as_str().unwrap_or("").trim().to_string();
                    let category = normalize_category(args["category"].as_str().unwrap_or("custom"));
                    let activation = match args["activation"].as_str().unwrap_or("auto") {
                        "always" => "always",
                        "manual" => "manual",
                        _ => "auto",
                    }
                    .to_string();
                    let tags: Vec<String> = args["tags"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                                .filter(|s| !s.is_empty())
                                .collect()
                        })
                        .unwrap_or_default();
                    let examples: Vec<String> = args["examples"]
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                                .filter(|s| !s.is_empty())
                                .collect()
                        })
                        .unwrap_or_default();
                    let icon = args["icon"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .map(|s| s.trim().to_string())
                        .unwrap_or_else(|| default_icon_for_category(&category));

                    let sk = SolasSkill {
                        id: new_skill_id(),
                        slug: slug.clone(),
                        name: name.clone(),
                        description,
                        category,
                        trigger,
                        instructions,
                        examples,
                        tags,
                        icon,
                        color: String::new(),
                        enabled: args["enabled"].as_bool().unwrap_or(true),
                        activation: activation.clone(),
                        scope: "global".into(),
                        agent_ids: Vec::new(),
                        created_by: created_by.clone(),
                        created_by_name: created_by_name.clone(),
                        created_by_agent_id,
                        created_by_provider,
                        migrated_from: String::new(),
                        source_path: String::new(),
                        companion_files: Vec::new(),
                        pinned: args["pinned"].as_bool().unwrap_or(false),
                        use_count: 0,
                        created_at: now,
                        updated_at: now,
                    };
                    sync_skill_markdown(base_dir, &sk);
                    skills.insert(0, sk.clone());
                    sort_skills(&mut skills);
                    save_skills(base_dir, &skills);
                    agents::write_sync_signal(
                        base_dir,
                        &actor_id_sig,
                        "skill_create",
                        &format!("{} criou a skill \"{}\"", created_by_name, name),
                    );
                    Some((
                        format!(
                            "Skill universal **{}** (`/{}`) criada e ATIVA em **Área de IA › Skills**! Disponível para Claude Code, Codex, Antigravity e todos os agentes (modo: `{}`).",
                            name, slug, activation
                        ),
                        false,
                    ))
                }

                "update" => {
                    let q = args["skill"]
                        .as_str()
                        .or_else(|| args["slug"].as_str())
                        .or_else(|| args["name"].as_str())
                        .unwrap_or("")
                        .trim();
                    let Some(pos) = find_skill_pos(&skills, q) else {
                        return Some((format!("Skill '{}' não encontrada.", q), true));
                    };
                    let old_slug = skills[pos].slug.clone();
                    let target_id = skills[pos].id.clone();
                    let desired_slug = args["slug"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .map(|s| unique_slug(&skills, s, Some(&target_id)));

                    let sk = &mut skills[pos];
                    if let Some(new_slug) = desired_slug {
                        if new_slug != old_slug {
                            let old_dir = skill_folder(base_dir, &old_slug);
                            let new_dir = skill_folder(base_dir, &new_slug);
                            if old_dir.exists() && !new_dir.exists() {
                                let _ = std::fs::rename(&old_dir, &new_dir);
                            }
                            sk.slug = new_slug;
                        }
                    }
                    if let Some(v) = args["name"].as_str().filter(|s| !s.trim().is_empty()) {
                        sk.name = v.trim().to_string();
                    }
                    if let Some(v) = args["description"].as_str() {
                        sk.description = v.trim().to_string();
                    }
                    if let Some(v) = args["trigger"].as_str() {
                        sk.trigger = v.trim().to_string();
                    }
                    if let Some(v) = args["instructions"].as_str().filter(|s| !s.trim().is_empty()) {
                        sk.instructions = v.trim().to_string();
                    }
                    if let Some(v) = args["category"].as_str() {
                        sk.category = normalize_category(v);
                    }
                    if let Some(v) = args["activation"].as_str() {
                        sk.activation = match v {
                            "always" => "always",
                            "manual" => "manual",
                            _ => "auto",
                        }
                        .to_string();
                    }
                    if let Some(arr) = args["tags"].as_array() {
                        sk.tags = arr
                            .iter()
                            .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                            .filter(|s| !s.is_empty())
                            .collect();
                    }
                    if let Some(arr) = args["examples"].as_array() {
                        sk.examples = arr
                            .iter()
                            .filter_map(|x| x.as_str().map(|s| s.trim().to_string()))
                            .filter(|s| !s.is_empty())
                            .collect();
                    }
                    if let Some(v) = args["icon"].as_str().filter(|s| !s.trim().is_empty()) {
                        sk.icon = v.trim().to_string();
                    }
                    if let Some(v) = args["enabled"].as_bool() {
                        sk.enabled = v;
                    }
                    if let Some(v) = args["pinned"].as_bool() {
                        sk.pinned = v;
                    }
                    sk.updated_at = now;
                    let updated_name = sk.name.clone();
                    let updated_slug = sk.slug.clone();
                    let snapshot = sk.clone();
                    sync_skill_markdown(base_dir, &snapshot);
                    sort_skills(&mut skills);
                    save_skills(base_dir, &skills);
                    agents::write_sync_signal(
                        base_dir,
                        &actor_id_sig,
                        "skill_update",
                        &format!("{} atualizou a skill \"{}\"", created_by_name, updated_name),
                    );
                    Some((format!("Skill **{}** (`/{}`) atualizada.", updated_name, updated_slug), false))
                }

                "toggle" => {
                    let q = args["skill"].as_str().unwrap_or("").trim();
                    let Some(pos) = find_skill_pos(&skills, q) else {
                        return Some((format!("Skill '{}' não encontrada.", q), true));
                    };
                    let next = args["enabled"].as_bool().unwrap_or(!skills[pos].enabled);
                    skills[pos].enabled = next;
                    skills[pos].updated_at = now;
                    let nm = skills[pos].name.clone();
                    let sl = skills[pos].slug.clone();
                    save_skills(base_dir, &skills);
                    agents::write_sync_signal(
                        base_dir,
                        &actor_id_sig,
                        "skill_toggle",
                        &format!("{} {} a skill \"{}\"", created_by_name, if next { "ativou" } else { "pausou" }, nm),
                    );
                    Some((format!("Skill **{}** (`/{}`) agora está {}.", nm, sl, if next { "ativa" } else { "pausada" }), false))
                }

                "delete" => {
                    let q = args["skill"].as_str().unwrap_or("").trim();
                    let Some(pos) = find_skill_pos(&skills, q) else {
                        return Some((format!("Skill '{}' não encontrada.", q), true));
                    };
                    let removed = skills.remove(pos);
                    delete_skill_folder(base_dir, &removed.slug);
                    save_skills(base_dir, &skills);
                    agents::write_sync_signal(
                        base_dir,
                        &actor_id_sig,
                        "skill_delete",
                        &format!("{} removeu a skill \"{}\"", created_by_name, removed.name),
                    );
                    Some((format!("Skill **{}** (`/{}`) removida do Solas.", removed.name, removed.slug), false))
                }

                _ => Some(("Ação inválida. Use list, create, update, toggle ou delete.".into(), true)),
            }
        }

        _ => None,
    }
}

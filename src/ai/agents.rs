//! Agentes Especializados & Equipe da Área de IA do Solas.
//!
//! Arquitetura file-first inspirada em agentes.chat, OpenClaw (`SOUL.md`, `MEMORY.md`, `SKILLS.md`)
//! e Hermes Agent (memória em camadas, skills procedurais, auto-configuração e orquestração via Braço Direito):
//! - Cada agente tem cérebro próprio (assinatura + modelo + esforço), SOUL/instruções, projetos/pastas e DM privada.
//! - O primeiro agente criado nasce automaticamente como **Braço Direito**, com autoridade para criar,
//!   configurar e coordenar outros agentes da equipe.
//! - Memória avançada persistida em `<data>/ai/agents/<id>/memory.json` + espelho Markdown (`MEMORY.md`,
//!   `SOUL.md`, `SKILLS.md`) e memória compartilhada da equipe em `<data>/ai/agents/team_memory.json`.
//! - Ferramentas MCP nativas (`agent_*`) permitem que o agente gerencie sua memória, refine seu SOUL/Skills,
//!   troque o próprio modelo/configuração e (se permitido) gerencie a equipe em tempo real.

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const MAX_AGENT_MEMORIES: usize = 400;
pub const MAX_TEAM_MEMORIES: usize = 250;
pub const MAX_INBOX_NOTES: usize = 40;

fn default_true() -> bool {
    true
}
fn default_agent_icon() -> String {
    "bot".to_string()
}
fn default_perm_mode() -> String {
    "agent".to_string()
}
fn default_effort() -> String {
    "medium".to_string()
}
fn default_mem_cat() -> String {
    "fact".to_string()
}
fn default_importance() -> u8 {
    3
}
fn default_source() -> String {
    "agent".to_string()
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn new_id(prefix: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id() as u128;
    format!("{}_{:x}{:x}", prefix, nanos, pid)
}

// ───────────────────────────── modelos de dados ─────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCapabilities {
    /// Pode alterar o próprio modelo, esforço, nome, cargo, ícone, cor e pastas quando pedido
    #[serde(default = "default_true")]
    pub can_self_config: bool,
    /// Pode refinar seu próprio SOUL e registrar/atualizar Skills procedurais
    #[serde(default = "default_true")]
    pub can_edit_soul: bool,
    /// Pode criar, editar, configurar e remover outros agentes da equipe (padrão ON no Braço Direito)
    #[serde(default)]
    pub can_manage_team: bool,
    /// Pode consultar a equipe e deixar notas/briefings para outros agentes
    #[serde(default = "default_true")]
    pub can_consult_team: bool,
    /// Pode gravar fatos e decisões na Memória Compartilhada da Equipe
    #[serde(default)]
    pub can_write_team_memory: bool,
}

impl Default for AgentCapabilities {
    fn default() -> Self {
        Self {
            can_self_config: true,
            can_edit_soul: true,
            can_manage_team: false,
            can_consult_team: true,
            can_write_team_memory: false,
        }
    }
}

impl AgentCapabilities {
    pub fn right_hand_defaults() -> Self {
        Self {
            can_self_config: true,
            can_edit_soul: true,
            can_manage_team: true,
            can_consult_team: true,
            can_write_team_memory: true,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSkill {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub trigger: String,
    pub instructions: String,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryEntry {
    pub id: String,
    /// "fact" | "preference" | "decision" | "lesson" | "procedure" | "person" | "project"
    #[serde(default = "default_mem_cat")]
    pub category: String,
    pub content: String,
    #[serde(default)]
    pub tags: Vec<String>,
    /// 1..=5 (4-5 entram sempre em prioridade no topo do contexto)
    #[serde(default = "default_importance")]
    pub importance: u8,
    #[serde(default)]
    pub pinned: bool,
    /// "agent" | "user" | "team"
    #[serde(default = "default_source")]
    pub source: String,
    #[serde(default)]
    pub author_name: String,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentInboxNote {
    pub id: String,
    pub from_agent_id: String,
    pub from_agent_name: String,
    pub subject: String,
    pub body: String,
    #[serde(default)]
    pub read: bool,
    pub created_at: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiAgent {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub tagline: String,
    #[serde(default = "default_agent_icon")]
    pub icon: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub avatar_data: String,
    #[serde(default)]
    pub is_right_hand: bool,
    #[serde(default)]
    pub account_id: String,
    #[serde(default)]
    pub provider: String,
    #[serde(default)]
    pub model: String,
    #[serde(default = "default_effort")]
    pub effort: String,
    #[serde(default)]
    pub soul: String,
    #[serde(default)]
    pub skills: Vec<AgentSkill>,
    #[serde(default)]
    pub project_ids: Vec<String>,
    #[serde(default)]
    pub extra_folders: Vec<String>,
    #[serde(default = "default_perm_mode")]
    pub perm_mode: String,
    #[serde(default)]
    pub allowed_apps: Vec<String>,
    #[serde(default)]
    pub capabilities: AgentCapabilities,
    #[serde(default)]
    pub dm_conv_id: String,
    #[serde(default = "default_true")]
    pub memory_enabled: bool,
    #[serde(default)]
    pub pinned: bool,
    pub created_at: u64,
    pub updated_at: u64,
    #[serde(default)]
    pub last_active_at: u64,
    /// Mensagens que o agente mandou por conta própria e o usuário ainda não abriu.
    #[serde(default)]
    pub dm_unread: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentSyncSignal {
    pub seq: u64,
    pub ts: u64,
    pub agent_id: String,
    pub action: String,
    pub summary: String,
}

// ───────────────────────────── caminhos & persistência ─────────────────────────────

pub fn agents_dir(base_dir: &Path) -> PathBuf {
    base_dir.join("agents")
}

pub fn agent_dir(base_dir: &Path, agent_id: &str) -> PathBuf {
    agents_dir(base_dir).join(agent_id)
}

pub fn agent_workspace_dir(base_dir: &Path, agent_id: &str) -> PathBuf {
    agent_dir(base_dir, agent_id).join("workspace")
}

pub fn ensure_agent_workspace(base_dir: &Path, agent_id: &str) -> String {
    let ws = agent_workspace_dir(base_dir, agent_id);
    let _ = std::fs::create_dir_all(&ws);
    ws.to_string_lossy().to_string()
}

pub fn sync_signal_path(base_dir: &Path) -> PathBuf {
    agents_dir(base_dir).join(".sync")
}

pub fn write_sync_signal(base_dir: &Path, agent_id: &str, action: &str, summary: &str) {
    let dir = agents_dir(base_dir);
    let _ = std::fs::create_dir_all(&dir);
    let prev_seq = read_sync_signal(base_dir).map(|s| s.seq).unwrap_or(0);
    let sig = AgentSyncSignal {
        seq: prev_seq.saturating_add(1),
        ts: now_secs(),
        agent_id: agent_id.to_string(),
        action: action.to_string(),
        summary: summary.to_string(),
    };
    if let Ok(raw) = serde_json::to_string(&sig) {
        let _ = std::fs::write(sync_signal_path(base_dir), raw);
    }
}

pub fn read_sync_signal(base_dir: &Path) -> Option<AgentSyncSignal> {
    let raw = std::fs::read_to_string(sync_signal_path(base_dir)).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn load_agents(base_dir: &Path) -> Vec<AiAgent> {
    let p = base_dir.join("agents.json");
    let Ok(raw) = std::fs::read_to_string(&p) else {
        return Vec::new();
    };
    let mut list: Vec<AiAgent> = serde_json::from_str(&raw).unwrap_or_default();
    sort_agents(&mut list);
    list
}

pub fn sort_agents(list: &mut [AiAgent]) {
    list.sort_by(|a, b| {
        b.is_right_hand
            .cmp(&a.is_right_hand)
            .then_with(|| b.pinned.cmp(&a.pinned))
            .then_with(|| a.created_at.cmp(&b.created_at))
    });
}

pub fn save_agents(base_dir: &Path, list: &[AiAgent]) {
    let _ = std::fs::create_dir_all(agents_dir(base_dir));
    let p = base_dir.join("agents.json");
    if let Ok(s) = serde_json::to_string_pretty(list) {
        let _ = std::fs::write(p, s);
    }
}

pub fn sync_agent_markdown_files(base_dir: &Path, agent: &AiAgent) {
    let dir = agent_dir(base_dir, &agent.id);
    let _ = std::fs::create_dir_all(&dir);

    let soul_md = format!(
        "# {} — {}\n\n- ID: `{}`\n- Papel: {}\n- Braço Direito: {}\n- Modelo: `{}` ({})\n- Esforço: `{}`\n\n## SOUL & Instruções\n\n{}\n",
        agent.name,
        if agent.role.is_empty() { "Agente Especializado" } else { &agent.role },
        agent.id,
        if agent.role.is_empty() { "Especialista" } else { &agent.role },
        if agent.is_right_hand { "Sim" } else { "Não" },
        agent.model,
        agent.provider,
        agent.effort,
        agent.soul.trim()
    );
    let _ = std::fs::write(dir.join("SOUL.md"), soul_md);

    let mut skills_md = format!("# Skills de {}\n\n", agent.name);
    if agent.skills.is_empty() {
        skills_md.push_str("_Nenhuma skill procedural registrada ainda._\n");
    } else {
        for sk in &agent.skills {
            skills_md.push_str(&format!("## {}\n", sk.name));
            if !sk.trigger.trim().is_empty() {
                skills_md.push_str(&format!("**Quando usar:** {}\n\n", sk.trigger.trim()));
            }
            skills_md.push_str(&format!("{}\n\n", sk.instructions.trim()));
        }
    }
    let _ = std::fs::write(dir.join("SKILLS.md"), skills_md);
}

pub fn delete_agent_files(base_dir: &Path, agent_id: &str) {
    let _ = std::fs::remove_dir_all(agent_dir(base_dir, agent_id));
    let _ = std::fs::remove_file(base_dir.join(format!("runtime_mcp_{}.json", agent_id)));
    let _ = std::fs::remove_dir_all(base_dir.join("agy_home_agents").join(agent_id));
}

// ───────────────────────────── memória avançada ─────────────────────────────

pub fn load_memory(base_dir: &Path, agent_id: &str) -> Vec<MemoryEntry> {
    let p = agent_dir(base_dir, agent_id).join("memory.json");
    let Ok(raw) = std::fs::read_to_string(&p) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_memory(base_dir: &Path, agent_id: &str, entries: &[MemoryEntry]) {
    let dir = agent_dir(base_dir, agent_id);
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(s) = serde_json::to_string_pretty(entries) {
        let _ = std::fs::write(dir.join("memory.json"), s);
    }
    write_memory_md(&dir.join("MEMORY.md"), "Memória de Longo Prazo", entries);
}

pub fn load_team_memory(base_dir: &Path) -> Vec<MemoryEntry> {
    let p = agents_dir(base_dir).join("team_memory.json");
    let Ok(raw) = std::fs::read_to_string(&p) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_team_memory(base_dir: &Path, entries: &[MemoryEntry]) {
    let dir = agents_dir(base_dir);
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(s) = serde_json::to_string_pretty(entries) {
        let _ = std::fs::write(dir.join("team_memory.json"), s);
    }
    write_memory_md(&dir.join("TEAM_MEMORY.md"), "Memória Compartilhada da Equipe", entries);
}

fn write_memory_md(path: &Path, title: &str, entries: &[MemoryEntry]) {
    let mut out = format!("# {}\n\n", title);
    if entries.is_empty() {
        out.push_str("_Sem memórias salvas ainda._\n");
    } else {
        for e in entries {
            let pin = if e.pinned { " [FIXADA]" } else { "" };
            let tags = if e.tags.is_empty() {
                String::new()
            } else {
                format!(" ({})", e.tags.join(", "))
            };
            out.push_str(&format!(
                "- **[{} · P{}]{}**{} `{}`: {}\n",
                e.category, e.importance, pin, tags, e.id, e.content.replace('\n', " ")
            ));
        }
    }
    let _ = std::fs::write(path, out);
}

pub fn load_inbox(base_dir: &Path, agent_id: &str) -> Vec<AgentInboxNote> {
    let p = agent_dir(base_dir, agent_id).join("inbox.json");
    let Ok(raw) = std::fs::read_to_string(&p) else {
        return Vec::new();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

pub fn save_inbox(base_dir: &Path, agent_id: &str, notes: &[AgentInboxNote]) {
    let dir = agent_dir(base_dir, agent_id);
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(s) = serde_json::to_string_pretty(notes) {
        let _ = std::fs::write(dir.join("inbox.json"), s);
    }
}

pub fn add_memory_entry(
    list: &mut Vec<MemoryEntry>,
    category: &str,
    content: &str,
    tags: Vec<String>,
    importance: u8,
    pinned: bool,
    source: &str,
    author_name: &str,
    max_cap: usize,
) -> MemoryEntry {
    let now = now_secs();
    let cat = match category.trim().to_ascii_lowercase().as_str() {
        "preference" | "preferencia" | "preferência" => "preference",
        "decision" | "decisao" | "decisão" => "decision",
        "lesson" | "licao" | "lição" => "lesson",
        "procedure" | "procedimento" | "skill" => "procedure",
        "person" | "pessoa" => "person",
        "project" | "projeto" => "project",
        _ => "fact",
    }
    .to_string();
    let clean_content = content.trim().to_string();

    // Mesma informação com outras palavras: fica uma só, na versão mais completa
    if let Some(existing) = list
        .iter_mut()
        .find(|m| same_memory(&m.content, &clean_content))
    {
        if !existing.pinned && clean_content.chars().count() > existing.content.chars().count() {
            existing.content = clean_content;
        }
        existing.importance = existing.importance.max(importance.clamp(1, 5));
        existing.pinned = existing.pinned || pinned;
        existing.updated_at = now;
        for t in tags {
            if !existing.tags.iter().any(|x| x.eq_ignore_ascii_case(&t)) {
                existing.tags.push(t);
            }
        }
        return existing.clone();
    }

    let entry = MemoryEntry {
        id: new_id("mem"),
        category: cat,
        content: clean_content,
        tags,
        importance: importance.clamp(1, 5),
        pinned,
        source: source.to_string(),
        author_name: author_name.to_string(),
        created_at: now,
        updated_at: now,
    };
    list.insert(0, entry.clone());
    if list.len() > max_cap {
        // Remove menos importantes e não fixadas primeiro
        let mut idx_to_drop = None;
        let mut worst_score = u64::MAX;
        for (i, m) in list.iter().enumerate() {
            if m.pinned {
                continue;
            }
            let score = (m.importance as u64) * 1_000_000_000 + m.updated_at;
            if score < worst_score {
                worst_score = score;
                idx_to_drop = Some(i);
            }
        }
        if let Some(i) = idx_to_drop {
            list.remove(i);
        } else {
            list.truncate(max_cap);
        }
    }
    entry
}

/// Palavras que carregam sentido, sem acento e sem plural.
fn terms(s: &str) -> Vec<String> {
    super::autonomy::fold(s)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 1 && !matches!(*w, "de" | "do" | "da" | "dos" | "das" | "que" | "em" | "no" | "na" | "os" | "as" | "um" | "uma" | "para" | "pra" | "com" | "por" | "se" | "ao"))
        .map(|w| if w.len() > 4 { w.trim_end_matches('s').to_string() } else { w.to_string() })
        .collect()
}

fn same_memory(a: &str, b: &str) -> bool {
    let set = |s: &str| terms(s).into_iter().collect::<std::collections::HashSet<_>>();
    let (x, y) = (set(a), set(b));
    // Número ou negação diferente muda o sentido: não junta.
    let key = |s: &std::collections::HashSet<String>| {
        let mut k: Vec<String> = s.iter().filter(|w| w.chars().any(|c| c.is_ascii_digit()) || matches!(w.as_str(), "nao" | "nunca" | "sem")).cloned().collect();
        k.sort();
        k
    };
    let both = x.intersection(&y).count();
    a.eq_ignore_ascii_case(b) || (key(&x) == key(&y) && x.len().min(y.len()) >= 4 && both * 100 >= x.union(&y).count() * 82)
}

/// Procura nas conversas do próprio agente gravadas em disco.
fn search_history(base_dir: &Path, agent_id: &str, query: &str, conv_id: &str, limit: usize) -> String {
    let q = terms(query);
    let mut hits: Vec<(usize, u64, String)> = Vec::new();
    for f in std::fs::read_dir(base_dir.join("convs")).into_iter().flatten().flatten() {
        let Ok(raw) = std::fs::read_to_string(f.path()) else { continue };
        if !raw.contains(agent_id) { continue; }
        let Ok(c) = serde_json::from_str::<super::AiConversation>(&raw) else { continue };
        if c.agent_id != agent_id || (!conv_id.is_empty() && c.id != conv_id) { continue; }
        for m in c.messages.iter().filter(|m| !m.content.trim().is_empty()) {
            let hay = super::autonomy::fold(&m.content);
            let n = q.iter().filter(|t| hay.contains(t.as_str())).count();
            if !q.is_empty() && n == 0 { continue; }
            // Mostra o trecho em volta do termo, não só o começo.
            let at = q.iter().filter_map(|t| hay.find(t.as_str())).min().map_or(0, |b| hay[..b].chars().count()).saturating_sub(120);
            let cut: String = m.content.chars().skip(at).collect();
            hits.push((n, m.ts, format!("- {} · {} · {} (`{}`): {}", super::scheduler::format_local_short(m.ts),
                if m.role == "user" { "usuário" } else { "você" }, c.title, c.id, super::truncate_str(cut.trim(), 500))));
        }
    }
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
    hits.truncate(limit);
    if q.is_empty() { hits.sort_by_key(|h| h.1); }
    if hits.is_empty() { return "Nada encontrado nas suas conversas.".into(); }
    hits.into_iter().map(|h| h.2).collect::<Vec<_>>().join("\n")
}

pub fn search_memory_entries(
    entries: &[MemoryEntry],
    query: &str,
    category: Option<&str>,
    limit: usize,
) -> Vec<MemoryEntry> {
    let q_terms = terms(query);
    let cat_filter = category.map(|c| c.trim().to_ascii_lowercase()).filter(|c| !c.is_empty());

    let mut scored: Vec<(i64, &MemoryEntry)> = entries
        .iter()
        .filter(|m| {
            if let Some(ref cf) = cat_filter {
                if !m.category.eq_ignore_ascii_case(cf) {
                    return false;
                }
            }
            true
        })
        .filter_map(|m| {
            if q_terms.is_empty() {
                let s = (if m.pinned { 1000 } else { 0 }) + (m.importance as i64) * 100 + (m.updated_at as i64 / 100_000);
                return Some((s, m));
            }
            let hay = super::autonomy::fold(&format!("{} {} {}", m.content, m.tags.join(" "), m.category));
            let mut hits = 0i64;
            for t in &q_terms {
                if hay.contains(t) {
                    hits += 1;
                }
            }
            if hits == 0 {
                return None;
            }
            let s = hits * 500 + (if m.pinned { 200 } else { 0 }) + (m.importance as i64) * 40;
            Some((s, m))
        })
        .collect();

    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.updated_at.cmp(&a.1.updated_at)));
    scored.into_iter().take(limit).map(|(_, m)| m.clone()).collect()
}

// ───────────────────────────── montagem do super-prompt do agente ─────────────────────────────

pub fn build_agent_system_prompt(
    base_dir: &Path,
    agent: &AiAgent,
    all_agents: &[AiAgent],
    projects: &[super::AiProject],
) -> String {
    let mut out = String::new();

    out.push_str("\n\n═══════════════════ IDENTIDADE DO AGENTE ESPECIALIZADO (SOLAS EQUIPE) ═══════════════════\n");
    out.push_str(&format!(
        "Você é **{}** (ID: `{}`)",
        agent.name, agent.id
    ));
    if !agent.role.trim().is_empty() {
        out.push_str(&format!(" — **{}**", agent.role.trim()));
    }
    out.push_str(".\n");

    if agent.is_right_hand {
        out.push_str("⭐ **POSIÇÃO: BRAÇO DIREITO DO USUÁRIO (ORQUESTRADOR PRINCIPAL DA EQUIPE)**.\n");
        out.push_str("Você é o parceiro de confiança máxima do usuário dentro do Solas. Você conhece toda a equipe, pode criar novos agentes especialistas, configurá-los, delegar notas/briefings e manter a memória estratégica sempre afiada.\n");
    }

    out.push_str(&format!(
        "Você conversa em particular com o usuário. Seu cérebro configurado agora é `{}` ({}, esforço `{}`).\n",
        if agent.model.is_empty() { "padrão" } else { &agent.model },
        if agent.provider.is_empty() { "padrão" } else { &agent.provider },
        agent.effort
    ));

    // Pasta de trabalho própria do agente (workspace dedicado)
    let ws_path = ensure_agent_workspace(base_dir, &agent.id);
    out.push_str(&format!(
        "\n## Sua Pasta de Trabalho Própria (Workspace)\n- Caminho: `{}`\n- Esta é a SUA pasta pessoal de trabalho (`cwd`). Salve AQUI (organizando em subpastas quando útil) tudo que você criar, gerar, modelar, pesquisar ou entregar.\n",
        ws_path
    ));

    // Projetos vinculados (contexto / acesso secundário, NÃO são a pasta padrão de trabalho)
    if !agent.project_ids.is_empty() || !agent.extra_folders.is_empty() {
        let mut refs: Vec<String> = agent
            .project_ids
            .iter()
            .filter_map(|pid| projects.iter().find(|p| p.id == *pid))
            .map(|p| {
                let f = p.folders.first().map(|s| format!(" (`{}`)", s)).unwrap_or_default();
                format!("{}{}", p.name, f)
            })
            .collect();
        for f in &agent.extra_folders {
            if !f.trim().is_empty() {
                refs.push(format!("`{}`", f.trim()));
            }
        }
        if !refs.is_empty() {
            out.push_str(&format!(
                "- Pastas de projetos/contexto disponíveis para consulta: {}.\n- **REGRA IMPORTANTE**: NÃO salve arquivos novos, rascunhos ou entregas suas dentro das pastas dos projetos acima — use sempre a sua pasta de trabalho (`{}`), exceto se o usuário pedir explicitamente para alterar um projeto específico.\n",
                refs.join(", "),
                ws_path
            ));
        }
    }

    // SOUL / Instruções especiais
    if !agent.soul.trim().is_empty() {
        out.push_str("\n## Seu SOUL & Instruções Específicas\n");
        out.push_str(agent.soul.trim());
        out.push('\n');
    }

    // Skills procedurais
    if !agent.skills.is_empty() {
        out.push_str("\n## Suas Skills & Procedimentos Salvos\n");
        for sk in &agent.skills {
            out.push_str(&format!("- **{}**", sk.name));
            if !sk.trigger.trim().is_empty() {
                out.push_str(&format!(" (quando: {})", sk.trigger.trim()));
            }
            out.push_str(&format!(": {}\n", sk.instructions.trim()));
        }
    }

    // Memória avançada em camadas
    if agent.memory_enabled {
        let team_mems = load_team_memory(base_dir);
        if !team_mems.is_empty() {
            out.push_str("\n## Memória Compartilhada da Equipe\n");
            let mut ranked = team_mems.clone();
            ranked.sort_by(|a, b| {
                b.pinned
                    .cmp(&a.pinned)
                    .then_with(|| b.importance.cmp(&a.importance))
                    .then_with(|| b.updated_at.cmp(&a.updated_at))
            });
            for m in ranked.iter().take(12) {
                let pin = if m.pinned { "★ " } else { "" };
                out.push_str(&format!("- {}[{}] ({}) {}\n", pin, m.category, m.id, m.content));
            }
            if ranked.len() > 12 {
                out.push_str(&format!("_(+{} memórias da equipe disponíveis via `agent_memory_search` com `scope=\"team\"`)_\n", ranked.len() - 12));
            }
        }

        let personal_mems = load_memory(base_dir, &agent.id);
        if !personal_mems.is_empty() {
            out.push_str("\n## Sua Memória Pessoal de Longo Prazo\n");
            let mut ranked = personal_mems.clone();
            ranked.sort_by(|a, b| {
                b.pinned
                    .cmp(&a.pinned)
                    .then_with(|| b.importance.cmp(&a.importance))
                    .then_with(|| b.updated_at.cmp(&a.updated_at))
            });
            for m in ranked.iter().take(20) {
                let pin = if m.pinned { "★ " } else { "" };
                out.push_str(&format!("- {}[{}] ({}) {}\n", pin, m.category, m.id, m.content));
            }
            if ranked.len() > 20 {
                out.push_str(&format!("_(+{} memórias pessoais mais antigas disponíveis via `agent_memory_search`)_\n", ranked.len() - 20));
            }
        }
    }

    // Recados / briefings inter-agentes
    let inbox = load_inbox(base_dir, &agent.id);
    let unread: Vec<&AgentInboxNote> = inbox.iter().filter(|n| !n.read).collect();
    if !unread.is_empty() {
        out.push_str("\n## Briefings / Recados Recentes de Outros Agentes da Equipe\n");
        for n in unread.iter().take(8) {
            out.push_str(&format!("- De **{}** — **{}**: {}\n", n.from_agent_name, n.subject, n.body));
        }
    }

    // Mapa da equipe
    if all_agents.len() > 1 {
        out.push_str("\n## Outros Membros da Equipe no Solas\n");
        for other in all_agents {
            if other.id == agent.id {
                continue;
            }
            let badge = if other.is_right_hand { " [Braço Direito]" } else { "" };
            let role = if other.role.is_empty() { "Especialista" } else { &other.role };
            out.push_str(&format!(
                "- **{}**{} (`{}`) — {} · modelo `{}`\n",
                other.name, badge, other.id, role, other.model
            ));
        }
    }

    // Guia de poderes nativos MCP
    out.push_str("\n## Seus Poderes & Ferramentas Nativas do Solas (`solas` MCP)\n");
    out.push_str("Você tem acesso direto às ferramentas nativas do Solas para operar como um agente avançado:\n");
    if agent.memory_enabled {
        out.push_str("- `agent_memory_save` / `agent_memory_search` / `agent_memory_delete`: salve proativamente preferências importantes, decisões, fatos duráveis e lições aprendidas do usuário (sem perguntar toda vez, só o que realmente importa lembrar no futuro).\n");
    }
    if agent.capabilities.can_edit_soul {
        out.push_str("- `agent_soul_update`: você pode atualizar suas próprias instruções (`SOUL`) ou salvar novas Skills procedurais reutilizáveis quando o usuário pedir para mudar seu jeito de trabalhar ou aprender um novo fluxo.\n");
    }
    if agent.capabilities.can_self_config {
        out.push_str("- `agent_self_config`: você pode se auto-configurar em tempo real! Se o usuário pedir para trocar seu modelo, assinatura, esforço, nome, cargo, ícone, cor, modo de permissão ou vincular/desvincular projetos, chame `agent_self_config` (use `listModels: true` primeiro se precisar ver os IDs exatos dos modelos disponíveis no Solas).\n");
    }
    if agent.capabilities.can_consult_team {
        out.push_str("- `agent_team_list` / `agent_consult`: inspecione a equipe (e projetos/modelos) e envie recados ou briefings estruturados para outros agentes.\n");
    }
    out.push_str("- `agent_watch_manage`: seu radar. Vigia **qualquer app conectado** ou assunto na internet sem gastar tokens e te acorda quando chega novidade. Use quando pedirem \"fica de olho\" ou \"me avisa quando\".\n");
    out.push_str("- `agent_history_search`: lê e busca nas suas conversas passadas com o usuário, inclusive as paralelas.\n");
    out.push_str("- `agent_schedule_manage`: você pode **criar, listar, editar, pausar/ativar e excluir agendamentos (automações)** nativos do Solas (`action`: `list`, `create`, `update`, `toggle`, `delete`). Suporta `interval`, `daily`, `weekly`, `monthly`, `once` (ou `inMinutes` para daqui a X minutos) e `cron`. Tudo criado aqui aparece imediatamente na aba **Agendados** do Solas!\n");
    if agent.is_right_hand || agent.capabilities.can_manage_team {
        out.push_str("- `agent_team_manage`: **PODER DE GESTÃO DE EQUIPE ATIVO**. Quando o usuário pedir, você pode CRIAR novos agentes especializados (`action: \"create\"`), dar nome, cargo, SOUL detalhado, escolher cérebro/modelo, vincular projetos, definir permissões, editar agentes existentes (`action: \"update\"`) ou removê-los (`action: \"delete\"`). Antes de criar, consulte `agent_team_list` se precisar ver os projetos e modelos conectados!\n");
        let custom_mcps_dir = base_dir.join("custom_mcps");
        out.push_str(&format!(
            "- `agent_connector_manage`: **PODER DE CRIAR CONECTORES NATIVOS DO SOLAS ATIVO**. Quando o usuário pedir para criar, instalar ou conectar um servidor MCP / conector:\n  1. **NUNCA** registre MCPs dentro de `~/.claude`, `~/.codex` ou `~/.gemini` (isso limita a um único CLI e não aparece na UI).\n  2. Se precisar escrever o código de um servidor MCP local (Node/Python/etc.), crie-o dentro de `{}` (ex.: uma subpasta por conector) e depois registre-o no Solas com `agent_connector_manage(action: \"create_stdio\", name, description, command, args, env)` (ou `create_http` para URLs remotas).\n  3. O conector é testado na hora, aparece imediatamente em **Conexões › Conectores Customizados** e passa a funcionar automaticamente via `solas_call` no Claude Code, Codex, Antigravity e em toda a equipe!\n",
            custom_mcps_dir.display()
        ));
    }
    out.push_str("Nunca finja que executou uma alteração de memória, modelo ou equipe: sempre invoque a ferramenta real e confirme com base no retorno dela.\n");

    if let Some(ue) = super::instructions::render_ultra_efficient(base_dir) {
        out.push_str("\n");
        out.push_str(&ue);
        out.push('\n');
    }

    out
}

// ───────────────────────────── definições & execução das ferramentas MCP ─────────────────────────────

pub fn mcp_agent_tools_for(base_dir: &Path, agent_id: &str) -> Vec<Value> {
    let agents = load_agents(base_dir);
    let Some(agent) = agents.iter().find(|a| a.id == agent_id) else {
        return Vec::new();
    };
    let mut tools = vec![super::radar::tool_def(), json!({
        "name": "agent_history_search",
        "title": "Search Past Conversations",
        "description": "Search or read your own past conversations with the user (main chat, parallel chats and automatic runs). Give `query` to search, or `convId` alone to read the latest messages of one conversation.",
        "annotations": { "readOnlyHint": true },
        "inputSchema": { "type": "object", "properties": {
            "query": { "type": "string" },
            "convId": { "type": "string", "description": "Restrict to one conversation" },
            "limit": { "type": "integer", "minimum": 1, "maximum": 40 }
        } }
    })];

    if agent.memory_enabled {
        tools.push(json!({
            "name": "agent_memory_save",
            "title": "Save Agent Memory",
            "description": "Persist a durable fact, user preference, decision, lesson learned, person, project note, or procedure into long-term memory. Use scope='team' for shared team knowledge (if permitted).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "content": { "type": "string", "description": "Clear, concise memory statement to store." },
                    "category": { "type": "string", "enum": ["fact", "preference", "decision", "lesson", "procedure", "person", "project"], "description": "Memory category." },
                    "importance": { "type": "integer", "minimum": 1, "maximum": 5, "description": "Priority 1..5 (4-5 stay pinned in active context)." },
                    "pinned": { "type": "boolean", "description": "Always keep at top of active memory." },
                    "tags": { "type": "array", "items": { "type": "string" }, "description": "Optional searchable tags." },
                    "scope": { "type": "string", "enum": ["personal", "team"], "description": "personal (default) or team (shared across all agents)." }
                },
                "required": ["content"]
            }
        }));
        tools.push(json!({
            "name": "agent_memory_search",
            "title": "Search Agent Memory",
            "description": "Search your long-term memory and/or shared team memory by keywords or category.",
            "annotations": { "readOnlyHint": true },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Search keywords (omit to list top memories)." },
                    "category": { "type": "string", "description": "Optional category filter." },
                    "scope": { "type": "string", "enum": ["personal", "team", "all"], "description": "Which memory store to search (default 'all')." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50 }
                }
            }
        }));
        tools.push(json!({
            "name": "agent_memory_delete",
            "title": "Delete Agent Memory",
            "description": "Remove an outdated or incorrect memory entry by its ID.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Exact memory ID (e.g. mem_...)." },
                    "scope": { "type": "string", "enum": ["personal", "team"] }
                },
                "required": ["id"]
            }
        }));
    }

    if agent.capabilities.can_edit_soul {
        tools.push(json!({
            "name": "agent_soul_update",
            "title": "Update Agent SOUL & Skills",
            "description": "Modify your own SOUL instructions (replace or append) or add/remove reusable procedural skills (Hermes/OpenClaw style).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "mode": { "type": "string", "enum": ["replace_soul", "append_soul", "add_skill", "remove_skill"], "description": "Operation to perform." },
                    "soul": { "type": "string", "description": "Text to set or append to SOUL." },
                    "skillName": { "type": "string", "description": "Skill title (for add_skill / remove_skill)." },
                    "skillTrigger": { "type": "string", "description": "When to activate this skill." },
                    "skillInstructions": { "type": "string", "description": "Step-by-step reusable procedure for the skill." }
                },
                "required": ["mode"]
            }
        }));
    }

    if agent.capabilities.can_self_config {
        tools.push(json!({
            "name": "agent_self_config",
            "title": "Self-Configure Agent",
            "description": "Inspect available Solas accounts/models/projects (set listModels=true) OR modify your own configuration in real time: model, accountId, effort, name, role, tagline, icon, color, permMode, projectIds, extraFolders.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "listModels": { "type": "boolean", "description": "If true, returns all connected accounts, exact model IDs, effort levels, and Solas projects without changing anything." },
                    "model": { "type": "string", "description": "New model ID or partial model name (matched automatically against connected accounts)." },
                    "accountId": { "type": "string", "description": "Optional specific account ID." },
                    "effort": { "type": "string", "enum": ["low", "medium", "high", "xhigh", "max", "ultra"] },
                    "name": { "type": "string" },
                    "role": { "type": "string" },
                    "tagline": { "type": "string" },
                    "icon": { "type": "string" },
                    "color": { "type": "string" },
                    "avatarPath": { "type": "string", "description": "Local image file path (.png, .jpg, .webp, .gif) to set as profile photo (encoded automatically)." },
                    "avatarData": { "type": "string", "description": "Optional data:image/... base64 URL (or empty string to remove photo)." },
                    "permMode": { "type": "string", "enum": ["agent", "readonly"] },
                    "projectIds": { "type": "array", "items": { "type": "string" }, "description": "Replace linked project IDs." },
                    "addProjectId": { "type": "string", "description": "Add a project ID or project name to your context." },
                    "removeProjectId": { "type": "string", "description": "Remove a project ID or name from your context." }
                }
            }
        }));
    }

    if agent.capabilities.can_consult_team || agent.is_right_hand || agent.capabilities.can_manage_team {
        tools.push(json!({
            "name": "agent_team_list",
            "title": "Inspect Team, Projects & Models",
            "description": "List all agents in the Solas team (IDs, names, roles, models, right-hand status, projects) along with available Solas projects and connected AI models.",
            "annotations": { "readOnlyHint": true },
            "inputSchema": { "type": "object", "properties": {} }
        }));
        tools.push(json!({
            "name": "agent_consult",
            "title": "Send Briefing Note to Another Agent",
            "description": "Leave a structured briefing, handoff, or note in another team agent's private inbox so they have full context in their next turn.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "targetAgent": { "type": "string", "description": "Target agent ID or name." },
                    "subject": { "type": "string", "description": "Short subject line." },
                    "body": { "type": "string", "description": "Detailed briefing or handoff message." }
                },
                "required": ["targetAgent", "subject", "body"]
            }
        }));
    }

    if agent.is_right_hand || agent.capabilities.can_manage_team {
        tools.push(json!({
            "name": "agent_team_manage",
            "title": "Manage Team Agents (Right-Hand Authority)",
            "description": "Create, update, or delete specialized agents in the user's Solas team. Can assign name, role, tagline, detailed SOUL instructions, model/account, effort, icon, color, linked projects, permMode, and capabilities.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["create", "update", "delete"], "description": "Team management action." },
                    "agentId": { "type": "string", "description": "Target agent ID or name (required for update/delete)." },
                    "name": { "type": "string" },
                    "role": { "type": "string" },
                    "tagline": { "type": "string" },
                    "soul": { "type": "string", "description": "Detailed specialized instructions, persona, and operating rules." },
                    "model": { "type": "string", "description": "Model ID or partial name (resolved automatically to a connected account)." },
                    "accountId": { "type": "string" },
                    "effort": { "type": "string", "enum": ["low", "medium", "high", "xhigh", "max", "ultra"] },
                    "icon": { "type": "string", "description": "Optional fallback icon name." },
                    "color": { "type": "string", "description": "Hex accent color (e.g. #3b82f6, #10b981, #a855f7, #f97316, #ec4899, #eab308)." },
                    "avatarPath": { "type": "string", "description": "Local image file path (.png, .jpg, .webp, .gif) to set as the agent's profile photo (encoded automatically)." },
                    "avatarData": { "type": "string", "description": "Optional data:image/... base64 URL (or empty string to clear photo)." },
                    "projectIds": { "type": "array", "items": { "type": "string" }, "description": "Project IDs or exact names to attach." },
                    "extraFolders": { "type": "array", "items": { "type": "string" } },
                    "permMode": { "type": "string", "enum": ["agent", "readonly"] },
                    "canSelfConfig": { "type": "boolean" },
                    "canEditSoul": { "type": "boolean" },
                    "canManageTeam": { "type": "boolean" },
                    "canWriteTeamMemory": { "type": "boolean" }
                },
                "required": ["action"]
            }
        }));
        tools.push(json!({
            "name": "agent_connector_manage",
            "title": "Create & Manage Native Solas MCP Connectors",
            "description": "List, create, toggle, or delete native custom MCP connectors inside Solas Browser so they appear in Connections › Custom Connectors and work automatically across Claude Code, Codex, Antigravity, and the whole team. NEVER install MCPs inside ~/.claude or ~/.codex — always register them here!",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["list", "create_stdio", "create_http", "toggle", "delete"], "description": "Connector action." },
                    "name": { "type": "string", "description": "Display name of the connector (for create_stdio / create_http)." },
                    "slug": { "type": "string", "description": "Optional stable slug (e.g. 'mcp-meu-servidor')." },
                    "description": { "type": "string", "description": "Short description shown on the connector card." },
                    "command": { "type": "string", "description": "Executable for stdio MCP (e.g. 'node', 'python', 'npx', 'uvx')." },
                    "args": { "type": "array", "items": { "type": "string" }, "description": "Command arguments (e.g. ['C:\\\\...\\\\index.js'])." },
                    "env": { "type": "object", "additionalProperties": { "type": "string" }, "description": "Optional environment variables (stored encrypted via DPAPI)." },
                    "url": { "type": "string", "description": "MCP endpoint URL (for create_http)." },
                    "token": { "type": "string", "description": "Optional auth token (for create_http, stored encrypted via DPAPI)." },
                    "headerName": { "type": "string", "description": "Optional auth header name (default 'Authorization')." },
                    "kind": { "type": "string", "description": "Connector slug/kind (required for toggle / delete)." },
                    "enabled": { "type": "boolean", "description": "Enable/pause flag (for toggle)." }
                },
                "required": ["action"]
            }
        }));
    }

    tools.push(json!({
        "name": "agent_schedule_manage",
        "title": "Create & Manage Scheduled Tasks (Agendados)",
        "description": "List, create, update, toggle (pause/resume), or delete native Solas scheduled tasks (Agendados). Supports interval, daily, weekly, monthly, once (via onceAt unix timestamp or inMinutes), and 5-field cron expressions.",
        "inputSchema": {
            "type": "object",
            "properties": {
                "action": { "type": "string", "enum": ["list", "create", "update", "toggle", "delete"] },
                "scheduleId": { "type": "string", "description": "Task ID or exact name (for update/toggle/delete)." },
                "name": { "type": "string", "description": "Short task title." },
                "prompt": { "type": "string", "description": "Prompt the AI will run on each trigger." },
                "kind": { "type": "string", "enum": ["interval", "daily", "weekly", "monthly", "once", "cron"], "description": "Schedule type (default 'daily')." },
                "intervalValue": { "type": "integer", "minimum": 1 },
                "intervalUnit": { "type": "string", "enum": ["minutes", "hours", "days"] },
                "timeHhmm": { "type": "string", "description": "Local 24h time 'HH:MM' (for daily/weekly/monthly)." },
                "daysOfWeek": { "type": "array", "items": { "type": "integer", "minimum": 0, "maximum": 6 }, "description": "0=Sun..6=Sat (for weekly)." },
                "dayOfMonth": { "type": "integer", "minimum": 1, "maximum": 31 },
                "onceAt": { "type": "integer", "description": "Unix timestamp in seconds (for once)." },
                "inMinutes": { "type": "integer", "minimum": 1, "description": "Convenience for kind='once': run X minutes from now." },
                "cronExpr": { "type": "string", "description": "5-field cron expression 'min hour dom month dow'." },
                "model": { "type": "string", "description": "Optional model ID or partial name (defaults to your own model)." },
                "accountId": { "type": "string" },
                "effort": { "type": "string", "enum": ["low", "medium", "high", "xhigh", "max", "ultra"] },
                "projectId": { "type": "string", "description": "Optional Solas project ID or name." },
                "cwd": { "type": "string", "description": "Optional working directory (defaults to your agent workspace)." },
                "permMode": { "type": "string", "enum": ["agent", "readonly"] },
                "sessionMode": { "type": "string", "enum": ["new", "reuse"], "description": "'new' (fresh chat each run) or 'reuse' (continuous memory)." },
                "notifyOnDone": { "type": "boolean" },
                "enabled": { "type": "boolean" }
            },
            "required": ["action"]
        }
    }));

    tools
}

fn resolve_avatar_arg(args: &Value) -> Result<Option<String>, String> {
    if let Some(p_raw) = args["avatarPath"].as_str() {
        let p = p_raw.trim();
        if p.is_empty() {
            return Ok(Some(String::new()));
        }
        let path = Path::new(p);
        let bytes = std::fs::read(path)
            .map_err(|e| format!("Não consegui ler a imagem '{}': {}", p, e))?;
        if bytes.len() > 8 * 1024 * 1024 {
            return Err("Imagem muito grande (máximo 8 MB).".to_string());
        }
        let mime = match path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "jpg" | "jpeg" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            _ => "image/png",
        };
        let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
        return Ok(Some(format!("data:{};base64,{}", mime, b64)));
    }
    if let Some(d) = args["avatarData"].as_str() {
        let s = d.trim();
        if s.is_empty() || s.starts_with("data:image/") {
            return Ok(Some(s.to_string()));
        }
        return Err("`avatarData` deve começar com `data:image/` ou ser vazio.".to_string());
    }
    Ok(None)
}

fn load_accounts_json(base_dir: &Path) -> Vec<super::AiAccount> {
    let p = base_dir.join("accounts.json");
    std::fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn load_projects_json(base_dir: &Path) -> Vec<super::AiProject> {
    let p = base_dir.join("projects.json");
    std::fs::read_to_string(&p)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Resolve um pedido de modelo (ID exato ou nome parcial como "opus", "sonnet", "codex", "gemini")
/// para `(account_id, provider, model_id)` entre as contas conectadas no Solas.
fn resolve_model_from_accounts(
    accounts: &[super::AiAccount],
    req_account: Option<&str>,
    req_model: Option<&str>,
) -> Option<(String, String, String)> {
    let connected: Vec<&super::AiAccount> = accounts
        .iter()
        .filter(|a| a.status == "connected")
        .collect();
    if connected.is_empty() {
        return None;
    }

    let acc_pool: Vec<&super::AiAccount> = if let Some(aid) = req_account.filter(|s| !s.trim().is_empty()) {
        let q = aid.trim().to_ascii_lowercase();
        let matched: Vec<&super::AiAccount> = connected
            .iter()
            .copied()
            .filter(|a| {
                a.id == aid.trim()
                    || a.label.to_ascii_lowercase().contains(&q)
                    || a.provider.eq_ignore_ascii_case(&q)
            })
            .collect();
        if matched.is_empty() { connected.clone() } else { matched }
    } else {
        connected.clone()
    };

    if let Some(m_raw) = req_model.filter(|s| !s.trim().is_empty()) {
        let mq = m_raw.trim().to_ascii_lowercase();
        // 1. Match exato de ID
        for a in &acc_pool {
            if let Some(m) = a.models.iter().find(|m| m.id.eq_ignore_ascii_case(&mq)) {
                return Some((a.id.clone(), a.provider.clone(), m.id.clone()));
            }
        }
        // 2. Match parcial em ID ou nome (ex.: "opus", "sonnet", "codex", "neon")
        for a in &acc_pool {
            if let Some(m) = a.models.iter().find(|m| {
                m.id.to_ascii_lowercase().contains(&mq) || m.name.to_ascii_lowercase().contains(&mq)
            }) {
                return Some((a.id.clone(), a.provider.clone(), m.id.clone()));
            }
        }
        // 3. Match pelo nome do provedor (ex.: "claude", "codex", "antigravity")
        for a in &acc_pool {
            if a.provider.to_ascii_lowercase().contains(&mq) || a.label.to_ascii_lowercase().contains(&mq) {
                if let Some(m) = a.models.first() {
                    return Some((a.id.clone(), a.provider.clone(), m.id.clone()));
                }
            }
        }
    }

    // Fallback: primeiro modelo da primeira conta do pool
    let a = acc_pool.first()?;
    let mid = a.models.first().map(|m| m.id.clone()).unwrap_or_default();
    Some((a.id.clone(), a.provider.clone(), mid))
}

fn resolve_project_refs(projects: &[super::AiProject], raw_refs: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for r in raw_refs {
        let q = r.trim();
        if q.is_empty() {
            continue;
        }
        if let Some(p) = projects
            .iter()
            .find(|p| p.id == q || p.name.eq_ignore_ascii_case(q))
        {
            if !out.contains(&p.id) {
                out.push(p.id.clone());
            }
        }
    }
    out
}

fn format_catalog_summary(base_dir: &Path) -> String {
    let accounts = load_accounts_json(base_dir);
    let projects = load_projects_json(base_dir);
    let mut buf = String::new();
    buf.push_str("## Assinaturas e Modelos Conectados no Solas\n");
    for a in accounts.iter().filter(|a| a.status == "connected") {
        buf.push_str(&format!("- Conta `{}` — **{}** (`{}`):\n", a.id, a.label, a.provider));
        for m in &a.models {
            let effs: Vec<&str> = m.effort_levels.iter().map(|e| e.id.as_str()).collect();
            buf.push_str(&format!(
                "  - `{}` ({}) — esforços: [{}]\n",
                m.id,
                m.name,
                effs.join(", ")
            ));
        }
    }
    buf.push_str("\n## Projetos Disponíveis no Solas\n");
    if projects.is_empty() {
        buf.push_str("- (nenhum projeto criado ainda)\n");
    } else {
        for p in &projects {
            buf.push_str(&format!(
                "- `{}` — **{}** (pastas: {})\n",
                p.id,
                p.name,
                if p.folders.is_empty() { "nenhuma".to_string() } else { p.folders.join(", ") }
            ));
        }
    }
    buf
}

pub fn handle_mcp_agent_tool(
    base_dir: &Path,
    agent_id: &str,
    tool_name: &str,
    args: &Value,
) -> Option<(String, bool)> {
    if !tool_name.starts_with("agent_") {
        return None;
    }
    let mut agents = load_agents(base_dir);
    let Some(idx) = agents.iter().position(|a| a.id == agent_id) else {
        return Some((format!("Agente '{}' não encontrado.", agent_id), true));
    };

    match tool_name {
        "agent_watch_manage" => Some(super::radar::tool(base_dir, agent_id, args)),

        "agent_history_search" => Some((search_history(
            base_dir, agent_id, args["query"].as_str().unwrap_or(""), args["convId"].as_str().unwrap_or(""),
            args["limit"].as_u64().unwrap_or(12).clamp(1, 40) as usize), false)),

        "agent_memory_save" => {
            if !agents[idx].memory_enabled {
                return Some(("A memória está desativada para este agente.".into(), true));
            }
            let content = args["content"].as_str().unwrap_or("").trim();
            if content.is_empty() {
                return Some(("Campo `content` é obrigatório.".into(), true));
            }
            let cat = args["category"].as_str().unwrap_or("fact");
            let imp = args["importance"].as_u64().unwrap_or(3).clamp(1, 5) as u8;
            let pinned = args["pinned"].as_bool().unwrap_or(false);
            let tags: Vec<String> = args["tags"]
                .as_array()
                .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.trim().to_string())).filter(|s| !s.is_empty()).collect())
                .unwrap_or_default();
            let scope = args["scope"].as_str().unwrap_or("personal");

            if scope == "team" {
                if !(agents[idx].is_right_hand || agents[idx].capabilities.can_write_team_memory) {
                    return Some(("Sem permissão para gravar na memória compartilhada da equipe.".into(), true));
                }
                let mut list = load_team_memory(base_dir);
                let saved = add_memory_entry(
                    &mut list,
                    cat,
                    content,
                    tags,
                    imp,
                    pinned,
                    "team",
                    &agents[idx].name,
                    MAX_TEAM_MEMORIES,
                );
                save_team_memory(base_dir, &list);
                write_sync_signal(base_dir, agent_id, "team_memory", &format!("{} salvou memória na equipe", agents[idx].name));
                return Some((format!("Memória da equipe salva (`{}` · {}): {}", saved.id, saved.category, saved.content), false));
            }

            let mut list = load_memory(base_dir, agent_id);
            let saved = add_memory_entry(
                &mut list,
                cat,
                content,
                tags,
                imp,
                pinned,
                "agent",
                &agents[idx].name,
                MAX_AGENT_MEMORIES,
            );
            save_memory(base_dir, agent_id, &list);
            write_sync_signal(base_dir, agent_id, "memory", &format!("{} memorizou algo novo", agents[idx].name));
            Some((format!("Memória pessoal salva (`{}` · {} · P{}): {}", saved.id, saved.category, saved.importance, saved.content), false))
        }

        "agent_memory_search" => {
            let query = args["query"].as_str().unwrap_or("");
            let cat = args["category"].as_str();
            let scope = args["scope"].as_str().unwrap_or("all");
            let limit = args["limit"].as_u64().unwrap_or(15).clamp(1, 50) as usize;
            let mut lines = Vec::new();
            if scope == "personal" || scope == "all" {
                let mems = load_memory(base_dir, agent_id);
                let hits = search_memory_entries(&mems, query, cat, limit);
                if !hits.is_empty() {
                    lines.push(format!("### Memória Pessoal ({} resultados)", hits.len()));
                    for m in hits {
                        lines.push(format!("- `{}` [{} · P{}] {}", m.id, m.category, m.importance, m.content));
                    }
                }
            }
            if scope == "team" || scope == "all" {
                let mems = load_team_memory(base_dir);
                let hits = search_memory_entries(&mems, query, cat, limit);
                if !hits.is_empty() {
                    lines.push(format!("### Memória da Equipe ({} resultados)", hits.len()));
                    for m in hits {
                        lines.push(format!("- `{}` [{} · P{}] {}", m.id, m.category, m.importance, m.content));
                    }
                }
            }
            if lines.is_empty() {
                Some(("Nenhuma memória encontrada para esse filtro.".into(), false))
            } else {
                Some((lines.join("\n"), false))
            }
        }

        "agent_memory_delete" => {
            let mid = args["id"].as_str().unwrap_or("").trim();
            if mid.is_empty() {
                return Some(("Informe o `id` da memória.".into(), true));
            }
            let scope = args["scope"].as_str().unwrap_or("personal");
            if scope == "team" {
                if !(agents[idx].is_right_hand || agents[idx].capabilities.can_write_team_memory) {
                    return Some(("Sem permissão para remover memória da equipe.".into(), true));
                }
                let mut list = load_team_memory(base_dir);
                let before = list.len();
                list.retain(|m| m.id != mid);
                if list.len() == before {
                    return Some((format!("Memória `{}` não encontrada na equipe.", mid), true));
                }
                save_team_memory(base_dir, &list);
                write_sync_signal(base_dir, agent_id, "team_memory", &format!("{} atualizou a memória da equipe", agents[idx].name));
                return Some((format!("Memória `{}` removida da equipe.", mid), false));
            }
            let mut list = load_memory(base_dir, agent_id);
            let before = list.len();
            list.retain(|m| m.id != mid);
            if list.len() == before {
                return Some((format!("Memória `{}` não encontrada.", mid), true));
            }
            save_memory(base_dir, agent_id, &list);
            write_sync_signal(base_dir, agent_id, "memory", &format!("{} removeu uma memória antiga", agents[idx].name));
            Some((format!("Memória `{}` removida.", mid), false))
        }

        "agent_soul_update" => {
            if !agents[idx].capabilities.can_edit_soul {
                return Some(("Você não tem permissão para editar seu SOUL/Skills.".into(), true));
            }
            let mode = args["mode"].as_str().unwrap_or("");
            let now = now_secs();
            let agent = &mut agents[idx];
            match mode {
                "replace_soul" => {
                    let txt = args["soul"].as_str().unwrap_or("").trim();
                    if txt.is_empty() {
                        return Some(("Campo `soul` vazio.".into(), true));
                    }
                    agent.soul = txt.to_string();
                    agent.updated_at = now;
                    let summary = format!("{} atualizou seu próprio SOUL", agent.name);
                    sync_agent_markdown_files(base_dir, agent);
                    save_agents(base_dir, &agents);
                    write_sync_signal(base_dir, agent_id, "soul", &summary);
                    Some(("SOUL atualizado com sucesso e salvo em SOUL.md.".into(), false))
                }
                "append_soul" => {
                    let txt = args["soul"].as_str().unwrap_or("").trim();
                    if txt.is_empty() {
                        return Some(("Campo `soul` vazio.".into(), true));
                    }
                    if !agent.soul.trim().is_empty() {
                        agent.soul.push_str("\n\n");
                    }
                    agent.soul.push_str(txt);
                    agent.updated_at = now;
                    let summary = format!("{} adicionou novas diretrizes ao SOUL", agent.name);
                    sync_agent_markdown_files(base_dir, agent);
                    save_agents(base_dir, &agents);
                    write_sync_signal(base_dir, agent_id, "soul", &summary);
                    Some(("Diretriz anexada ao SOUL com sucesso.".into(), false))
                }
                "add_skill" => {
                    let sname = args["skillName"].as_str().unwrap_or("").trim();
                    let instr = args["skillInstructions"].as_str().unwrap_or("").trim();
                    let trig = args["skillTrigger"].as_str().unwrap_or("").trim();
                    if sname.is_empty() || instr.is_empty() {
                        return Some(("`skillName` e `skillInstructions` são obrigatórios.".into(), true));
                    }
                    if let Some(ex) = agent.skills.iter_mut().find(|s| s.name.eq_ignore_ascii_case(sname)) {
                        ex.trigger = trig.to_string();
                        ex.instructions = instr.to_string();
                        ex.updated_at = now;
                    } else {
                        agent.skills.push(AgentSkill {
                            id: new_id("sk"),
                            name: sname.to_string(),
                            trigger: trig.to_string(),
                            instructions: instr.to_string(),
                            created_at: now,
                            updated_at: now,
                        });
                    }
                    agent.updated_at = now;
                    let summary = format!("{} aprendeu a skill \"{}\"", agent.name, sname);
                    sync_agent_markdown_files(base_dir, agent);
                    save_agents(base_dir, &agents);
                    write_sync_signal(base_dir, agent_id, "skill", &summary);
                    Some((format!("Skill '{}' salva em SKILLS.md.", sname), false))
                }
                "remove_skill" => {
                    let sname = args["skillName"].as_str().unwrap_or("").trim();
                    let before = agent.skills.len();
                    agent.skills.retain(|s| !s.name.eq_ignore_ascii_case(sname) && s.id != sname);
                    if agent.skills.len() == before {
                        return Some((format!("Skill '{}' não encontrada.", sname), true));
                    }
                    agent.updated_at = now;
                    let summary = format!("{} removeu a skill \"{}\"", agent.name, sname);
                    sync_agent_markdown_files(base_dir, agent);
                    save_agents(base_dir, &agents);
                    write_sync_signal(base_dir, agent_id, "skill", &summary);
                    Some((format!("Skill '{}' removida.", sname), false))
                }
                _ => Some(("Modo inválido. Use replace_soul, append_soul, add_skill ou remove_skill.".into(), true)),
            }
        }

        "agent_self_config" => {
            if !agents[idx].capabilities.can_self_config {
                return Some(("Você não tem permissão de auto-configuração.".into(), true));
            }
            if args["listModels"].as_bool().unwrap_or(false) {
                return Some((format_catalog_summary(base_dir), false));
            }
            let accounts = load_accounts_json(base_dir);
            let projects = load_projects_json(base_dir);
            let mut changes = Vec::new();
            let agent = &mut agents[idx];

            if args.get("model").is_some() || args.get("accountId").is_some() {
                let req_acc = args["accountId"].as_str();
                let req_mdl = args["model"].as_str();
                if let Some((aid, prov, mid)) = resolve_model_from_accounts(&accounts, req_acc, req_mdl) {
                    agent.account_id = aid;
                    agent.provider = prov;
                    agent.model = mid.clone();
                    changes.push(format!("modelo → {}", mid));
                } else {
                    return Some(("Não encontrei um modelo correspondente entre as assinaturas conectadas. Use `listModels: true` para ver os IDs disponíveis.".into(), true));
                }
            }
            if let Some(eff) = args["effort"].as_str().filter(|s| !s.trim().is_empty()) {
                agent.effort = eff.trim().to_string();
                changes.push(format!("esforço → {}", agent.effort));
            }
            if let Some(n) = args["name"].as_str().filter(|s| !s.trim().is_empty()) {
                agent.name = n.trim().to_string();
                changes.push(format!("nome → {}", agent.name));
            }
            if let Some(r) = args["role"].as_str() {
                agent.role = r.trim().to_string();
                changes.push(format!("cargo → {}", agent.role));
            }
            if let Some(tg) = args["tagline"].as_str() {
                agent.tagline = tg.trim().to_string();
                changes.push("descrição atualizada".into());
            }
            if let Some(ic) = args["icon"].as_str().filter(|s| !s.trim().is_empty()) {
                agent.icon = ic.trim().to_string();
                changes.push(format!("ícone → {}", agent.icon));
            }
            if let Some(c) = args["color"].as_str() {
                agent.color = c.trim().to_string();
                changes.push(format!("cor → {}", agent.color));
            }
            match resolve_avatar_arg(args) {
                Ok(Some(av)) => {
                    agent.avatar_data = av.clone();
                    changes.push(if av.is_empty() { "foto removida".into() } else { "foto atualizada".into() });
                }
                Err(e) => return Some((e, true)),
                Ok(None) => {}
            }
            if let Some(pm) = args["permMode"].as_str() {
                agent.perm_mode = if pm == "readonly" { "readonly".into() } else { "agent".into() };
                changes.push(format!("permissão → {}", agent.perm_mode));
            }
            if let Some(arr) = args["projectIds"].as_array() {
                let refs: Vec<String> = arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect();
                agent.project_ids = resolve_project_refs(&projects, &refs);
                changes.push(format!("projetos ({})", agent.project_ids.len()));
            }
            if let Some(add_p) = args["addProjectId"].as_str().filter(|s| !s.trim().is_empty()) {
                for pid in resolve_project_refs(&projects, &[add_p.to_string()]) {
                    if !agent.project_ids.contains(&pid) {
                        agent.project_ids.push(pid);
                        changes.push(format!("projeto +{}", add_p));
                    }
                }
            }
            if let Some(rem_p) = args["removeProjectId"].as_str().filter(|s| !s.trim().is_empty()) {
                let to_rem = resolve_project_refs(&projects, &[rem_p.to_string()]);
                agent.project_ids.retain(|id| !to_rem.contains(id) && id != rem_p);
                changes.push(format!("projeto -{}", rem_p));
            }

            if changes.is_empty() {
                return Some(("Nenhuma alteração aplicada. Passe algum campo ou `listModels: true`.".into(), false));
            }

            agent.updated_at = now_secs();
            let summary = format!("{} se auto-configurou: {}", agent.name, changes.join(", "));
            sync_agent_markdown_files(base_dir, agent);
            save_agents(base_dir, &agents);
            write_sync_signal(base_dir, agent_id, "self_config", &summary);
            Some((format!("Auto-configuração aplicada imediatamente: {}. As mudanças já valem no próximo turno.", changes.join(", ")), false))
        }

        "agent_team_list" => {
            let mut out = String::from("## Equipe de Agentes no Solas\n");
            for a in &agents {
                let rh = if a.is_right_hand { " ⭐ [Braço Direito]" } else { "" };
                let me = if a.id == agent_id { " (você)" } else { "" };
                out.push_str(&format!(
                    "- `{}` — **{}**{}{} | cargo: {} | modelo: `{}` ({}) | esforço: `{}` | projetos: [{}]\n",
                    a.id,
                    a.name,
                    rh,
                    me,
                    if a.role.is_empty() { "Especialista" } else { &a.role },
                    a.model,
                    a.provider,
                    a.effort,
                    a.project_ids.join(", ")
                ));
            }
            out.push('\n');
            out.push_str(&format_catalog_summary(base_dir));
            Some((out, false))
        }

        "agent_consult" => {
            if !agents[idx].capabilities.can_consult_team {
                return Some(("Sem permissão para enviar briefings para outros agentes.".into(), true));
            }
            let target_q = args["targetAgent"].as_str().unwrap_or("").trim();
            let subject = args["subject"].as_str().unwrap_or("").trim();
            let body = args["body"].as_str().unwrap_or("").trim();
            if target_q.is_empty() || subject.is_empty() || body.is_empty() {
                return Some(("`targetAgent`, `subject` e `body` são obrigatórios.".into(), true));
            }
            let Some(target) = agents.iter().find(|a| {
                a.id == target_q || a.name.eq_ignore_ascii_case(target_q)
            }) else {
                return Some((format!("Agente destino '{}' não encontrado.", target_q), true));
            };
            let target_id = target.id.clone();
            let target_name = target.name.clone();
            let from_name = agents[idx].name.clone();
            let mut inbox = load_inbox(base_dir, &target_id);
            inbox.insert(
                0,
                AgentInboxNote {
                    id: new_id("note"),
                    from_agent_id: agent_id.to_string(),
                    from_agent_name: from_name.clone(),
                    subject: subject.to_string(),
                    body: body.to_string(),
                    read: false,
                    created_at: now_secs(),
                },
            );
            inbox.truncate(MAX_INBOX_NOTES);
            save_inbox(base_dir, &target_id, &inbox);
            write_sync_signal(base_dir, agent_id, "consult", &format!("{} enviou briefing para {}", from_name, target_name));
            Some((format!("Briefing entregue na caixa de contexto de **{}** (`{}`).", target_name, target_id), false))
        }

        "agent_team_manage" => {
            if !(agents[idx].is_right_hand || agents[idx].capabilities.can_manage_team) {
                return Some(("Apenas o Braço Direito ou agentes com permissão `canManageTeam` podem gerenciar a equipe.".into(), true));
            }
            let action = args["action"].as_str().unwrap_or("");
            let accounts = load_accounts_json(base_dir);
            let projects = load_projects_json(base_dir);
            let actor_name = agents[idx].name.clone();

            match action {
                "create" => {
                    let name = args["name"].as_str().unwrap_or("").trim().to_string();
                    if name.is_empty() {
                        return Some(("Campo `name` é obrigatório para criar um agente.".into(), true));
                    }
                    let (acc_id, provider, model) = resolve_model_from_accounts(
                        &accounts,
                        args["accountId"].as_str(),
                        args["model"].as_str(),
                    )
                    .unwrap_or_else(|| {
                        (
                            agents[idx].account_id.clone(),
                            agents[idx].provider.clone(),
                            agents[idx].model.clone(),
                        )
                    });
                    let proj_refs: Vec<String> = args["projectIds"]
                        .as_array()
                        .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                        .unwrap_or_default();
                    let extra_folders: Vec<String> = args["extraFolders"]
                        .as_array()
                        .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.trim().to_string())).filter(|s| !s.is_empty()).collect())
                        .unwrap_or_default();

                    let avatar_data = match resolve_avatar_arg(args) {
                        Ok(Some(av)) => av,
                        Ok(None) => String::new(),
                        Err(e) => return Some((e, true)),
                    };
                    let now = now_secs();
                    let new_agent = AiAgent {
                        id: new_id("agent"),
                        name: name.clone(),
                        role: args["role"].as_str().unwrap_or("Especialista").trim().to_string(),
                        tagline: args["tagline"].as_str().unwrap_or("").trim().to_string(),
                        icon: args["icon"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or("bot").trim().to_string(),
                        color: args["color"].as_str().unwrap_or("#3b82f6").trim().to_string(),
                        avatar_data,
                        is_right_hand: false,
                        account_id: acc_id,
                        provider,
                        model: model.clone(),
                        effort: args["effort"].as_str().unwrap_or("medium").trim().to_string(),
                        soul: args["soul"].as_str().unwrap_or("").trim().to_string(),
                        skills: Vec::new(),
                        project_ids: resolve_project_refs(&projects, &proj_refs),
                        extra_folders,
                        perm_mode: if args["permMode"].as_str() == Some("readonly") { "readonly".into() } else { "agent".into() },
                        allowed_apps: Vec::new(),
                        capabilities: AgentCapabilities {
                            can_self_config: args["canSelfConfig"].as_bool().unwrap_or(true),
                            can_edit_soul: args["canEditSoul"].as_bool().unwrap_or(true),
                            can_manage_team: args["canManageTeam"].as_bool().unwrap_or(false),
                            can_consult_team: true,
                            can_write_team_memory: args["canWriteTeamMemory"].as_bool().unwrap_or(false),
                        },
                        dm_conv_id: new_id("conv"),
                        memory_enabled: true,
                        pinned: false,
                        created_at: now,
                        updated_at: now,
                        last_active_at: now,
                        dm_unread: 0,
                    };
                    let new_id_s = new_agent.id.clone();
                    sync_agent_markdown_files(base_dir, &new_agent);
                    agents.push(new_agent);
                    sort_agents(&mut agents);
                    save_agents(base_dir, &agents);
                    let summary = format!("{} criou o agente \"{}\"", actor_name, name);
                    write_sync_signal(base_dir, agent_id, "team_create", &summary);
                    Some((format!("Agente **{}** (`{}`) criado na equipe com modelo `{}` e já disponível na barra lateral!", name, new_id_s, model), false))
                }
                "update" => {
                    let target_q = args["agentId"].as_str().unwrap_or("").trim();
                    let Some(tidx) = agents.iter().position(|a| a.id == target_q || a.name.eq_ignore_ascii_case(target_q)) else {
                        return Some((format!("Agente '{}' não encontrado.", target_q), true));
                    };
                    let t = &mut agents[tidx];
                    if let Some(n) = args["name"].as_str().filter(|s| !s.trim().is_empty()) { t.name = n.trim().to_string(); }
                    if let Some(r) = args["role"].as_str() { t.role = r.trim().to_string(); }
                    if let Some(tg) = args["tagline"].as_str() { t.tagline = tg.trim().to_string(); }
                    if let Some(s) = args["soul"].as_str() { t.soul = s.trim().to_string(); }
                    if let Some(ic) = args["icon"].as_str().filter(|s| !s.trim().is_empty()) { t.icon = ic.trim().to_string(); }
                    if let Some(c) = args["color"].as_str() { t.color = c.trim().to_string(); }
                    match resolve_avatar_arg(args) {
                        Ok(Some(av)) => { t.avatar_data = av; }
                        Err(e) => return Some((e, true)),
                        Ok(None) => {}
                    }
                    if let Some(ef) = args["effort"].as_str().filter(|s| !s.trim().is_empty()) { t.effort = ef.trim().to_string(); }
                    if let Some(pm) = args["permMode"].as_str() { t.perm_mode = if pm == "readonly" { "readonly".into() } else { "agent".into() }; }
                    if args.get("model").is_some() || args.get("accountId").is_some() {
                        if let Some((aid, prov, mid)) = resolve_model_from_accounts(&accounts, args["accountId"].as_str(), args["model"].as_str()) {
                            t.account_id = aid;
                            t.provider = prov;
                            t.model = mid;
                        }
                    }
                    if let Some(arr) = args["projectIds"].as_array() {
                        let refs: Vec<String> = arr.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect();
                        t.project_ids = resolve_project_refs(&projects, &refs);
                    }
                    if let Some(b) = args["canSelfConfig"].as_bool() { t.capabilities.can_self_config = b; }
                    if let Some(b) = args["canEditSoul"].as_bool() { t.capabilities.can_edit_soul = b; }
                    if let Some(b) = args["canManageTeam"].as_bool() { t.capabilities.can_manage_team = b; }
                    if let Some(b) = args["canWriteTeamMemory"].as_bool() { t.capabilities.can_write_team_memory = b; }
                    t.updated_at = now_secs();
                    let tname = t.name.clone();
                    sync_agent_markdown_files(base_dir, t);
                    save_agents(base_dir, &agents);
                    write_sync_signal(base_dir, agent_id, "team_update", &format!("{} atualizou o agente \"{}\"", actor_name, tname));
                    Some((format!("Agente **{}** atualizado com sucesso.", tname), false))
                }
                "delete" => {
                    let target_q = args["agentId"].as_str().unwrap_or("").trim();
                    let Some(tidx) = agents.iter().position(|a| a.id == target_q || a.name.eq_ignore_ascii_case(target_q)) else {
                        return Some((format!("Agente '{}' não encontrado.", target_q), true));
                    };
                    if agents[tidx].id == agent_id {
                        return Some(("Um agente não pode excluir a si mesmo.".into(), true));
                    }
                    let removed = agents.remove(tidx);
                    delete_agent_files(base_dir, &removed.id);
                    save_agents(base_dir, &agents);
                    write_sync_signal(base_dir, agent_id, "team_delete", &format!("{} removeu o agente \"{}\"", actor_name, removed.name));
                    Some((format!("Agente **{}** removido da equipe.", removed.name), false))
                }
                _ => Some(("Ação inválida. Use create, update ou delete.".into(), true)),
            }
        }

        "agent_schedule_manage" => {
            let action = args["action"].as_str().unwrap_or("list").trim();
            let mut tasks = super::scheduler::load_schedules(base_dir);
            let actor = agents[idx].clone();
            let now = now_secs();

            let build_spec = |base: Option<&super::scheduler::ScheduleSpec>| -> super::scheduler::ScheduleSpec {
                let mut sp = base.cloned().unwrap_or_default();
                if let Some(k) = args["kind"].as_str().filter(|s| !s.trim().is_empty()) {
                    sp.kind = k.trim().to_string();
                } else if args["inMinutes"].as_u64().is_some() || args["onceAt"].as_u64().is_some() {
                    sp.kind = "once".into();
                } else if args["cronExpr"].as_str().is_some() {
                    sp.kind = "cron".into();
                } else if args["intervalValue"].as_u64().is_some() {
                    sp.kind = "interval".into();
                }
                if let Some(v) = args["intervalValue"].as_u64() { sp.interval_value = v.max(1); }
                if let Some(u) = args["intervalUnit"].as_str().filter(|s| !s.trim().is_empty()) { sp.interval_unit = u.trim().to_string(); }
                if let Some(t) = args["timeHhmm"].as_str().filter(|s| !s.trim().is_empty()) { sp.time_hhmm = t.trim().to_string(); }
                if let Some(arr) = args["daysOfWeek"].as_array() {
                    let mut d: Vec<u8> = arr.iter().filter_map(|x| x.as_u64().map(|n| n as u8)).filter(|&n| n <= 6).collect();
                    d.sort_unstable();
                    d.dedup();
                    if !d.is_empty() { sp.days_of_week = d; }
                }
                if let Some(dom) = args["dayOfMonth"].as_u64() { sp.day_of_month = dom.clamp(1, 31) as u8; }
                if let Some(mins) = args["inMinutes"].as_u64() {
                    sp.once_at = Some(now.saturating_add(mins.max(1) * 60));
                } else if let Some(at) = args["onceAt"].as_u64().filter(|&x| x > 0) {
                    sp.once_at = Some(at);
                }
                if let Some(c) = args["cronExpr"].as_str() { sp.cron_expr = c.trim().to_string(); }
                sp
            };

            match action {
                "list" => {
                    if tasks.is_empty() {
                        return Some(("Nenhum agendamento criado no Solas ainda.".into(), false));
                    }
                    let mut lines = vec![format!("## Agendamentos no Solas ({})", tasks.len())];
                    for t in &tasks {
                        let next_s = t
                            .next_run_at
                            .map(super::scheduler::format_local_short)
                            .unwrap_or_else(|| "—".into());
                        lines.push(format!(
                            "- `{}` — **{}** | ativo: {} | tipo: `{}` | próxima: {} | modelo: `{}` | execuções: {}",
                            t.id, t.name, t.enabled, t.schedule.kind, next_s, t.model, t.run_count
                        ));
                    }
                    Some((lines.join("\n"), false))
                }
                "create" => {
                    let name = args["name"].as_str().unwrap_or("").trim().to_string();
                    let prompt = args["prompt"].as_str().unwrap_or("").trim().to_string();
                    if name.is_empty() || prompt.is_empty() {
                        return Some(("`name` e `prompt` são obrigatórios para criar um agendamento.".into(), true));
                    }
                    let spec = build_spec(None);
                    if let Err(err) = super::scheduler::validate_spec(&spec) {
                        return Some((err, true));
                    }
                    let enabled = args["enabled"].as_bool().unwrap_or(true);
                    let next_run_at = if enabled {
                        super::scheduler::compute_next_run(&spec, now)
                    } else {
                        None
                    };
                    let accounts = load_accounts_json(base_dir);
                    let projects = load_projects_json(base_dir);
                    // Vazio = usa sempre o cérebro atual do agente dono
                    let (acc_id, model) = if args.get("model").is_some() || args.get("accountId").is_some() {
                        resolve_model_from_accounts(&accounts, args["accountId"].as_str(), args["model"].as_str())
                            .map(|(a, _, m)| (a, m))
                            .unwrap_or_default()
                    } else {
                        Default::default()
                    };
                    let project_id = args["projectId"]
                        .as_str()
                        .map(|r| resolve_project_refs(&projects, &[r.to_string()]).into_iter().next().unwrap_or_default())
                        .unwrap_or_default();
                    let cwd = args["cwd"]
                        .as_str()
                        .filter(|s| !s.trim().is_empty())
                        .map(|s| s.trim().to_string())
                        .unwrap_or_else(|| ensure_agent_workspace(base_dir, &actor.id));

                    let task = super::scheduler::ScheduledTask {
                        id: new_id("sched"),
                        name: name.clone(),
                        prompt,
                        enabled,
                        schedule: spec,
                        agent_id: actor.id.clone(),
                        account_id: acc_id,
                        model: model.clone(),
                        effort: args["effort"].as_str().unwrap_or(&actor.effort).trim().to_string(),
                        project_id,
                        cwd,
                        perm_mode: if args["permMode"].as_str() == Some("readonly") { "readonly".into() } else { actor.perm_mode.clone() },
                        session_mode: if args["sessionMode"].as_str() == Some("reuse") { "reuse".into() } else { "new".into() },
                        persistent_conv_id: String::new(),
                        notify_on_done: args["notifyOnDone"].as_bool().unwrap_or(true),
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
                    let tid = task.id.clone();
                    let next_lbl = next_run_at
                        .map(super::scheduler::format_local_short)
                        .unwrap_or_else(|| "pausado".into());
                    tasks.insert(0, task);
                    super::scheduler::save_schedules(base_dir, &tasks);
                    write_sync_signal(base_dir, agent_id, "schedule_create", &format!("{} criou o agendamento \"{}\"", actor.name, name));
                    Some((format!("Agendamento **{}** (`{}`) criado em **Agendados**! Próxima execução: {} · modelo `{}`.", name, tid, next_lbl, if model.is_empty() { &actor.model } else { &model }), false))
                }
                "update" => {
                    let q = args["scheduleId"].as_str().unwrap_or("").trim();
                    let Some(pos) = tasks.iter().position(|t| t.id == q || t.name.eq_ignore_ascii_case(q)) else {
                        return Some((format!("Agendamento '{}' não encontrado.", q), true));
                    };
                    let spec = build_spec(Some(&tasks[pos].schedule));
                    if let Err(err) = super::scheduler::validate_spec(&spec) {
                        return Some((err, true));
                    }
                    let t = &mut tasks[pos];
                    if let Some(n) = args["name"].as_str().filter(|s| !s.trim().is_empty()) { t.name = n.trim().to_string(); }
                    if let Some(p) = args["prompt"].as_str().filter(|s| !s.trim().is_empty()) { t.prompt = p.trim().to_string(); }
                    if let Some(en) = args["enabled"].as_bool() { t.enabled = en; }
                    if let Some(ef) = args["effort"].as_str().filter(|s| !s.trim().is_empty()) { t.effort = ef.trim().to_string(); }
                    if let Some(pm) = args["permMode"].as_str() { t.perm_mode = if pm == "readonly" { "readonly".into() } else { "agent".into() }; }
                    if let Some(sm) = args["sessionMode"].as_str() { t.session_mode = if sm == "reuse" { "reuse".into() } else { "new".into() }; }
                    if let Some(nd) = args["notifyOnDone"].as_bool() { t.notify_on_done = nd; }
                    t.schedule = spec;
                    t.updated_at = now;
                    t.next_run_at = if t.enabled { super::scheduler::compute_next_run(&t.schedule, now) } else { None };
                    let tname = t.name.clone();
                    super::scheduler::save_schedules(base_dir, &tasks);
                    write_sync_signal(base_dir, agent_id, "schedule_update", &format!("{} atualizou o agendamento \"{}\"", actor.name, tname));
                    Some((format!("Agendamento **{}** atualizado.", tname), false))
                }
                "toggle" => {
                    let q = args["scheduleId"].as_str().unwrap_or("").trim();
                    let Some(pos) = tasks.iter().position(|t| t.id == q || t.name.eq_ignore_ascii_case(q)) else {
                        return Some((format!("Agendamento '{}' não encontrado.", q), true));
                    };
                    let t = &mut tasks[pos];
                    let next_en = args["enabled"].as_bool().unwrap_or(!t.enabled);
                    t.enabled = next_en;
                    t.updated_at = now;
                    t.next_run_at = if next_en { super::scheduler::compute_next_run(&t.schedule, now) } else { None };
                    let tname = t.name.clone();
                    super::scheduler::save_schedules(base_dir, &tasks);
                    write_sync_signal(base_dir, agent_id, "schedule_toggle", &format!("{} {} o agendamento \"{}\"", actor.name, if next_en { "ativou" } else { "pausou" }, tname));
                    Some((format!("Agendamento **{}** agora está {}.", tname, if next_en { "ativo" } else { "pausado" }), false))
                }
                "delete" => {
                    let q = args["scheduleId"].as_str().unwrap_or("").trim();
                    let Some(pos) = tasks.iter().position(|t| t.id == q || t.name.eq_ignore_ascii_case(q)) else {
                        return Some((format!("Agendamento '{}' não encontrado.", q), true));
                    };
                    let removed = tasks.remove(pos);
                    super::scheduler::save_schedules(base_dir, &tasks);
                    write_sync_signal(base_dir, agent_id, "schedule_delete", &format!("{} removeu o agendamento \"{}\"", actor.name, removed.name));
                    Some((format!("Agendamento **{}** removido.", removed.name), false))
                }
                _ => Some(("Ação inválida. Use list, create, update, toggle ou delete.".into(), true)),
            }
        }

        _ => None,
    }
}

#[cfg(test)]
mod memory_tests {
    use super::*;

    #[test]
    fn accents_plural_and_near_duplicates() {
        let mut l = Vec::new();
        let mut add = |t: &str| { add_memory_entry(&mut l, "fact", t, vec![], 3, false, "x", "x", 10); };
        add("Caio fecha o relatório semanal na sexta");
        add("O Caio fecha o relatorio semanal na sexta.");
        add("Caio não fecha o relatório semanal na sexta");
        assert_eq!(l.len(), 2);
        assert_eq!(search_memory_entries(&l, "relatorios", None, 5).len(), 2);
    }
}

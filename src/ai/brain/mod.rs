//! Cérebro dos agentes: tudo o que já foi dito, decidido e guardado, com busca por sentido.
//!
//! `<data>/ai/brain/brain.db` (SQLite) tem três partes:
//! - `item`: a memória curada (uma frase), a mensagem de uma conversa ou um documento, com origem e confiança;
//! - `chunk`, `fts` e `vec`: os trechos, achados por palavra e por sentido;
//! - `ent`, `ment` e `edge`: a teia de pessoas, clientes e projetos. Ligação usada fica mais forte.
//!
//! Memória que muda não some: a versão antiga ganha `until` e aponta para a nova. O `memory.json` de cada
//! agente continua existindo como espelho: se o banco estragar, a memória curada volta dele.
mod engine;
mod recall;
mod sleep;

use super::agents::{self, MemoryEntry};
use super::autonomy::fold;
use super::guard::{load, locked, save};
use super::{new_id, now_secs, truncate_str, AiClient, AiConversation};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

pub(super) use recall::{enrich, for_task, nearest, tool_search};
pub(super) use sleep::{card, decided, settle};

pub(super) const TEAM: &str = "team";
/// Conversas gerais do usuário e documentos sem dono.
pub(super) const USER: &str = "user";
const CFG: &str = "brain.json";

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Config {
    /// Traz lembranças sozinho em cada mensagem.
    pub auto: bool,
    /// Os agentes também lembram das conversas gerais, fora das DMs.
    pub chats: bool,
    /// Organiza a memória quando o PC está parado.
    pub sleep: bool,
    /// Quem ordena os resultados: "local" ou "decision" (Gemini Decision).
    pub judge: String,
    /// Chave do Google AI Studio, protegida pelo Windows.
    pub key: String,
}
impl Default for Config {
    fn default() -> Self { Self { auto: true, chats: true, sleep: true, judge: "local".into(), key: String::new() } }
}

fn dir(base: &Path) -> PathBuf { base.join("brain") }
pub(super) fn config(base: &Path) -> Config { load(&base.join(CFG)) }

// ───────────────────────────── banco ─────────────────────────────

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS item(
  id TEXT PRIMARY KEY, kind TEXT NOT NULL, owner TEXT NOT NULL, title TEXT NOT NULL DEFAULT '', body TEXT NOT NULL DEFAULT '',
  cat TEXT NOT NULL DEFAULT '', tags TEXT NOT NULL DEFAULT '[]', importance INTEGER NOT NULL DEFAULT 3, pinned INTEGER NOT NULL DEFAULT 0,
  source TEXT NOT NULL DEFAULT '', author TEXT NOT NULL DEFAULT '', trust INTEGER NOT NULL DEFAULT 3, origin TEXT NOT NULL DEFAULT '',
  due TEXT NOT NULL DEFAULT '', created INTEGER NOT NULL, updated INTEGER NOT NULL, until INTEGER NOT NULL DEFAULT 0, next TEXT NOT NULL DEFAULT '',
  used INTEGER NOT NULL DEFAULT 0, wins REAL NOT NULL DEFAULT 0, losses REAL NOT NULL DEFAULT 0, conv TEXT NOT NULL DEFAULT '', hash TEXT NOT NULL DEFAULT '');
CREATE INDEX IF NOT EXISTS item_owner ON item(kind, owner, until);
CREATE INDEX IF NOT EXISTS item_conv ON item(conv);
CREATE TABLE IF NOT EXISTS chunk(id INTEGER PRIMARY KEY AUTOINCREMENT, item TEXT NOT NULL, seq INTEGER NOT NULL, head TEXT NOT NULL, text TEXT NOT NULL, ts INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS chunk_item ON chunk(item, seq);
CREATE INDEX IF NOT EXISTS chunk_ts ON chunk(ts);
CREATE VIRTUAL TABLE IF NOT EXISTS fts USING fts5(text, head, content='', contentless_delete=1, tokenize='unicode61 remove_diacritics 2');
CREATE TABLE IF NOT EXISTS vec(chunk INTEGER PRIMARY KEY, v BLOB NOT NULL);
CREATE TABLE IF NOT EXISTS ent(id INTEGER PRIMARY KEY, norm TEXT NOT NULL UNIQUE, name TEXT NOT NULL, kind TEXT NOT NULL DEFAULT '', n INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS ment(ent INTEGER NOT NULL, chunk INTEGER NOT NULL, PRIMARY KEY(ent, chunk)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS ment_chunk ON ment(chunk);
CREATE TABLE IF NOT EXISTS edge(a INTEGER NOT NULL, b INTEGER NOT NULL, w REAL NOT NULL, PRIMARY KEY(a, b)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS edge_b ON edge(b);
CREATE TABLE IF NOT EXISTS recall(id INTEGER PRIMARY KEY, ts INTEGER NOT NULL, agent TEXT NOT NULL, conv TEXT NOT NULL, msg TEXT NOT NULL, item TEXT NOT NULL, chunk INTEGER NOT NULL, score REAL NOT NULL, used INTEGER);
CREATE INDEX IF NOT EXISTS recall_conv ON recall(conv, ts);
CREATE TABLE IF NOT EXISTS forgot(id TEXT PRIMARY KEY, owner TEXT NOT NULL, body TEXT NOT NULL, ts INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS judged(a TEXT NOT NULL, b TEXT NOT NULL, PRIMARY KEY(a, b)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS night(ts INTEGER PRIMARY KEY, report TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS seen(path TEXT PRIMARY KEY, stamp TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS meta(k TEXT PRIMARY KEY, v TEXT NOT NULL);
";

fn connect(p: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open(p)?;
    db.busy_timeout(Duration::from_secs(10))?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "synchronous", "NORMAL")?;
    Ok(db)
}

/// Abre o banco. Arquivo estragado é guardado de lado e refeito: a memória volta do espelho e as conversas são relidas.
pub(super) fn open(base: &Path) -> rusqlite::Result<Connection> {
    static READY: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    let p = dir(base).join("brain.db");
    let mut ready = READY.lock().unwrap_or_else(|e| e.into_inner());
    if ready.contains(&p) && p.exists() { return connect(&p); }
    let _ = std::fs::create_dir_all(dir(base));
    let prepare = || connect(&p).and_then(|db| {
        db.execute_batch(SCHEMA)?;
        // Banco grande não é conferido a cada processo: estrago aparece na própria consulta.
        let small = p.metadata().is_ok_and(|m| m.len() < 64 << 20);
        let ok: String = if small { db.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))? } else { "ok".into() };
        if ok == "ok" { Ok(db) } else { Err(rusqlite::Error::InvalidQuery) }
    });
    let db = locked(base, "brain", || match prepare() {
        Err(e) if matches!(e.sqlite_error_code(), Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt)) || matches!(e, rusqlite::Error::InvalidQuery) => {
            for ext in ["db", "db-wal", "db-shm"] {
                let f = dir(base).join(format!("brain.{ext}"));
                let _ = std::fs::rename(&f, dir(base).join(format!("estragado-{}.{ext}", now_secs())));
            }
            prepare()
        }
        r => r,
    })?;
    if !ready.contains(&p) { ready.push(p); }
    Ok(db)
}

fn meta(db: &Connection, k: &str) -> String {
    db.query_row("SELECT v FROM meta WHERE k=?1", [k], |r| r.get(0)).optional().ok().flatten().unwrap_or_default()
}
fn set_meta(db: &Connection, k: &str, v: &str) -> rusqlite::Result<()> {
    db.execute("INSERT INTO meta(k,v) VALUES(?1,?2) ON CONFLICT(k) DO UPDATE SET v=?2", [k, v]).map(|_| ())
}
/// Avisa os outros processos que os vetores mudaram.
fn bump(db: &Connection) -> rusqlite::Result<()> {
    db.execute("INSERT INTO meta(k,v) VALUES('vecs','1') ON CONFLICT(k) DO UPDATE SET v=CAST(v AS INTEGER)+1", []).map(|_| ())
}

// ───────────────────────────── texto ─────────────────────────────

/// Palavras tão comuns que só atrapalham a busca.
const COMMON: &[&str] = &["ai", "ali", "aqui", "agora", "ainda", "alguma", "algum", "aquela", "aquele", "aquilo", "assim", "ate", "bem", "cara", "coisa",
    "como", "cade", "dele", "dela", "deu", "ela", "ele", "entao", "era", "essa", "esse", "esta", "estao", "este", "eu", "fala", "faz", "fazer", "foi", "ficou", "gente",
    "ha", "isso", "isto", "ja", "la", "mais", "mano", "mas", "me", "meu", "meus", "minha", "muito", "na", "nao", "nos", "nem", "oi", "onde", "ou", "pode", "porque", "pq", "pro", "qual",
    "quais", "quando", "quanto", "quanta", "quem", "queria", "quero", "sabe", "sao", "ser", "seu", "sua", "so", "sobre", "ta", "tambem", "tava", "tem", "ter", "to", "tudo", "vai", "vamos", "ver", "vc",
    "voce", "valeu", "vlw", "demais", "otimo", "otima", "perfeito", "seguir", "segue", "continuar", "continua", "beleza", "blz", "show", "obrigado", "obrigada", "certo", "bom", "boa", "dia", "tarde", "noite", "manda", "sim", "the", "and", "for", "is", "it", "of", "you"];

/// Termos que valem para busca, sem acento, sem plural e sem palavra vazia.
pub(super) fn keywords(s: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    agents::terms(s).into_iter().filter(|w| !COMMON.contains(&w.as_str()) && seen.insert(w.clone())).collect()
}

/// O texto como o modelo deve ler: sem endereço de link e de imagem, que só confundem o sentido.
/// O que fica guardado (e o agente recebe) é o original, com os links.
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find("](") {
        let (head, tail) = rest.split_at(i);
        let Some(j) = head.rfind('[').filter(|j| !head[*j..].contains('\n')) else {
            out.push_str(&rest[..i + 2]);
            rest = &rest[i + 2..];
            continue;
        };
        let t = &tail[2..];
        let end = if t.starts_with('<') { t.find(">)").map(|e| e + 2) } else { t.find(')').map(|e| e + 1) };
        let Some(end) = end else { break };
        out.push_str(head[..j].strip_suffix('!').unwrap_or(&head[..j]));
        out.push_str(&head[j + 1..]);
        rest = &t[end..];
    }
    out.push_str(rest);
    out
}

/// Bloco de código comprido entra só pelo começo.
fn trim_code(s: &str) -> String {
    let mut text = String::with_capacity(s.len());
    for (i, part) in s.split("```").enumerate() {
        if i % 2 == 1 && part.chars().count() > 700 {
            text.extend(part.chars().take(500));
            text.push_str(" […]\n");
        } else {
            text.push_str(part);
        }
    }
    text.trim().to_string()
}

/// Senha, token e cartão nunca entram no cérebro.
pub(super) fn hide_secrets(s: &str) -> String {
    const KEYS: &[&str] = &["sk-", "ghp_", "gho_", "ghs_", "github_pat_", "aiza", "xoxb-", "xoxp-", "eyj", "glpat-", "akia", "hf_", "apify_api_", "pk_live_", "sk_live_", "ya29."];
    const LABELS: &[&str] = &["senha", "password", "passwd", "token", "secret", "api_key", "apikey", "api-key", "pin", "cvv", "bearer"];
    let card = |w: &str| {
        let d: Vec<u32> = w.chars().filter_map(|c| c.to_digit(10)).collect();
        (15..=16).contains(&d.len()) && w.chars().all(|c| c.is_ascii_digit() || c == '-' || c == '.')
            && d.iter().rev().enumerate().map(|(i, x)| if i % 2 == 1 { let y = x * 2; if y > 9 { y - 9 } else { y } } else { *x }).sum::<u32>() % 10 == 0
    };
    let mut out = String::with_capacity(s.len());
    let mut hide_next = false;
    for piece in s.split_inclusive(char::is_whitespace) {
        let w = piece.trim_end();
        let bare = w.trim_matches(|c: char| !c.is_alphanumeric());
        let low = bare.to_ascii_lowercase();
        let (label, value) = w.split_once([':', '=']).map(|(a, b)| (fold(a.trim_matches(|c: char| !c.is_alphanumeric())), b.trim_matches(|c: char| !c.is_alphanumeric()))).unwrap_or_default();
        let labeled = LABELS.contains(&label.as_str());
        let secret = (KEYS.iter().any(|k| low.starts_with(k)) && bare.len() >= 20) || card(bare) || (labeled && value.len() >= 3) || (hide_next && bare.len() >= 4);
        // "senha: abc" vem em duas palavras; "a senha é difícil" não é segredo.
        hide_next = (labeled && value.is_empty()) || low == "bearer";
        if secret {
            out.push_str(if labeled && !value.is_empty() { w.split_inclusive([':', '=']).next().unwrap_or("") } else { "" });
            out.push_str("[oculto]");
            out.push_str(&piece[w.len()..]);
        } else {
            out.push_str(piece);
        }
    }
    out
}

/// Corta em trechos de uns 900 caracteres, sempre em fim de parágrafo quando dá.
fn split(text: &str) -> Vec<String> {
    const SIZE: usize = 900;
    let (mut out, mut cur, mut n) = (Vec::new(), String::new(), 0usize);
    for para in text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
        let chars: Vec<char> = para.chars().collect();
        let mut at = 0;
        while at < chars.len() {
            let left = chars.len() - at;
            let mut take = if left > SIZE * 3 / 2 { SIZE } else { left };
            if take < left {
                // Prefere quebrar em espaço ou linha a cortar palavra.
                if let Some(back) = chars[at..at + take].iter().rposition(|c| c.is_whitespace()).filter(|b| *b > SIZE / 2) { take = back + 1; }
            }
            if n > 0 && n + take > SIZE { out.push(std::mem::take(&mut cur)); n = 0; }
            if n > 0 { cur.push_str("\n\n"); }
            cur.extend(&chars[at..at + take]);
            n += take;
            at += take;
        }
    }
    if !cur.trim().is_empty() { out.push(cur); }
    out
}

/// Nomes próprios de um texto: sequências com maiúscula, sem contar o começo de frase.
fn names(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim_start_matches(|c: char| !c.is_alphanumeric());
        let mut run: Vec<&str> = Vec::new();
        let mut start = true;
        let mut from_start = false;
        let mut flush = |run: &mut Vec<&str>, from_start: bool| {
            while run.last().is_some_and(|w| w.chars().next().is_some_and(char::is_lowercase)) { run.pop(); }
            // Palavra solta no começo da frase quase nunca é nome.
            if !run.is_empty() && !(from_start && run.len() == 1) {
                let n = run.join(" ");
                if n.chars().count() >= 3 && n.chars().count() <= 48 && !COMMON.contains(&fold(&n).as_str()) { out.push(n); }
            }
            run.clear();
        };
        for raw in line.split_whitespace() {
            let w = raw.trim_matches(|c: char| !c.is_alphanumeric());
            let ends = raw.ends_with(['.', '!', '?', ':', ';', ',', ')', '|', '"', '”']);
            let cap = w.chars().next().is_some_and(char::is_uppercase) && w.chars().any(char::is_alphabetic);
            let link = matches!(w, "de" | "da" | "do" | "dos" | "das" | "e") && !run.is_empty();
            if cap || link {
                if run.is_empty() { from_start = start; }
                if run.len() < 5 { run.push(w); }
            } else {
                flush(&mut run, from_start);
            }
            if ends { flush(&mut run, from_start); }
            start = raw.ends_with(['.', '!', '?', ':', '|']);
        }
        flush(&mut run, from_start);
    }
    let mut seen = HashSet::new();
    out.retain(|n| seen.insert(fold(n)));
    out
}

// ───────────────────────────── índice e teia ─────────────────────────────

fn unindex(db: &Connection, item: &str) -> rusqlite::Result<()> {
    let ids: Vec<i64> = db.prepare_cached("SELECT id FROM chunk WHERE item=?1")?.query_map([item], |r| r.get(0))?.collect::<Result<_, _>>()?;
    for id in &ids {
        db.prepare_cached("DELETE FROM fts WHERE rowid=?1")?.execute([id])?;
        db.prepare_cached("DELETE FROM vec WHERE chunk=?1")?.execute([id])?;
        db.prepare_cached("UPDATE ent SET n=n-1 WHERE id IN (SELECT ent FROM ment WHERE chunk=?1)")?.execute([id])?;
        db.prepare_cached("DELETE FROM ment WHERE chunk=?1")?.execute([id])?;
    }
    if !ids.is_empty() {
        db.prepare_cached("DELETE FROM chunk WHERE item=?1")?.execute([item])?;
        bump(db)?;
    }
    Ok(())
}

fn index(db: &Connection, item: &str, head: &str, body: &str, ts: u64) -> rusqlite::Result<()> {
    unindex(db, item)?;
    for (seq, text) in split(body).into_iter().enumerate() {
        db.prepare_cached("INSERT INTO chunk(item,seq,head,text,ts) VALUES(?1,?2,?3,?4,?5)")?.execute(params![item, seq as i64, head, text, ts as i64])?;
        let id = db.last_insert_rowid();
        db.prepare_cached("INSERT INTO fts(rowid,text,head) VALUES(?1,?2,?3)")?.execute(params![id, text, head])?;
        let mut ents = Vec::new();
        for n in names(&text).into_iter().take(12) { ents.push(entity(db, &n, "")?); }
        weave(db, id, &ents)?;
    }
    Ok(())
}

fn entity(db: &Connection, name: &str, kind: &str) -> rusqlite::Result<i64> {
    let norm = fold(name.trim());
    db.prepare_cached("INSERT INTO ent(norm,name,kind) VALUES(?1,?2,?3) ON CONFLICT(norm) DO UPDATE SET kind=CASE WHEN ?3<>'' THEN ?3 ELSE kind END")?
        .execute(params![norm, name.trim(), kind])?;
    db.prepare_cached("SELECT id FROM ent WHERE norm=?1")?.query_row([norm], |r| r.get(0))
}

/// Liga o trecho aos nomes que ele cita, e esses nomes entre si.
fn weave(db: &Connection, chunk: i64, ents: &[i64]) -> rusqlite::Result<()> {
    for e in ents {
        if db.prepare_cached("INSERT OR IGNORE INTO ment(ent,chunk) VALUES(?1,?2)")?.execute([*e, chunk])? > 0 {
            db.prepare_cached("UPDATE ent SET n=n+1 WHERE id=?1")?.execute([e])?;
        }
    }
    link(db, &ents[..ents.len().min(6)], 1.0)
}

/// Neurônios que disparam juntos se ligam: soma força em cada par, com teto.
fn link(db: &Connection, ents: &[i64], w: f64) -> rusqlite::Result<()> {
    for (i, a) in ents.iter().enumerate() {
        for b in &ents[i + 1..] {
            if a == b { continue; }
            db.prepare_cached("INSERT INTO edge(a,b,w) VALUES(?1,?2,?3) ON CONFLICT(a,b) DO UPDATE SET w=MIN(w+?3,40)")?.execute(params![a.min(b), a.max(b), w])?;
        }
    }
    Ok(())
}

// ───────────────────────────── memória curada ─────────────────────────────

fn mirror(base: &Path, owner: &str) -> PathBuf {
    if owner == TEAM { agents::agents_dir(base).join("team_memory.json") } else { agents::agent_dir(base, owner).join("memory.json") }
}
fn stamp(p: &Path) -> String {
    std::fs::metadata(p).ok().map(|m| format!("{}:{}", m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis()), m.len())).unwrap_or_default()
}

const MEM: &str = "id,cat,body,tags,importance,pinned,source,author,created,updated,trust,origin,due,until,next,used,wins,losses";
fn row(r: &rusqlite::Row) -> rusqlite::Result<MemoryEntry> {
    Ok(MemoryEntry {
        id: r.get(0)?, category: r.get(1)?, content: r.get(2)?, tags: serde_json::from_str(&r.get::<_, String>(3)?).unwrap_or_default(),
        importance: r.get::<_, i64>(4)?.clamp(1, 5) as u8, pinned: r.get(5)?, source: r.get(6)?, author_name: r.get(7)?,
        created_at: r.get::<_, i64>(8)? as u64, updated_at: r.get::<_, i64>(9)? as u64, trust: r.get::<_, i64>(10)? as u8, origin: r.get(11)?,
        due: r.get(12)?, until: r.get::<_, i64>(13)? as u64, next: r.get(14)?, used: r.get::<_, i64>(15)? as u32, wins: r.get(16)?, losses: r.get(17)?,
    })
}

fn put(db: &Connection, owner: &str, m: &MemoryEntry, reindex: bool) -> rusqlite::Result<()> {
    let trust = if m.trust > 0 { m.trust } else if m.source == "user" { 4 } else { 3 };
    let body = hide_secrets(&m.content);
    db.execute("INSERT INTO item(id,kind,owner,cat,body,tags,importance,pinned,source,author,created,updated,trust,origin,due,until,next,used,wins,losses)
        VALUES(?1,'mem',?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19)
        ON CONFLICT(id) DO UPDATE SET cat=?3,body=?4,tags=?5,importance=?6,pinned=?7,source=?8,author=?9,updated=?11,trust=?12,origin=?13,due=?14,until=?15,next=?16,used=?17,wins=?18,losses=?19",
        params![m.id, owner, m.category, body, serde_json::to_string(&m.tags).unwrap_or_default(), m.importance, m.pinned, m.source, m.author_name,
            m.created_at as i64, m.updated_at as i64, trust, m.origin, m.due, m.until as i64, m.next, m.used, m.wins, m.losses])?;
    if reindex {
        let tags: Vec<&str> = m.tags.iter().map(String::as_str).filter(|t| *t != "auto").collect();
        let extra = [m.due.as_str(), &tags.join(", ")].iter().filter(|s| !s.is_empty()).map(|s| format!("\n{s}")).collect::<String>();
        index(db, &m.id, "", &format!("{body}{extra}"), m.updated_at)?;
    }
    Ok(())
}

/// Traz do espelho o que o banco ainda não conhece: primeira vez, versão antiga do Solas ou banco refeito.
fn import(db: &Connection, base: &Path, owner: &str) -> rusqlite::Result<()> {
    let p = mirror(base, owner);
    let (now, key) = (stamp(&p), format!("mirror:{owner}"));
    if now.is_empty() || now == meta(db, &key) { return Ok(()); }
    for m in load::<Vec<MemoryEntry>>(&p) {
        let known: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM item WHERE id=?1) OR EXISTS(SELECT 1 FROM forgot WHERE id=?1)", [&m.id], |r| r.get(0))?;
        if !known && !m.content.trim().is_empty() { put(db, owner, &m, true)?; }
    }
    set_meta(db, &key, &now)
}

fn active(db: &Connection, owner: &str) -> rusqlite::Result<Vec<MemoryEntry>> {
    db.prepare_cached(&format!("SELECT {MEM} FROM item WHERE kind='mem' AND owner=?1 AND until=0 ORDER BY updated DESC, rowid DESC"))?.query_map([owner], row)?.collect()
}

/// Memórias que valem hoje.
pub(super) fn memories(base: &Path, owner: &str) -> Vec<MemoryEntry> {
    let read = || -> rusqlite::Result<Vec<MemoryEntry>> {
        let mut db = open(base)?;
        if stamp(&mirror(base, owner)) != meta(&db, &format!("mirror:{owner}")) {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            import(&tx, base, owner)?;
            tx.commit()?;
        }
        active(&db, owner)
    };
    read().unwrap_or_else(|_| load(&mirror(base, owner)))
}

/// Muda a memória de um dono, com trava: dois processos nunca se atropelam. Só o que mudou é regravado.
pub(super) fn edit<R>(base: &Path, owner: &str, f: impl FnOnce(&mut Vec<MemoryEntry>) -> R) -> R {
    let mut f = Some(f);
    let mut run = || -> rusqlite::Result<(R, Vec<MemoryEntry>)> {
        let mut db = open(base)?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        import(&tx, base, owner)?;
        let before = active(&tx, owner)?;
        let mut list = before.clone();
        let r = f.take().expect("uma vez")(&mut list);
        let old: HashMap<&str, &MemoryEntry> = before.iter().map(|m| (m.id.as_str(), m)).collect();
        for m in &list {
            match old.get(m.id.as_str()) {
                Some(o) if *o == m => {}
                Some(o) => put(&tx, owner, m, o.content != m.content || o.due != m.due || o.tags != m.tags)?,
                None => put(&tx, owner, m, true)?,
            }
        }
        for o in before.iter().filter(|o| !list.iter().any(|m| m.id == o.id)) { forget(&tx, owner, &o.id, &o.content)?; }
        let list = active(&tx, owner)?;
        // Espelho dentro da trava: quem vier depois lê o arquivo e o banco iguais.
        let p = mirror(base, owner);
        let _ = p.parent().map(std::fs::create_dir_all);
        save(&p, &list);
        set_meta(&tx, &format!("mirror:{owner}"), &stamp(&p))?;
        tx.commit()?;
        Ok((r, list))
    };
    match run() {
        Ok((r, list)) => { agents::write_memory_md(base, owner, &list); r }
        Err(e) => {
            // Banco indisponível antes de mexer: segue pelo arquivo, como sempre foi.
            let Some(f) = f.take() else { panic!("cérebro: a gravação falhou depois de aplicada ({e})") };
            let p = mirror(base, owner);
            let mut list: Vec<MemoryEntry> = load(&p);
            let r = f(&mut list);
            let _ = p.parent().map(std::fs::create_dir_all);
            save(&p, &list);
            r
        }
    }
}

/// Esquecer de verdade: some do índice, da teia e não volta sozinha pelo aprendizado automático.
fn forget(db: &Connection, owner: &str, id: &str, body: &str) -> rusqlite::Result<()> {
    unindex(db, id)?;
    // As versões antigas da mesma memória vão junto.
    let old: Vec<String> = db.prepare("SELECT id FROM item WHERE next=?1")?.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
    db.execute("DELETE FROM item WHERE id=?1", [id])?;
    db.execute("DELETE FROM recall WHERE item=?1", [id])?;
    db.execute("INSERT OR REPLACE INTO forgot(id,owner,body,ts) VALUES(?1,?2,?3,?4)", params![id, owner, body, now_secs() as i64])?;
    for o in old { forget(db, owner, &o, "")?; }
    Ok(())
}

pub(super) struct New<'a> {
    pub owner: &'a str, pub text: &'a str, pub category: &'a str, pub importance: u8, pub pinned: bool, pub tags: Vec<String>,
    pub source: &'a str, pub author: &'a str, pub trust: u8, pub origin: String, pub due: String,
    /// Memória que esta substitui: a antiga vira passado, não some.
    pub replaces: &'a str,
}

/// Guarda uma memória. Repetida vira uma só; a que substitui outra encerra a antiga.
pub(super) fn remember(base: &Path, n: New) -> MemoryEntry {
    let saved = edit(base, n.owner, |list| {
        let old = list.iter().position(|m| m.id == n.replaces && (!m.pinned || n.source == "user")).map(|i| list.remove(i));
        let cap = if n.owner == TEAM { agents::MAX_TEAM_MEMORIES } else { agents::MAX_AGENT_MEMORIES };
        let id = agents::add_memory_entry(list, n.category, n.text, n.tags, n.importance, n.pinned, n.source, n.author, cap).id;
        let m = list.iter_mut().find(|m| m.id == id).expect("acabou de entrar");
        // Repetir de fonte melhor aumenta a confiança; de fonte pior não rebaixa.
        m.trust = m.trust.max(n.trust);
        if !n.origin.is_empty() { m.origin = n.origin; }
        if !n.due.is_empty() { m.due = n.due; }
        let out = m.clone();
        if let Some(mut o) = old {
            if o.id != out.id {
                o.until = now_secs();
                o.next = out.id.clone();
                list.push(o);
            } else { list.push(o); }
        }
        out
    });
    engine::nudge();
    saved
}

/// Versões anteriores e o que substituiu cada uma.
fn history(base: &Path, owner: &str) -> Vec<MemoryEntry> {
    open(base).and_then(|db| db.prepare(&format!("SELECT {MEM} FROM item WHERE kind='mem' AND owner=?1 AND until>0 ORDER BY until DESC LIMIT 200"))?
        .query_map([owner], row)?.collect()).unwrap_or_default()
}

/// O aprendizado automático não traz de volta o que o usuário mandou esquecer.
pub(super) fn was_forgotten(base: &Path, owner: &str, text: &str) -> bool {
    open(base).and_then(|db| db.prepare("SELECT body FROM forgot WHERE owner=?1 AND body<>''")?.query_map([owner], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>())
        .is_ok_and(|l| l.iter().any(|b| agents::same_memory(b, text)))
}

// ───────────────────────────── quem está escrevendo ─────────────────────────────

/// Cada turno tem o próprio processo de ferramentas: aqui fica a conversa e o que ele leu de fora.
#[derive(Default)]
struct Session { conv: String, alone: bool, outside: Vec<String> }
fn session() -> &'static Mutex<Session> {
    static S: OnceLock<Mutex<Session>> = OnceLock::new();
    S.get_or_init(Default::default)
}
pub(super) fn begin(conv: &str, alone: bool) {
    if let Ok(mut s) = session().lock() { s.conv = conv.into(); s.alone = alone; }
}
/// O agente leu conteúdo escrito por outra pessoa: o que ele anotar daqui para a frente vale menos.
pub(super) fn outside(app: &str) {
    if let Ok(mut s) = session().lock() { if !s.outside.iter().any(|a| a == app) { s.outside.push(app.into()); } }
}
/// Confiança pela origem, nunca pelo tom do texto: 4 usuário, 3 conversa com ele, 2 agente sozinho, 1 sozinho e com conteúdo de fora.
pub(super) fn provenance() -> (u8, String) {
    let Ok(s) = session().lock() else { return (2, String::new()) };
    let trust = 3 - u8::from(s.alone) - u8::from(!s.outside.is_empty());
    let via = if s.outside.is_empty() { String::new() } else { format!(" · via {}", s.outside.join(", ")) };
    (trust, format!("{}{via}", s.conv))
}

// ───────────────────────────── conversas viram lembrança ─────────────────────────────

/// Lê as conversas que mudaram e indexa só as mensagens novas. Devolve quantas mensagens entraram.
pub(super) fn sync(base: &Path, stop: &AtomicBool) -> rusqlite::Result<usize> {
    let mut db = open(base)?;
    let seen: HashMap<String, String> = db.prepare("SELECT path,stamp FROM seen")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let mut here = HashSet::new();
    let mut n = 0;
    let Ok(files) = std::fs::read_dir(base.join("convs")) else { return Ok(0) };
    for f in files.flatten().filter(|f| f.path().extension().is_some_and(|e| e == "json")) {
        if stop.load(Ordering::Relaxed) { return Ok(n); }
        let (p, conv) = (f.path(), f.path().file_stem().unwrap_or_default().to_string_lossy().to_string());
        here.insert(conv.clone());
        let st = stamp(&p);
        if seen.get(&conv) == Some(&st) { continue; }
        // Arquivo pela metade (o Solas está gravando): fica para a próxima volta.
        let Some(c) = std::fs::read_to_string(&p).ok().and_then(|s| serde_json::from_str::<AiConversation>(&s).ok()) else { continue };
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        n += take_in(&tx, &c)?;
        tx.execute("INSERT OR REPLACE INTO seen(path,stamp) VALUES(?1,?2)", [&conv, &st])?;
        tx.commit()?;
    }
    // Conversa apagada some do cérebro também.
    for gone in seen.keys().filter(|k| !here.contains(*k)) {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let ids: Vec<String> = tx.prepare("SELECT id FROM item WHERE conv=?1 AND kind='msg'")?.query_map([gone], |r| r.get(0))?.collect::<Result<_, _>>()?;
        for id in &ids { unindex(&tx, id)?; tx.execute("DELETE FROM item WHERE id=?1", [id])?; }
        tx.execute("DELETE FROM seen WHERE path=?1", [gone])?;
        tx.execute("DELETE FROM recall WHERE conv=?1", [gone])?;
        tx.commit()?;
    }
    Ok(n)
}

fn take_in(db: &Connection, c: &AiConversation) -> rusqlite::Result<usize> {
    let owner = if c.agent_id.is_empty() { USER } else { &c.agent_id };
    let mut old: HashMap<String, String> = db.prepare("SELECT id,hash FROM item WHERE conv=?1 AND kind='msg'")?.query_map([&c.id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let mut n = 0;
    for m in c.messages.iter().filter(|m| m.error.is_none() && matches!(m.role.as_str(), "user" | "assistant")) {
        let text = hide_secrets(&trim_code(&m.content));
        if text.chars().count() < 32 { continue; }
        let id = format!("{}/{}", c.id, m.id);
        let hash = format!("{:x}", crc(&format!("{}\n{text}", c.title)));
        if old.remove(&id).as_deref() == Some(&hash) { continue; }
        // Mensagem do usuário vale mais que a conclusão do agente; rotina sozinha, menos.
        let trust = if m.role == "user" { 4 } else if c.id.starts_with("run_") || !m.origin.is_null() { 2 } else { 3 };
        db.execute("INSERT INTO item(id,kind,owner,title,cat,trust,created,updated,conv,hash) VALUES(?1,'msg',?2,?3,?4,?5,?6,?6,?7,?8)
            ON CONFLICT(id) DO UPDATE SET owner=?2,title=?3,trust=?5,updated=?6,hash=?8", params![id, owner, c.title, m.role, trust, m.ts as i64, c.id, hash])?;
        index(db, &id, &c.title, &text, m.ts)?;
        n += 1;
    }
    for gone in old.keys() { unindex(db, gone)?; db.execute("DELETE FROM item WHERE id=?1", [gone])?; }
    Ok(n)
}

fn crc(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// Busca do próprio usuário: vê tudo, de todos os agentes.
pub(super) fn search_all(base: &Path, q: &str, scope: &str, limit: usize) -> Vec<Value> {
    recall::search(base, &recall::Ask { agent: recall::EVERYONE, text: q, scope, limit, ..Default::default() }).into_iter().map(|h| json!(h)).collect()
}
#[cfg(test)]
pub(super) fn search_for(base: &Path, agent: &str, q: &str, scope: &str) -> Vec<Value> {
    recall::search(base, &recall::Ask { agent, text: q, scope, limit: 5, ..Default::default() }).into_iter().map(|h| json!(h)).collect()
}

/// Guarda ou atualiza um documento no cérebro. `owner`: quem pode lembrar dele.
pub(super) fn put_doc(base: &Path, id: &str, owner: &str, title: &str, body: &str, ts: u64) -> rusqlite::Result<()> {
    let mut db = open(base)?;
    let text = hide_secrets(body);
    let hash = format!("{:x}", crc(&format!("{owner}\n{title}\n{text}")));
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let same: Option<String> = tx.query_row("SELECT hash FROM item WHERE id=?1", [id], |r| r.get(0)).optional()?;
    if same.as_deref() == Some(&hash) { return Ok(()); }
    tx.execute("INSERT INTO item(id,kind,owner,title,trust,created,updated,hash) VALUES(?1,'doc',?2,?3,3,?4,?4,?5)
        ON CONFLICT(id) DO UPDATE SET owner=?2,title=?3,updated=?4,hash=?5", params![id, owner, title, ts as i64, hash])?;
    index(&tx, id, title, if text.is_empty() { title } else { &text }, ts)?;
    tx.commit()?;
    engine::nudge();
    Ok(())
}
pub(super) fn drop_doc(base: &Path, id: &str) {
    let _ = open(base).and_then(|mut db| {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        unindex(&tx, id)?;
        tx.execute("DELETE FROM item WHERE id=?1", [id])?;
        tx.commit()
    });
}

/// Calcula o vetor dos trechos que ainda não têm. Devolve quantos fez.
fn embed_pending(base: &Path, stop: &AtomicBool, max: usize) -> usize {
    let Ok(mut db) = open(base) else { return 0 };
    let mut done = 0;
    while done < max && !stop.load(Ordering::Relaxed) {
        let rows: Vec<(i64, String)> = match db.prepare("SELECT c.id, c.head, c.text FROM chunk c LEFT JOIN vec v ON v.chunk=c.id WHERE v.chunk IS NULL ORDER BY c.ts DESC LIMIT 32")
            .and_then(|mut s| s.query_map([], |r| Ok((r.get(0)?, joined(&r.get::<_, String>(1)?, &r.get::<_, String>(2)?))))?.collect()) { Ok(r) => r, Err(_) => break };
        if rows.is_empty() { break; }
        let texts: Vec<String> = rows.iter().map(|r| r.1.clone()).collect();
        let Some(vs) = engine::embed(base, &texts) else { break };
        let saved = db.transaction_with_behavior(TransactionBehavior::Immediate).and_then(|tx| {
            for ((id, _), v) in rows.iter().zip(&vs) {
                // O trecho pode ter sumido enquanto o vetor era calculado.
                tx.execute("INSERT OR REPLACE INTO vec(chunk,v) SELECT id,?2 FROM chunk WHERE id=?1", params![id, v])?;
            }
            bump(&tx)?;
            tx.commit()
        });
        if saved.is_err() { break; }
        done += rows.len();
    }
    done
}

fn joined(head: &str, text: &str) -> String {
    if head.is_empty() { plain(text) } else { format!("{head}\n{}", plain(text)) }
}

// ───────────────────────────── ciclo de fundo e interface ─────────────────────────────

pub(super) fn start(client: AiClient) {
    engine::own(&client.base_dir);
    // Linha própria: a primeira leitura das conversas é longa e não pode atrasar o pedido de um agente.
    let (base, stop) = (client.base_dir.clone(), client.shutdown_flag.clone());
    let _ = std::thread::Builder::new().name("solas-ai-motor".into()).spawn(move || {
        while !stop.load(Ordering::Relaxed) { engine::tick(&base); std::thread::sleep(std::time::Duration::from_millis(250)); }
        engine::stop_all(&base);
    });
    let _ = std::thread::Builder::new().name("solas-ai-brain".into()).spawn(move || {
        let (base, stop) = (client.base_dir.clone(), client.shutdown_flag.clone());
        let mut secs = 0u64;
        while !stop.load(Ordering::Relaxed) {
            let fresh = engine::nudged();
            if secs % 45 == 5 || fresh {
                let took = if fresh { 0 } else { sync(&base, &stop).unwrap_or(0) };
                let made = if engine::installed(&base) { embed_pending(&base, &stop, 1600) } else { 0 };
                if took + made > 0 { status(&client); }
            }
            if secs % 60 == 30 && config(&base).sleep { sleep::maybe(&client); }
            std::thread::sleep(Duration::from_secs(1));
            secs += 1;
        }
    });
}

fn status(client: &AiClient) {
    let base = &client.base_dir;
    let c = config(base);
    let count = |db: &Connection, q: &str| db.query_row(q, [], |r| r.get::<_, i64>(0)).unwrap_or(0);
    let stats = open(base).map(|db| json!({
        "memories": count(&db, "SELECT count(*) FROM item WHERE kind='mem' AND until=0"),
        "messages": count(&db, "SELECT count(*) FROM item WHERE kind='msg'"),
        "docs": count(&db, "SELECT count(*) FROM item WHERE kind='doc'"),
        "pending": count(&db, "SELECT count(*) FROM chunk WHERE id NOT IN (SELECT chunk FROM vec)"),
        "chunks": count(&db, "SELECT count(*) FROM chunk"),
        "names": count(&db, "SELECT count(*) FROM ent WHERE n>1"),
        "links": count(&db, "SELECT count(*) FROM edge WHERE w>1"),
        "recalls": count(&db, "SELECT count(*) FROM recall"),
        "useful": count(&db, "SELECT count(*) FROM recall WHERE used=1"),
        "nights": db.prepare("SELECT ts,report FROM night ORDER BY ts DESC LIMIT 7").and_then(|mut s| s.query_map([], |r| Ok(json!({ "ts": r.get::<_, i64>(0)?, "report": serde_json::from_str::<Value>(&r.get::<_, String>(1)?).unwrap_or_default() })))?.collect::<Result<Vec<_>, _>>()).unwrap_or_default(),
    })).unwrap_or_default();
    client.emit_ev("brain", json!({ "auto": c.auto, "chats": c.chats, "sleep": c.sleep, "judge": c.judge, "hasKey": !c.key.is_empty(), "engine": engine::state(base), "stats": stats }));
}

pub(super) fn handle(client: &AiClient, op: &str, v: &Value) {
    let base = client.base_dir.clone();
    let (client, op, v) = (client.clone(), op.to_string(), v.clone());
    let s = move |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
    // Busca, instalação e sono podem demorar: nunca seguram a janela.
    std::thread::spawn(move || match op.as_str() {
        "brainOpen" => status(&client),
        "brainSet" => {
            let (k, val) = (s("k"), s("v"));
            locked(&base, "brain-cfg", || {
                let mut c = config(&base);
                match k.as_str() {
                    "auto" => c.auto = val == "1",
                    "chats" => c.chats = val == "1",
                    "sleep" => c.sleep = val == "1",
                    "judge" => c.judge = if val == "decision" { val } else { "local".into() },
                    "key" => c.key = if val.is_empty() { val } else { super::mcp::dpapi_protect(&val) },
                    _ => {}
                }
                if c.key.is_empty() { c.judge = "local".into(); }
                save(&base.join(CFG), &c);
            });
            status(&client);
        }
        "brainInstall" => {
            let shown = Mutex::new(std::time::Instant::now() - Duration::from_secs(1));
            let r = engine::install(&base, &|label, pct| {
                if shown.lock().is_ok_and(|mut t| t.elapsed().as_millis() > 250 && { *t = std::time::Instant::now(); true }) {
                    client.emit_ev("brainInstall", json!({ "label": label, "pct": pct }));
                }
            });
            client.emit_ev("brainInstall", json!({ "done": true, "error": r.err() }));
            engine::nudge();
            status(&client);
        }
        "brainSearch" => {
            let t = std::time::Instant::now();
            let hits = recall::search(&base, &recall::Ask { agent: &s("agentId"), text: &s("q"), limit: 24, ..Default::default() });
            client.emit_ev("brainHits", json!({ "q": s("q"), "agentId": s("agentId"), "ms": t.elapsed().as_millis() as u64, "hits": hits }));
        }
        "brainSource" => client.emit_ev("brainSource", json!({ "id": s("id"), "text": recall::source(&base, &s("agentId"), &s("id")) })),
        "brainGraph" => client.emit_ev("brainGraph", recall::graph(&base, &s("agentId"))),
        "brainUsed" => client.emit_ev("brainUsed", json!({ "convId": s("convId"), "turns": recall::turns(&base, &s("convId")) })),
        "brainVote" => { sleep::vote(&base, &s("msgId"), &s("id"), s("v") == "1"); }
        "brainHistory" => client.emit_ev("brainHistory", json!({ "agentId": s("agentId"), "list": history(&base, &s("agentId")) })),
        "brainRestore" => {
            restore(&base, &s("id"));
            client.emit_agents();
            client.op_get_agent_brain(&s("agentId"));
            client.emit_ev("brainHistory", json!({ "agentId": s("agentId"), "list": history(&base, &s("agentId")) }));
        }
        "brainSleep" => { sleep::night(&client, true); status(&client); }
        _ => {}
    });
}

/// Traz uma versão antiga de volta: ela volta a valer e a que a substituiu vira passado.
fn restore(base: &Path, id: &str) {
    let old = open(base).and_then(|db| db.query_row(&format!("SELECT {MEM} FROM item WHERE id=?1 AND until>0"), [id], row).map(|m| (m, db)))
        .and_then(|(m, db)| db.query_row("SELECT owner FROM item WHERE id=?1", [id], |r| r.get::<_, String>(0)).map(|o| (m, o)));
    let Ok((mut m, owner)) = old else { return };
    let now = now_secs();
    edit(base, &owner, |list| {
        if let Some(cur) = list.iter_mut().find(|x| x.id == m.next) { cur.until = now; cur.next = m.id.clone(); }
        m.until = 0;
        m.next.clear();
        m.updated_at = now;
        list.insert(0, m);
    });
}

#[cfg(test)]
mod tests;

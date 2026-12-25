//! Backup e restauração num arquivo só (`.solas`, JSON comprimido). Senhas, logins, contas e conexões nunca entram.
//!
//! Restaurar só prepara: a troca acontece na abertura seguinte, antes de qualquer arquivo ser lido, para o Solas
//! aberto não gravar por cima. O que já existe continua; a restauração acrescenta o que falta.

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

/// Arquivos da Área de IA que são listas ou ajustes. Nada de `accounts`, `connections`, `servers` ou `custom_mcps`.
const AI_FILES: &[&str] = &["agents.json", "projects.json", "prompt_library.json", "instructions.json", "skills.json", "sidebar.json"];
const AI_DIRS: &[&str] = &["skills", "docs", "brain"];
const BROWSER: &[&str] = &["settings", "bookmarks", "readlater", "history", "session"];
const MAX_FILE: u64 = 25 << 20;
const MAX_OPEN: u64 = 1 << 30;

fn read_json(p: &Path) -> Value {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)
}

/// Caminho relativo seguro (sem `..`, sem unidade de disco).
fn safe_rel(rel: &str) -> Option<PathBuf> {
    let p = Path::new(rel);
    (!rel.is_empty() && !rel.contains(':') && p.components().all(|c| matches!(c, Component::Normal(_)))).then(|| p.to_path_buf())
}

fn walk(dir: &Path, rel: &str, out: &mut Vec<(String, PathBuf)>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let (Ok(ft), Ok(name)) = (e.file_type(), e.file_name().into_string()) else { continue };
        let r = format!("{rel}/{name}");
        if ft.is_dir() { walk(&e.path(), &r, out); } else if ft.is_file() && !name.ends_with(".bak") && !name.ends_with(".lock") && !name.ends_with(".tmp") { out.push((r, e.path())); }
    }
}

/// Grava o backup. `ui` traz os dados do navegador; `parts` diz o que entra. Devolve quantos arquivos grandes ficaram de fora.
pub fn save(data: &Path, to: &Path, ui: &Value, parts: &[String], version: &str, now: u64) -> Result<usize, String> {
    let has = |p: &str| parts.iter().any(|x| x == p);
    let ai = data.join("ai");
    let browser: Map<String, Value> = BROWSER.iter().filter(|k| has(k)).filter_map(|k| ui.get(*k).filter(|v| !v.is_null()).map(|v| (k.to_string(), v.clone()))).collect();
    let (mut lists, mut convs, mut files, mut skipped) = (Map::new(), Map::new(), Map::new(), 0);
    if has("ai") {
        for f in AI_FILES {
            let v = read_json(&ai.join(f));
            if !v.is_null() { lists.insert(f.to_string(), v); }
        }
        let mut found = Vec::new();
        for d in AI_DIRS { walk(&ai.join(d), d, &mut found); }
        for (rel, p) in found {
            if p.metadata().map_or(true, |m| m.len() > MAX_FILE) { skipped += 1; continue; }
            if let Ok(b) = std::fs::read(&p) { files.insert(rel, json!(B64.encode(b))); }
        }
    }
    if has("convs") {
        for e in std::fs::read_dir(ai.join("convs")).into_iter().flatten().flatten() {
            let p = e.path();
            let Some(id) = p.file_stem().and_then(|s| s.to_str()) else { continue };
            if p.extension().is_some_and(|x| x == "json") && !id.starts_with("cmp_") {
                let v = read_json(&p);
                if v.is_object() { convs.insert(id.to_string(), v); }
            }
        }
    }
    let doc = json!({ "solasBackup": 1, "version": version, "date": now, "browser": browser, "lists": lists, "files": files, "convs": convs });
    let tmp = to.with_extension("parte");
    let run = || -> std::io::Result<()> {
        let mut gz = flate2::write::GzEncoder::new(std::io::BufWriter::new(std::fs::File::create(&tmp)?), flate2::Compression::default());
        serde_json::to_writer(&mut gz, &doc)?;
        gz.finish()?.flush()?;
        std::fs::rename(&tmp, to)
    };
    run().map_err(|e| { let _ = std::fs::remove_file(&tmp); e.to_string() })?;
    Ok(skipped)
}

pub fn open(p: &Path) -> Result<Value, String> {
    let bad = || "Este arquivo não é um backup do Solas.".to_string();
    let f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut s = Vec::new();
    flate2::read::GzDecoder::new(f).take(MAX_OPEN).read_to_end(&mut s).map_err(|_| bad())?;
    let v: Value = serde_json::from_slice(&s).map_err(|_| bad())?;
    match v["solasBackup"].as_u64() {
        Some(1) => Ok(v),
        Some(_) => Err("Este backup foi feito por uma versão mais nova do Solas.".into()),
        None => Err(bad()),
    }
}

/// O que o arquivo tem, para o dono escolher.
pub fn summary(v: &Value) -> Value {
    let n = |x: &Value| x.as_array().map(Vec::len).or_else(|| x.as_object().map(Map::len)).unwrap_or(0);
    let b = &v["browser"];
    json!({
        "version": v["version"], "date": v["date"],
        "settings": b["settings"].is_object(), "session": n(&b["session"]["tabs"]),
        "bookmarks": n(&b["bookmarks"]), "readlater": n(&b["readlater"]), "history": n(&b["history"]),
        "convs": n(&v["convs"]), "ai": n(&v["lists"]) + n(&v["files"]),
        "agents": n(&v["lists"]["agents.json"]), "prompts": n(&v["lists"]["prompt_library.json"]),
    })
}

fn pending(data: &Path) -> PathBuf { data.join("restaurar.json") }

/// Deixa a restauração pronta para a próxima abertura.
pub fn stage(data: &Path, from: &Path, parts: &[String]) -> Result<(), String> {
    open(from)?;
    let note = json!({ "file": from, "parts": parts }).to_string();
    crate::store::write(&pending(data), note.as_bytes()).map_err(|e| e.to_string())
}

/// Junta listas pela chave (`id` ou endereço). O que existe aqui vence.
fn merge(cur: Value, new: &Value) -> Value {
    let key = |v: &Value| v["id"].as_str().or_else(|| v["u"].as_str()).map(str::to_string);
    match (cur, new) {
        (Value::Array(mut a), Value::Array(b)) => {
            let have: std::collections::HashSet<_> = a.iter().filter_map(key).collect();
            a.extend(b.iter().filter(|x| key(x).is_some_and(|k| !have.contains(&k))).cloned());
            Value::Array(a)
        }
        (Value::Object(mut a), Value::Object(b)) => {
            for (k, v) in b { a.entry(k.clone()).or_insert_with(|| v.clone()); }
            Value::Object(a)
        }
        (Value::Null, n) => n.clone(),
        (c, _) => c,
    }
}

/// Aplica a restauração pendente. Chamar antes de carregar qualquer dado. Devolve o recado para mostrar.
pub fn apply_pending(data: &Path) -> Option<Result<String, String>> {
    let note = read_json(&pending(data));
    let from = PathBuf::from(note["file"].as_str()?);
    let parts: Vec<String> = note["parts"].as_array()?.iter().filter_map(|x| x.as_str().map(str::to_string)).collect();
    // Uma tentativa só: um backup ruim não pode travar todas as aberturas.
    let _ = std::fs::remove_file(pending(data));
    Some(open(&from).and_then(|v| restore(data, &v, &parts)))
}

fn restore(data: &Path, v: &Value, parts: &[String]) -> Result<String, String> {
    let has = |p: &str| parts.iter().any(|x| x == p);
    let ai = data.join("ai");
    let put = |p: &Path, v: &Value| {
        if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
        // A versão anterior fica ao lado, para desfazer à mão.
        if p.exists() { let _ = std::fs::copy(p, p.with_extension("antes-da-restauracao.json")); }
        crate::store::write(p, v.to_string().as_bytes()).map_err(|e| e.to_string())
    };
    let mut n = 0;
    for k in BROWSER.iter().filter(|k| has(k)) {
        let new = &v["browser"][*k];
        if new.is_null() { continue; }
        let p = data.join(format!("{k}.json"));
        let out = if matches!(*k, "settings" | "session") { new.clone() } else { merge(read_json(&p), new) };
        put(&p, &out)?;
        n += 1;
    }
    if has("ai") {
        for f in AI_FILES {
            if v["lists"][*f].is_null() { continue; }
            let p = ai.join(f);
            put(&p, &merge(read_json(&p), &v["lists"][*f]))?;
            n += 1;
        }
        for (rel, b) in v["files"].as_object().into_iter().flatten() {
            let Some(r) = safe_rel(rel).filter(|r| AI_DIRS.iter().any(|d| r.starts_with(d))) else { continue };
            let p = ai.join(r);
            if p.exists() { continue; }
            let Some(bytes) = b.as_str().and_then(|s| B64.decode(s).ok()) else { continue };
            if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
            crate::store::write(&p, &bytes).map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    if has("convs") {
        let dir = ai.join("convs");
        let _ = std::fs::create_dir_all(&dir);
        let size = |c: &Value| c["messages"].as_array().map_or(0, Vec::len);
        for (id, c) in v["convs"].as_object().into_iter().flatten() {
            if safe_rel(id).is_none_or(|r| r.components().count() != 1) || !c.is_object() { continue; }
            let p = dir.join(format!("{id}.json"));
            if p.exists() && size(&read_json(&p)) >= size(c) { continue; }
            crate::store::write(&p, c.to_string().as_bytes()).map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    Ok(if n == 0 { "Tudo o que havia no backup já estava aqui.".into() } else { "Backup restaurado.".into() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("solas-backup-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("ai/convs")).unwrap();
        d
    }
    fn all() -> Vec<String> { ["settings", "bookmarks", "readlater", "history", "session", "ai", "convs"].map(String::from).to_vec() }

    #[test]
    fn round_trip_adds_what_is_missing_and_keeps_what_exists() {
        let (a, b) = (dir("a"), dir("b"));
        std::fs::write(a.join("ai/agents.json"), r#"[{"id":"1","name":"velho"},{"id":"2","name":"Bia"}]"#).unwrap();
        std::fs::write(a.join("ai/convs/x.json"), r#"{"id":"x","messages":[1,2,3]}"#).unwrap();
        std::fs::write(a.join("ai/convs/y.json"), r#"{"id":"y","messages":[1]}"#).unwrap();
        std::fs::create_dir_all(a.join("ai/docs/n")).unwrap();
        std::fs::write(a.join("ai/docs/n/t.md"), "olá").unwrap();
        for secret in ["accounts.json", "connections.json"] { std::fs::write(a.join("ai").join(secret), r#"{"k":"SEGREDO"}"#).unwrap(); }
        std::fs::write(a.join("cofre.json"), r#"{"k":"SEGREDO"}"#).unwrap();
        let ui = json!({ "settings": {"theme":"dark"}, "bookmarks": [{"u":"https://a"},{"u":"https://b","t":"B"}], "cofre": "SEGREDO" });
        let f = a.join("t.solas");
        assert_eq!(save(&a, &f, &ui, &all(), "0.6.0", 1).unwrap(), 0);
        let v = open(&f).unwrap();
        assert!(!v.to_string().contains("SEGREDO"));
        let s = summary(&v);
        assert_eq!((s["convs"].as_u64(), s["bookmarks"].as_u64(), s["agents"].as_u64()), (Some(2), Some(2), Some(2)));

        std::fs::write(b.join("ai/agents.json"), r#"[{"id":"1","name":"novo"}]"#).unwrap();
        std::fs::write(b.join("ai/convs/y.json"), r#"{"id":"y","messages":[1,2]}"#).unwrap();
        std::fs::write(b.join("bookmarks.json"), r#"[{"u":"https://a","t":"meu"}]"#).unwrap();
        stage(&b, &f, &all()).unwrap();
        assert!(apply_pending(&b).unwrap().is_ok());
        assert!(apply_pending(&b).is_none(), "só aplica uma vez");
        let ag = read_json(&b.join("ai/agents.json"));
        assert_eq!((ag[0]["name"].as_str(), ag[1]["name"].as_str()), (Some("novo"), Some("Bia")));
        assert_eq!(read_json(&b.join("bookmarks.json"))[0]["t"], "meu");
        assert_eq!(read_json(&b.join("bookmarks.json")).as_array().unwrap().len(), 2);
        assert_eq!(read_json(&b.join("ai/convs/y.json"))["messages"].as_array().unwrap().len(), 2, "a conversa mais completa fica");
        assert_eq!(read_json(&b.join("ai/convs/x.json"))["messages"].as_array().unwrap().len(), 3);
        assert_eq!(std::fs::read_to_string(b.join("ai/docs/n/t.md")).unwrap(), "olá");
        let _ = (std::fs::remove_dir_all(a), std::fs::remove_dir_all(b));
    }

    #[test]
    fn refuses_other_files_and_paths_outside() {
        let d = dir("c");
        std::fs::write(d.join("x.solas"), "nada").unwrap();
        assert!(open(&d.join("x.solas")).is_err());
        assert!(stage(&d, &d.join("x.solas"), &all()).is_err());
        for p in ["../a", "docs/../../a", "C:/a", "/a", "docs\\..\\a", ""] { assert!(safe_rel(p).is_none(), "{p}"); }
        let v = json!({"solasBackup":1,"files":{"../fora.txt":"YQ==","accounts/x":"YQ=="},"convs":{"../fora":{"messages":[]}}});
        restore(&d, &v, &all()).unwrap();
        assert!(!d.join("fora.txt").exists() && !d.join("ai/accounts").exists() && !d.join("ai/fora.json").exists());
        let _ = std::fs::remove_dir_all(d);
    }
}

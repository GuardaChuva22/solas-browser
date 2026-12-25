//! Backup e restauração num arquivo só (`.solas`): linhas JSON comprimidas. Senhas, logins, contas e conexões nunca entram.
//!
//! A primeira linha traz o navegador, as listas e as contagens; depois vem uma linha por conversa ou arquivo, e a última
//! confirma que chegou inteiro. Assim nada precisa caber na memória de uma vez.
//!
//! Restaurar só prepara: a troca acontece na abertura seguinte, antes de qualquer arquivo ser lido, para o Solas
//! aberto não gravar por cima. O que já existe continua; a restauração acrescenta o que falta.

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde_json::{json, Map, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Component, Path, PathBuf};

/// Arquivos da Área de IA que são listas ou ajustes. Nada de `accounts`, `connections`, `servers` ou `custom_mcps`.
const AI_FILES: &[&str] = &["agents.json", "projects.json", "prompt_library.json", "instructions.json", "skills.json", "sidebar.json", "schedules.json", "brain.json"];
/// O índice do cérebro fica fora: a memória curada mora em `agents/` e as conversas são relidas dali em diante.
const AI_DIRS: &[&str] = &["skills", "docs/files", "agents"];
const DOCS: &str = "docs/docs.db";
const BROWSER: &[&str] = &["settings", "bookmarks", "readlater", "history", "session"];
const MAX_FILE: u64 = 25 << 20;
const MAX_LINE: u64 = 512 << 20;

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
        if name.starts_with('.') || [".bak", ".lock", ".tmp"].iter().any(|x| name.ends_with(x)) { continue; }
        let r = format!("{rel}/{name}");
        if ft.is_dir() { if name != "node_modules" { walk(&e.path(), &r, out); } } else if ft.is_file() { out.push((r, e.path())); }
    }
}

/// Uma lista da Área de IA como ela sai daqui: sem a chave do cérebro.
fn list_out(name: &str, mut v: Value) -> Value {
    if name == "brain.json" { if let Some(o) = v.as_object_mut() { o.remove("key"); } }
    v
}

/// Uma lista como ela entra: tarefa agendada volta desligada, para não rodar em dois computadores ao mesmo tempo.
fn list_in(name: &str, mut v: Value) -> Value {
    if name == "schedules.json" {
        for t in v.as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) { t.insert("enabled".into(), json!(false)); }
    }
    v
}

/// Grava o backup. `ui` traz os dados do navegador; `parts` diz o que entra. Devolve quantos arquivos grandes ficaram de fora.
pub fn save(data: &Path, to: &Path, ui: &Value, parts: &[String], version: &str, now: u64) -> Result<usize, String> {
    let has = |p: &str| parts.iter().any(|x| x == p);
    let ai = data.join("ai");
    let browser: Map<String, Value> = BROWSER.iter().filter(|k| has(k)).filter_map(|k| ui.get(*k).filter(|v| !v.is_null()).map(|v| (k.to_string(), v.clone()))).collect();
    let (mut lists, mut convs, mut files, mut skipped) = (Map::new(), Vec::new(), Vec::new(), 0);
    let snap = to.with_extension("documentos");
    if has("ai") {
        for f in AI_FILES {
            let v = read_json(&ai.join(f));
            if !v.is_null() { lists.insert(f.to_string(), list_out(f, v)); }
        }
        for d in AI_DIRS { walk(&ai.join(d), d, &mut files); }
        let all = files.len();
        files.retain(|(_, p)| p.metadata().is_ok_and(|m| m.len() <= MAX_FILE));
        skipped = all - files.len();
        // Banco aberto não se copia: a foto sai inteira, com o que ainda está no diário.
        if crate::ai::docs_snapshot(&ai, &snap)? { files.push((DOCS.into(), snap.clone())); }
    }
    if has("convs") {
        for e in std::fs::read_dir(ai.join("convs")).into_iter().flatten().flatten() {
            let p = e.path();
            let Some(id) = p.file_stem().and_then(|s| s.to_str()).map(str::to_string) else { continue };
            if p.extension().is_some_and(|x| x == "json") && !id.starts_with("cmp_") { convs.push((id, p)); }
        }
    }
    let head = json!({ "solasBackup": 1, "version": version, "date": now, "browser": browser, "lists": lists, "convs": convs.len(), "files": files.len() });
    let tmp = to.with_extension("parte");
    let run = || -> std::io::Result<()> {
        let mut gz = flate2::write::GzEncoder::new(std::io::BufWriter::new(std::fs::File::create(&tmp)?), flate2::Compression::default());
        let mut line = |v: Value| -> std::io::Result<()> { serde_json::to_writer(&mut gz, &v)?; gz.write_all(b"\n") };
        line(head)?;
        for (id, p) in &convs {
            let v = read_json(p);
            if v.is_object() { line(json!({ "c": id, "v": v }))?; }
        }
        for (rel, p) in &files {
            if let Ok(b) = std::fs::read(p) { line(json!({ "f": rel, "b": B64.encode(b) }))?; }
        }
        line(json!({ "end": true }))?;
        gz.finish()?.flush()?;
        std::fs::rename(&tmp, to)
    };
    let r = run();
    let _ = std::fs::remove_file(&snap);
    r.map_err(|e| { let _ = std::fs::remove_file(&tmp); e.to_string() })?;
    Ok(skipped)
}

fn bad() -> String { "Este arquivo não é um backup do Solas.".into() }

/// Passa pelo arquivo, uma linha por vez, até a marca do fim. A primeira é o cabeçalho.
fn each(p: &Path, mut f: impl FnMut(Value) -> Result<(), String>) -> Result<(), String> {
    let mut r = BufReader::new(flate2::read::GzDecoder::new(std::fs::File::open(p).map_err(|e| e.to_string())?));
    let (mut buf, mut first) = (Vec::new(), true);
    loop {
        buf.clear();
        let n = r.by_ref().take(MAX_LINE).read_until(b'\n', &mut buf).map_err(|_| if first { bad() } else { "O arquivo de backup está incompleto ou danificado.".to_string() })?;
        if n == 0 { return Err(if first { bad() } else { "O arquivo de backup está incompleto.".into() }); }
        let v: Value = serde_json::from_slice(&buf).map_err(|_| if first { bad() } else { "O arquivo de backup está danificado.".to_string() })?;
        if first {
            match v["solasBackup"].as_u64() {
                Some(1) => {}
                Some(_) => return Err("Este backup foi feito por uma versão mais nova do Solas.".into()),
                None => return Err(bad()),
            }
            first = false;
        } else if v["end"] == true { return Ok(()); }
        f(v)?;
    }
}

/// Confere o arquivo inteiro e devolve o cabeçalho.
pub fn open(p: &Path) -> Result<Value, String> {
    let mut head = Value::Null;
    each(p, |v| { if head.is_null() { head = v; } Ok(()) })?;
    Ok(head)
}

/// O que o arquivo tem, para o dono escolher.
pub fn summary(v: &Value) -> Value {
    let n = |x: &Value| x.as_array().map(Vec::len).or_else(|| x.as_object().map(Map::len)).unwrap_or(0);
    let b = &v["browser"];
    json!({
        "version": v["version"], "date": v["date"],
        "settings": b["settings"].is_object(), "session": n(&b["session"]["tabs"]),
        "bookmarks": n(&b["bookmarks"]), "readlater": n(&b["readlater"]), "history": n(&b["history"]),
        "convs": v["convs"], "ai": n(&v["lists"]) as u64 + v["files"].as_u64().unwrap_or(0),
        "agents": n(&v["lists"]["agents.json"]), "prompts": n(&v["lists"]["prompt_library.json"]), "schedules": n(&v["lists"]["schedules.json"]),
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
    let mut n = 0;
    // Confere tudo antes de mexer em qualquer coisa.
    let r = open(&from).and_then(|_| each(&from, |v| { n += restore(data, &v, &parts)?; Ok(()) }));
    Some(r.map(|_| if n == 0 { "Tudo o que havia no backup já estava aqui.".into() } else { "Backup restaurado.".into() }))
}

fn write(p: &Path, b: &[u8]) -> Result<(), String> {
    if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
    crate::store::write(p, b).map_err(|e| e.to_string())
}

/// Troca um JSON e deixa a versão anterior ao lado, para desfazer à mão. Igual não conta.
fn put(p: &Path, v: &Value) -> Result<usize, String> {
    let old = read_json(p);
    if old == *v { return Ok(0); }
    if !old.is_null() { let _ = std::fs::copy(p, p.with_extension("antes-da-restauracao.json")); }
    write(p, v.to_string().as_bytes()).map(|_| 1)
}

/// Uma linha do backup. Devolve quantas coisas mudaram aqui.
fn restore(data: &Path, v: &Value, parts: &[String]) -> Result<usize, String> {
    let has = |p: &str| parts.iter().any(|x| x == p);
    let ai = data.join("ai");
    let mut n = 0;
    if let Some(id) = v["c"].as_str() {
        let c = &v["v"];
        if !has("convs") || !c.is_object() || safe_rel(id).is_none_or(|r| r.components().count() != 1) { return Ok(0); }
        let size = |c: &Value| c["messages"].as_array().map_or(0, Vec::len);
        let p = ai.join("convs").join(format!("{id}.json"));
        if p.exists() && size(&read_json(&p)) >= size(c) { return Ok(0); }
        return write(&p, c.to_string().as_bytes()).map(|_| 1);
    }
    if let Some(rel) = v["f"].as_str() {
        if !has("ai") { return Ok(0); }
        let Some(bytes) = v["b"].as_str().and_then(|s| B64.decode(s).ok()) else { return Ok(0) };
        if rel == DOCS {
            let tmp = ai.join("docs/restaurar.db");
            write(&tmp, &bytes)?;
            let r = crate::ai::docs_absorb(&ai, &tmp);
            let _ = std::fs::remove_file(&tmp);
            return r;
        }
        let Some(r) = safe_rel(rel).filter(|r| AI_DIRS.iter().any(|d| r.starts_with(d))) else { return Ok(0) };
        let p = ai.join(r);
        if !p.exists() { return write(&p, &bytes).map(|_| 1); }
        // A memória do agente é lista: junta as duas.
        if rel.ends_with("memory.json") {
            if let Ok(new @ Value::Array(_)) = serde_json::from_slice(&bytes) { return put(&p, &merge(read_json(&p), &new)); }
        }
        return Ok(0);
    }
    for k in BROWSER.iter().filter(|k| has(k)) {
        let new = &v["browser"][*k];
        if new.is_null() { continue; }
        let p = data.join(format!("{k}.json"));
        n += put(&p, &if matches!(*k, "settings" | "session") { new.clone() } else { merge(read_json(&p), new) })?;
    }
    if has("ai") {
        for f in AI_FILES {
            if v["lists"][*f].is_null() { continue; }
            let p = ai.join(f);
            n += put(&p, &merge(read_json(&p), &list_in(f, v["lists"][*f].clone())))?;
        }
    }
    Ok(n)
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
        for (rel, body) in [("docs/files/n/t.md", "olá"), ("agents/1/memory.json", r#"[{"id":"m1"},{"id":"m2"}]"#), ("schedules.json", r#"[{"id":"s","enabled":true}]"#),
            ("brain.json", r#"{"auto":false,"key":"SEGREDO"}"#), ("brain/engine/x.dll", "SEGREDO"), ("agents/.sync", "SEGREDO")] { write(&a.join("ai").join(rel), body.as_bytes()).unwrap(); }
        for secret in ["accounts.json", "connections.json"] { std::fs::write(a.join("ai").join(secret), r#"{"k":"SEGREDO"}"#).unwrap(); }
        std::fs::write(a.join("cofre.json"), r#"{"k":"SEGREDO"}"#).unwrap();
        let ui = json!({ "settings": {"theme":"dark"}, "bookmarks": [{"u":"https://a"},{"u":"https://b","t":"B"}], "cofre": "SEGREDO" });
        let f = a.join("t.solas");
        assert_eq!(save(&a, &f, &ui, &all(), "0.6.0", 1).unwrap(), 0);
        let v = open(&f).unwrap();
        let mut whole = String::new();
        flate2::read::GzDecoder::new(std::fs::File::open(&f).unwrap()).read_to_string(&mut whole).unwrap();
        assert!(!whole.contains("SEGREDO") && !whole.contains(&B64.encode("SEGREDO")));
        let s = summary(&v);
        assert_eq!((s["convs"].as_u64(), s["bookmarks"].as_u64(), s["agents"].as_u64()), (Some(2), Some(2), Some(2)));

        std::fs::write(b.join("ai/agents.json"), r#"[{"id":"1","name":"novo"}]"#).unwrap();
        std::fs::write(b.join("ai/convs/y.json"), r#"{"id":"y","messages":[1,2]}"#).unwrap();
        write(&b.join("ai/agents/1/memory.json"), br#"[{"id":"m1","content":"daqui"}]"#).unwrap();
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
        assert_eq!(std::fs::read_to_string(b.join("ai/docs/files/n/t.md")).unwrap(), "olá");
        let m = read_json(&b.join("ai/agents/1/memory.json"));
        assert_eq!((m[0]["content"].as_str(), m[1]["id"].as_str()), (Some("daqui"), Some("m2")), "as memórias se juntam");
        assert_eq!(read_json(&b.join("ai/schedules.json"))[0]["enabled"], false, "tarefa volta desligada");
        assert_eq!(read_json(&b.join("ai/brain.json"))["auto"], false);
        stage(&b, &f, &all()).unwrap();
        assert!(apply_pending(&b).unwrap().unwrap().contains("já estava"), "de novo não muda nada");

        // Arquivo cortado no meio: recusado inteiro, sem tocar em nada.
        let cut = std::fs::read(&f).unwrap();
        std::fs::write(a.join("cortado.solas"), &cut[..cut.len() - 40]).unwrap();
        assert!(open(&a.join("cortado.solas")).is_err());
        let _ = (std::fs::remove_dir_all(a), std::fs::remove_dir_all(b));
    }

    #[test]
    fn refuses_other_files_and_paths_outside() {
        let d = dir("c");
        std::fs::write(d.join("x.solas"), "nada").unwrap();
        assert!(open(&d.join("x.solas")).is_err());
        assert!(stage(&d, &d.join("x.solas"), &all()).is_err());
        for p in ["../a", "docs/../../a", "C:/a", "/a", "docs\\..\\a", ""] { assert!(safe_rel(p).is_none(), "{p}"); }
        for v in [json!({"f":"../fora.txt","b":"YQ=="}), json!({"f":"accounts/x","b":"YQ=="}), json!({"f":"agents/../../fora.txt","b":"YQ=="}), json!({"c":"../fora","v":{"messages":[]}})] {
            assert_eq!(restore(&d, &v, &all()).unwrap(), 0);
        }
        assert!(!d.join("fora.txt").exists() && !d.join("ai/accounts").exists() && !d.join("ai/fora.json").exists());
        let _ = std::fs::remove_dir_all(d);
    }
}

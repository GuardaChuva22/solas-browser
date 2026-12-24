//! Checkpoints e mudanças: uma foto da pasta antes e depois de cada turno.
//!
//! As fotos vivem num repositório git à parte (`<data>/ai/checkpoints/<pasta>`), com a pasta do usuário só
//! como árvore de trabalho. O `.git` do projeto nunca é tocado, e pastas sem git também funcionam.
//! O que o `.gitignore` ignora (e arquivos acima de 20 MB) fica de fora: não é fotografado nem mexido.
use super::guard::{load, locked, save};
use super::{home_dir, kill_process_tree, new_id, now_secs, truncate_str, AiClient, AiMessage, CREATE_NO_WINDOW};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DIR: &str = "checkpoints";
const MAX_FILES: usize = 20_000;
const MAX_FILE: u64 = 20 * 1024 * 1024;
const KEEP_DAYS: u64 = 30;
const SKIP: &[&str] = &["node_modules", "target", ".venv", "venv", "__pycache__", ".next", ".nuxt", ".cache", ".gradle", "DerivedData"];

// ───────────────────────────── git ─────────────────────────────

/// Roda o git sem janela, com tempo limite. Saída em bytes: patches podem não ser UTF-8.
pub(super) fn git_raw(dir: &Path, env: &[(&str, &Path)], args: &[&str], input: Option<&[u8]>, secs: u64) -> Result<Vec<u8>, String> {
    let mut c = Command::new("git");
    c.current_dir(dir).args(["-c", "core.quotepath=false", "-c", "core.longpaths=true", "-c", "core.fsmonitor=false"]).args(args)
        .env("GIT_TERMINAL_PROMPT", "0").env("GIT_LITERAL_PATHSPECS", "1").env("GIT_OPTIONAL_LOCKS", "0")
        .env_remove("GIT_DIR").env_remove("GIT_WORK_TREE").env_remove("GIT_INDEX_FILE");
    for (k, v) in env { c.env(k, v); }
    run_cmd(c, input, secs).and_then(|(ok, out, err)| if ok { Ok(out) } else {
        let e = String::from_utf8_lossy(if err.is_empty() { &out } else { &err }).trim().to_string();
        Err(if e.is_empty() { "O git falhou.".into() } else { truncate_str(&e, 400) })
    })
}

pub(super) fn run_cmd(mut c: Command, input: Option<&[u8]>, secs: u64) -> Result<(bool, Vec<u8>, Vec<u8>), String> {
    let mut child = c.stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW).spawn().map_err(|e| format!("Não foi possível iniciar: {e}"))?;
    let pump = |r: Option<Box<dyn Read + Send>>| std::thread::spawn(move || {
        let mut b = Vec::new();
        if let Some(mut r) = r { let _ = r.read_to_end(&mut b); }
        b
    });
    let so = pump(child.stdout.take().map(|x| Box::new(x) as _));
    let se = pump(child.stderr.take().map(|x| Box::new(x) as _));
    let feed = input.map(<[u8]>::to_vec).zip(child.stdin.take()).map(|(b, mut i)| std::thread::spawn(move || { let _ = i.write_all(&b); }));
    let t0 = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? { break s; }
        if t0.elapsed() > Duration::from_secs(secs) {
            kill_process_tree(child.id());
            let _ = child.wait();
            return Err(format!("Passou de {secs} s e foi interrompido."));
        }
        std::thread::sleep(Duration::from_millis(8));
    };
    if let Some(f) = feed { let _ = f.join(); }
    Ok((status.success(), so.join().unwrap_or_default(), se.join().unwrap_or_default()))
}

pub(super) fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    git_raw(dir, &[], args, None, 90).map(|b| String::from_utf8_lossy(&b).trim().to_string())
}

// ───────────────────────────── fotos ─────────────────────────────

/// Repositório-sombra de uma pasta. Uma trava por pasta: dois turnos não disputam o mesmo índice.
struct Shadow { git: PathBuf, tree: PathBuf }

fn key(dir: &Path) -> String {
    use sha2::Digest;
    let s = dir.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    sha2::Sha256::digest(s.as_bytes()).iter().take(10).map(|b| format!("{b:02x}")).collect()
}

fn gate(k: &str) -> Arc<Mutex<()>> {
    static ALL: Mutex<Option<HashMap<String, Arc<Mutex<()>>>>> = Mutex::new(None);
    let mut g = ALL.lock().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(HashMap::new).entry(k.into()).or_default().clone()
}

/// Pasta pessoal, raiz de disco e pastas do sistema não são projeto: fotografar seria lento e invasivo.
fn allowed(dir: &Path) -> Result<(), String> {
    let low = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let (d, home) = (low(dir), low(&home_dir()));
    let wide = ["", "\\documents", "\\desktop", "\\downloads", "\\onedrive", "\\appdata", "\\appdata\\local", "\\appdata\\roaming"];
    let above_home = home.starts_with(&format!("{d}\\"));
    if !dir.is_dir() || dir.components().filter(|c| matches!(c, Component::Normal(_))).count() == 0 || above_home
        || wide.iter().any(|w| d == format!("{home}{w}")) || d.contains(":\\windows") || d.contains(":\\program files") {
        return Err("Escolha a pasta de um projeto para ter checkpoints.".into());
    }
    Ok(())
}

/// Conta os arquivos e separa os grandes demais. Para cedo se a pasta for imensa.
fn survey(dir: &Path) -> Result<Vec<String>, String> {
    let (mut n, mut big, mut todo) = (0usize, Vec::new(), vec![dir.to_path_buf()]);
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let (Ok(t), name) = (e.file_type(), e.file_name()) else { continue };
            if t.is_symlink() || name == ".git" { continue; }
            if t.is_dir() {
                if !SKIP.iter().any(|s| name.eq_ignore_ascii_case(s)) { todo.push(e.path()); }
                continue;
            }
            n += 1;
            if n > MAX_FILES { return Err(format!("Pasta com mais de {MAX_FILES} arquivos: sem checkpoint.")); }
            if e.metadata().is_ok_and(|m| m.len() > MAX_FILE) {
                if let Ok(r) = e.path().strip_prefix(dir) { big.push(r.to_string_lossy().replace('\\', "/")); }
            }
        }
    }
    Ok(big)
}

impl Shadow {
    fn at(base: &Path, dir: &Path) -> Self { Self { git: base.join(DIR).join(key(dir)), tree: dir.to_path_buf() } }

    fn run(&self, args: &[&str], input: Option<&[u8]>) -> Result<Vec<u8>, String> {
        git_raw(&self.tree, &[("GIT_DIR", &self.git), ("GIT_WORK_TREE", &self.tree)], args, input, 120)
    }
    fn text(&self, args: &[&str]) -> Result<String, String> { self.run(args, None).map(|b| String::from_utf8_lossy(&b).trim().to_string()) }

    fn open(&self) -> Result<(), String> {
        let big = survey(&self.tree)?;
        if !self.git.join("HEAD").is_file() {
            std::fs::create_dir_all(&self.git).map_err(|e| e.to_string())?;
            self.run(&["init", "-q"], None)?;
            for (k, v) in [("core.autocrlf", "false"), ("core.safecrlf", "false"), ("core.filemode", "false"), ("core.symlinks", "false"),
                ("core.excludesFile", ""), ("core.hooksPath", "NUL"), ("gc.auto", "0"), ("core.compression", "1")] {
                self.run(&["config", k, v], None)?;
            }
            // Byte por byte: sem conversão de fim de linha, LFS ou outros filtros do projeto.
            let _ = std::fs::create_dir_all(self.git.join("info"));
            std::fs::write(self.git.join("info").join("attributes"), "* -text -filter -ident -working-tree-encoding\n").map_err(|e| e.to_string())?;
        }
        // Uma queda no meio da foto deixa a trava do índice para trás; aqui dentro só nós escrevemos.
        let _ = std::fs::remove_file(self.git.join("index.lock"));
        let esc = |s: &String| s.chars().flat_map(|c| if "\\[]*?!# ".contains(c) { vec!['\\', c] } else { vec![c] }).collect::<String>();
        let ex: Vec<String> = SKIP.iter().map(|s| format!("{s}/")).chain(big.iter().map(|b| format!("/{}", esc(b)))).collect();
        std::fs::write(self.git.join("info").join("exclude"), ex.join("\n") + "\n").map_err(|e| e.to_string())
    }

    fn snap(&self, name: &str) -> Result<String, String> {
        self.open()?;
        // Arquivo aberto por outro programa não impede a foto do resto.
        if let Err(e) = self.run(&["add", "-A", "--ignore-errors", "."], None) {
            if self.text(&["ls-files", "--cached"]).map_or(true, |s| s.is_empty()) { return Err(e); }
        }
        let tree = self.text(&["write-tree"])?;
        let commit = String::from_utf8_lossy(&git_raw(&self.tree, &[("GIT_DIR", &self.git), ("GIT_WORK_TREE", &self.tree)],
            &["-c", "user.name=Solas", "-c", "user.email=solas@localhost", "commit-tree", &tree, "-m", "solas"], None, 30)?).trim().to_string();
        self.run(&["update-ref", &format!("refs/solas/{name}"), &commit], None)?;
        Ok(tree)
    }

    fn files(&self, a: &str, b: &str) -> Result<Vec<FileChange>, String> {
        let args = |f: &'static str| ["diff", "--no-renames", "--no-ext-diff", "--ignore-submodules=all", f, "-z", a, b];
        let names = self.run(&args("--name-status"), None)?;
        let nums = self.run(&args("--numstat"), None)?;
        let mut count: HashMap<String, (i64, i64)> = HashMap::new();
        for l in String::from_utf8_lossy(&nums).split('\0').filter(|s| !s.is_empty()) {
            let mut p = l.splitn(3, '\t');
            let (x, y, f) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""));
            count.insert(f.into(), (x.parse().unwrap_or(-1), y.parse().unwrap_or(-1)));
        }
        let raw = String::from_utf8_lossy(&names).into_owned();
        let mut it = raw.split('\0');
        let mut out = Vec::new();
        while let (Some(s), Some(p)) = (it.next().filter(|s| !s.is_empty()), it.next()) {
            let (add, del) = count.get(p).copied().unwrap_or((0, 0));
            out.push(FileChange { path: p.into(), status: s.chars().next().unwrap_or('M').into(), add, del, ..Default::default() });
        }
        Ok(out)
    }

    fn patch(&self, a: &str, b: &str, path: &str) -> Result<Vec<u8>, String> {
        self.run(&["diff", "--no-renames", "--no-ext-diff", "--no-color", "--no-textconv", "--binary", "-U3", a, b, "--", path], None)
    }

    /// `None` = o arquivo não existe naquela foto.
    fn blob(&self, tree: &str, path: &str) -> Result<Option<String>, String> {
        let s = self.run(&["ls-tree", "-z", tree, "--", path], None)?;
        Ok(String::from_utf8_lossy(&s).split_whitespace().nth(2).map(str::to_string))
    }

    /// Volta cada arquivo ao que era em `tree`. Só mexe nos caminhos pedidos.
    fn restore(&self, tree: &str, paths: &[String]) -> Result<(), String> {
        let (mut back, mut fail) = (Vec::new(), Vec::new());
        for p in paths {
            let full = safe_join(&self.tree, p)?;
            if self.blob(tree, p)?.is_some() { back.push(p.clone()); }
            else if full.exists() {
                if let Err(e) = std::fs::remove_file(&full) { fail.push(format!("{p}: {e}")); continue; }
                // Pastas que ficaram vazias saem junto, sem passar da raiz do projeto.
                let mut d = full.parent();
                while let Some(x) = d.filter(|x| *x != self.tree) { if std::fs::remove_dir(x).is_err() { break; } d = x.parent(); }
            }
        }
        if !back.is_empty() {
            self.run(&["checkout", tree, "--pathspec-from-file=-", "--pathspec-file-nul"], Some(back.join("\0").as_bytes()))
                .map_err(|e| format!("Alguns arquivos não voltaram: {e}"))?;
        }
        if fail.is_empty() { Ok(()) } else { Err(format!("Em uso por outro programa: {}", fail.join("; "))) }
    }

    /// Fotos antigas saem uma vez por dia; as recentes ficam.
    fn prune(&self) {
        let mark = self.git.join("solas_pruned");
        if std::fs::metadata(&mark).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < 86_400)) { return; }
        let _ = std::fs::write(&mark, "");
        let cut = now_secs().saturating_sub(KEEP_DAYS * 86_400);
        let Ok(l) = self.text(&["for-each-ref", "--format=%(committerdate:unix) %(refname)", "refs/solas"]) else { return };
        for (t, r) in l.lines().filter_map(|x| x.split_once(' ')) {
            if t.parse::<u64>().is_ok_and(|t| t < cut) { let _ = self.run(&["update-ref", "-d", r], None); }
        }
        let _ = self.run(&["prune", "--expire=1.hour.ago"], None);
    }
}

/// Foto avulsa, para poder desfazer algo que o próprio Solas vai escrever na pasta.
pub(super) fn snapshot(base: &Path, dir: &Path, name: &str) -> Result<String, String> {
    allowed(dir)?;
    let g = gate(&key(dir));
    let _g = g.lock().unwrap_or_else(|e| e.into_inner());
    Shadow::at(base, dir).snap(name)
}
pub(super) fn restore(base: &Path, dir: &Path, tree: &str, paths: &[String]) -> Result<(), String> {
    let g = gate(&key(dir));
    let _g = g.lock().unwrap_or_else(|e| e.into_inner());
    Shadow::at(base, dir).restore(tree, paths)
}

fn safe_join(root: &Path, rel: &str) -> Result<PathBuf, String> {
    let p = Path::new(rel);
    if rel.is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) { return Err("Caminho inválido.".into()); }
    Ok(root.join(p))
}

// ───────────────────────────── registro por conversa ─────────────────────────────

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct FileChange {
    pub path: String,
    /// A | M | D
    pub status: String,
    /// -1 = binário
    pub add: i64,
    pub del: i64,
    /// "" | rejected | partial
    pub review: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Record {
    pub dir: String,
    pub before: String,
    pub after: String,
    pub files: Vec<FileChange>,
    /// Outra tarefa mexeu na mesma pasta ao mesmo tempo: a lista pode misturar as duas.
    pub shared: bool,
    pub error: String,
    pub ts: u64,
    /// Trechos rejeitados: "<caminho>#<assinatura>"
    pub rejected: Vec<String>,
    pub check: Value,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Undo { id: String, dir: String, tree: String, paths: Vec<String>, messages: Vec<AiMessage>, kept: usize, ts: u64 }

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Book { records: BTreeMap<String, Record>, undo: Option<Undo> }

fn book_path(base: &Path, conv: &str) -> PathBuf {
    let safe: String = conv.chars().filter(|c| c.is_ascii_alphanumeric() || "_-".contains(*c)).collect();
    base.join(DIR).join("convs").join(format!("{safe}.json"))
}
fn book(base: &Path, conv: &str) -> Book { load(&book_path(base, conv)) }
fn edit<R>(base: &Path, conv: &str, f: impl FnOnce(&mut Book) -> R) -> R {
    locked(base, "checkpoints", || {
        let p = book_path(base, conv);
        let _ = std::fs::create_dir_all(p.parent().unwrap());
        let mut b: Book = load(&p);
        let r = f(&mut b);
        save(&p, &b);
        r
    })
}
pub(super) fn record(base: &Path, conv: &str, msg: &str) -> Option<Record> { book(base, conv).records.remove(msg) }

/// Turnos em andamento por pasta, para saber quando dois se misturam.
fn busy(dir: &str, by: i32) -> i32 {
    static N: Mutex<Option<HashMap<String, i32>>> = Mutex::new(None);
    let mut g = N.lock().unwrap_or_else(|e| e.into_inner());
    let n = g.get_or_insert_with(HashMap::new).entry(key(Path::new(dir))).or_default();
    *n += by;
    *n
}

/// Uma foto aberta no começo do turno e fechada no fim.
pub(super) struct Turn { base: PathBuf, conv: String, msg: String, rec: Record, on: bool }

pub(super) fn begin(base: &Path, conv: &str, msg: &str, dir: &str, readonly: bool) -> Turn {
    let mut t = Turn { base: base.into(), conv: conv.into(), msg: msg.into(), rec: Record { dir: dir.into(), ts: now_secs(), ..Default::default() }, on: false };
    let d = Path::new(dir);
    if readonly || allowed(d).is_err() { return t; }
    t.on = true;
    t.rec.shared = busy(dir, 1) > 1;
    let g = gate(&key(d));
    let _g = g.lock().unwrap_or_else(|e| e.into_inner());
    match Shadow::at(base, d).snap(&format!("{msg}/a")) {
        Ok(x) => t.rec.before = x,
        Err(e) => t.rec.error = e,
    }
    t
}

impl Turn {
    /// `msg` pode ter mudado: ao trocar de assinatura no meio, a resposta continua em outra mensagem.
    pub(super) fn finish(mut self, client: &AiClient, msg: &str) -> Option<Record> {
        if !self.on { return None; }
        self.on = false;
        let alone = busy(&self.rec.dir, -1) == 0;
        self.rec.shared |= !alone;
        if !self.rec.error.is_empty() { return None; }
        let d = PathBuf::from(&self.rec.dir);
        let sh = Shadow::at(&self.base, &d);
        let g = gate(&key(&d));
        let _g = g.lock().unwrap_or_else(|e| e.into_inner());
        match sh.snap(&format!("{}/b", self.msg)).and_then(|a| sh.files(&self.rec.before, &a).map(|f| (a, f))) {
            Ok((a, f)) => { self.rec.after = a; self.rec.files = f; }
            Err(e) => { self.rec.error = e; return None; }
        }
        sh.prune();
        if self.rec.files.is_empty() { return None; }
        let (rec, m) = (self.rec.clone(), msg.to_string());
        edit(&self.base, &self.conv, |b| { b.records.insert(m, rec); });
        emit(client, &self.conv);
        Some(self.rec.clone())
    }
}
impl Drop for Turn {
    fn drop(&mut self) { if self.on { busy(&self.rec.dir, -1); } }
}

pub(super) fn emit(client: &AiClient, conv: &str) {
    let b = book(&client.base_dir, conv);
    client.emit_ev("changes", json!({ "convId": conv, "records": b.records, "undo": b.undo.map(|u| u.id) }));
}

/// Depois de uma mensagem nova, desfazer o retorno embaralharia a conversa.
pub(super) fn forget_undo(client: &AiClient, conv: &str) {
    if book(&client.base_dir, conv).undo.is_some() {
        edit(&client.base_dir, conv, |b| b.undo = None);
        emit(client, conv);
    }
}

pub(super) fn set_check(client: &AiClient, conv: &str, msg: &str, check: Value) {
    edit(&client.base_dir, conv, |b| if let Some(r) = b.records.get_mut(msg) { r.check = check; });
    emit(client, conv);
}

/// Resumo do que mudou para o revisor ler.
pub(super) fn digest(base: &Path, r: &Record, max: usize) -> String {
    let sh = Shadow::at(base, Path::new(&r.dir));
    let mut out = String::new();
    for f in &r.files {
        let p = if f.add < 0 { "(binário)".into() } else { sh.patch(&r.before, &r.after, &f.path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default() };
        out.push_str(&format!("### {} [{}] +{} -{}\n{}\n", f.path, f.status, f.add.max(0), f.del.max(0), truncate_str(&p, 6000)));
        if out.len() > max { out.push_str("(lista cortada)"); break; }
    }
    truncate_str(&out, max)
}

// ───────────────────────────── trechos ─────────────────────────────

/// Separa cabeçalho e trechos sem perder nenhum byte.
fn hunks(patch: &[u8]) -> (Vec<u8>, Vec<Vec<u8>>) {
    let (mut head, mut list): (Vec<u8>, Vec<Vec<u8>>) = (Vec::new(), Vec::new());
    for l in patch.split_inclusive(|b| *b == b'\n') {
        if l.starts_with(b"@@ ") { list.push(l.to_vec()); }
        else if let Some(h) = list.last_mut() { h.extend_from_slice(l); }
        else { head.extend_from_slice(l); }
    }
    (head, list)
}

fn sig(h: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(h).iter().take(6).map(|b| format!("{b:02x}")).collect()
}

/// Trechos de um patch para leitura.
pub(super) fn view(patch: &[u8]) -> Value {
    json!(hunks(patch).1.iter().map(|h| json!({ "id": sig(h), "text": truncate_str(&String::from_utf8_lossy(h), 60_000) })).collect::<Vec<_>>())
}

fn diff_view(base: &Path, r: &Record, path: &str) -> Result<Value, String> {
    let p = Shadow::at(base, Path::new(&r.dir)).patch(&r.before, &r.after, path)?;
    let (_, list) = hunks(&p);
    Ok(json!(list.iter().map(|h| {
        let s = sig(h);
        json!({ "id": s, "text": truncate_str(&String::from_utf8_lossy(h), 60_000), "rejected": r.rejected.contains(&format!("{path}#{s}")) })
    }).collect::<Vec<_>>()))
}

fn reject(base: &Path, r: &mut Record, path: &str, hunk: &str) -> Result<(), String> {
    let dir = PathBuf::from(&r.dir);
    safe_join(&dir, path)?;
    let sh = Shadow::at(base, &dir);
    let g = gate(&key(&dir));
    let _g = g.lock().unwrap_or_else(|e| e.into_inner());
    let (head, list) = hunks(&sh.patch(&r.before, &r.after, path)?);
    let now = sh.snap("last")?;
    if hunk.is_empty() && sh.blob(&now, path)? == sh.blob(&r.after, path)? {
        sh.restore(&r.before, &[path.into()])?;
    } else {
        // O arquivo mudou depois (ou é só um trecho): desfaz com o patch ao contrário.
        let pick: Vec<&Vec<u8>> = list.iter().filter(|h| {
            let s = sig(h);
            (hunk.is_empty() || s == hunk) && !r.rejected.contains(&format!("{path}#{s}"))
        }).collect();
        if pick.is_empty() { return Err("Este arquivo mudou depois e não dá para desfazer sozinho.".into()); }
        let mut one = head;
        for h in pick { one.extend_from_slice(h); }
        sh.run(&["apply", "-R", "--whitespace=nowarn", "--recount", "-"], Some(&one))
            .map_err(|_| "Este trecho foi alterado depois. Desfaça à mão ou peça ao agente.".to_string())?;
    }
    for h in &list {
        let k = format!("{path}#{}", sig(h));
        if (hunk.is_empty() || k.ends_with(&format!("#{hunk}"))) && !r.rejected.contains(&k) { r.rejected.push(k); }
    }
    let done = list.iter().filter(|h| r.rejected.contains(&format!("{path}#{}", sig(h)))).count();
    if let Some(f) = r.files.iter_mut().find(|f| f.path == path) { f.review = if done >= list.len() { "rejected" } else { "partial" }.into(); }
    Ok(())
}

// ───────────────────────────── voltar no tempo ─────────────────────────────

struct Plan { dir: PathBuf, paths: BTreeMap<String, (String, String)> }

/// O que esta conversa mudou desta mensagem em diante: caminho → (como era antes, como ela deixou).
fn plan(client: &AiClient, conv: &str, msg: &str) -> Result<(Plan, usize), String> {
    let st = client.state.lock().map_err(|_| "Tente de novo.")?;
    let c = st.conversations.get(conv).ok_or("Conversa não encontrada.")?;
    if st.active_runs.contains_key(conv) { return Err("Espere a resposta terminar ou clique em Parar.".into()); }
    let at = c.messages.iter().position(|m| m.id == msg).ok_or("Mensagem não encontrada.")?;
    let from = c.messages[..=at].iter().rposition(|m| m.role == "user").unwrap_or(at);
    let ids: Vec<String> = c.messages[from..].iter().map(|m| m.id.clone()).collect();
    drop(st);
    let b = book(&client.base_dir, conv);
    let recs: Vec<&Record> = ids.iter().filter_map(|i| b.records.get(i)).collect();
    let dir = recs.first().map(|r| r.dir.clone()).unwrap_or_default();
    let mut paths: BTreeMap<String, (String, String)> = BTreeMap::new();
    for r in recs.iter().filter(|r| r.dir.eq_ignore_ascii_case(&dir)) {
        for f in &r.files { paths.entry(f.path.clone()).or_insert_with(|| (r.before.clone(), String::new())).1 = r.after.clone(); }
    }
    Ok((Plan { dir: dir.into(), paths }, from))
}

fn preview(client: &AiClient, conv: &str, msg: &str) -> Result<Value, String> {
    let (p, from) = plan(client, conv, msg)?;
    let mut files = Vec::new();
    if !p.paths.is_empty() {
        let sh = Shadow::at(&client.base_dir, &p.dir);
        let g = gate(&key(&p.dir));
        let _g = g.lock().unwrap_or_else(|e| e.into_inner());
        let now = sh.snap("last")?;
        for (path, (before, after)) in &p.paths {
            let (b, a, n) = (sh.blob(before, path)?, sh.blob(after, path)?, sh.blob(&now, path)?);
            if n == b { continue; }
            files.push(json!({ "path": path, "act": if b.is_none() { "apaga" } else if n.is_none() { "recria" } else { "volta" }, "changedLater": n != a }));
        }
    }
    let count = client.state.lock().ok().and_then(|s| s.conversations.get(conv).map(|c| c.messages.len() - from)).unwrap_or(0);
    Ok(json!({ "convId": conv, "msgId": msg, "dir": p.dir, "files": files, "messages": count }))
}

fn rewind(client: &AiClient, conv: &str, msg: &str, files: bool, talk: bool) -> Result<Value, String> {
    let (p, from) = plan(client, conv, msg)?;
    let mut undo = Undo { id: new_id("undo"), dir: p.dir.to_string_lossy().into(), kept: from, ts: now_secs(), ..Default::default() };
    if files && !p.paths.is_empty() {
        let sh = Shadow::at(&client.base_dir, &p.dir);
        let g = gate(&key(&p.dir));
        let _g = g.lock().unwrap_or_else(|e| e.into_inner());
        undo.tree = sh.snap(&format!("{}/u", undo.id))?;
        undo.paths = p.paths.keys().cloned().collect();
        // Guarda o caminho de volta antes de mexer em qualquer arquivo.
        edit(&client.base_dir, conv, |b| b.undo = Some(undo.clone()));
        let mut by: BTreeMap<&str, Vec<String>> = BTreeMap::new();
        for (path, (before, _)) in &p.paths { by.entry(before).or_default().push(path.clone()); }
        for (tree, paths) in by { sh.restore(tree, &paths)?; }
    }
    let mut draft = String::new();
    if talk {
        let mut st = client.state.lock().map_err(|_| "Tente de novo.")?;
        if st.active_runs.contains_key(conv) { return Err("Os arquivos voltaram, mas a conversa começou outra resposta.".into()); }
        let c = st.conversations.get_mut(conv).ok_or("Conversa não encontrada.")?;
        undo.messages = c.messages.split_off(from.min(c.messages.len()));
        draft = undo.messages.first().filter(|m| m.role == "user").map(|m| m.content.clone()).unwrap_or_default();
        fresh_session(c);
        AiClient::save_conversation(&client.base_dir, c);
    }
    edit(&client.base_dir, conv, |b| b.undo = Some(undo));
    Ok(json!({ "convId": conv, "draft": draft, "talk": talk, "files": if files { p.paths.len() } else { 0 } }))
}

/// A sessão da CLI ainda lembra do que saiu: a próxima mensagem recomeça com o histórico que ficou.
fn fresh_session(c: &mut super::AiConversation) {
    c.cli_session_id.clear();
    c.cli_session_account_id.clear();
    c.ctx_used = 0;
    c.updated_at = now_secs();
}

fn undo(client: &AiClient, conv: &str, id: &str) -> Result<Value, String> {
    let u = book(&client.base_dir, conv).undo.filter(|u| u.id == id).ok_or("Não há mais o que desfazer.")?;
    {
        let mut st = client.state.lock().map_err(|_| "Tente de novo.")?;
        if st.active_runs.contains_key(conv) { return Err("Espere a resposta terminar.".into()); }
        let c = st.conversations.get_mut(conv).ok_or("Conversa não encontrada.")?;
        if !u.messages.is_empty() && c.messages.len() != u.kept { return Err("A conversa já continuou por outro caminho.".into()); }
        if !u.messages.is_empty() {
            c.messages.extend(u.messages.clone());
            fresh_session(c);
            AiClient::save_conversation(&client.base_dir, c);
        }
    }
    if !u.paths.is_empty() {
        let d = PathBuf::from(&u.dir);
        let g = gate(&key(&d));
        let _g = g.lock().unwrap_or_else(|e| e.into_inner());
        Shadow::at(&client.base_dir, &d).restore(&u.tree, &u.paths)?;
    }
    edit(&client.base_dir, conv, |b| b.undo = None);
    Ok(json!({ "convId": conv, "draft": "", "talk": !u.messages.is_empty(), "files": u.paths.len(), "undone": true }))
}

// ───────────────────────────── commit e PR ─────────────────────────────

pub(super) fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in super::autonomy::fold(s).chars() {
        if c.is_ascii_alphanumeric() { out.push(c); } else if !out.ends_with('-') { out.push('-'); }
    }
    let t: String = out.trim_matches('-').chars().take(36).collect();
    if t.is_empty() { "tarefa".into() } else { t.trim_matches('-').into() }
}

pub(super) fn is_repo(dir: &Path) -> bool { git(dir, &["rev-parse", "--is-inside-work-tree"]).is_ok_and(|s| s == "true") }

/// Endereço da comparação no GitHub: quem abre o PR, depois de ler, é o usuário.
pub(super) fn push_for_pr(dir: &Path, branch: &str) -> Result<String, String> {
    let remote = git(dir, &["remote", "get-url", "origin"]).map_err(|_| "Este projeto não tem um repositório remoto (origin).")?;
    let repo = remote.trim_end_matches(".git").rsplit_once("github.com").map(|(_, r)| r.trim_start_matches([':', '/']).to_string())
        .ok_or("Por enquanto, PR só com repositórios do GitHub.")?;
    git_raw(dir, &[], &["push", "-u", "origin", branch], None, 180).map_err(|e| format!("O envio ao GitHub falhou: {e}"))?;
    Ok(format!("https://github.com/{repo}/compare/{branch}?expand=1"))
}

fn commit(r: &Record, message: &str, pr: bool) -> Result<Value, String> {
    let dir = PathBuf::from(&r.dir);
    if !is_repo(&dir) { return Err("Esta pasta não é um repositório git.".into()); }
    let message = message.trim();
    if message.is_empty() { return Err("Escreva a mensagem do commit.".into()); }
    let files: Vec<&str> = r.files.iter().filter(|f| f.review != "rejected").map(|f| f.path.as_str()).collect();
    if files.is_empty() { return Err("Tudo aqui foi rejeitado: não há o que salvar.".into()); }
    let mut branch = git(&dir, &["branch", "--show-current"])?;
    if pr {
        let main = git(&dir, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"]).ok().and_then(|s| s.split_once('/').map(|x| x.1.to_string()));
        if branch.is_empty() || main.map_or(matches!(branch.as_str(), "main" | "master"), |m| m == branch) {
            branch = format!("solas/{}-{}", slug(message.lines().next().unwrap_or("")), now_secs() % 100_000);
            git(&dir, &["switch", "-c", &branch])?;
        }
    }
    // Arquivos já no histórico mas ausentes do disco também entram (remoções).
    let mut add = vec!["add", "-A", "--"];
    add.extend(&files);
    git(&dir, &add)?;
    let mut c = vec!["commit", "-m", message, "--"];
    c.extend(&files);
    git(&dir, &c)?;
    let sha = git(&dir, &["rev-parse", "--short", "HEAD"])?;
    let url = if pr { push_for_pr(&dir, &branch)? } else { String::new() };
    Ok(json!({ "sha": sha, "branch": branch, "url": url }))
}

// ───────────────────────────── interface ─────────────────────────────

pub(super) fn handle(client: &AiClient, op: &str, v: &Value) {
    let (c, op, v) = (client.clone(), op.to_string(), v.clone());
    // Fora da linha da janela: o git pode demorar.
    std::thread::spawn(move || {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let (conv, msg) = (s("convId"), s("msgId"));
        let rec = || record(&c.base_dir, &conv, &msg).ok_or_else(|| "Este checkpoint não existe mais.".to_string());
        let r: Result<(), String> = match op.as_str() {
            "changesGet" => { emit(&c, &conv); Ok(()) }
            "changesDiff" => rec().and_then(|r| diff_view(&c.base_dir, &r, &s("path")))
                .map(|h| c.emit_ev("changesDiff", json!({ "convId": conv, "msgId": msg, "path": s("path"), "hunks": h }))),
            "changesReject" => rec().and_then(|mut r| {
                reject(&c.base_dir, &mut r, &s("path"), &s("hunk"))?;
                let h = diff_view(&c.base_dir, &r, &s("path"))?;
                edit(&c.base_dir, &conv, |b| { b.records.insert(msg.clone(), r); });
                emit(&c, &conv);
                c.emit_ev("changesDiff", json!({ "convId": conv, "msgId": msg, "path": s("path"), "hunks": h }));
                Ok(())
            }),
            "changesPreview" => preview(&c, &conv, &msg).map(|p| c.emit_ev("changesPreview", p)),
            "changesRewind" | "changesUndo" => {
                let r = if op == "changesUndo" { undo(&c, &conv, &s("id")) } else {
                    rewind(&c, &conv, &msg, v["files"] == true, v["talk"] == true)
                };
                emit(&c, &conv);
                r.map(|p| {
                    if let Ok(st) = c.state.lock() {
                        if let Some(x) = st.conversations.get(&conv) { c.emit_ev("convDetail", json!({ "requestedId": conv, "conv": x, "running": false })); }
                    }
                    c.emit_conversations();
                    c.emit_ev("changesRewound", p);
                })
            }
            "changesCommit" => rec().and_then(|r| commit(&r, &s("message"), v["pr"] == true)).map(|p| c.emit_ev("changesCommitted", p)),
            "changesVerify" => { super::jobs::check_message(&c, &conv, &msg); Ok(()) }
            _ => Ok(()),
        };
        if let Err(e) = r { c.emit_ev("changesError", json!({ "convId": conv, "msg": e })); }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dirs(n: &str) -> (PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("solas_cp_{n}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (b, d) = (root.join("data"), root.join("Projeto ação"));
        std::fs::create_dir_all(&b).unwrap();
        std::fs::create_dir_all(d.join("sub")).unwrap();
        (b, d)
    }
    fn rd(p: PathBuf) -> String { std::fs::read_to_string(p).unwrap() }

    #[test]
    fn volta_byte_a_byte_e_so_o_que_mudou() {
        let (b, d) = dirs("volta");
        std::fs::write(d.join(".gitattributes"), "* text=auto eol=lf\n").unwrap();
        std::fs::write(d.join("a.txt"), "um\r\ndois\r\n").unwrap();
        std::fs::write(d.join("sub/é [1].bin"), [0u8, 13, 10, 255]).unwrap();
        std::fs::write(d.join("meu.txt"), "meu").unwrap();
        let sh = Shadow::at(&b, &d);
        let t0 = sh.snap("x/a").unwrap();
        std::fs::write(d.join("a.txt"), "outro").unwrap();
        std::fs::remove_file(d.join("sub/é [1].bin")).unwrap();
        std::fs::create_dir_all(d.join("novo/fundo")).unwrap();
        std::fs::write(d.join("novo/fundo/n.txt"), "n").unwrap();
        let t1 = sh.snap("x/b").unwrap();
        std::fs::write(d.join("meu.txt"), "editado por mim").unwrap();
        let f = sh.files(&t0, &t1).unwrap();
        assert_eq!(f.iter().map(|x| format!("{}{}", x.status, x.path)).collect::<Vec<_>>(), ["Ma.txt", "Anovo/fundo/n.txt", "Dsub/é [1].bin"]);
        sh.restore(&t0, &f.iter().map(|x| x.path.clone()).collect::<Vec<_>>()).unwrap();
        assert_eq!(rd(d.join("a.txt")), "um\r\ndois\r\n");
        assert_eq!(std::fs::read(d.join("sub/é [1].bin")).unwrap(), [0u8, 13, 10, 255]);
        assert!(!d.join("novo").exists());
        assert_eq!(rd(d.join("meu.txt")), "editado por mim");
        assert!(!d.join(".git").exists());
        let _ = std::fs::remove_dir_all(b.parent().unwrap());
    }

    #[test]
    fn rejeita_um_trecho_e_mantem_o_outro() {
        let (b, d) = dirs("trecho");
        let base: Vec<String> = (1..=30).map(|i| format!("linha {i}")).collect();
        std::fs::write(d.join("f.txt"), base.join("\r\n")).unwrap();
        let sh = Shadow::at(&b, &d);
        let before = sh.snap("x/a").unwrap();
        let mut m = base.clone();
        m[1] = "MUDOU 2".into();
        m[27] = "MUDOU 28".into();
        std::fs::write(d.join("f.txt"), m.join("\r\n")).unwrap();
        let after = sh.snap("x/b").unwrap();
        let mut r = Record { dir: d.to_string_lossy().into(), files: sh.files(&before, &after).unwrap(), before, after, ..Default::default() };
        let (_, list) = hunks(&sh.patch(&r.before, &r.after, "f.txt").unwrap());
        assert_eq!(list.len(), 2);
        reject(&b, &mut r, "f.txt", &sig(&list[0])).unwrap();
        m[1] = "linha 2".into();
        assert_eq!(rd(d.join("f.txt")), m.join("\r\n"));
        assert_eq!(r.files[0].review, "partial");
        reject(&b, &mut r, "f.txt", "").unwrap();
        assert_eq!(rd(d.join("f.txt")), base.join("\r\n"));
        assert_eq!(r.files[0].review, "rejected");
        let _ = std::fs::remove_dir_all(b.parent().unwrap());
    }

    #[test]
    fn voltar_e_desfazer_com_arquivos_e_conversa() {
        let (b, d) = dirs("tempo");
        let msg = |id: &str, role: &str, t: &str| json!({ "id": id, "role": role, "content": t, "ts": 1 });
        std::fs::create_dir_all(b.join("ai/convs")).unwrap();
        std::fs::write(b.join("ai/convs/conv_t.json"), json!({ "id": "conv_t", "title": "t", "cwd": d, "createdAt": 1, "updatedAt": 1, "cliSessionId": "s",
            "messages": [msg("u1", "user", "um"), msg("a1", "assistant", "ok"), msg("u2", "user", "dois"), msg("a2", "assistant", "ok")] }).to_string()).unwrap();
        let c = AiClient::new(&b, |_| {});
        let dir = d.to_string_lossy().to_string();
        std::fs::write(d.join("f.txt"), "0").unwrap();
        for (m, v) in [("a1", "1"), ("a2", "2")] {
            let t = begin(&c.base_dir, "conv_t", m, &dir, false);
            std::fs::write(d.join("f.txt"), v).unwrap();
            std::fs::write(d.join(format!("{m}.txt")), v).unwrap();
            assert_eq!(t.finish(&c, m).unwrap().files.len(), 2);
        }
        // Só leitura não fotografa, e turno sem mudança não vira cartão.
        assert!(begin(&c.base_dir, "conv_t", "r", &dir, true).finish(&c, "r").is_none());
        assert!(begin(&c.base_dir, "conv_t", "n", &dir, false).finish(&c, "n").is_none());
        let p = preview(&c, "conv_t", "u2").unwrap();
        assert_eq!((p["files"].as_array().unwrap().len(), p["messages"].as_u64()), (2, Some(2)));
        let r = rewind(&c, "conv_t", "u2", true, true).unwrap();
        assert_eq!(r["draft"], "dois");
        assert_eq!(rd(d.join("f.txt")), "1");
        assert!(!d.join("a2.txt").exists() && d.join("a1.txt").exists());
        let id = book(&c.base_dir, "conv_t").undo.unwrap().id;
        undo(&c, "conv_t", &id).unwrap();
        assert_eq!(rd(d.join("f.txt")), "2");
        assert!(d.join("a2.txt").exists());
        assert_eq!(c.state.lock().unwrap().conversations["conv_t"].messages.len(), 4);
        // Até o começo: some tudo o que a conversa criou.
        rewind(&c, "conv_t", "a1", true, false).unwrap();
        assert_eq!(rd(d.join("f.txt")), "0");
        assert!(!d.join("a1.txt").exists());
        c.shutdown();
        let _ = std::fs::remove_dir_all(b.parent().unwrap());
    }

    #[test]
    fn pastas_largas_e_caminhos_de_fuga_nao_passam() {
        assert!(allowed(&home_dir()).is_err());
        assert!(allowed(&home_dir().join("Documents")).is_err());
        assert!(allowed(Path::new("C:\\")).is_err());
        assert!(allowed(home_dir().parent().unwrap()).is_err());
        assert!(safe_join(Path::new("C:\\p"), "..\\x").is_err());
        assert!(safe_join(Path::new("C:\\p"), "C:\\x").is_err());
        assert_eq!(slug("Corrigir a Ação: botão!"), "corrigir-a-acao-botao");
    }
}

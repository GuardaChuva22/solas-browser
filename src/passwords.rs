//! Senhas do Solas e importação de outros navegadores.
//!
//! - Cofre local em `data/passwords.json`: cada senha criptografada com Windows DPAPI (só este
//!   usuário do Windows abre). A interface só recebe a senha quando o dono pede (mostrar/copiar).
//! - Importa favoritos, histórico e senhas de Chrome, Edge, Brave, Vivaldi, Opera (Chromium)
//!   e favoritos/histórico do Firefox. Senhas do Firefox e as protegidas por "App-Bound
//!   Encryption" (v20) entram pelo CSV que o próprio navegador exporta.
//! - Script das abas: oferece as contas salvas ao focar um campo de login (o preenchimento só
//!   acontece com o clique do dono) e pergunta se quer salvar ao enviar um formulário com senha.

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

// ───────────────────────────── DPAPI ─────────────────────────────

fn dpapi(data: &[u8], protect: bool) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    unsafe {
        let inb = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
        let mut out = CRYPT_INTEGER_BLOB::default();
        let ok = if protect {
            CryptProtectData(&inb, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).is_ok()
        } else {
            CryptUnprotectData(&inb, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut out).is_ok()
        };
        if !ok || out.pbData.is_null() {
            return None;
        }
        let v = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        let _ = LocalFree(Some(HLOCAL(out.pbData as *mut _)));
        Some(v)
    }
}

fn seal(plain: &str) -> String {
    dpapi(plain.as_bytes(), true).map(|b| B64.encode(b)).unwrap_or_default()
}

fn open(sealed: &str) -> String {
    B64.decode(sealed)
        .ok()
        .and_then(|b| dpapi(&b, false))
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_default()
}

// ───────────────────────────── cofre ─────────────────────────────

/// `scheme://host[:port]` — a chave das senhas (como no Chrome).
pub fn origin_of(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else { return String::new() };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.rsplit('@').next().unwrap_or(host).to_ascii_lowercase();
    if host.is_empty() || !matches!(scheme, "http" | "https") {
        return String::new();
    }
    format!("{}://{}", scheme.to_ascii_lowercase(), host)
}

pub fn host_of_origin(origin: &str) -> String {
    origin.split("://").nth(1).unwrap_or("").split(':').next().unwrap_or("").trim_start_matches("www.").to_string()
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Cred {
    pub id: String,
    pub origin: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub user: String,
    /// senha selada com DPAPI (base64)
    pub enc: String,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub used: u64,
    /// de onde veio: "solas", "Chrome · Pessoa 1", "CSV"…
    #[serde(default)]
    pub src: String,
}

#[derive(Default, Serialize, Deserialize)]
struct VaultFile {
    #[serde(default)]
    creds: Vec<Cred>,
    /// sites em que o dono pediu "nunca salvar"
    #[serde(default)]
    never: Vec<String>,
}

pub struct Vault {
    path: PathBuf,
    f: VaultFile,
}

#[derive(PartialEq)]
pub enum Upsert {
    Added,
    Updated,
    Same,
}

impl Vault {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("passwords.json");
        let f = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Vault { path, f }
    }

    pub fn save(&self) {
        if let Ok(s) = serde_json::to_string(&self.f) {
            let tmp = self.path.with_extension("tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, &self.path);
            }
        }
    }

    /// Lista para a interface (sem senhas).
    pub fn view(&self) -> Value {
        let mut items: Vec<&Cred> = self.f.creds.iter().collect();
        items.sort_by(|a, b| host_of_origin(&a.origin).cmp(&host_of_origin(&b.origin)).then(a.user.cmp(&b.user)));
        json!({
            "t": "pwList",
            "items": items.iter().map(|c| json!({
                "id": c.id, "origin": c.origin, "host": host_of_origin(&c.origin), "url": c.url,
                "user": c.user, "src": c.src, "created": c.created, "used": c.used
            })).collect::<Vec<_>>(),
            "never": self.f.never,
        })
    }

    pub fn upsert(&mut self, origin: &str, url: &str, user: &str, pass: &str, src: &str) -> Upsert {
        if origin.is_empty() || pass.is_empty() {
            return Upsert::Same;
        }
        if let Some(c) = self.f.creds.iter_mut().find(|c| c.origin == origin && c.user == user) {
            if open(&c.enc) == pass {
                return Upsert::Same;
            }
            c.enc = seal(pass);
            if !url.is_empty() {
                c.url = url.to_string();
            }
            return Upsert::Updated;
        }
        let id = format!("{:x}{:04x}", now_ms(), self.f.creds.len() % 0xffff);
        self.f.creds.push(Cred {
            id,
            origin: origin.to_string(),
            url: url.to_string(),
            user: user.to_string(),
            enc: seal(pass),
            created: now_ms(),
            used: 0,
            src: src.to_string(),
        });
        Upsert::Added
    }

    /// Como `upsert`, mas sem gravar nada: diz se aquela senha seria nova/alterada.
    pub fn would_change(&self, origin: &str, user: &str, pass: &str) -> Option<bool> {
        match self.f.creds.iter().find(|c| c.origin == origin && c.user == user) {
            Some(c) if open(&c.enc) == pass => None,
            Some(_) => Some(true),
            None => Some(false),
        }
    }

    pub fn remove(&mut self, id: &str) {
        self.f.creds.retain(|c| c.id != id);
    }

    pub fn reveal(&self, id: &str) -> Option<String> {
        self.f.creds.iter().find(|c| c.id == id).map(|c| open(&c.enc))
    }

    /// Contas que valem para a página (mesma origem; www. e sem www. contam como o mesmo site).
    pub fn for_origin(&self, origin: &str) -> Vec<&Cred> {
        let h = host_of_origin(origin);
        let https = origin.starts_with("https://");
        self.f
            .creds
            .iter()
            .filter(|c| host_of_origin(&c.origin) == h && (https || !c.origin.starts_with("https://")))
            .collect()
    }

    /// Senha de uma conta, só se ela pertence ao site que pediu.
    pub fn fill(&mut self, origin: &str, id: &str) -> Option<(String, String)> {
        let ok = self.for_origin(origin).iter().any(|c| c.id == id);
        if !ok {
            return None;
        }
        let c = self.f.creds.iter_mut().find(|c| c.id == id)?;
        c.used = now_ms();
        Some((c.user.clone(), open(&c.enc)))
    }

    pub fn is_never(&self, origin: &str) -> bool {
        let h = host_of_origin(origin);
        self.f.never.iter().any(|x| *x == h)
    }

    pub fn set_never(&mut self, origin: &str, on: bool) {
        let h = host_of_origin(origin);
        self.f.never.retain(|x| *x != h);
        if on && !h.is_empty() {
            self.f.never.push(h);
        }
    }
}

// ───────────────────────────── navegadores instalados ─────────────────────────────

struct Family {
    id: &'static str,
    name: &'static str,
    /// pasta "User Data" (relativa a LOCALAPPDATA, ou APPDATA quando `roaming`)
    dir: &'static str,
    roaming: bool,
    /// Opera guarda o perfil direto na raiz
    single: bool,
}

const CHROMIUM: &[Family] = &[
    Family { id: "chrome", name: "Google Chrome", dir: r"Google\Chrome\User Data", roaming: false, single: false },
    Family { id: "edge", name: "Microsoft Edge", dir: r"Microsoft\Edge\User Data", roaming: false, single: false },
    Family { id: "brave", name: "Brave", dir: r"BraveSoftware\Brave-Browser\User Data", roaming: false, single: false },
    Family { id: "vivaldi", name: "Vivaldi", dir: r"Vivaldi\User Data", roaming: false, single: false },
    Family { id: "opera", name: "Opera", dir: r"Opera Software\Opera Stable", roaming: true, single: true },
    Family { id: "operagx", name: "Opera GX", dir: r"Opera Software\Opera GX Stable", roaming: true, single: true },
    Family { id: "arc", name: "Arc", dir: r"Packages\TheBrowserCompany.Arc_ttt1ap7aakyb4\LocalCache\Local\Arc\User Data", roaming: false, single: false },
];

fn env_dir(k: &str) -> PathBuf {
    std::env::var_os(k).map(PathBuf::from).unwrap_or_default()
}

fn read_json(p: &Path) -> Value {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)
}

/// Navegadores e perfis encontrados: [{ key, browser, profile, kind }]
pub fn scan() -> Value {
    let mut out = Vec::new();
    for f in CHROMIUM {
        let root = env_dir(if f.roaming { "APPDATA" } else { "LOCALAPPDATA" }).join(f.dir);
        let ls = read_json(&root.join("Local State"));
        if ls.is_null() {
            continue;
        }
        if f.single {
            out.push(json!({ "key": format!("{}|", f.id), "browser": f.name, "profile": "Padrão", "kind": "chromium" }));
            continue;
        }
        let mut profs: Vec<(String, String)> = ls["profile"]["info_cache"]
            .as_object()
            .map(|m| m.iter().map(|(d, v)| (d.clone(), v["name"].as_str().unwrap_or(d).to_string())).collect())
            .unwrap_or_default();
        profs.retain(|(d, _)| root.join(d).is_dir());
        profs.sort();
        for (dir, name) in profs {
            out.push(json!({ "key": format!("{}|{}", f.id, dir), "browser": f.name, "profile": name, "kind": "chromium" }));
        }
    }
    let ff = env_dir("APPDATA").join(r"Mozilla\Firefox\Profiles");
    if let Ok(rd) = std::fs::read_dir(&ff) {
        for e in rd.flatten() {
            let p = e.path();
            if p.join("places.sqlite").is_file() {
                let dir = e.file_name().to_string_lossy().to_string();
                let name = dir.split_once('.').map(|x| x.1).unwrap_or(&dir).to_string();
                out.push(json!({ "key": format!("firefox|{}", dir), "browser": "Firefox", "profile": name, "kind": "firefox" }));
            }
        }
    }
    json!({ "t": "browsers", "list": out })
}

fn profile_path(key: &str) -> Option<(&'static str, PathBuf, PathBuf, String)> {
    let (id, dir) = key.split_once('|')?;
    if dir.contains("..") || dir.contains('/') || dir.contains('\\') {
        return None;
    }
    if id == "firefox" {
        let p = env_dir("APPDATA").join(r"Mozilla\Firefox\Profiles").join(dir);
        return Some(("Firefox", p.clone(), p, dir.to_string()));
    }
    let f = CHROMIUM.iter().find(|f| f.id == id)?;
    let root = env_dir(if f.roaming { "APPDATA" } else { "LOCALAPPDATA" }).join(f.dir);
    let prof = if f.single { root.clone() } else { root.join(dir) };
    Some((f.name, root, prof, dir.to_string()))
}

/// Abre um SQLite de outro navegador mesmo com ele aberto: copia para a pasta temporária
/// (com o WAL, se houver); se a cópia falhar, lê o original em modo imutável.
fn open_db(src: &Path, tmp_dir: &Path, name: &str) -> Option<rusqlite::Connection> {
    use rusqlite::OpenFlags;
    if !src.is_file() {
        return None;
    }
    let _ = std::fs::create_dir_all(tmp_dir);
    let dst = tmp_dir.join(name);
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    if std::fs::copy(src, &dst).is_ok() {
        for ext in ["-wal", "-journal"] {
            let s = PathBuf::from(format!("{}{}", src.display(), ext));
            if s.is_file() {
                let _ = std::fs::copy(&s, PathBuf::from(format!("{}{}", dst.display(), ext)));
            }
        }
        if let Ok(c) = rusqlite::Connection::open_with_flags(&dst, flags) {
            return Some(c);
        }
    }
    let uri = format!("file:///{}?immutable=1", src.display().to_string().replace('\\', "/").replace(' ', "%20").replace('#', "%23").replace('?', "%3F"));
    rusqlite::Connection::open_with_flags(uri, flags).ok()
}

fn chromium_bookmarks(prof: &Path) -> Vec<Value> {
    fn walk(n: &Value, out: &mut Vec<Value>) {
        if n["type"] == "url" {
            if let Some(u) = n["url"].as_str().filter(|u| u.starts_with("http")) {
                out.push(json!({ "u": u, "t": n["name"].as_str().unwrap_or("") }));
            }
        }
        if let Some(ch) = n["children"].as_array() {
            for c in ch {
                walk(c, out);
            }
        }
    }
    let j = read_json(&prof.join("Bookmarks"));
    let mut out = Vec::new();
    if let Some(roots) = j["roots"].as_object() {
        for k in ["bookmark_bar", "other", "synced"] {
            if let Some(r) = roots.get(k) {
                walk(r, &mut out);
            }
        }
    }
    out
}

fn chromium_history(prof: &Path, tmp: &Path) -> Vec<Value> {
    let Some(db) = open_db(&prof.join("History"), tmp, "History") else { return Vec::new() };
    let Ok(mut st) = db.prepare(
        "SELECT url, title, visit_count, last_visit_time FROM urls WHERE hidden = 0 AND url LIKE 'http%' ORDER BY last_visit_time DESC LIMIT 4000",
    ) else {
        return Vec::new();
    };
    let rows = st.query_map([], |r| {
        let u: String = r.get(0)?;
        let t: String = r.get::<_, Option<String>>(1)?.unwrap_or_default();
        let n: i64 = r.get(2)?;
        let ts: i64 = r.get(3)?;
        // microssegundos desde 1601 → ms desde 1970
        let ms = (ts / 1000 - 11_644_473_600_000).max(0);
        Ok(json!({ "u": u, "t": t, "n": n.max(1), "ts": ms }))
    });
    rows.map(|it| it.flatten().collect()).unwrap_or_default()
}

fn chromium_key(root: &Path) -> Option<Vec<u8>> {
    let ls = read_json(&root.join("Local State"));
    let b = B64.decode(ls["os_crypt"]["encrypted_key"].as_str()?).ok()?;
    let b = b.strip_prefix(b"DPAPI")?;
    dpapi(b, false).filter(|k| k.len() == 32)
}

/// (origem, url, usuário, senha) + quantas estavam travadas pela App-Bound Encryption
fn chromium_passwords(root: &Path, prof: &Path, tmp: &Path) -> (Vec<(String, String, String, String)>, usize) {
    let mut out = Vec::new();
    let mut locked = 0;
    let key = chromium_key(root);
    let cipher = key.as_ref().and_then(|k| Aes256Gcm::new_from_slice(k).ok());
    for file in ["Login Data", "Login Data For Account"] {
        let Some(db) = open_db(&prof.join(file), tmp, &file.replace(' ', "_")) else { continue };
        let Ok(mut st) = db.prepare("SELECT origin_url, username_value, password_value FROM logins WHERE blacklisted_by_user = 0") else {
            continue;
        };
        let rows: Vec<(String, String, Vec<u8>)> = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map(|it| it.flatten().collect())
            .unwrap_or_default();
        for (url, user, blob) in rows {
            let origin = origin_of(&url);
            if origin.is_empty() || blob.is_empty() {
                continue;
            }
            let pass = if blob.starts_with(b"v10") || blob.starts_with(b"v11") {
                match (&cipher, blob.len() > 15 + 16) {
                    (Some(c), true) => c
                        .decrypt(Nonce::from_slice(&blob[3..15]), &blob[15..])
                        .ok()
                        .and_then(|p| String::from_utf8(p).ok()),
                    _ => None,
                }
            } else if blob.starts_with(b"v2") {
                None
            } else {
                dpapi(&blob, false).and_then(|p| String::from_utf8(p).ok())
            };
            match pass {
                Some(p) if !p.is_empty() => out.push((origin, url, user, p)),
                _ => locked += 1,
            }
        }
    }
    (out, locked)
}

fn firefox_bookmarks(prof: &Path, tmp: &Path) -> Vec<Value> {
    let Some(db) = open_db(&prof.join("places.sqlite"), tmp, "places.sqlite") else { return Vec::new() };
    let Ok(mut st) = db.prepare(
        "SELECT p.url, b.title FROM moz_bookmarks b JOIN moz_places p ON b.fk = p.id WHERE b.type = 1 AND p.url LIKE 'http%' ORDER BY b.dateAdded DESC",
    ) else {
        return Vec::new();
    };
    st.query_map([], |r| {
        Ok(json!({ "u": r.get::<_, String>(0)?, "t": r.get::<_, Option<String>>(1)?.unwrap_or_default() }))
    })
    .map(|it| it.flatten().collect())
    .unwrap_or_default()
}

fn firefox_history(prof: &Path, tmp: &Path) -> Vec<Value> {
    let Some(db) = open_db(&prof.join("places.sqlite"), tmp, "places_h.sqlite") else { return Vec::new() };
    let Ok(mut st) = db.prepare(
        "SELECT url, title, visit_count, last_visit_date FROM moz_places WHERE last_visit_date IS NOT NULL AND hidden = 0 AND url LIKE 'http%' ORDER BY last_visit_date DESC LIMIT 4000",
    ) else {
        return Vec::new();
    };
    st.query_map([], |r| {
        let ts: i64 = r.get(3)?;
        Ok(json!({
            "u": r.get::<_, String>(0)?, "t": r.get::<_, Option<String>>(1)?.unwrap_or_default(),
            "n": r.get::<_, i64>(2)?.max(1), "ts": ts / 1000
        }))
    })
    .map(|it| it.flatten().collect())
    .unwrap_or_default()
}

/// Importa do perfil escolhido. Favoritos e histórico voltam para a interface (ela é dona deles);
/// senhas vão direto para o cofre.
pub fn import(vault: &std::sync::Mutex<Vault>, key: &str, bookmarks: bool, history: bool, passwords: bool) -> Value {
    let Some((browser, root, prof, dir)) = profile_path(key) else {
        return json!({ "t": "imported", "error": "Perfil não encontrado." });
    };
    let tmp = std::env::temp_dir().join(format!("solas-import-{}", now_ms()));
    let firefox = browser == "Firefox";
    let src = if dir.is_empty() || firefox { browser.to_string() } else { format!("{} · {}", browser, dir) };
    let bms = if !bookmarks { Vec::new() } else if firefox { firefox_bookmarks(&prof, &tmp) } else { chromium_bookmarks(&prof) };
    let hist = if !history { Vec::new() } else if firefox { firefox_history(&prof, &tmp) } else { chromium_history(&prof, &tmp) };
    let (mut added, mut updated, mut locked) = (0, 0, 0);
    let mut pw_note = "";
    if passwords {
        if firefox {
            pw_note = "firefox";
        } else {
            let (list, l) = chromium_passwords(&root, &prof, &tmp);
            locked = l;
            if let Ok(mut v) = vault.lock() {
                for (origin, url, user, pass) in list {
                    match v.upsert(&origin, &url, &user, &pass, &src) {
                        Upsert::Added => added += 1,
                        Upsert::Updated => updated += 1,
                        Upsert::Same => {}
                    }
                }
                v.save();
            }
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    json!({
        "t": "imported", "browser": browser,
        "bookmarks": bms, "history": hist,
        "pw": { "added": added, "updated": updated, "locked": locked, "note": pw_note },
    })
}

// ───────────────────────────── CSV exportado pelos navegadores ─────────────────────────────

fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut f = String::new();
    let mut q = false;
    let mut it = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = it.next() {
        if q {
            match c {
                '"' if it.peek() == Some(&'"') => {
                    f.push('"');
                    it.next();
                }
                '"' => q = false,
                _ => f.push(c),
            }
        } else {
            match c {
                '"' => q = true,
                ',' => row.push(std::mem::take(&mut f)),
                '\r' => {}
                '\n' => {
                    row.push(std::mem::take(&mut f));
                    rows.push(std::mem::take(&mut row));
                }
                _ => f.push(c),
            }
        }
    }
    if !f.is_empty() || !row.is_empty() {
        row.push(f);
        rows.push(row);
    }
    rows
}

/// CSV de senhas do Chrome/Edge/Brave/Opera (name,url,username,password) ou do Firefox (url,username,password,…).
pub fn import_csv(vault: &std::sync::Mutex<Vault>, text: &str) -> Value {
    let rows = parse_csv(text);
    let Some(head) = rows.first() else { return json!({ "t": "csvImported", "error": "Arquivo vazio." }) };
    let col = |names: &[&str]| head.iter().position(|h| names.contains(&h.trim().to_ascii_lowercase().as_str()));
    let (Some(cu), Some(cn), Some(cp)) = (col(&["url", "origin", "website", "login_uri"]), col(&["username", "login", "user", "login_username"]), col(&["password", "login_password"])) else {
        return json!({ "t": "csvImported", "error": "Não reconheci as colunas. Use o CSV exportado pelo navegador (com url, username e password)." });
    };
    let (mut added, mut updated, mut skipped) = (0, 0, 0);
    if let Ok(mut v) = vault.lock() {
        for r in rows.iter().skip(1) {
            let g = |i: usize| r.get(i).map(|s| s.trim().to_string()).unwrap_or_default();
            let (url, user, pass) = (g(cu), g(cn), g(cp));
            let origin = origin_of(&url);
            if origin.is_empty() || pass.is_empty() {
                skipped += 1;
                continue;
            }
            match v.upsert(&origin, &url, &user, &pass, "CSV") {
                Upsert::Added => added += 1,
                Upsert::Updated => updated += 1,
                Upsert::Same => {}
            }
        }
        v.save();
    }
    json!({ "t": "csvImported", "added": added, "updated": updated, "skipped": skipped })
}

// ───────────────────────────── script das abas ─────────────────────────────

/// Roda em toda página (frame principal). Conversa com o Solas por `chrome.webview`:
///  → {solasPw:'q'} ao focar um campo de login · {solasPw:'pick',id} ao escolher a conta
///  → {solasPw:'sub',user,pass} ao enviar um login
///  ← {solasPw:'list',items:[{id,user}]} · {solasPw:'fill',user,pass}
/// O Solas decide pelo endereço real da página (não pelo que o script diz).
pub const TAB_JS: &str = r#"(()=>{if(window.top!==window||!window.chrome||!chrome.webview||window.__solasPw)return;window.__solasPw=1;
const post=m=>{try{chrome.webview.postMessage(Object.assign({solasPw:1},m))}catch(e){}};
const vis=e=>e&&e.offsetParent!==null&&!e.disabled&&!e.readOnly;
const pwOf=r=>[...(r||document).querySelectorAll('input[type=password]')].filter(vis);
const userOf=p=>{const f=p.form||document;const c=[...f.querySelectorAll('input')].filter(i=>vis(i)&&/^(text|email|tel|)$/i.test(i.type||'')&&i!==p);let best=null;for(const i of c){if(i.compareDocumentPosition(p)&Node.DOCUMENT_POSITION_FOLLOWING)best=i}return best||c.find(i=>/user|mail|login|cpf|conta/i.test(i.name+i.id+i.autocomplete))||null};
const setV=(el,v)=>{if(!el)return;const d=Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value');d.set.call(el,v);el.dispatchEvent(new Event('input',{bubbles:true}));el.dispatchEvent(new Event('change',{bubbles:true}))};
let host=null,box=null,target=null,asked=0;
const close=()=>{if(host){host.remove();host=null}};
const show=items=>{close();if(!items.length||!target)return;const r=target.getBoundingClientRect();host=document.createElement('div');host.style.cssText='position:fixed;z-index:2147483647;left:'+Math.max(4,r.left)+'px;top:'+(r.bottom+4)+'px';const sh=host.attachShadow({mode:'closed'});
sh.innerHTML='<style>.b{min-width:220px;max-width:340px;background:#202127;color:#ececee;border:1px solid #3a3b44;border-radius:10px;box-shadow:0 12px 32px rgba(0,0,0,.45);font:13px/1.3 Segoe UI,system-ui,sans-serif;padding:5px;}.h{font-size:11px;color:#9a9ca8;padding:5px 8px 6px}.i{display:flex;gap:8px;align-items:center;padding:7px 8px;border-radius:7px;cursor:pointer}.i:hover{background:#2e3038}.k{width:18px;height:18px;border-radius:5px;background:#34d39933;color:#34d399;display:grid;place-items:center;font-size:11px;font-weight:700}</style><div class=b><div class=h>Solas · senhas salvas</div></div>';
const b=sh.querySelector('.b');for(const it of items){const d=document.createElement('div');d.className='i';const k=document.createElement('span');k.className='k';k.textContent='•';const t=document.createElement('span');t.textContent=it.user||'(sem usuário)';d.append(k,t);d.addEventListener('mousedown',e=>{e.preventDefault();post({t:'pick',id:it.id});close()});b.append(d)}
document.documentElement.appendChild(host)};
document.addEventListener('focusin',e=>{const el=e.target;if(!(el instanceof HTMLInputElement))return;const pws=pwOf();if(!pws.length)return;const isPw=el.type==='password';const isUser=!isPw&&pws.some(p=>userOf(p)===el);if(!isPw&&!isUser){close();return}target=el;post({t:'q'})},true);
document.addEventListener('focusout',()=>setTimeout(close,150),true);
window.addEventListener('scroll',close,true);
chrome.webview.addEventListener('message',e=>{const m=e.data;if(!m||!m.solasPw)return;if(m.solasPw==='list')show(m.items||[]);
if(m.solasPw==='fill'){const p=(target&&target.type==='password')?target:pwOf()[0];const u=p?userOf(p):null;if(u&&m.user)setV(u,m.user);setV(p,m.pass)}});
const grab=root=>{const p=pwOf(root).find(x=>x.value);if(!p)return;const now=Date.now();if(now-asked<1500)return;asked=now;const u=userOf(p);post({t:'sub',user:u?u.value:'',pass:p.value})};
document.addEventListener('submit',e=>grab(e.target),true);
document.addEventListener('keydown',e=>{if(e.key==='Enter'&&e.target instanceof HTMLInputElement&&e.target.form!==undefined)grab(e.target.form||document)},true);
document.addEventListener('click',e=>{const b=e.target.closest&&e.target.closest('button,input[type=submit],[role=button]');if(b)grab(b.form||document)},true);
})();"#;

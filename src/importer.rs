//! Importação de outros navegadores: Chrome, Edge, Brave, Vivaldi, Opera, Opera GX, Arc e Firefox.
//!
//! - Favoritos com as pastas, histórico com ícones, abas abertas, buscador, endereços e senhas.
//!   (As extensões vão por `extensions.rs`, que baixa cada uma da loja.)
//! - Só lê: os arquivos do outro navegador são copiados para uma pasta temporária antes.
//! - O que o navegador protege com a chave dele (senhas v20, cookies) não é contornado: as
//!   senhas entram pelo CSV que ele mesmo exporta.

use crate::addresses::{Address, Book};
use crate::passwords::{dpapi, origin_of, Upsert, Vault};
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;
/// O mesmo limite do histórico na interface (`HIST_MAX`, em app.js).
const MAX_HISTORY: usize = 10_000;
const MAX_TABS: usize = 150;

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

/// `%LOCALAPPDATA%` ou `%APPDATA%`. A cópia de teste (SOLAS_TEST) troca o LOCALAPPDATA dela, mas os
/// outros navegadores continuam na pasta de verdade.
fn env_dir(k: &str) -> PathBuf {
    if cfg!(debug_assertions) && std::env::var_os("SOLAS_TEST").is_some() {
        if let Some(h) = std::env::var_os("USERPROFILE") {
            return PathBuf::from(h).join(if k == "APPDATA" { r"AppData\Roaming" } else { r"AppData\Local" });
        }
    }
    std::env::var_os(k).map(PathBuf::from).unwrap_or_default()
}

fn read_json(p: &Path) -> Value {
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)
}

/// O ícone que o navegador cria para o perfil (marca + foto), só na versão de ~48 px.
fn profile_icon(prof: &Path) -> Option<String> {
    let f = ["Google Profile.ico", "Edge Profile.ico"].iter().map(|n| prof.join(n)).find(|p| p.is_file())?;
    let b = std::fs::read(f).ok()?;
    let n = u16::from_le_bytes([*b.get(4)?, *b.get(5)?]) as usize;
    let ent = (0..n).filter_map(|i| b.get(6 + i * 16..22 + i * 16)).min_by_key(|e| (if e[0] == 0 { 256 } else { e[0] as i32 } - 48).abs() * 100 - e[6] as i32)?;
    let at = |o: usize| u32::from_le_bytes([ent[o], ent[o + 1], ent[o + 2], ent[o + 3]]) as usize;
    let img = b.get(at(12)..at(12).checked_add(at(8))?)?;
    let one = [&[0, 0, 1, 0, 1, 0], &ent[..12], &22u32.to_le_bytes(), img].concat();
    Some(format!("data:image/x-icon;base64,{}", B64.encode(one)))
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
            out.push(json!({ "key": format!("{}|{}", f.id, dir), "browser": f.name, "profile": name, "kind": "chromium", "icon": profile_icon(&root.join(&dir)) }));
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

/// Pasta de um perfil Chromium.
pub fn profile_dir(key: &str) -> Option<PathBuf> {
    profile_path(key).filter(|p| p.0 != "Firefox").map(|p| p.2)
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

// ───────────────────────────── favoritos ─────────────────────────────

fn chromium_bookmarks(prof: &Path) -> Vec<Value> {
    fn walk(n: &Value, path: &[String], out: &mut Vec<Value>) {
        if n["type"] == "url" {
            if let Some(u) = n["url"].as_str().filter(|u| u.starts_with("http")) {
                out.push(json!({ "u": u, "t": n["name"].as_str().unwrap_or(""), "d": path }));
            }
        }
        for c in n["children"].as_array().into_iter().flatten() {
            if c["type"] == "folder" {
                let mut p = path.to_vec();
                p.push(c["name"].as_str().unwrap_or("Pasta").to_string());
                walk(c, &p, out);
            } else {
                walk(c, path, out);
            }
        }
    }
    let mut out = Vec::new();
    // `AccountBookmarks`: os da conta Google, que o Chrome novo guarda à parte.
    for f in ["Bookmarks", "AccountBookmarks"] {
        let j = read_json(&prof.join(f));
        // Os da barra ficam na raiz; o resto entra na pasta com o nome que o navegador usa.
        for (k, folder) in [("bookmark_bar", None), ("other", Some("Outros favoritos")), ("synced", Some("Celular"))] {
            walk(&j["roots"][k], &folder.map(str::to_string).into_iter().collect::<Vec<_>>(), &mut out);
        }
    }
    out
}

fn firefox_bookmarks(prof: &Path, tmp: &Path) -> Vec<Value> {
    let Some(db) = open_db(&prof.join("places.sqlite"), tmp, "places.sqlite") else { return Vec::new() };
    let read = || -> rusqlite::Result<Vec<Value>> {
        let mut st = db.prepare("SELECT id, parent, IFNULL(title,''), guid FROM moz_bookmarks WHERE type = 2")?;
        let dirs: HashMap<i64, (i64, String, String)> =
            st.query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))?.flatten().collect();
        let path = |mut id: i64| {
            let mut p = Vec::new();
            while let Some((up, name, guid)) = dirs.get(&id) {
                match guid.as_str() {
                    "root________" | "toolbar_____" => break,
                    "menu________" => p.push("Menu".to_string()),
                    "unfiled_____" => p.push("Outros favoritos".into()),
                    "mobile______" => p.push("Celular".into()),
                    _ => p.push(name.clone()),
                }
                if p.len() > 20 {
                    break;
                }
                id = *up;
            }
            p.reverse();
            p
        };
        let mut st = db.prepare(
            "SELECT p.url, IFNULL(b.title,''), b.parent FROM moz_bookmarks b JOIN moz_places p ON b.fk = p.id WHERE b.type = 1 AND p.url LIKE 'http%' ORDER BY b.parent, b.position",
        )?;
        let rows = st.query_map([], |r| Ok(json!({ "u": r.get::<_, String>(0)?, "t": r.get::<_, String>(1)?, "d": path(r.get(2)?) })))?;
        Ok(rows.flatten().collect())
    };
    read().unwrap_or_default()
}

// ───────────────────────────── histórico e ícones ─────────────────────────────

/// Endereço da página → endereço do ícone.
fn chromium_icons(prof: &Path, tmp: &Path) -> HashMap<String, String> {
    let Some(db) = open_db(&prof.join("Favicons"), tmp, "Favicons") else { return HashMap::new() };
    let Ok(mut st) = db.prepare("SELECT m.page_url, f.url FROM icon_mapping m JOIN favicons f ON f.id = m.icon_id WHERE f.icon_type = 1 AND f.url LIKE 'http%' AND length(f.url) < 500") else {
        return HashMap::new();
    };
    st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map(|it| it.flatten().collect()).unwrap_or_default()
}

fn history(db: Option<rusqlite::Connection>, sql: &str, to_ms: fn(i64) -> i64) -> Vec<Value> {
    let Some(db) = db else { return Vec::new() };
    let Ok(mut st) = db.prepare(&format!("{sql} LIMIT {MAX_HISTORY}")) else { return Vec::new() };
    st.query_map([], |r| {
        let n: i64 = r.get(2)?;
        Ok(json!({ "u": r.get::<_, String>(0)?, "t": r.get::<_, Option<String>>(1)?.unwrap_or_default(), "n": n.max(1), "ts": to_ms(r.get(3)?) }))
    })
    .map(|it| it.flatten().collect())
    .unwrap_or_default()
}

fn chromium_history(prof: &Path, tmp: &Path) -> Vec<Value> {
    // microssegundos desde 1601 → ms desde 1970
    history(
        open_db(&prof.join("History"), tmp, "History"),
        "SELECT url, title, visit_count, last_visit_time FROM urls WHERE hidden = 0 AND url LIKE 'http%' ORDER BY last_visit_time DESC",
        |t| (t / 1000 - 11_644_473_600_000).max(0),
    )
}

fn firefox_history(prof: &Path, tmp: &Path) -> Vec<Value> {
    history(
        open_db(&prof.join("places.sqlite"), tmp, "places_h.sqlite"),
        "SELECT url, title, visit_count, last_visit_date FROM moz_places WHERE last_visit_date IS NOT NULL AND hidden = 0 AND url LIKE 'http%' ORDER BY last_visit_date DESC",
        |t| t / 1000,
    )
}

// ───────────────────────────── abas abertas ─────────────────────────────

#[derive(Default)]
struct SnTab {
    win: i32,
    pos: i32,
    sel: i32,
    pinned: bool,
    nav: BTreeMap<i32, (String, String)>,
}

/// Arquivo de sessão do Chromium ("SNSS"): registros `[tamanho u16][comando u8][dados]`.
/// As versões 2 e 4 são criptografadas pelo navegador e ficam de fora.
fn snss(b: &[u8]) -> Vec<Value> {
    let i32at = |p: &[u8], o: usize| p.get(o..o + 4).map(|x| i32::from_le_bytes([x[0], x[1], x[2], x[3]]));
    if b.get(..4) != Some(b"SNSS") || !matches!(i32at(b, 4), Some(1 | 3)) {
        return Vec::new();
    }
    let mut tabs: BTreeMap<i32, SnTab> = BTreeMap::new();
    let mut i = 8;
    while let Some(z) = b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as usize) {
        let Some(rec) = b.get(i + 2..i + 2 + z).filter(|r| !r.is_empty()) else { break };
        i += 2 + z;
        let p = &rec[1..];
        let (Some(a), n) = (i32at(p, 0), i32at(p, 4)) else { continue };
        match (rec[0], n) {
            (0, Some(tab)) => tabs.entry(tab).or_default().win = a,
            (2, Some(n)) => tabs.entry(a).or_default().pos = n,
            (7, Some(n)) => tabs.entry(a).or_default().sel = n,
            (12, Some(n)) => tabs.entry(a).or_default().pinned = n & 0xff != 0,
            (16, _) => {
                tabs.remove(&a);
            }
            (17, _) => tabs.retain(|_, t| t.win != a),
            (6, Some(tab)) => {
                // Pickle: tamanho, aba, índice, url (u32 + bytes, alinhado em 4), título (u32 + UTF-16)
                let nav = (|| {
                    let idx = i32at(p, 8)?;
                    let ul = i32at(p, 12)? as usize;
                    let url = String::from_utf8(p.get(16..16usize.checked_add(ul)?)?.to_vec()).ok()?;
                    let o = (16 + ul).div_ceil(4) * 4;
                    let tl = i32at(p, o)? as usize;
                    let raw = p.get(o + 4..(o + 4).checked_add(tl.checked_mul(2)?)?)?;
                    let t: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                    Some((idx, url, String::from_utf16_lossy(&t)))
                })();
                if let Some((idx, url, title)) = nav {
                    tabs.entry(tab).or_default().nav.insert(idx, (url, title));
                }
            }
            _ => {}
        }
    }
    let mut all: Vec<SnTab> = tabs.into_values().collect();
    all.sort_by_key(|t| (t.win, t.pos));
    let page = |t: &SnTab| t.nav.get(&t.sel).or_else(|| t.nav.values().last()).cloned();
    all.iter().filter_map(|t| page(t).map(|(u, n)| json!({ "u": u, "t": n, "p": t.pinned }))).collect()
}

/// Só sites, sem repetir.
fn tidy_tabs(list: Vec<Value>) -> Vec<Value> {
    let mut seen = HashSet::new();
    list.into_iter()
        .filter(|t| t["u"].as_str().is_some_and(|u| u.starts_with("http") && seen.insert(u.to_string())))
        .take(MAX_TABS)
        .collect()
}

fn chromium_tabs(prof: &Path) -> Vec<Value> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(prof.join("Sessions"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("Session_")))
        .collect();
    files.sort();
    // O mais novo é a sessão atual; se estiver vazio, vale a anterior.
    files.iter().rev().filter_map(|f| std::fs::read(f).ok()).map(|b| tidy_tabs(snss(&b))).find(|t| !t.is_empty()).unwrap_or_default()
}

/// Bloco LZ4 (os arquivos `.jsonlz4` do Firefox: "mozLz40\0" + tamanho + bloco).
fn mozlz4(b: &[u8]) -> Option<Vec<u8>> {
    let size = u32::from_le_bytes(b.get(8..12)?.try_into().ok()?) as usize;
    let b = b.strip_prefix(b"mozLz40\0")?.get(4..)?;
    if size > 256 << 20 {
        return None;
    }
    let (mut out, mut i) = (Vec::with_capacity(size), 0);
    while i < b.len() {
        let t = b[i] as usize;
        i += 1;
        let len = |mut n: usize, i: &mut usize| -> Option<usize> {
            if n == 15 {
                loop {
                    let x = *b.get(*i)? as usize;
                    *i += 1;
                    n += x;
                    if x != 255 {
                        break;
                    }
                }
            }
            Some(n)
        };
        let lit = len(t >> 4, &mut i)?;
        out.extend_from_slice(b.get(i..i.checked_add(lit)?)?);
        i += lit;
        if i >= b.len() {
            break;
        }
        let off = u16::from_le_bytes([b[i], *b.get(i + 1)?]) as usize;
        i += 2;
        let n = len(t & 15, &mut i)? + 4;
        let from = out.len().checked_sub(off).filter(|_| off > 0)?;
        if out.len() + n > size {
            return None;
        }
        for k in 0..n {
            out.push(out[from + k]);
        }
    }
    (out.len() == size).then_some(out)
}

fn firefox_tabs(prof: &Path) -> Vec<Value> {
    let files = [r"sessionstore-backups\recovery.jsonlz4", "sessionstore.jsonlz4", r"sessionstore-backups\previous.jsonlz4"];
    let read = |f: &str| {
        let j: Value = serde_json::from_slice(&mozlz4(&std::fs::read(prof.join(f)).ok()?)?).ok()?;
        let mut out = Vec::new();
        for t in j["windows"].as_array()?.iter().flat_map(|w| w["tabs"].as_array().into_iter().flatten()) {
            let i = (t["index"].as_u64().unwrap_or(1) as usize).saturating_sub(1);
            let e = t["entries"].get(i).unwrap_or(&Value::Null);
            out.push(json!({ "u": e["url"], "t": e["title"].as_str().unwrap_or(""), "p": t["pinned"].as_bool().unwrap_or(false) }));
        }
        Some(tidy_tabs(out)).filter(|v| !v.is_empty())
    };
    files.iter().find_map(|f| read(f)).unwrap_or_default()
}

// ───────────────────────────── buscador e endereços ─────────────────────────────

/// Buscador padrão, na chave que a interface usa (vazio = não deu para saber).
fn chromium_search(prof: &Path) -> &'static str {
    for f in ["Secure Preferences", "Preferences"] {
        let j = read_json(&prof.join(f));
        for k in ["template_url_data", "mirrored_template_url_data"] {
            let d = &j["default_search_provider_data"][k];
            let s = format!("{} {}", d["url"].as_str().unwrap_or(""), d["keyword"].as_str().unwrap_or("")).to_lowercase();
            for (hint, id) in [("duckduckgo", "duck"), ("search.brave", "brave"), ("bing.", "bing"), ("startpage", "startpage"), ("google", "google")] {
                if s.contains(hint) {
                    return id;
                }
            }
        }
    }
    ""
}

fn chromium_addresses(prof: &Path, tmp: &Path) -> Vec<Address> {
    let Some(db) = open_db(&prof.join("Web Data"), tmp, "Web_Data") else { return Vec::new() };
    let mut out = Vec::new();
    for table in ["address_type_tokens", "local_addresses_type_tokens", "contact_info_type_tokens"] {
        let Ok(mut st) = db.prepare(&format!("SELECT guid, type, value FROM {table} WHERE value <> ''")) else { continue };
        let rows: Vec<(String, i64, String)> = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map(|i| i.flatten().collect()).unwrap_or_default();
        let mut by: BTreeMap<String, HashMap<i64, String>> = BTreeMap::new();
        for (g, t, v) in rows {
            by.entry(g).or_default().insert(t, v);
        }
        for m in by.values() {
            // Números do enum FieldType do Chromium.
            let g = |t: i64| m.get(&t).cloned().unwrap_or_default();
            let name = if g(7).is_empty() { format!("{} {}", g(3), g(5)).trim().to_string() } else { g(7) };
            out.push(Address { id: String::new(), name, email: g(9), phone: g(14), company: g(60), street: g(77), district: g(81), city: g(33), state: g(34), zip: g(35), country: g(36) });
        }
    }
    out
}

fn firefox_addresses(prof: &Path) -> Vec<Address> {
    let j = read_json(&prof.join("autofill-profiles.json"));
    let list = j["addresses"].as_array().into_iter().flatten().filter(|a| a["deleted"] != true);
    list.map(|a| {
        let g = |k: &str| a[k].as_str().unwrap_or("").to_string();
        let name = if g("name").is_empty() { format!("{} {}", g("given-name"), g("family-name")).trim().to_string() } else { g("name") };
        Address {
            id: String::new(), name, email: g("email"), phone: g("tel"), company: g("organization"), street: g("street-address"),
            district: g("address-level3"), city: g("address-level2"), state: g("address-level1"), zip: g("postal-code"), country: g("country"),
        }
    })
    .collect()
}

// ───────────────────────────── senhas ─────────────────────────────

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

// ───────────────────────────── importação ─────────────────────────────

/// Extensões de um perfil, para a interface mostrar antes de importar.
pub fn extensions(key: &str) -> Value {
    let list: Vec<Value> = profile_dir(key).map(|p| crate::extensions::installed(&p)).unwrap_or_default().iter().map(|e| json!({ "id": e.id, "name": e.name })).collect();
    json!({ "t": "importExts", "key": key, "list": list })
}

/// Importa um perfil. Favoritos, histórico, abas e buscador voltam para a interface (ela é dona
/// deles); senhas e endereços vão direto para os arquivos criptografados. Os cookies (contas
/// logadas) voltam numa lista à parte, para a interface injetar na sessão do WebView2.
pub fn run(vault: &Mutex<Vault>, book: &Mutex<Book>, key: &str, want: &Value) -> (Value, Vec<crate::cookies::Cookie>) {
    let Some((browser, root, prof, dir)) = profile_path(key) else {
        return (json!({ "t": "imported", "key": key, "error": "Perfil não encontrado." }), Vec::new());
    };
    let family = key.split_once('|').map(|x| x.0).unwrap_or("");
    let on = |k: &str| want[k].as_bool() == Some(true);
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("solas-import-{stamp}"));
    let ff = browser == "Firefox";

    let icons = if !ff && (on("history") || on("bookmarks")) { chromium_icons(&prof, &tmp) } else { HashMap::new() };
    let with_icon = |mut list: Vec<Value>| {
        for e in &mut list {
            if let Some(i) = e["u"].as_str().and_then(|u| icons.get(u)) {
                e["f"] = i.as_str().into();
            }
        }
        list
    };
    let bookmarks = with_icon(if !on("bookmarks") { Vec::new() } else if ff { firefox_bookmarks(&prof, &tmp) } else { chromium_bookmarks(&prof) });
    let history = with_icon(if !on("history") { Vec::new() } else if ff { firefox_history(&prof, &tmp) } else { chromium_history(&prof, &tmp) });
    let tabs = if !on("tabs") { Vec::new() } else if ff { firefox_tabs(&prof) } else { chromium_tabs(&prof) };
    let search = if on("search") && !ff { chromium_search(&prof) } else { "" };

    let mut addresses = 0;
    if on("addresses") {
        let list = if ff { firefox_addresses(&prof) } else { chromium_addresses(&prof, &tmp) };
        if let Ok(mut b) = book.lock() {
            addresses = list.into_iter().filter(|a| b.add(a.clone())).count();
            b.save();
        }
    }

    let (mut added, mut updated, mut locked) = (0, 0, 0);
    if on("passwords") && !ff {
        let src = if dir.is_empty() { browser.to_string() } else { format!("{browser} · {dir}") };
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
    let _ = std::fs::remove_dir_all(&tmp);

    // Contas logadas: só Chromium, abrindo o próprio navegador sobre uma cópia do perfil.
    let (cookies, cookies_err) = if on("cookies") && !ff {
        match crate::cookies::collect(family, &root, &dir) {
            Ok(list) => (list, None),
            Err(e) => (Vec::new(), Some(e)),
        }
    } else {
        (Vec::new(), None)
    };

    (
        json!({
            "t": "imported", "key": key, "browser": browser,
            "bookmarks": bookmarks, "history": history, "tabs": tabs, "search": search, "addresses": addresses,
            "pw": { "added": added, "updated": updated, "locked": locked, "firefox": on("passwords") && ff },
            "cookies": cookies.len(), "cookiesFailed": cookies_err, "cookiesFirefox": on("cookies") && ff,
        }),
        cookies,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(cmd: u8, p: &[u8]) -> Vec<u8> {
        [&((p.len() + 1) as u16).to_le_bytes()[..], &[cmd], p].concat()
    }
    fn two(a: i32, b: i32) -> Vec<u8> {
        [a.to_le_bytes(), b.to_le_bytes()].concat()
    }
    fn nav(tab: i32, idx: i32, url: &str, title: &str) -> Vec<u8> {
        let mut p = [&0i32.to_le_bytes()[..], &two(tab, idx), &(url.len() as u32).to_le_bytes(), url.as_bytes()].concat();
        p.resize(p.len().div_ceil(4) * 4, 0);
        let t: Vec<u16> = title.encode_utf16().collect();
        p.extend((t.len() as u32).to_le_bytes());
        p.extend(t.iter().flat_map(|c| c.to_le_bytes()));
        rec(6, &p)
    }

    #[test]
    fn abas_da_sessao() {
        let mut b = [b"SNSS".as_slice(), &3u32.to_le_bytes()].concat();
        for r in [
            rec(0, &two(9, 1)), rec(0, &two(9, 2)), rec(0, &two(9, 3)), rec(2, &two(1, 1)), rec(2, &two(2, 0)), rec(12, &two(2, 1)),
            nav(1, 0, "https://a.com/", "A"), nav(1, 1, "https://a.com/dois", "Título"), rec(7, &two(1, 0)),
            nav(2, 0, "https://b.com", "B"), nav(3, 0, "https://fechada.com", ""), rec(16, &two(3, 0)),
        ] {
            b.extend(r);
        }
        let t = tidy_tabs(snss(&b));
        assert_eq!(t, vec![json!({"u":"https://b.com","t":"B","p":true}), json!({"u":"https://a.com/","t":"A","p":false})]);
        b[4] = 4; // criptografada
        assert!(snss(&b).is_empty());
        assert!(snss(b"SNSS\x03\0\0\0\xff\xff\x06").is_empty());
    }

    #[test]
    fn lz4_do_firefox() {
        // "abcd" literal + cópia de 8 bytes a 4 de distância + "!" final
        let b = [b"mozLz40\0".as_slice(), &13u32.to_le_bytes(), &[0x44], b"abcd", &[4, 0, 0x10], b"!"].concat();
        assert_eq!(mozlz4(&b).unwrap(), b"abcdabcdabcd!");
        assert!(mozlz4(b"mozLz40\0\x04\0\0\0\x0f").is_none());
    }
}

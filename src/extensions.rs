//! Extensões do Chrome no Solas.
//!
//! - Baixa o CRX direto da Chrome Web Store, confere que o pacote é mesmo daquele ID e extrai em
//!   `%LOCALAPPDATA%\Solas\extensions\<id>\<versão>`. A chave pública vai para o `manifest.json`,
//!   então o ID (e os dados salvos) continua igual ao da loja.
//! - Nada entra sem o dono confirmar: primeiro `fetch` (baixa e lê as permissões), depois a
//!   instalação no perfil do WebView2 (`AddBrowserExtension`, em main.rs, na thread da interface).
//! - Atualização: uma checagem por dia; versão nova é instalada por cima, sem perder os dados.

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2_10::{Digest, Sha256};
use std::io::Read as _;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const STORE: &str = "https://clients2.google.com/service/update2/crx";
const MAX_CRX: u64 = 200 * 1024 * 1024;

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub struct Ext {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub desc: String,
    /// pasta da versão instalada
    pub dir: PathBuf,
    #[serde(default)]
    pub popup: String,
    #[serde(default)]
    pub options: String,
    /// painel lateral (abre como aba)
    #[serde(default)]
    pub panel: String,
    /// botão sem popup: o clique vai para o código de fundo
    #[serde(default)]
    pub click: bool,
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub pinned: bool,
    /// veio da Chrome Web Store (recebe atualização)
    #[serde(default)]
    pub store: bool,
}

pub fn valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b))
}

/// Tira o ID de um link da loja ou do próprio ID.
pub fn id_from(text: &str) -> Option<String> {
    text.split(|c: char| !c.is_ascii_alphanumeric()).find(|p| valid_id(p)).map(str::to_string)
}

// ───────────────────────────── registro em disco ─────────────────────────────

pub fn load(root: &Path) -> Vec<Ext> {
    std::fs::read_to_string(root.join("extensions.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

pub fn save(root: &Path, list: &[Ext]) {
    let _ = std::fs::create_dir_all(root);
    if let Ok(s) = serde_json::to_string(list) {
        let tmp = root.join("extensions.tmp");
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, root.join("extensions.json"));
        }
    }
}

/// Apaga versões antigas e restos (roda antes de o motor abrir os arquivos).
pub fn sweep(root: &Path, list: &[Ext]) {
    let Ok(rd) = std::fs::read_dir(root) else { return };
    for e in rd.flatten().filter(|e| e.path().is_dir()) {
        let p = e.path();
        let id = e.file_name().to_string_lossy().to_string();
        if id == "tmp" || (valid_id(&id) && !list.iter().any(|x| x.dir.starts_with(&p))) {
            let _ = std::fs::remove_dir_all(&p);
            continue;
        }
        for v in std::fs::read_dir(&p).into_iter().flatten().flatten() {
            if v.path().is_dir() && valid_id(&id) && !list.iter().any(|x| x.dir == v.path()) {
                let _ = std::fs::remove_dir_all(v.path());
            }
        }
    }
}

// ───────────────────────────── manifesto ─────────────────────────────

fn read_json(p: &Path) -> Option<Value> {
    let s = std::fs::read_to_string(p).ok()?;
    let s = s.trim_start_matches('\u{feff}');
    serde_json::from_str(s).ok().or_else(|| serde_json::from_str(&strip_comments(s)).ok())
}

/// O Chrome aceita comentários `//` e `/* */` no manifesto; o serde não.
fn strip_comments(s: &str) -> String {
    let (mut out, mut it, mut q) = (String::with_capacity(s.len()), s.chars().peekable(), false);
    while let Some(c) = it.next() {
        match c {
            '\\' if q => {
                out.push(c);
                out.extend(it.next());
            }
            '"' => {
                q = !q;
                out.push(c);
            }
            '/' if !q && it.peek() == Some(&'/') => {
                while it.peek().is_some_and(|c| *c != '\n') {
                    it.next();
                }
            }
            '/' if !q && it.peek() == Some(&'*') => {
                it.next();
                let mut last = ' ';
                for c in it.by_ref() {
                    if last == '*' && c == '/' {
                        break;
                    }
                    last = c;
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// Resolve `__MSG_chave__` (português primeiro, depois o idioma padrão da extensão).
fn localized(dir: &Path, m: &Value, text: &str) -> String {
    let Some(key) = text.strip_prefix("__MSG_").and_then(|t| t.strip_suffix("__")) else { return text.to_string() };
    for l in ["pt_BR", "pt", m["default_locale"].as_str().unwrap_or("en"), "en"] {
        let Some(j) = read_json(&dir.join("_locales").join(l).join("messages.json")) else { continue };
        let hit = j.as_object().and_then(|o| o.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)));
        if let Some(s) = hit.and_then(|(_, v)| v["message"].as_str()) {
            return s.to_string();
        }
    }
    key.to_string()
}

fn clean(p: &str) -> String {
    p.trim_start_matches(['/', '.']).to_string()
}

pub fn read(dir: &Path, id: &str) -> Option<Ext> {
    let m = read_json(&dir.join("manifest.json"))?;
    let act = ["action", "browser_action", "page_action"].iter().map(|k| &m[*k]).find(|a| a.is_object());
    let options = m["options_ui"]["page"].as_str().or(m["options_page"].as_str()).unwrap_or("");
    Some(Ext {
        id: id.to_string(),
        name: localized(dir, &m, m["name"].as_str()?),
        version: m["version"].as_str().unwrap_or("0").to_string(),
        desc: localized(dir, &m, m["description"].as_str().unwrap_or("")),
        dir: dir.to_path_buf(),
        popup: clean(act.and_then(|a| a["default_popup"].as_str()).unwrap_or("")),
        options: clean(options),
        panel: clean(m["side_panel"]["default_path"].as_str().unwrap_or("")),
        click: dir.join(CLICK_PAGE).is_file(),
        enabled: true,
        pinned: false,
        store: valid_id(id),
    })
}

/// Tema, app antigo ou pacote interno: não é extensão que faça sentido aqui.
fn unsupported(m: &Value) -> bool {
    m["theme"].is_object() || m["app"].is_object()
}

/// Ícone (~48 px) como data URL.
pub fn icon(dir: &Path) -> String {
    let Some(m) = read_json(&dir.join("manifest.json")) else { return String::new() };
    let act = if m["action"].is_object() { &m["action"] } else { &m["browser_action"] };
    let mut all: Vec<(i32, String)> = Vec::new();
    for o in [&m["icons"], &act["default_icon"]] {
        if let Some(o) = o.as_object() {
            all.extend(o.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v.as_str()?.to_string()))));
        } else if let Some(s) = o.as_str() {
            all.push((32, s.to_string()));
        }
    }
    all.sort_by_key(|(n, _)| (n - 48).abs());
    for (_, p) in all {
        let f = dir.join(clean(&p));
        if !f.starts_with(dir) || p.contains("..") {
            continue;
        }
        let Ok(b) = std::fs::read(&f) else { continue };
        if b.is_empty() || b.len() > 400_000 {
            continue;
        }
        let mime = match f.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
            "svg" => "image/svg+xml",
            "webp" => "image/webp",
            "jpg" | "jpeg" => "image/jpeg",
            _ => "image/png",
        };
        return format!("data:{mime};base64,{}", B64.encode(b));
    }
    String::new()
}

/// Permissões em português, das mais sensíveis para as mais leves.
pub fn permissions(dir: &Path) -> Vec<String> {
    let Some(m) = read_json(&dir.join("manifest.json")) else { return Vec::new() };
    let mut names: Vec<String> = Vec::new();
    for k in ["permissions", "host_permissions"] {
        names.extend(m[k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)));
    }
    for cs in m["content_scripts"].as_array().into_iter().flatten() {
        names.extend(cs["matches"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)));
    }
    let is_host = |n: &str| n.contains("://") || n == "<all_urls>";
    let is_all = |n: &str| n == "<all_urls>" || n.split("://").nth(1).is_some_and(|r| r.starts_with("*/"));
    let mut out = Vec::new();
    if names.iter().any(|n| is_all(n)) {
        out.push("Ler e alterar seus dados em todos os sites".to_string());
    } else {
        let mut hosts: Vec<String> = names
            .iter()
            .filter(|n| is_host(n))
            .filter_map(|n| n.split("://").nth(1)?.split('/').next().map(|h| h.trim_start_matches("*.").to_string()))
            .filter(|h| !h.is_empty())
            .collect();
        hosts.sort();
        hosts.dedup();
        if !hosts.is_empty() {
            let more = hosts.len().saturating_sub(4);
            let tail = if more > 0 { format!(" e mais {more}") } else { String::new() };
            out.push(format!("Ler e alterar seus dados em {}{tail}", hosts[..hosts.len().min(4)].join(", ")));
        }
    }
    for (perm, text) in [
        ("debugger", "Controlar páginas como um depurador"),
        ("nativeMessaging", "Conversar com programas instalados no PC"),
        ("proxy", "Mudar o proxy da conexão"),
        ("cookies", "Ler e alterar cookies"),
        ("history", "Ler e alterar o histórico"),
        ("tabs", "Ver o endereço das abas abertas"),
        ("webNavigation", "Ver o endereço das abas abertas"),
        ("bookmarks", "Ler e alterar favoritos"),
        ("downloads", "Gerenciar downloads"),
        ("clipboardRead", "Ler o que você copia"),
        ("management", "Gerenciar outras extensões"),
        ("geolocation", "Saber sua localização"),
        ("notifications", "Mostrar notificações"),
    ] {
        if names.iter().any(|n| n == perm) && !out.iter().any(|o| o == text) {
            out.push(text.to_string());
        }
    }
    out
}

pub fn view(e: &Ext) -> Value {
    json!({
        "id": e.id, "name": e.name, "version": e.version, "desc": e.desc, "icon": icon(&e.dir),
        "popup": !e.popup.is_empty(), "options": e.options, "panel": e.panel, "click": e.click, "enabled": e.enabled, "pinned": e.pinned, "store": e.store,
    })
}

// ───────────────────────────── pacote CRX ─────────────────────────────

fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
    let (mut v, mut s) = (0u64, 0);
    loop {
        let x = *b.get(*i)?;
        *i += 1;
        v |= ((x & 0x7f) as u64) << s;
        if x & 0x80 == 0 {
            return Some(v);
        }
        s += 7;
        if s > 63 {
            return None;
        }
    }
}

/// Campos `bytes` de uma mensagem protobuf: (número, conteúdo).
fn proto(b: &[u8]) -> Vec<(u64, &[u8])> {
    let (mut i, mut out) = (0, Vec::new());
    while i < b.len() {
        let Some(tag) = varint(b, &mut i) else { break };
        match tag & 7 {
            0 => {
                if varint(b, &mut i).is_none() {
                    break;
                }
            }
            2 => {
                let Some(n) = varint(b, &mut i) else { break };
                let Some(s) = i.checked_add(n as usize).and_then(|e| b.get(i..e)) else { break };
                i += n as usize;
                out.push((tag >> 3, s));
            }
            _ => break,
        }
    }
    out
}

fn id_of(raw: &[u8]) -> String {
    raw.iter().take(16).flat_map(|b| [b >> 4, b & 15]).map(|n| (b'a' + n) as char).collect()
}

/// Separa o CRX3 em (chave pública em base64, zip), conferindo que o pacote é do `id` pedido.
fn split_crx<'a>(b: &'a [u8], id: &str) -> Result<(String, &'a [u8]), String> {
    let bad = || "pacote inválido da loja".to_string();
    let u32le = |o: usize| b.get(o..o + 4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]) as usize);
    if b.get(..4) != Some(b"Cr24") || u32le(4) != Some(3) {
        return Err(bad());
    }
    let n = u32le(8).ok_or_else(bad)?;
    let end = 12usize.checked_add(n).ok_or_else(bad)?;
    let fields = proto(b.get(12..end).ok_or_else(bad)?);
    let signed = fields.iter().find(|(k, _)| *k == 10000).ok_or_else(bad)?.1;
    let crx_id = proto(signed).into_iter().find(|(k, _)| *k == 1).ok_or_else(bad)?.1;
    if id_of(crx_id) != id {
        return Err("a loja devolveu outra extensão".into());
    }
    // 2 = provas RSA; a chave do desenvolvedor é a que gera o ID.
    let key = fields
        .iter()
        .filter(|(k, _)| *k == 2 || *k == 3)
        .filter_map(|(_, p)| proto(p).into_iter().find(|(k, _)| *k == 1).map(|x| x.1))
        .find(|k| id_of(&Sha256::digest(k)) == id)
        .ok_or_else(bad)?;
    Ok((B64.encode(key), &b[end..]))
}

fn unzip(zip: &Path, out: &Path) -> Result<(), String> {
    let tar = std::env::var("SystemRoot").map(|r| format!(r"{r}\System32\tar.exe")).unwrap_or_else(|_| "tar".into());
    let ok = Command::new(tar).arg("-xf").arg(zip).arg("-C").arg(out).creation_flags(CREATE_NO_WINDOW).status().is_ok_and(|s| s.success());
    ok.then_some(()).ok_or_else(|| "falha ao extrair o pacote".into())
}

/// Página que repete o clique no botão da barra (só para extensões sem popup).
pub const CLICK_PAGE: &str = "solas-click.html";
pub const SHIM: &str = concat!(include_str!("ext_window.js"), include_str!("ext_shim.js"));
/// Só a parte da janela, para as páginas de extensão abertas em aba.
pub const WINDOW_JS: &str = include_str!("ext_window.js");

/// Põe o ajuste do WebView2 antes do código de fundo da extensão (ver `ext_shim.js`).
fn adapt(dir: &Path, m: &mut Value) -> std::io::Result<()> {
    let popup = ["action", "browser_action"].iter().any(|k| m[*k]["default_popup"].as_str().is_some_and(|p| !p.is_empty()));
    let button = ["action", "browser_action"].iter().any(|k| m[*k].is_object());
    let bg = &mut m["background"];
    if let Some(sw) = bg["service_worker"].as_str().map(clean) {
        // Na mesma pasta do original: os caminhos relativos dele continuam valendo.
        let (path, file) = sw.rsplit_once('/').map(|(d, f)| (format!("{d}/"), f.to_string())).unwrap_or((String::new(), sw.clone()));
        let base = dir.join(&path);
        std::fs::write(base.join("solas-shim.js"), SHIM)?;
        let q = |f: &str| serde_json::to_string(&format!("./{f}")).unwrap_or_default();
        let code = if bg["type"] == "module" {
            format!("import {};\nimport {};\n", q("solas-shim.js"), q(&file))
        } else {
            format!("importScripts({}, {});\n", q("solas-shim.js"), q(&file))
        };
        std::fs::write(base.join("solas-sw.js"), code)?;
        bg["service_worker"] = format!("{path}solas-sw.js").into();
    } else if let Some(list) = bg["scripts"].as_array_mut() {
        std::fs::write(dir.join("solas-shim.js"), SHIM)?;
        list.insert(0, "solas-shim.js".into());
    } else {
        return Ok(());
    }
    if button && !popup {
        std::fs::write(dir.join(CLICK_PAGE), "<!doctype html><script src=\"solas-click.js\"></script>")?;
        std::fs::write(dir.join("solas-click.js"), "chrome.runtime.sendMessage('solas:click').catch(()=>{}).finally(()=>setTimeout(()=>window.close(),200));")?;
    }
    Ok(())
}

/// Leva o ajuste novo do Solas a uma extensão já instalada. `true` = mudou e precisa recarregar no motor.
pub fn refresh(dir: &Path) -> bool {
    let Some(m) = read_json(&dir.join("manifest.json")) else { return false };
    let at = match m["background"]["service_worker"].as_str() {
        Some(sw) => dir.join(clean(sw)).with_file_name("solas-shim.js"),
        None => dir.join("solas-shim.js"),
    };
    std::fs::read_to_string(&at).is_ok_and(|s| s != SHIM) && std::fs::write(&at, SHIM).is_ok()
}

/// Limite que o dono precisa saber antes de instalar.
pub fn caveat(dir: &Path) -> &'static str {
    let Some(m) = read_json(&dir.join("manifest.json")) else { return "" };
    let has = |k: &str, f: &dyn Fn(&str) -> bool| m[k].as_array().is_some_and(|a| a.iter().any(|x| x.as_str().is_some_and(f)));
    let hosts = |n: &str| n.contains("://") || n == "<all_urls>";
    if has("permissions", &|n| n == "activeTab") && !has("permissions", &hosts) && !has("host_permissions", &hosts) {
        return "Ela pede acesso só à aba atual, um tipo de permissão que o motor do Solas ainda não oferece. Parte dela pode não funcionar.";
    }
    if has("permissions", &|n| n == "userScripts") {
        return "Ela roda scripts escritos por você, e o motor do Solas ainda não libera essa opção. Os scripts podem não rodar.";
    }
    if has("permissions", &|n| n == "nativeMessaging") {
        return "Ela conversa com um programa instalado no PC, e esse programa pode não reconhecer o Solas.";
    }
    ""
}

/// Arruma a pasta para o motor aceitar como "sem pacote" e devolve os dados da extensão.
fn finish(dir: &Path, id: &str, key: Option<&str>) -> Result<Ext, String> {
    for d in ["_metadata", "__MACOSX"] {
        let _ = std::fs::remove_dir_all(dir.join(d));
    }
    let mf = dir.join("manifest.json");
    let mut m = read_json(&mf).ok_or("manifest.json ausente ou inválido")?;
    if unsupported(&m) {
        return Err("temas e apps do Chrome não funcionam no Solas".into());
    }
    if let Some(k) = key {
        m["key"] = k.into();
    }
    adapt(dir, &mut m).map_err(|e| e.to_string())?;
    if let Some(o) = m.as_object_mut() {
        o.remove("update_url");
    }
    std::fs::write(&mf, serde_json::to_string_pretty(&m).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    read(dir, id).ok_or_else(|| "manifesto sem nome".into())
}

fn slot(root: &Path, id: &str) -> Result<PathBuf, String> {
    let tmp = root.join("tmp").join(id);
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    Ok(tmp)
}

/// Move a pasta pronta para `<id>/<versão>`; se a versão já existir (em uso), usa outro nome.
fn settle(root: &Path, tmp: &Path, mut e: Ext) -> Result<Ext, String> {
    let base = root.join(&e.id);
    std::fs::create_dir_all(&base).map_err(|x| x.to_string())?;
    let ver: String = e.version.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '.').collect();
    let mut dst = base.join(&ver);
    let mut n = 1;
    while dst.exists() {
        dst = base.join(format!("{ver}_{n}"));
        n += 1;
    }
    std::fs::rename(tmp, &dst).map_err(|x| x.to_string())?;
    e.dir = dst;
    Ok(e)
}

fn get(url: &str, secs: u64) -> Result<Vec<u8>, String> {
    let r = ureq::get(url).set("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/140.0.0.0").timeout(Duration::from_secs(secs)).call();
    let r = r.map_err(|e| match e {
        ureq::Error::Status(404 | 204, _) => "extensão não encontrada na Chrome Web Store".to_string(),
        ureq::Error::Status(c, _) => format!("a loja respondeu {c}"),
        _ => "sem conexão com a Chrome Web Store".to_string(),
    })?;
    let mut b = Vec::new();
    r.into_reader().take(MAX_CRX).read_to_end(&mut b).map_err(|e| e.to_string())?;
    Ok(b)
}

/// Baixa da loja e deixa pronta para instalar (ainda não instala).
pub fn fetch(root: &Path, id: &str, chromium: &str) -> Result<Ext, String> {
    if !valid_id(id) {
        return Err("link ou ID inválido".into());
    }
    let b = get(&format!("{STORE}?response=redirect&prodversion={chromium}&acceptformat=crx3&x=id%3D{id}%26installsource%3Dondemand%26uc"), 120)?;
    if b.is_empty() {
        return Err("extensão não encontrada na Chrome Web Store, ou incompatível com esta versão".into());
    }
    let (key, zip) = split_crx(&b, id)?;
    let tmp = slot(root, id)?;
    let zf = root.join("tmp").join(format!("{id}.zip"));
    std::fs::write(&zf, zip).map_err(|e| e.to_string())?;
    let r = unzip(&zf, &tmp);
    let _ = std::fs::remove_file(&zf);
    r?;
    settle(root, &tmp, finish(&tmp, id, Some(&key))?)
}

/// Extensão instalada em outro navegador: copia a pasta (quando a loja não tem o pacote).
pub fn copy_from(root: &Path, id: &str, src: &Path) -> Result<Ext, String> {
    fn cp(a: &Path, b: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(b)?;
        for e in std::fs::read_dir(a)? {
            let e = e?;
            let to = b.join(e.file_name());
            if e.file_type()?.is_dir() {
                cp(&e.path(), &to)?;
            } else if e.file_type()?.is_file() {
                std::fs::copy(e.path(), &to)?;
            }
        }
        Ok(())
    }
    let tmp = slot(root, id)?;
    cp(src, &tmp).map_err(|e| e.to_string())?;
    let mut e = finish(&tmp, id, None)?;
    e.store = false;
    settle(root, &tmp, e)
}

fn newer(a: &str, b: &str) -> bool {
    let p = |s: &str| s.split('.').map(|x| x.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    p(a) > p(b)
}

/// Extensões da loja com versão nova: baixa e devolve prontas para instalar por cima.
pub fn updates(root: &Path, list: &[Ext], chromium: &str) -> Vec<Ext> {
    let mut out = Vec::new();
    for e in list.iter().filter(|e| e.store) {
        let q = format!("{STORE}?response=updatecheck&prodversion={chromium}&acceptformat=crx3&x=id%3D{}%26v%3D{}%26uc", e.id, e.version);
        let Ok(b) = get(&q, 20) else { continue };
        let xml = String::from_utf8_lossy(&b);
        let ver = xml.split("<updatecheck").nth(1).and_then(|s| s.split(" version=\"").nth(1)).and_then(|s| s.split('"').next()).unwrap_or("");
        if newer(ver, &e.version) {
            if let Ok(mut n) = fetch(root, &e.id, chromium) {
                (n.enabled, n.pinned) = (e.enabled, e.pinned);
                out.push(n);
            }
        }
    }
    out
}

// ───────────────────────────── extensões de outros navegadores ─────────────────────────────

/// Pacotes internos dos navegadores e bloqueadores que o Solas já traz.
const SKIP: &[&str] = &[
    "nmmhkkegccagdldgiimedpiccmgmieda", // pagamentos da loja
    "ghbmnnjooekpmoecnnnilnnbdlolhkhi", // Docs offline
    "cjpalhdlnbpafiamejdnhcphjbkeiagm", // uBlock Origin
    "ddkjiahejlhfcafbddmgiahcphecmpfh", // uBlock Origin Lite
    "odfafepnkmbhccpbejgmiehpchacaeak", // uBlock Origin (Edge)
    "jmjflgjpcpepeafmmgdpfkogkghcpiha", // Edge relevant text
    "ncbjelpjchkpbikbpkcchkhkblodoama", // Edge interno
];

/// (id, pasta da versão mais nova) das extensões de um perfil Chromium.
pub fn installed(prof: &Path) -> Vec<Ext> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(prof.join("Extensions")) else { return out };
    for e in rd.flatten() {
        let id = e.file_name().to_string_lossy().to_string();
        if !valid_id(&id) || SKIP.contains(&id.as_str()) {
            continue;
        }
        let mut vers: Vec<PathBuf> = std::fs::read_dir(e.path()).into_iter().flatten().flatten().map(|v| v.path()).filter(|p| p.join("manifest.json").is_file()).collect();
        vers.sort_by_key(|p| p.metadata().and_then(|m| m.modified()).ok());
        let Some(dir) = vers.pop() else { continue };
        if read_json(&dir.join("manifest.json")).is_none_or(|m| unsupported(&m)) {
            continue;
        }
        out.extend(read(&dir, &id));
    }
    out.sort_by_key(|e| e.name.to_lowercase());
    out
}

/// Botão "Adicionar ao Solas" nas páginas da Chrome Web Store. Só pede: quem confirma é o dono,
/// na interface do Solas, depois de ver as permissões.
pub const STORE_JS: &str = r#"(()=>{if(window.top!==window||location.hostname!=='chromewebstore.google.com'||!window.chrome||!chrome.webview)return;
let host=null,cur='';const idOf=()=>{const m=location.pathname.match(/\/detail\/(?:[^/]+\/)?([a-p]{32})/);return m?m[1]:''};
const tick=()=>{const id=idOf();if(id===cur&&(!id||host&&host.isConnected))return;if(!document.documentElement)return;cur=id;if(host){host.remove();host=null}if(!id)return;
host=document.createElement('div');host.style.cssText='all:initial;position:fixed;right:28px;bottom:28px;z-index:2147483647';const sh=host.attachShadow({mode:'closed'});
const b=document.createElement('button');b.type='button';b.textContent='Adicionar ao Solas';b.style.cssText='box-sizing:border-box;border:0;height:48px;padding:0 24px;border-radius:14px;background:#161616;color:#fff;font:600 15px/1 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;cursor:pointer;box-shadow:0 14px 40px -8px rgba(0,0,0,.5),inset 0 0 0 1px rgba(255,255,255,.16);transition:background .18s';
b.addEventListener('mouseenter',()=>b.style.background='#2b2b2b');b.addEventListener('mouseleave',()=>b.style.background='#161616');
b.addEventListener('click',e=>{if(!e.isTrusted)return;chrome.webview.postMessage({solasExt:'add',id:cur});b.textContent='Baixando…';setTimeout(()=>{b.textContent='Adicionar ao Solas'},4000)});
sh.append(b);document.documentElement.append(host)};setInterval(tick,500);addEventListener('DOMContentLoaded',tick)})();"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ajuste_no_codigo_de_fundo() {
        let dir = std::env::temp_dir().join(format!("solas-ext-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("bg")).unwrap();
        let mf = r#"{"name":"X","version":"1.0","manifest_version":3,"action":{},"permissions":["activeTab"],"background":{"service_worker":"bg/main.js","type":"module"}}"#;
        std::fs::write(dir.join("manifest.json"), mf).unwrap();
        let e = finish(&dir, "eimadpbcbfnmbkopoojfekhnkhdbieeh", Some("k")).unwrap();
        assert!(e.click && e.popup.is_empty() && !caveat(&dir).is_empty());
        assert_eq!(std::fs::read_to_string(dir.join("bg/solas-sw.js")).unwrap(), "import \"./solas-shim.js\";\nimport \"./main.js\";\n");
        let m = read_json(&dir.join("manifest.json")).unwrap();
        assert_eq!((m["background"]["service_worker"].as_str(), m["key"].as_str()), (Some("bg/solas-sw.js"), Some("k")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn id_do_link() {
        let id = "eimadpbcbfnmbkopoojfekhnkhdbieeh";
        assert_eq!(id_from(&format!("https://chromewebstore.google.com/detail/dark-reader/{id}?hl=pt")).as_deref(), Some(id));
        assert_eq!(id_from("https://exemplo.com"), None);
    }

    #[test]
    fn versao_e_comentarios() {
        assert!(newer("1.10.0", "1.9.9") && !newer("1.0", "1.0") && !newer("", "1.0"));
        let v: Value = serde_json::from_str(&strip_comments("{\"a\":\"http://x\",// oi\n\"b\":/* z */1}")).unwrap();
        assert_eq!((v["a"].as_str(), v["b"].as_i64()), (Some("http://x"), Some(1)));
    }

    #[test]
    fn crx_de_outro_id_e_recusado() {
        let key = b"chave";
        let id = id_of(&Sha256::digest(key));
        let raw: Vec<u8> = Sha256::digest(key)[..16].to_vec();
        let f = |n: u64, b: &[u8]| {
            let (mut t, mut o) = (n << 3 | 2, Vec::new());
            while t > 127 {
                o.push(t as u8 | 128);
                t >>= 7;
            }
            o.push(t as u8);
            o.push(b.len() as u8);
            o.extend(b);
            o
        };
        let hdr = [f(2, &f(1, key)), f(10000, &f(1, &raw))].concat();
        let crx = [b"Cr24".as_slice(), &3u32.to_le_bytes(), &(hdr.len() as u32).to_le_bytes(), &hdr, b"PK"].concat();
        assert_eq!(split_crx(&crx, &id).unwrap(), (B64.encode(key), b"PK".as_slice()));
        assert!(split_crx(&crx, "eimadpbcbfnmbkopoojfekhnkhdbieeh").is_err());
    }
}

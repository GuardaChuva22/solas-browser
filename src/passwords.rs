//! Senhas do Solas e importação de outros navegadores.
//!
//! - Cofre local em `data/passwords.json`: cada senha criptografada com Windows DPAPI (só este
//!   usuário do Windows abre). A interface só recebe a senha quando o dono pede (mostrar/copiar).
//! - Importa favoritos, histórico e senhas de Chrome, Edge, Brave, Vivaldi, Opera (Chromium)
//!   e favoritos/histórico do Firefox. Senhas do Firefox e as protegidas por "App-Bound
//!   Encryption" (v20) entram pelo CSV que o próprio navegador exporta.
//! - Script das abas (`tab_passwords.js`): preenche o login ao abrir a página (só no mesmo host),
//!   oferece as contas ao focar o campo e, depois que o login deu certo, avisa se a senha é nova.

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

pub fn dpapi(data: &[u8], protect: bool) -> Option<Vec<u8>> {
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

pub fn seal(plain: &str) -> String {
    dpapi(plain.as_bytes(), true).map(|b| B64.encode(b)).unwrap_or_default()
}

pub fn open(sealed: &str) -> String {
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

/// Hospedagens em que cada subdomínio é de um dono diferente.
const SHARED: &[&str] = &[
    "github.io", "gitlab.io", "vercel.app", "netlify.app", "pages.dev", "workers.dev", "herokuapp.com", "web.app",
    "firebaseapp.com", "blogspot.com", "azurewebsites.net", "cloudfront.net", "amazonaws.com", "onrender.com",
    "fly.dev", "railway.app", "surge.sh", "glitch.me", "replit.app", "replit.dev", "repl.co", "myshopify.com",
    "wordpress.com", "wixsite.com", "lovable.app", "supabase.co", "ngrok.io", "ngrok.app", "ngrok-free.app",
    "trycloudflare.com", "duckdns.org", "hf.space", "streamlit.app", "tumblr.com", "notion.site", "framer.app",
    "webflow.io", "weebly.com", "lojaintegrada.com.br", "nuvemshop.com.br",
];

/// Domínio de quem é dono do site. Na dúvida devolve o host inteiro (mais restrito).
fn site_of(host: &str) -> String {
    if SHARED.iter().any(|s| host == *s || host.ends_with(&format!(".{s}"))) {
        return host.to_string();
    }
    let key = crate::geo::site_key(host);
    // Categorias de país fora da lista do geo (jus.br, adv.br, gov.xx…) não são um site só.
    if let Some((sld, tld)) = key.split_once('.') {
        let generic = matches!(tld, "io" | "ai" | "me" | "tv" | "gg" | "co");
        if key != host && (tld == "br" || (tld.len() == 2 && !generic && sld.len() <= 3)) {
            return host.to_string();
        }
    }
    key
}

pub fn same_site(a: &str, b: &str) -> bool {
    !a.is_empty() && !b.is_empty() && (a == b || site_of(a) == site_of(b))
}

/// Uma senha de site https não vai para página http (menos na rede local).
pub fn allowed(page: &str, saved: &str) -> bool {
    let h = host_of_origin(page);
    page.starts_with("https://") || !saved.starts_with("https://") || !h.contains('.') || h.parse::<std::net::Ipv4Addr>().is_ok()
}

/// Uma conta salva que vale para a página, do Cofre (`v:<id>`) ou do navegador.
pub struct Login {
    pub id: String,
    /// nomes de usuário da conta; o primeiro é o que se preenche
    pub names: Vec<String>,
    pub pass: String,
    pub used: u64,
    /// mesmo host da página (e não só o mesmo domínio)
    pub exact: bool,
    pub label: String,
}

impl Login {
    pub fn user(&self) -> &str {
        self.names.first().map(String::as_str).unwrap_or("")
    }
    fn is(&self, user: &str) -> bool {
        self.names.iter().any(|n| n.trim().eq_ignore_ascii_case(user.trim()))
    }
    /// CPF/telefone com ou sem pontuação; "caio" e "caio@x.com".
    fn is_like(&self, user: &str) -> bool {
        let digits = |s: &str| -> Option<String> {
            let d: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
            (d.len() >= 8 && !s.chars().any(|c| c.is_alphabetic())).then_some(d)
        };
        let u = user.trim();
        self.names.iter().any(|n| {
            let n = n.trim();
            if digits(u).is_some() && digits(u) == digits(n) {
                return true;
            }
            match (n.split_once('@'), u.split_once('@')) {
                (Some((l, _)), None) => l.eq_ignore_ascii_case(u),
                (None, Some((l, _))) => l.eq_ignore_ascii_case(n),
                _ => false,
            }
        })
    }
}

fn matching<'a>(saved: &'a [Login], user: &str) -> Vec<&'a Login> {
    let strict: Vec<&Login> = saved.iter().filter(|l| l.is(user)).collect();
    if !strict.is_empty() {
        return strict;
    }
    let like: Vec<&Login> = saved.iter().filter(|l| l.is_like(user)).collect();
    // Contas diferentes que se parecem: melhor não adivinhar.
    if like.iter().all(|l| l.is(like[0].user())) { like } else { Vec::new() }
}

#[derive(PartialEq)]
pub enum Decision {
    Known,
    Update(Vec<String>),
    New,
}

/// O que fazer com um login que acabou de ser usado. `old` = senha atual num formulário de troca.
pub fn decide(saved: &[Login], user: &str, pass: &str, old: &str) -> Decision {
    let hit: Vec<&Login> = if !user.trim().is_empty() {
        if saved.iter().any(|l| l.user().is_empty() && l.pass == pass) {
            return Decision::Known;
        }
        matching(saved, user)
    } else if saved.iter().any(|l| l.pass == pass) {
        return Decision::Known;
    } else {
        let by_old: Vec<&Login> = saved.iter().filter(|l| !old.is_empty() && l.pass == old).collect();
        if by_old.is_empty() && saved.len() == 1 { saved.iter().collect() } else { by_old }
    };
    if hit.is_empty() {
        return Decision::New;
    }
    let stale: Vec<String> = hit.iter().filter(|l| l.pass != pass).map(|l| l.id.clone()).collect();
    if stale.is_empty() { Decision::Known } else { Decision::Update(stale) }
}

/// Conta para preencher sozinho: só do mesmo host e sem ambiguidade. `typed` = usuário já no
/// campo; `last` = usuário da etapa anterior; `has_user` = a página mostra o campo de usuário.
pub fn auto_choice<'a>(saved: &'a [Login], typed: &str, last: &str, has_user: bool) -> Option<&'a Login> {
    let exact = || saved.iter().filter(|l| l.exact);
    for who in [typed, last] {
        if !who.trim().is_empty() {
            let hit = exact().find(|l| l.is(who)).or_else(|| exact().find(|l| l.is_like(who)));
            if hit.is_some() || who == typed {
                return hit;
            }
        }
    }
    if exact().count() == 1 {
        return exact().next();
    }
    // Várias contas: a última usada, desde que o usuário apareça na tela.
    exact().filter(|l| has_user && l.used > 0).max_by_key(|l| l.used)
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

    /// Contas do site desta página, com a senha aberta.
    pub fn logins(&self, origin: &str) -> Vec<Login> {
        let h = host_of_origin(origin);
        self.for_origin(origin)
            .into_iter()
            .map(|c| Login {
                id: c.id.clone(),
                names: vec![c.user.clone()],
                pass: open(&c.enc),
                used: c.used,
                exact: host_of_origin(&c.origin) == h,
                label: host_of_origin(&c.origin),
            })
            .collect()
    }

    pub fn set_pass(&mut self, id: &str, pass: &str) -> bool {
        let Some(c) = self.f.creds.iter_mut().find(|c| c.id == id) else { return false };
        c.enc = seal(pass);
        c.used = now_ms();
        true
    }

    pub fn touch(&mut self, id: &str) {
        if let Some(c) = self.f.creds.iter_mut().find(|c| c.id == id) {
            c.used = now_ms();
        }
    }

    /// (origem, url, usuário, senha) de uma conta — para mover ao Cofre.
    pub fn get(&self, id: &str) -> Option<(String, String, String, String)> {
        self.f.creds.iter().find(|c| c.id == id).map(|c| (c.origin.clone(), c.url.clone(), c.user.clone(), open(&c.enc)))
    }

    pub fn ids(&self) -> Vec<String> {
        self.f.creds.iter().map(|c| c.id.clone()).collect()
    }

    pub fn remove(&mut self, id: &str) {
        self.f.creds.retain(|c| c.id != id);
    }

    pub fn reveal(&self, id: &str) -> Option<String> {
        self.f.creds.iter().find(|c| c.id == id).map(|c| open(&c.enc))
    }

    /// Contas que valem para a página (mesmo domínio: login.site.com e site.com são um só).
    pub fn for_origin(&self, origin: &str) -> Vec<&Cred> {
        let h = host_of_origin(origin);
        self.f.creds.iter().filter(|c| same_site(&h, &host_of_origin(&c.origin)) && allowed(origin, &c.origin)).collect()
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

// ───────────────────────────── CSV exportado pelos navegadores ─────────────────────────────

pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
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

/// Roda em toda página (frame principal); o protocolo está no topo de `tab_passwords.js`.
/// O Solas decide pelo endereço real da página (não pelo que o script diz).
pub const TAB_JS: &str = include_str!("tab_passwords.js");

#[cfg(test)]
mod tests {
    use super::*;

    fn l(id: &str, user: &str, pass: &str) -> Login {
        Login { id: id.into(), names: vec![user.into()], pass: pass.into(), used: 0, exact: true, label: String::new() }
    }

    #[test]
    fn sites() {
        assert!(same_site("accounts.google.com", "mail.google.com"));
        assert!(same_site("loja.com.br", "conta.loja.com.br"));
        assert!(!same_site("a.com.br", "b.com.br"));
        assert!(!same_site("tjmg.jus.br", "trt3.jus.br"));
        assert!(!same_site("a.github.io", "b.github.io"));
        assert!(!same_site("a.vercel.app", "b.vercel.app"));
        assert!(!same_site("", ""));
        assert!(allowed("https://x.com", "http://x.com"));
        assert!(!allowed("http://x.com", "https://x.com"));
        assert!(allowed("http://192.168.0.1", "https://192.168.0.1"));
    }

    #[test]
    fn smart_save() {
        let saved = [l("1", "caio@x.com", "a"), l("2", "123.456.789-00", "b")];
        assert!(decide(&saved, "Caio@x.com ", "a", "") == Decision::Known);
        assert!(decide(&saved, "caio", "a", "") == Decision::Known);
        assert!(decide(&saved, "12345678900", "b", "") == Decision::Known);
        assert!(decide(&saved, "", "b", "") == Decision::Known);
        assert!(decide(&saved, "caio@x.com", "novo", "") == Decision::Update(vec!["1".into()]));
        assert!(decide(&saved, "", "novo", "b") == Decision::Update(vec!["2".into()]));
        assert!(decide(&saved, "", "novo", "") == Decision::New);
        assert!(decide(&saved, "outra@x.com", "a", "") == Decision::New);
        assert!(decide(&[], "caio", "a", "") == Decision::New);
        // cópia velha em um dos dois lugares: atualiza só ela
        let two = [l("v:1", "caio@x.com", "novo"), l("9", "caio@x.com", "velho")];
        assert!(decide(&two, "caio@x.com", "novo", "") == Decision::Update(vec!["9".into()]));
    }

    #[test]
    fn auto_pick() {
        let mut a = [l("1", "a@x.com", "1"), l("2", "b@x.com", "2")];
        assert!(auto_choice(&a, "", "", true).is_none());
        assert_eq!(auto_choice(&a, "b@x.com", "", true).unwrap().id, "2");
        assert!(auto_choice(&a, "c@x.com", "", true).is_none());
        assert_eq!(auto_choice(&a, "", "a@x.com", false).unwrap().id, "1");
        a[1].used = 5;
        assert_eq!(auto_choice(&a, "", "", true).unwrap().id, "2");
        assert!(auto_choice(&a, "", "", false).is_none());
        a[0].exact = false;
        assert_eq!(auto_choice(&a, "", "", false).unwrap().id, "2");
    }
}

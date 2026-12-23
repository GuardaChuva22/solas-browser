//! Cofre do Solas: senhas, autenticador (TOTP) e notas seguras atrás de uma senha mestra.
//!
//! - Arquivo `data/cofre.json`: { salt, iter, check, data }. A chave sai da senha mestra com
//!   PBKDF2-HMAC-SHA256 (600.000 iterações, sal aleatório) e cifra tudo com AES-256-GCM
//!   (nonce aleatório por gravação). A senha mestra nunca é gravada; sem ela não há recuperação.
//! - "Pedir a senha mestra só uma vez": a chave (não a senha) fica em `auto`, selada com o DPAPI do
//!   Windows, e o Cofre abre junto com o Solas neste usuário do PC. Trancar à mão apaga essa cópia.
//! - Destrancado, os itens ficam só na memória deste processo; trancar apaga a chave.
//! - A interface nunca recebe senhas/segredos na listagem: só quando o dono pede (mostrar/copiar).
//!   Os códigos TOTP são calculados aqui e enviados prontos.
//! - Importa: otpauth://, otpauth-migration:// (Google Authenticator), Aegis/2FAS (JSON sem
//!   criptografia), Bitwarden (JSON/CSV), CSV dos navegadores, JSON genérico (ex.: Omniarch) e QR.

use aes_gcm::aead::rand_core::RngCore;
use aes_gcm::aead::{Aead, KeyInit, OsRng};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::passwords;

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;
const ITER: u32 = 600_000;
const CHECK: &str = "solas-cofre-v1";
const MIN_MASTER: usize = 8;

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

// ───────────────────────────── cripto ─────────────────────────────

fn derive(master: &str, salt: &[u8], iter: u32) -> [u8; 32] {
    let mut k = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<sha2_10::Sha256>(master.as_bytes(), salt, iter, &mut k);
    k
}

fn enc(key: &[u8; 32], plain: &[u8]) -> String {
    let c = Aes256Gcm::new_from_slice(key).expect("chave de 32 bytes");
    let mut n = [0u8; 12];
    OsRng.fill_bytes(&mut n);
    let ct = c.encrypt(Nonce::from_slice(&n), plain).unwrap_or_default();
    let mut out = n.to_vec();
    out.extend(ct);
    B64.encode(out)
}

fn dec(key: &[u8; 32], s: &str) -> Option<Vec<u8>> {
    let b = B64.decode(s).ok()?;
    if b.len() < 28 {
        return None;
    }
    let c = Aes256Gcm::new_from_slice(key).ok()?;
    c.decrypt(Nonce::from_slice(&b[..12]), &b[12..]).ok()
}

// ───────────────────────────── TOTP ─────────────────────────────

pub fn b32(s: &str) -> Option<Vec<u8>> {
    let (mut buf, mut bits, mut out) = (0u64, 0u32, Vec::new());
    for c in s.chars().filter(|c| !matches!(c, ' ' | '-' | '=' | '\t')) {
        let c = c.to_ascii_uppercase();
        let v = match c {
            'A'..='Z' => c as u64 - 'A' as u64,
            '2'..='7' => c as u64 - '2' as u64 + 26,
            _ => return None,
        };
        buf = (buf << 5) | v;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

fn b32_enc(b: &[u8]) -> String {
    const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let (mut buf, mut bits, mut out) = (0u64, 0u32, String::new());
    for &x in b {
        buf = (buf << 8) | x as u64;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(A[((buf >> bits) & 31) as usize] as char);
        }
        buf &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(A[((buf << (5 - bits)) & 31) as usize] as char);
    }
    out
}

fn hmac_of(algo: &str, k: &[u8], m: &[u8]) -> Vec<u8> {
    match algo {
        "SHA256" => {
            let mut x = <Hmac<sha2_10::Sha256> as Mac>::new_from_slice(k).unwrap();
            x.update(m);
            x.finalize().into_bytes().to_vec()
        }
        "SHA512" => {
            let mut x = <Hmac<sha2_10::Sha512> as Mac>::new_from_slice(k).unwrap();
            x.update(m);
            x.finalize().into_bytes().to_vec()
        }
        _ => {
            let mut x = <Hmac<sha1::Sha1> as Mac>::new_from_slice(k).unwrap();
            x.update(m);
            x.finalize().into_bytes().to_vec()
        }
    }
}

/// Código TOTP (RFC 6238). `algo` = SHA1 | SHA256 | SHA512 | STEAM.
pub fn totp(secret: &str, algo: &str, digits: u32, period: u64, t: u64) -> String {
    let Some(key) = b32(secret) else { return String::new() };
    let period = period.max(1);
    let h = hmac_of(algo, &key, &(t / period).to_be_bytes());
    let o = (h[h.len() - 1] & 0x0f) as usize;
    let bin = u32::from_be_bytes([h[o] & 0x7f, h[o + 1], h[o + 2], h[o + 3]]);
    if algo == "STEAM" {
        const S: &[u8] = b"23456789BCDFGHJKMNPQRTVWXY";
        let mut v = bin;
        return (0..5)
            .map(|_| {
                let c = S[(v % 26) as usize] as char;
                v /= 26;
                c
            })
            .collect();
    }
    let d = digits.clamp(4, 10);
    format!("{:0w$}", bin as u64 % 10u64.pow(d), w = d as usize)
}

// ───────────────────────────── itens ─────────────────────────────

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub id: String,
    /// login | totp | note
    pub kind: String,
    pub title: String,
    pub url: String,
    pub email: String,
    pub user: String,
    pub pass: String,
    pub category: String,
    pub notes: String,
    pub fav: bool,
    /// TOTP: segredo base32 (num login, é o 2FA daquela conta)
    pub secret: String,
    pub issuer: String,
    pub account: String,
    pub digits: u32,
    pub period: u64,
    pub algo: String,
    pub src: String,
    pub created: u64,
    pub updated: u64,
    pub used: u64,
}

impl Item {
    fn host(&self) -> String {
        passwords::host_of_origin(&passwords::origin_of(&norm_url(&self.url)))
    }
    fn code(&self, t: u64) -> Value {
        if self.secret.is_empty() {
            return Value::Null;
        }
        let p = if self.period == 0 { 30 } else { self.period };
        json!({ "code": totp(&self.secret, &self.algo, if self.digits == 0 { 6 } else { self.digits }, p, t), "left": p - (t % p), "period": p })
    }
}

fn norm_url(u: &str) -> String {
    let u = u.trim();
    if u.is_empty() || u.contains("://") {
        u.to_string()
    } else {
        format!("https://{u}")
    }
}

fn new_id(n: usize) -> String {
    let mut r = [0u8; 4];
    OsRng.fill_bytes(&mut r);
    format!("{:x}{:02x}{}", now_ms(), n % 256, r.iter().map(|b| format!("{b:02x}")).collect::<String>())
}

#[derive(Default, Serialize, Deserialize)]
struct Hdr {
    v: u32,
    salt: String,
    iter: u32,
    check: String,
    data: String,
    /// chave selada com DPAPI (base64); vazio = pede a senha mestra
    #[serde(default)]
    auto: String,
}

/// Chave selada para este usuário do Windows.
fn seal_key(key: &[u8; 32]) -> String {
    passwords::dpapi(key, true).map(|b| B64.encode(b)).unwrap_or_default()
}

pub struct Cofre {
    path: PathBuf,
    hdr: Option<Hdr>,
    key: Option<[u8; 32]>,
    items: Vec<Item>,
}

impl Cofre {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("cofre.json");
        let hdr = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok());
        let mut c = Cofre { path, hdr, key: None, items: Vec::new() };
        let key = c.hdr.as_ref().filter(|h| !h.auto.is_empty()).and_then(|h| B64.decode(&h.auto).ok());
        if let Some(k) = key.and_then(|b| passwords::dpapi(&b, false)).and_then(|b| <[u8; 32]>::try_from(b).ok()) {
            c.open_with(k);
        }
        c
    }

    /// Lembrar (ou esquecer) a chave neste PC. Só destrancado dá para lembrar.
    fn trust(&mut self, on: bool) {
        let auto = if on { self.key.as_ref().map(seal_key).unwrap_or_default() } else { String::new() };
        if let Some(h) = self.hdr.as_mut() {
            if h.auto.is_empty() && auto.is_empty() {
                return;
            }
            h.auto = auto;
            self.write();
        }
    }

    pub fn unlocked(&self) -> bool {
        self.key.is_some()
    }

    fn state(&self) -> Value {
        json!({ "t": "vaultState", "exists": self.hdr.is_some(), "unlocked": self.unlocked(),
            "trusted": self.hdr.as_ref().is_some_and(|h| !h.auto.is_empty()) })
    }

    pub fn exists(&self) -> bool {
        self.hdr.is_some()
    }

    pub fn persist(&mut self) {
        let (Some(k), Some(h)) = (self.key.as_ref(), self.hdr.as_mut()) else { return };
        let plain = serde_json::to_vec(&self.items).unwrap_or_default();
        h.data = enc(k, &plain);
        self.write();
    }

    fn write(&self) {
        let Some(h) = self.hdr.as_ref() else { return };
        if let Ok(s) = serde_json::to_string(h) {
            let tmp = self.path.with_extension("tmp");
            if std::fs::write(&tmp, s).is_ok() {
                let _ = std::fs::rename(&tmp, &self.path);
            }
        }
    }

    fn create(&mut self, master: &str) -> Result<(), String> {
        if self.hdr.is_some() {
            return Err("O cofre já existe.".into());
        }
        if master.chars().count() < MIN_MASTER {
            return Err(format!("A senha mestra precisa de pelo menos {MIN_MASTER} caracteres."));
        }
        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
        let key = derive(master, &salt, ITER);
        self.hdr = Some(Hdr { v: 1, salt: B64.encode(salt), iter: ITER, check: enc(&key, CHECK.as_bytes()), data: String::new(), auto: String::new() });
        self.key = Some(key);
        self.items.clear();
        self.persist();
        Ok(())
    }

    fn unlock(&mut self, master: &str) -> bool {
        let Some(h) = self.hdr.as_ref() else { return false };
        let Ok(salt) = B64.decode(&h.salt) else { return false };
        let key = derive(master, &salt, h.iter.max(1));
        self.open_with(key)
    }

    fn open_with(&mut self, key: [u8; 32]) -> bool {
        let Some(h) = self.hdr.as_ref() else { return false };
        if dec(&key, &h.check).as_deref() != Some(CHECK.as_bytes()) {
            return false;
        }
        self.items = if h.data.is_empty() {
            Vec::new()
        } else {
            match dec(&key, &h.data).and_then(|b| serde_json::from_slice(&b).ok()) {
                Some(v) => v,
                None => return false,
            }
        };
        self.key = Some(key);
        true
    }

    pub fn lock(&mut self) {
        if let Some(k) = self.key.as_mut() {
            k.iter_mut().for_each(|b| *b = 0);
        }
        self.key = None;
        for it in self.items.iter_mut() {
            it.pass.clear();
            it.secret.clear();
        }
        self.items.clear();
    }

    fn verify(&self, m: &str) -> bool {
        let Some(h) = self.hdr.as_ref() else { return false };
        let Ok(salt) = B64.decode(&h.salt) else { return false };
        dec(&derive(m, &salt, h.iter), &h.check).as_deref() == Some(CHECK.as_bytes())
    }

    fn change_master(&mut self, old: &str, new: &str) -> Result<(), String> {
        let h = self.hdr.as_ref().ok_or("Cofre não existe.")?;
        let salt = B64.decode(&h.salt).map_err(|_| "Cofre corrompido.")?;
        if dec(&derive(old, &salt, h.iter), &h.check).as_deref() != Some(CHECK.as_bytes()) {
            return Err("Senha mestra atual incorreta.".into());
        }
        if new.chars().count() < MIN_MASTER {
            return Err(format!("A nova senha precisa de pelo menos {MIN_MASTER} caracteres."));
        }
        let mut salt = [0u8; 16];
        OsRng.fill_bytes(&mut salt);
        let key = derive(new, &salt, ITER);
        let auto = if h.auto.is_empty() { String::new() } else { seal_key(&key) };
        self.hdr = Some(Hdr { v: 1, salt: B64.encode(salt), iter: ITER, check: enc(&key, CHECK.as_bytes()), data: String::new(), auto });
        self.key = Some(key);
        self.persist();
        Ok(())
    }

    fn list(&self) -> Value {
        let t = now_ms() / 1000;
        json!({ "t": "vaultList", "items": self.items.iter().map(|i| json!({
            "id": i.id, "kind": i.kind, "title": i.title, "url": i.url, "host": i.host(), "email": i.email,
            "user": i.user, "category": i.category, "notes": !i.notes.is_empty(), "fav": i.fav,
            "hasPass": !i.pass.is_empty(), "hasTotp": !i.secret.is_empty(), "issuer": i.issuer, "account": i.account,
            "digits": i.digits, "period": i.period, "algo": i.algo, "src": i.src,
            "created": i.created, "updated": i.updated, "used": i.used, "otp": i.code(t),
        })).collect::<Vec<_>>() })
    }

    fn codes(&self) -> Value {
        let t = now_ms() / 1000;
        let m: serde_json::Map<String, Value> =
            self.items.iter().filter(|i| !i.secret.is_empty()).map(|i| (i.id.clone(), i.code(t))).collect();
        json!({ "t": "vaultCodes", "codes": m })
    }

    /// Cria/edita a partir do formulário. `pass`/`secret` ausentes (null) = mantém o atual.
    fn save_item(&mut self, v: &Value) -> Result<String, String> {
        let s = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
        let id = s("id");
        let mut it = if id.is_empty() {
            Item { id: new_id(self.items.len()), created: now_ms(), src: "Solas".into(), ..Default::default() }
        } else {
            self.items.iter().find(|i| i.id == id).cloned().ok_or("Item não encontrado.")?
        };
        it.kind = match s("kind").as_str() {
            "totp" => "totp",
            "note" => "note",
            _ => "login",
        }
        .into();
        for (k, f) in [("title", &mut it.title), ("url", &mut it.url), ("email", &mut it.email), ("user", &mut it.user), ("category", &mut it.category), ("issuer", &mut it.issuer), ("account", &mut it.account)] {
            if !v[k].is_null() {
                *f = s(k);
            }
        }
        if let Some(n) = v["notes"].as_str() {
            it.notes = n.to_string();
        }
        if let Some(p) = v["pass"].as_str() {
            it.pass = p.to_string();
        }
        if let Some(b) = v["fav"].as_bool() {
            it.fav = b;
        }
        if let Some(sec) = v["secret"].as_str() {
            let sec = sec.trim();
            if sec.is_empty() {
                it.secret.clear();
            } else if sec.starts_with("otpauth://") {
                let o = parse_otpauth(sec).ok_or("Link otpauth inválido.")?;
                it.secret = o.secret;
                it.algo = o.algo;
                it.digits = o.digits;
                it.period = o.period;
                if it.issuer.is_empty() {
                    it.issuer = o.issuer;
                }
                if it.account.is_empty() {
                    it.account = o.account;
                }
            } else {
                let clean: String = sec.chars().filter(|c| !c.is_whitespace() && *c != '-').collect::<String>().to_ascii_uppercase();
                b32(&clean).ok_or("Chave do autenticador inválida (use a chave base32 ou o link otpauth://).")?;
                it.secret = clean.trim_end_matches('=').to_string();
            }
        }
        if let Some(d) = v["digits"].as_u64() {
            it.digits = d as u32;
        }
        if let Some(p) = v["period"].as_u64() {
            it.period = p;
        }
        if let Some(a) = v["algo"].as_str() {
            it.algo = a.to_ascii_uppercase();
        }
        if it.kind == "totp" && it.secret.is_empty() {
            return Err("Informe a chave do autenticador.".into());
        }
        if it.title.is_empty() {
            it.title = if it.kind == "totp" { it.issuer.clone() } else { it.host() };
        }
        if it.title.is_empty() && it.kind != "totp" {
            return Err("Dê um nome ao item.".into());
        }
        it.updated = now_ms();
        let out = it.id.clone();
        match self.items.iter_mut().find(|i| i.id == it.id) {
            Some(x) => *x = it,
            None => self.items.push(it),
        }
        Ok(out)
    }

    /// Login vindo do navegador (aviso "salvar" ou mover). Mesmo site + usuário = atualiza.
    pub fn add_login(&mut self, url: &str, user: &str, pass: &str, src: &str) -> bool {
        if pass.is_empty() || !self.unlocked() {
            return false;
        }
        let host = passwords::host_of_origin(&passwords::origin_of(&norm_url(url)));
        let is_mail = user.contains('@');
        if let Some(i) = self.items.iter_mut().find(|i| i.kind == "login" && i.host() == host && (i.user == user || (is_mail && i.email == user))) {
            i.pass = pass.to_string();
            i.updated = now_ms();
            return true;
        }
        let title = host.split('.').next().map(|h| {
            let mut c = h.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        });
        let n = self.items.len();
        self.items.push(Item {
            id: new_id(n),
            kind: "login".into(),
            title: title.unwrap_or_else(|| host.clone()),
            url: if url.is_empty() { format!("https://{host}") } else { url.to_string() },
            email: if is_mail { user.to_string() } else { String::new() },
            user: if is_mail { String::new() } else { user.to_string() },
            pass: pass.to_string(),
            category: "Outros".into(),
            src: src.to_string(),
            created: now_ms(),
            updated: now_ms(),
            ..Default::default()
        });
        true
    }

    fn matches(origin: &str, i: &Item) -> bool {
        passwords::same_site(&passwords::host_of_origin(origin), &i.host())
            && passwords::allowed(origin, &passwords::origin_of(&norm_url(&i.url)))
    }

    /// Logins do Cofre para a página (só destrancado).
    pub fn logins(&self, origin: &str) -> Vec<passwords::Login> {
        let page = passwords::host_of_origin(origin);
        self.items
            .iter()
            .filter(|i| i.kind == "login" && !i.pass.is_empty() && Self::matches(origin, i))
            .map(|i| {
                let names: Vec<String> = [&i.email, &i.user].into_iter().filter(|x| !x.is_empty()).cloned().collect();
                passwords::Login {
                    id: format!("v:{}", i.id),
                    names,
                    pass: i.pass.clone(),
                    used: i.used,
                    exact: i.host() == page,
                    label: if i.title.is_empty() { i.host() } else { i.title.clone() },
                }
            })
            .collect()
    }

    /// Troca só a senha de um login (`id` sem o `v:`).
    pub fn set_pass(&mut self, id: &str, pass: &str) -> bool {
        let Some(i) = self.items.iter_mut().find(|i| i.id == id && i.kind == "login") else { return false };
        i.pass = pass.to_string();
        i.updated = now_ms();
        i.used = i.updated;
        true
    }

    pub fn touch(&mut self, id: &str) {
        if let Some(i) = self.items.iter_mut().find(|i| i.id == id) {
            i.used = now_ms();
        }
    }

    /// Códigos TOTP que servem para a página: logins do site com 2FA + autenticadores cujo emissor aparece no domínio.
    pub fn otp_for_origin(&self, origin: &str) -> Vec<Value> {
        let page = passwords::host_of_origin(origin);
        let t = now_ms() / 1000;
        self.items
            .iter()
            .filter(|i| !i.secret.is_empty())
            .filter(|i| {
                if i.kind == "login" {
                    return Self::matches(origin, i);
                }
                let iss: String = i.issuer.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
                iss.len() >= 3 && page.replace(['.', '-'], "").contains(&iss)
            })
            .map(|i| {
                let c = i.code(t);
                let who = [&i.account, &i.email, &i.user].into_iter().find(|x| !x.is_empty()).cloned().unwrap_or_default();
                json!({ "id": format!("t:{}", i.id), "k": "otp", "user": c["code"], "sub": format!("{} · {}", if i.issuer.is_empty() { &i.title } else { &i.issuer }, who) })
            })
            .collect()
    }

    /// Preenchimento: `v:<id>` = (usuário, senha); `t:<id>` = código.
    pub fn fill(&mut self, origin: &str, id: &str) -> Option<Value> {
        if let Some(id) = id.strip_prefix("v:") {
            let i = self.items.iter_mut().find(|i| i.id == id && i.kind == "login")?;
            if !Self::matches(origin, i) {
                return None;
            }
            i.used = now_ms();
            let who = if !i.user.is_empty() && i.email.is_empty() { i.user.clone() } else if !i.email.is_empty() { i.email.clone() } else { i.user.clone() };
            return Some(json!({ "solasPw": "fill", "user": who, "pass": i.pass }));
        }
        let id = id.strip_prefix("t:")?;
        let ok = self.otp_for_origin(origin).iter().any(|x| x["id"].as_str() == Some(&format!("t:{id}")));
        if !ok {
            return None;
        }
        let i = self.items.iter().find(|i| i.id == id)?;
        Some(json!({ "solasPw": "otp", "code": i.code(now_ms() / 1000)["code"] }))
    }

    // ── importação ──

    fn add_otp(&mut self, o: Otp, src: &str) -> bool {
        if b32(&o.secret).is_none() || self.items.iter().any(|i| i.secret.eq_ignore_ascii_case(&o.secret)) {
            return false;
        }
        let n = self.items.len();
        self.items.push(Item {
            id: new_id(n),
            kind: "totp".into(),
            title: if o.issuer.is_empty() { o.account.clone() } else { o.issuer.clone() },
            issuer: o.issuer,
            account: o.account,
            secret: o.secret,
            digits: o.digits,
            period: o.period,
            algo: o.algo,
            category: "Autenticador".into(),
            src: src.into(),
            created: now_ms(),
            updated: now_ms(),
            ..Default::default()
        });
        true
    }

    fn add_full(&mut self, mut it: Item, src: &str) -> bool {
        if it.pass.is_empty() && it.secret.is_empty() && it.notes.is_empty() {
            return false;
        }
        if !it.secret.is_empty() {
            if it.secret.starts_with("otpauth://") {
                match parse_otpauth(&it.secret) {
                    Some(o) => {
                        it.secret = o.secret;
                        it.algo = o.algo;
                        it.digits = o.digits;
                        it.period = o.period;
                    }
                    None => it.secret.clear(),
                }
            } else {
                it.secret = it.secret.replace([' ', '-'], "").to_ascii_uppercase();
                if b32(&it.secret).is_none() {
                    it.secret.clear();
                }
            }
        }
        let host = it.host();
        let dup = self.items.iter_mut().find(|i| {
            i.kind == "login" && i.host() == host && i.user == it.user && i.email == it.email && i.title.eq_ignore_ascii_case(&it.title)
        });
        if let Some(d) = dup {
            if !it.pass.is_empty() {
                d.pass = it.pass;
            }
            if !it.secret.is_empty() {
                d.secret = it.secret;
            }
            d.updated = now_ms();
            return true;
        }
        it.id = new_id(self.items.len());
        it.kind = if it.pass.is_empty() && it.secret.is_empty() { "note".into() } else { "login".into() };
        if it.title.is_empty() {
            it.title = host;
        }
        if it.category.is_empty() {
            it.category = "Outros".into();
        }
        it.src = src.into();
        it.created = now_ms();
        it.updated = now_ms();
        self.items.push(it);
        true
    }

    fn import(&mut self, text: &str, ext: &str) -> Result<(usize, usize), String> {
        let text = text.trim().trim_start_matches('\u{feff}');
        let (mut lg, mut tp) = (0usize, 0usize);
        if text.starts_with('{') || text.starts_with('[') {
            let v: Value = serde_json::from_str(text).map_err(|_| "JSON inválido.")?;
            // Aegis
            if v.get("db").is_some() {
                let entries = v["db"]["entries"].as_array().ok_or("Backup do Aegis criptografado: exporte sem criptografia (Configurações › Importar e exportar).")?;
                for e in entries {
                    let inf = &e["info"];
                    let algo = if e["type"].as_str() == Some("steam") { "STEAM".into() } else { inf["algo"].as_str().unwrap_or("SHA1").to_ascii_uppercase() };
                    let o = Otp { secret: inf["secret"].as_str().unwrap_or("").into(), issuer: e["issuer"].as_str().unwrap_or("").into(), account: e["name"].as_str().unwrap_or("").into(), digits: inf["digits"].as_u64().unwrap_or(6) as u32, period: inf["period"].as_u64().unwrap_or(30), algo };
                    tp += self.add_otp(o, "Aegis") as usize;
                }
                return Ok((lg, tp));
            }
            // 2FAS
            if let Some(sv) = v.get("services").and_then(|x| x.as_array()) {
                if sv.is_empty() && v.get("servicesEncrypted").is_some() {
                    return Err("Backup do 2FAS criptografado: exporte sem senha.".into());
                }
                for e in sv {
                    let otp = &e["otp"];
                    let steam = otp["tokenType"].as_str() == Some("STEAM");
                    let o = Otp {
                        secret: e["secret"].as_str().unwrap_or("").into(),
                        issuer: otp["issuer"].as_str().or(e["name"].as_str()).unwrap_or("").into(),
                        account: otp["account"].as_str().or(otp["label"].as_str()).unwrap_or("").into(),
                        digits: otp["digits"].as_u64().unwrap_or(6) as u32,
                        period: otp["period"].as_u64().unwrap_or(30),
                        algo: if steam { "STEAM".into() } else { otp["algorithm"].as_str().unwrap_or("SHA1").to_ascii_uppercase() },
                    };
                    tp += self.add_otp(o, "2FAS") as usize;
                }
                return Ok((lg, tp));
            }
            // Bitwarden
            if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
                if v["encrypted"].as_bool() == Some(true) {
                    return Err("Exportação do Bitwarden criptografada: exporte em JSON comum.".into());
                }
                for e in items {
                    let l = &e["login"];
                    let user = l["username"].as_str().unwrap_or("");
                    let it = Item {
                        title: e["name"].as_str().unwrap_or("").into(),
                        url: l["uris"][0]["uri"].as_str().unwrap_or("").into(),
                        email: if user.contains('@') { user.into() } else { String::new() },
                        user: if user.contains('@') { String::new() } else { user.into() },
                        pass: l["password"].as_str().unwrap_or("").into(),
                        secret: l["totp"].as_str().unwrap_or("").into(),
                        notes: e["notes"].as_str().unwrap_or("").into(),
                        fav: e["favorite"].as_bool().unwrap_or(false),
                        ..Default::default()
                    };
                    lg += self.add_full(it, "Bitwarden") as usize;
                }
                return Ok((lg, tp));
            }
            // Lista genérica (Omniarch, exportações próprias…)
            let mut arr = v.as_array().cloned().or_else(|| v.get("passwords").and_then(|x| x.as_array()).cloned()).ok_or("Formato JSON não reconhecido.")?;
            // Omniarch: senhas/notas "v2:" cifradas com a senha mestra de lá (PBKDF2-SHA256 + AES-GCM).
            if let Some(salt) = v["vault"]["salt"].as_str() {
                if ext.is_empty() {
                    return Err("OMNI_MASTER".into());
                }
                let salt = B64.decode(salt).map_err(|_| "Arquivo do Omniarch inválido.")?;
                let iter = v["vault"]["iterations"].as_u64().unwrap_or(600_000) as u32;
                let ver = v["vault"]["verifier"].as_str().unwrap_or("").strip_prefix("v2:").unwrap_or("");
                // tenta como digitada e sem espaços nas pontas (colar costuma trazer espaço/quebra)
                let key = [ext, ext.trim()]
                    .into_iter()
                    .map(|m| derive(m, &salt, iter))
                    .find(|k| dec(k, ver).as_deref() == Some(&b"omniarch-vault"[..]))
                    .ok_or("Senha mestra do Omniarch incorreta.")?;
                let open = |x: &str| x.strip_prefix("v2:").and_then(|c| dec(&key, c)).and_then(|b| String::from_utf8(b).ok());
                for e in arr.iter_mut() {
                    for k in ["password", "notes"] {
                        if let Some(c) = e[k].as_str().filter(|c| c.starts_with("v2:")).map(|c| c.to_string()) {
                            e[k] = open(&c).map(Value::from).unwrap_or(Value::Null);
                        }
                    }
                }
            }
            for e in arr {
                let g = |ks: &[&str]| ks.iter().find_map(|k| e[*k].as_str().filter(|s| !s.is_empty())).unwrap_or("").to_string();
                if e["secret"].is_string() && e["password"].is_null() && e["pass"].is_null() {
                    let o = Otp { secret: g(&["secret"]), issuer: g(&["issuer", "title", "name"]), account: g(&["account", "label", "email", "username"]), digits: e["digits"].as_u64().unwrap_or(6) as u32, period: e["period"].as_u64().unwrap_or(30), algo: g(&["algorithm", "algo"]).to_ascii_uppercase() };
                    tp += self.add_otp(o, "Importado") as usize;
                    continue;
                }
                let it = Item {
                    title: g(&["title", "name"]),
                    url: g(&["url", "website", "login_uri"]),
                    email: g(&["email"]),
                    user: g(&["username", "user", "login"]),
                    pass: g(&["password", "pass"]),
                    category: g(&["category", "folder"]),
                    notes: g(&["notes", "note"]),
                    secret: g(&["totp", "otp", "secret"]),
                    fav: e["is_favorite"].as_bool().or(e["fav"].as_bool()).or(e["favorite"].as_bool()).unwrap_or(false),
                    ..Default::default()
                };
                lg += self.add_full(it, "Importado") as usize;
            }
            return Ok((lg, tp));
        }
        if text.contains("otpauth") {
            for w in text.split(|c: char| c.is_whitespace() || c == '"' || c == '\'' || c == ',') {
                if w.starts_with("otpauth-migration://") {
                    for o in parse_migration(w) {
                        tp += self.add_otp(o, "Google Authenticator") as usize;
                    }
                } else if w.starts_with("otpauth://") {
                    if let Some(o) = parse_otpauth(w) {
                        tp += self.add_otp(o, "otpauth") as usize;
                    }
                }
            }
            return if tp > 0 { Ok((0, tp)) } else { Err("Nenhuma conta nova encontrada nos links.".into()) };
        }
        // CSV (navegadores, Bitwarden, Dashlane, 1Password, Proton…)
        let rows = passwords::parse_csv(text);
        let head: Vec<String> = rows.first().ok_or("Arquivo vazio.")?.iter().map(|h| h.trim().to_lowercase()).collect();
        let col = |names: &[&str]| head.iter().position(|h| names.contains(&h.as_str()));
        let (ct, cu, cn, ce, cp, co, cno, cc) = (
            col(&["name", "title", "nome", "titulo", "título"]),
            col(&["url", "login_uri", "website", "site", "origin_url"]),
            col(&["username", "login_username", "user", "login", "usuário", "usuario"]),
            col(&["email", "e-mail"]),
            col(&["password", "login_password", "senha", "pass"]),
            col(&["totp", "login_totp", "otpauth", "otp", "otpurl", "one-time password"]),
            col(&["note", "notes", "extra", "notas", "comments"]),
            col(&["category", "folder", "grouping", "categoria", "vault"]),
        );
        if cp.is_none() {
            return Err("CSV sem coluna de senha (password).".into());
        }
        let get = |r: &Vec<String>, c: Option<usize>| c.and_then(|c| r.get(c)).map(|s| s.trim().to_string()).unwrap_or_default();
        for r in rows.iter().skip(1) {
            let user = get(r, cu);
            let mut email = get(r, ce);
            let mut user2 = user.clone();
            if email.is_empty() && user.contains('@') {
                email = user;
                user2 = String::new();
            }
            let it = Item { title: get(r, ct), url: get(r, cn), email, user: user2, pass: get(r, cp), secret: get(r, co), notes: get(r, cno), category: get(r, cc), ..Default::default() };
            lg += self.add_full(it, "CSV") as usize;
        }
        Ok((lg, tp))
    }

    fn export(&self) -> Value {
        json!({ "t": "vaultExport", "text": serde_json::to_string_pretty(&self.items.iter().map(|i| json!({
            "title": i.title, "kind": i.kind, "url": i.url, "email": i.email, "username": i.user, "password": i.pass,
            "category": i.category, "notes": i.notes, "is_favorite": i.fav, "totp": if i.secret.is_empty() { String::new() } else {
                format!("otpauth://totp/{}?secret={}&issuer={}&digits={}&period={}&algorithm={}", pct(&i.account), i.secret, pct(&i.issuer), if i.digits == 0 { 6 } else { i.digits }, if i.period == 0 { 30 } else { i.period }, if i.algo.is_empty() { "SHA1" } else { &i.algo })
            },
        })).collect::<Vec<_>>()).unwrap_or_default() })
    }
}

// ───────────────────────────── formatos de autenticador ─────────────────────────────

struct Otp {
    secret: String,
    issuer: String,
    account: String,
    digits: u32,
    period: u64,
    algo: String,
}

fn pct(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn unpct(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(x) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(x);
                i += 3;
                continue;
            }
        }
        out.push(if b[i] == b'+' { b' ' } else { b[i] });
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query(u: &str) -> Vec<(String, String)> {
    u.split_once('?').map(|(_, q)| q).unwrap_or("").split('&').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.to_ascii_lowercase(), v.to_string())).collect()
}

fn parse_otpauth(u: &str) -> Option<Otp> {
    let rest = u.strip_prefix("otpauth://")?;
    let (kind, rest) = rest.split_once('/')?;
    if !kind.eq_ignore_ascii_case("totp") && !kind.eq_ignore_ascii_case("steam") {
        return None;
    }
    let label = unpct(rest.split('?').next().unwrap_or(""));
    let q = query(u);
    let get = |k: &str| q.iter().find(|(a, _)| a == k).map(|(_, v)| unpct(v)).unwrap_or_default();
    let (li, acc) = match label.split_once(':') {
        Some((a, b)) => (a.trim().to_string(), b.trim().to_string()),
        None => (String::new(), label.trim().to_string()),
    };
    let issuer = { let i = get("issuer"); if i.is_empty() { li } else { i } };
    let secret = get("secret").replace(' ', "").to_ascii_uppercase();
    b32(&secret)?;
    let steam = kind.eq_ignore_ascii_case("steam") || get("encoder").eq_ignore_ascii_case("steam");
    Some(Otp {
        secret,
        issuer,
        account: acc,
        digits: get("digits").parse().unwrap_or(6),
        period: get("period").parse().unwrap_or(30),
        algo: if steam { "STEAM".into() } else { let a = get("algorithm").to_ascii_uppercase(); if a.is_empty() { "SHA1".into() } else { a } },
    })
}

enum Pf<'a> {
    V(u64),
    B(&'a [u8]),
}

fn varint(b: &[u8], i: &mut usize) -> Option<u64> {
    let (mut x, mut s) = (0u64, 0);
    loop {
        let c = *b.get(*i)?;
        *i += 1;
        x |= ((c & 0x7f) as u64) << s;
        if c < 0x80 {
            return Some(x);
        }
        s += 7;
        if s > 63 {
            return None;
        }
    }
}

fn proto(b: &[u8]) -> Vec<(u64, Pf<'_>)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let Some(tag) = varint(b, &mut i) else { break };
        match tag & 7 {
            0 => match varint(b, &mut i) {
                Some(v) => out.push((tag >> 3, Pf::V(v))),
                None => break,
            },
            2 => {
                let Some(n) = varint(b, &mut i) else { break };
                let end = i + n as usize;
                if end > b.len() {
                    break;
                }
                out.push((tag >> 3, Pf::B(&b[i..end])));
                i = end;
            }
            1 => i += 8,
            5 => i += 4,
            _ => break,
        }
    }
    out
}

/// otpauth-migration://offline?data=… (exportação do Google Authenticator)
fn parse_migration(u: &str) -> Vec<Otp> {
    let data = query(u).into_iter().find(|(k, _)| k == "data").map(|(_, v)| unpct(&v).replace(' ', "+")).unwrap_or_default();
    let Ok(raw) = B64.decode(data.trim_end_matches('=').to_string() + &"=".repeat((4 - data.trim_end_matches('=').len() % 4) % 4)) else { return Vec::new() };
    let mut out = Vec::new();
    for (f, p) in proto(&raw) {
        let (1, Pf::B(op)) = (f, p) else { continue };
        let mut o = Otp { secret: String::new(), issuer: String::new(), account: String::new(), digits: 6, period: 30, algo: "SHA1".into() };
        let mut is_totp = true;
        for (k, x) in proto(op) {
            match (k, x) {
                (1, Pf::B(s)) => o.secret = b32_enc(s),
                (2, Pf::B(s)) => o.account = String::from_utf8_lossy(s).into(),
                (3, Pf::B(s)) => o.issuer = String::from_utf8_lossy(s).into(),
                (4, Pf::V(a)) => o.algo = match a { 2 => "SHA256", 3 => "SHA512", _ => "SHA1" }.into(),
                (5, Pf::V(d)) => o.digits = if d == 2 { 8 } else { 6 },
                (6, Pf::V(t)) => is_totp = t != 1,
                _ => {}
            }
        }
        if let Some((a, b)) = o.account.clone().split_once(':') {
            if o.issuer.is_empty() || o.issuer == a.trim() {
                o.issuer = a.trim().into();
                o.account = b.trim().into();
            }
        }
        if is_totp && !o.secret.is_empty() {
            out.push(o);
        }
    }
    out
}

/// Lê QR(s) de uma imagem em tons de cinza (w×h bytes).
fn read_qr(w: usize, h: usize, gray: &[u8]) -> Vec<String> {
    if w == 0 || h == 0 || gray.len() < w * h {
        return Vec::new();
    }
    let mut img = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| gray[y * w + x]);
    img.detect_grids().into_iter().filter_map(|g| g.decode().ok().map(|(_, s)| s)).collect()
}

// ───────────────────────────── mensagens da interface ─────────────────────────────

fn err(m: impl Into<String>) -> Value {
    json!({ "t": "vaultErr", "msg": m.into() })
}

/// Trata `vault*` (roda fora da thread da interface: PBKDF2 é lento de propósito).
pub fn handle(c: &Mutex<Cofre>, browser: &Mutex<passwords::Vault>, v: &Value) -> Vec<Value> {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let Ok(mut c) = c.lock() else { return vec![] };
    let t = s("t");
    match t.as_str() {
        "vaultState" => {}
        "vaultCreate" => {
            if let Err(e) = c.create(&s("master")) {
                return vec![err(e)];
            }
            c.trust(v["trust"].as_bool() == Some(true));
        }
        "vaultUnlock" => {
            if !c.unlock(&s("master")) {
                return vec![err("Senha mestra incorreta."), c.state()];
            }
            c.trust(v["trust"].as_bool() == Some(true));
        }
        "vaultTrust" => {
            c.trust(v["on"].as_bool() == Some(true));
            return vec![c.state()];
        }
        "vaultLock" => {
            c.trust(false);
            c.lock();
            return vec![c.state()];
        }
        "vaultMaster" => {
            return vec![match c.change_master(&s("old"), &s("new")) {
                Ok(()) => json!({ "t": "vaultOk", "msg": "Senha mestra alterada" }),
                Err(e) => err(e),
            }];
        }
        _ if !c.unlocked() => return vec![c.state()],
        "vaultList" => {}
        "vaultCodes" => return vec![c.codes()],
        "vaultSave" => match c.save_item(&v["item"]) {
            Ok(id) => {
                c.persist();
                return vec![c.list(), json!({ "t": "vaultOk", "msg": "Salvo no Cofre", "id": id })];
            }
            Err(e) => return vec![err(e)],
        },
        "vaultDelete" => {
            let id = s("id");
            c.items.retain(|i| i.id != id);
            c.persist();
        }
        "vaultFav" => {
            let id = s("id");
            if let Some(i) = c.items.iter_mut().find(|i| i.id == id) {
                i.fav = !i.fav;
            }
            c.persist();
        }
        "vaultReveal" => {
            let id = s("id");
            let f = s("field");
            let val = c.items.iter_mut().find(|i| i.id == id).map(|i| {
                if v["copy"].as_bool() == Some(true) {
                    i.used = now_ms();
                }
                match f.as_str() {
                    "secret" => i.secret.clone(),
                    "notes" => i.notes.clone(),
                    _ => i.pass.clone(),
                }
            });
            return vec![json!({ "t": "vaultReveal", "id": id, "field": f, "value": val, "copy": v["copy"] })];
        }
        "vaultImport" => {
            return match c.import(&s("text"), &s("ext")) {
                Ok((l, o)) => {
                    c.persist();
                    vec![c.list(), json!({ "t": "vaultImported", "logins": l, "otps": o })]
                }
                Err(e) => vec![err(e)],
            };
        }
        "vaultQr" => {
            let gray = B64.decode(s("gray")).unwrap_or_default();
            let found = read_qr(v["w"].as_u64().unwrap_or(0) as usize, v["h"].as_u64().unwrap_or(0) as usize, &gray);
            if found.is_empty() {
                return vec![err("Nenhum QR code encontrado na imagem.")];
            }
            return match c.import(&found.join("\n"), "") {
                Ok((l, o)) => {
                    c.persist();
                    vec![c.list(), json!({ "t": "vaultImported", "logins": l, "otps": o })]
                }
                Err(e) => vec![err(e)],
            };
        }
        "vaultFromBrowser" => {
            let ids = if v["all"].as_bool() == Some(true) { browser.lock().map(|b| b.ids()).unwrap_or_default() } else { vec![s("pid")] };
            let remove = v["remove"].as_bool() == Some(true);
            let mut n = 0;
            if let Ok(mut b) = browser.lock() {
                for id in ids {
                    if let Some((origin, url, user, pass)) = b.get(&id) {
                        if c.add_login(if url.is_empty() { &origin } else { &url }, &user, &pass, "Navegador") {
                            n += 1;
                            if remove {
                                b.remove(&id);
                            }
                        }
                    }
                }
                b.save();
            }
            c.persist();
            let bv = browser.lock().map(|b| b.view()).unwrap_or(Value::Null);
            return vec![c.list(), bv, json!({ "t": "vaultOk", "msg": format!("{n} senha{} no Cofre", if n == 1 { "" } else { "s" }) })];
        }
        "vaultExport" => return vec![if c.verify(&s("master")) { c.export() } else { err("Senha mestra incorreta.") }],
        _ => return vec![],
    }
    let st = c.state();
    if c.unlocked() {
        vec![st, c.list()]
    } else {
        vec![st]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rfc6238() {
        let s = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
        assert_eq!(totp(s, "SHA1", 8, 30, 59), "94287082");
        assert_eq!(totp(s, "SHA1", 8, 30, 1111111109), "07081804");
        assert_eq!(b32_enc(&b32(s).unwrap()), s);
        let o = parse_otpauth("otpauth://totp/ACME%20Co:john@x.com?secret=JBSWY3DPEHPK3PXP&issuer=ACME%20Co&period=30").unwrap();
        assert_eq!((o.issuer.as_str(), o.account.as_str()), ("ACME Co", "john@x.com"));
        let k = derive("x", b"salt", 10);
        assert_eq!(dec(&k, &enc(&k, b"oi")).unwrap(), b"oi");
        let mut c = Cofre { path: std::env::temp_dir().join("x.json"), hdr: None, key: Some([0; 32]), items: vec![] };
        let r = c.import(include_str!("omni-test.json"), "Teste@12345");
        assert_eq!(r.as_ref().map(|x| x.0).map_err(|e| e.clone()), Ok(1));
        assert_eq!(c.items[0].pass, "segredo");
    }

    #[test]
    fn remembers_key_until_locked() {
        let dir = std::env::temp_dir().join(format!("solas-cofre-{}", new_id(0)));
        std::fs::create_dir_all(&dir).unwrap();
        let mut c = Cofre::load(&dir);
        c.create("senha-mestra").unwrap();
        assert!(c.add_login("https://site.com/login", "caio@x.com", "s3nha", "Solas"));
        c.persist();
        assert!(!Cofre::load(&dir).unlocked());
        c.trust(true);
        let again = Cofre::load(&dir);
        assert_eq!(again.logins("https://conta.site.com")[0].pass, "s3nha");
        assert!(again.logins("https://outro.com").is_empty());
        c.change_master("senha-mestra", "outra-senha").unwrap();
        assert!(Cofre::load(&dir).unlocked());
        c.trust(false);
        c.lock();
        let mut last = Cofre::load(&dir);
        assert!(!last.unlocked() && !last.unlock("senha-mestra") && last.unlock("outra-senha"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

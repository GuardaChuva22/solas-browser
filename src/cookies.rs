//! Migração de contas logadas (cookies de sessão) de outro navegador Chromium.
//!
//! Não burla nenhuma chave: roda o **próprio navegador de origem** (o binário de verdade) sobre
//! uma cópia do perfil, com depuração remota, e pede os cookies já decriptados pelo protocolo
//! DevTools (CDP `Storage.getCookies`). Assim cobre todas as versões — inclusive os cookies novos
//! com App-Bound Encryption (`v20`), que só o próprio navegador consegue abrir. Depois os cookies
//! entram na sessão do Solas pelo `CookieManager` do WebView2 (ver `comp::CompWebView::add_cookies`).
//!
//! Mesmo PC e mesmo usuário do Windows: a chave do DPAPI e o serviço de elevação do navegador
//! continuam valendo. A cópia fica numa pasta temporária isolada e é apagada no fim.

use serde_json::Value;
use std::net::TcpStream;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Um cookie pronto para entrar no WebView2.
#[derive(Debug)]
pub struct Cookie {
    pub domain: String,
    pub name: String,
    pub value: String,
    pub path: String,
    pub secure: bool,
    pub http_only: bool,
    /// segundos desde 1970; 0 = cookie de sessão (sem validade).
    pub expires: f64,
    /// 0 = None, 1 = Lax, 2 = Strict.
    pub same_site: u8,
}

/// Executáveis candidatos de cada família (o primeiro que existir vence).
fn executable(family: &str) -> Option<PathBuf> {
    let pf = std::env::var_os("ProgramFiles").map(PathBuf::from);
    let pf86 = std::env::var_os("ProgramFiles(x86)").map(PathBuf::from);
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let rel: &[&str] = match family {
        "chrome" => &[r"Google\Chrome\Application\chrome.exe"],
        "edge" => &[r"Microsoft\Edge\Application\msedge.exe"],
        "brave" => &[r"BraveSoftware\Brave-Browser\Application\brave.exe"],
        "vivaldi" => &[r"Vivaldi\Application\vivaldi.exe"],
        _ => return None,
    };
    for r in rel {
        for base in [&pf, &pf86, &local] {
            if let Some(b) = base {
                let p = b.join(r);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Copia o mínimo para o navegador abrir e decriptar os cookies: a chave (`Local State`) e o banco
/// de cookies do perfil. Nada de cache — a cópia tem que ser rápida.
fn stage_profile(root: &Path, profile_dir: &str, tmp: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(tmp.join(profile_dir).join("Network"))?;
    let _ = std::fs::copy(root.join("Local State"), tmp.join("Local State"));
    let prof_src = root.join(profile_dir);
    let prof_dst = tmp.join(profile_dir);
    for f in ["Preferences", "Secure Preferences"] {
        let _ = std::fs::copy(prof_src.join(f), prof_dst.join(f));
    }
    // O Chromium novo guarda os cookies em `Network\Cookies`; o antigo, direto no perfil.
    let copied = copy_cookie_db(&prof_src.join("Network").join("Cookies"), &prof_dst.join("Network").join("Cookies"));
    if !copied {
        copy_cookie_db(&prof_src.join("Cookies"), &prof_dst.join("Cookies"));
    }
    Ok(())
}

/// Copia o SQLite dos cookies junto com o WAL/journal (estado consistente mesmo com o navegador
/// de origem aberto). Devolve `true` se o banco existia.
fn copy_cookie_db(src: &Path, dst: &Path) -> bool {
    if !src.is_file() {
        return false;
    }
    if std::fs::copy(src, dst).is_err() {
        return false;
    }
    for ext in ["-wal", "-journal"] {
        let s = PathBuf::from(format!("{}{}", src.display(), ext));
        if s.is_file() {
            let _ = std::fs::copy(&s, PathBuf::from(format!("{}{}", dst.display(), ext)));
        }
    }
    true
}

/// `<port>` e `/devtools/browser/<id>` do arquivo que o Chromium escreve ao abrir a porta de
/// depuração. Espera até ~20 s pelo arquivo.
fn devtools_endpoint(tmp: &Path) -> Option<(u16, String)> {
    let file = tmp.join("DevToolsActivePort");
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if let Ok(s) = std::fs::read_to_string(&file) {
            let mut lines = s.lines();
            if let (Some(port), Some(path)) = (lines.next(), lines.next()) {
                if let Ok(port) = port.trim().parse::<u16>() {
                    return Some((port, path.trim().to_string()));
                }
            }
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    None
}

/// Pede todos os cookies ao navegador pela porta de depuração (CDP, texto puro já decriptado).
fn fetch_via_cdp(port: u16, ws_path: &str) -> Result<Vec<Cookie>, String> {
    let stream = TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    stream.set_read_timeout(Some(Duration::from_secs(25))).ok();
    stream.set_write_timeout(Some(Duration::from_secs(10))).ok();
    let url = format!("ws://127.0.0.1:{port}{ws_path}");
    let (mut ws, _) = tungstenite::client::client(url.as_str(), stream).map_err(|e| e.to_string())?;
    ws.send(tungstenite::Message::Text(r#"{"id":1,"method":"Storage.getCookies"}"#.into()))
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(25);
    while Instant::now() < deadline {
        let msg = match ws.read() {
            Ok(m) => m,
            Err(e) => return Err(e.to_string()),
        };
        let tungstenite::Message::Text(t) = msg else { continue };
        let Ok(v) = serde_json::from_str::<Value>(t.as_str()) else { continue };
        if v["id"].as_i64() != Some(1) {
            continue;
        }
        if let Some(err) = v["error"]["message"].as_str() {
            return Err(err.to_string());
        }
        for c in v["result"]["cookies"].as_array().into_iter().flatten() {
            let name = c["name"].as_str().unwrap_or("");
            let domain = c["domain"].as_str().unwrap_or("");
            if name.is_empty() || domain.is_empty() {
                continue;
            }
            let session = c["session"].as_bool().unwrap_or(false);
            let exp = c["expires"].as_f64().unwrap_or(-1.0);
            out.push(Cookie {
                domain: domain.to_string(),
                name: name.to_string(),
                value: c["value"].as_str().unwrap_or("").to_string(),
                path: c["path"].as_str().unwrap_or("/").to_string(),
                secure: c["secure"].as_bool().unwrap_or(false),
                http_only: c["httpOnly"].as_bool().unwrap_or(false),
                expires: if session || exp <= 0.0 { 0.0 } else { exp },
                same_site: match c["sameSite"].as_str() {
                    Some("Strict") => 2,
                    Some("None") => 0,
                    _ => 1, // Lax é o padrão do navegador quando não vem definido
                },
            });
        }
        break;
    }
    // Pede para o navegador fechar sozinho (o kill vem depois como garantia).
    let _ = ws.send(tungstenite::Message::Text(r#"{"id":2,"method":"Browser.close"}"#.into()));
    let _ = ws.read();
    let _ = ws.close(None);
    Ok(out)
}

/// Coleta os cookies logados de um perfil Chromium. `family` é o id do `importer` (chrome/edge/brave…).
pub fn collect(family: &str, root: &Path, profile_dir: &str) -> Result<Vec<Cookie>, String> {
    let exe = executable(family).ok_or("Navegador de origem não encontrado para abrir a sessão.")?;
    let dir = if profile_dir.is_empty() { "Default" } else { profile_dir };
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("solas-cookies-{stamp}"));
    stage_profile(root, dir, &tmp).map_err(|e| format!("Falha ao preparar a cópia do perfil: {e}"))?;

    let mut child = Command::new(&exe)
        .creation_flags(CREATE_NO_WINDOW)
        .arg(format!("--user-data-dir={}", tmp.display()))
        .arg(format!("--profile-directory={dir}"))
        .args([
            "--headless=new",
            "--remote-debugging-port=0",
            "--remote-allow-origins=*",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-sync",
            "--disable-extensions",
            "--disable-background-networking",
            "--disable-component-update",
            "--disable-gpu",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Não deu para abrir o navegador de origem: {e}"))?;

    let result = match devtools_endpoint(&tmp) {
        Some((port, ws_path)) => fetch_via_cdp(port, &ws_path),
        None => Err("O navegador de origem não abriu a sessão de depuração a tempo.".into()),
    };

    // Garante que o processo morra e limpa a cópia.
    std::thread::sleep(Duration::from_millis(200));
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&tmp);
    result
}

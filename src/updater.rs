//! Auto-atualização do Solas a partir das releases do GitHub.
//!
//! Suave e robusto, sem instalar nada: em segundo plano o Solas consulta a release mais nova,
//! baixa o pacote certo (o `.zip` quando o `avora-bridge.exe` está ao lado, senão o `solas.exe`
//! avulso), confere o **SHA-256** publicado e deixa os arquivos novos prontos numa pasta de
//! preparo ao lado do executável. A troca em si acontece **ao sair** do app (o executável em uso
//! não pode ser sobrescrito, mas pode ser renomeado): na próxima abertura já roda a versão nova.
//! Quem quiser aplicar na hora clica em "Reiniciar agora".
//!
//! Só funciona quando o Solas foi extraído numa pasta com permissão de escrita (o padrão do
//! pacote portátil). Se algo falhar — rede, checksum, permissão — o app segue rodando normal.

use serde_json::Value;
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const REPO: &str = "GuardaChuva22/solas-browser";
const UA: &str = concat!("Solas/", env!("CARGO_PKG_VERSION"));
const NO_WINDOW: u32 = 0x0800_0000;
/// Marca que a pasta de preparo tem uma atualização pronta (guarda a versão).
const READY: &str = "ready";

pub struct Update {
    pub version: String,
    /// asset a baixar: o `.zip` do pacote ou o `solas.exe` avulso.
    url: String,
    sha: String,
    /// `true` quando o alvo é o `.zip` (precisa descompactar).
    is_zip: bool,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(60))
        .user_agent(UA)
        .build()
}

/// "1.2.3" → (1, 2, 3), tolerante a prefixo "v" e a lixo no fim.
fn parse_ver(s: &str) -> (u32, u32, u32) {
    let s = s.trim().trim_start_matches(['v', 'V']);
    let mut it = s.split(['.', '-', '+', ' ']).map(|x| x.chars().take_while(|c| c.is_ascii_digit()).collect::<String>());
    let mut next = || it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    (next(), next(), next())
}

/// A release nova é mais recente que a versão em execução?
pub fn is_newer(latest: &str, current: &str) -> bool {
    parse_ver(latest) > parse_ver(current)
}

/// Pasta onde o executável está rodando (onde a troca acontece).
fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(|p| p.to_path_buf())
}

fn stage_dir() -> Option<PathBuf> {
    exe_dir().map(|d| d.join(".solas-update"))
}

/// Consulta a release mais nova. `Ok(None)` = já está atualizado (ou sem pacote compatível).
pub fn check() -> Result<Option<Update>, String> {
    let r = agent().get(&format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?;
    let v: Value = serde_json::from_str(&r.into_string().map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let tag = v["tag_name"].as_str().unwrap_or("");
    if tag.is_empty() || v["draft"].as_bool() == Some(true) || v["prerelease"].as_bool() == Some(true) {
        return Ok(None);
    }
    if !is_newer(tag, env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let assets = v["assets"].as_array().cloned().unwrap_or_default();
    // Com o avora-bridge.exe ao lado, atualiza os dois pelo .zip; senão, só o solas.exe.
    let want_zip = exe_dir().map(|d| d.join("avora-bridge.exe").exists()).unwrap_or(false);
    let pick = |is_zip: bool| {
        assets.iter().find(|a| {
            let n = a["name"].as_str().unwrap_or("").to_ascii_lowercase();
            if is_zip { n.ends_with(".zip") && n.contains("windows") } else { n == "solas.exe" }
        })
    };
    let (asset, is_zip) = match pick(want_zip).or_else(|| pick(!want_zip)) {
        Some(a) => (a, a["name"].as_str().unwrap_or("").to_ascii_lowercase().ends_with(".zip")),
        None => return Ok(None),
    };
    let sha = asset["digest"].as_str().unwrap_or("").strip_prefix("sha256:").map(|s| s.to_ascii_lowercase());
    let Some(sha) = sha else {
        return Err("a release nova não publicou o checksum; por segurança não foi baixada".into());
    };
    Ok(Some(Update {
        version: tag.trim_start_matches(['v', 'V']).to_string(),
        url: asset["browser_download_url"].as_str().unwrap_or("").to_string(),
        sha,
        is_zip,
    }))
}

fn download(url: &str, dest: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let r = agent().get(url).call().map_err(|e| e.to_string())?;
    let mut rd = r.into_reader();
    let mut f = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut hs = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = rd.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        hs.update(&buf[..n]);
    }
    Ok(hs.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn unzip(zip: &Path, to: &Path) -> bool {
    let _ = std::fs::create_dir_all(to);
    if Command::new("tar").arg("-xf").arg(zip).arg("-C").arg(to).creation_flags(NO_WINDOW).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()) {
        return true;
    }
    Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!("Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force", zip.display(), to.display()))
        .creation_flags(NO_WINDOW)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_file(&p, name) {
                return Some(f);
            }
        } else if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            return Some(p);
        }
    }
    None
}

/// Baixa e verifica a atualização, deixando `solas.exe` (e `avora-bridge.exe`, se vier no .zip)
/// prontos em `.solas-update`. Não troca nada ainda. Devolve a pasta de preparo.
pub fn download_and_stage(u: &Update) -> Result<PathBuf, String> {
    let stage = stage_dir().ok_or("não foi possível localizar a pasta do app")?;
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| format!("sem permissão de escrita na pasta do app: {e}"))?;

    let dl = stage.join(if u.is_zip { "pkg.zip" } else { "solas.exe" });
    let sha = download(&u.url, &dl)?;
    if sha != u.sha {
        let _ = std::fs::remove_dir_all(&stage);
        return Err("o download não bateu com o checksum publicado; descartado".into());
    }
    if u.is_zip {
        let raw = stage.join("raw");
        if !unzip(&dl, &raw) {
            let _ = std::fs::remove_dir_all(&stage);
            return Err("falha ao descompactar o pacote".into());
        }
        for name in ["solas.exe", "avora-bridge.exe"] {
            if let Some(src) = find_file(&raw, name) {
                std::fs::copy(&src, stage.join(name)).map_err(|e| e.to_string())?;
            }
        }
        let _ = std::fs::remove_file(&dl);
        let _ = std::fs::remove_dir_all(&raw);
    }
    if !stage.join("solas.exe").is_file() {
        let _ = std::fs::remove_dir_all(&stage);
        return Err("o pacote não trouxe o solas.exe".into());
    }
    std::fs::write(stage.join(READY), u.version.as_bytes()).map_err(|e| e.to_string())?;
    Ok(stage)
}

/// Se já existe uma atualização preparada (desta ou de uma sessão anterior), devolve a pasta.
pub fn staged() -> Option<PathBuf> {
    let s = stage_dir()?;
    (s.join(READY).is_file() && s.join("solas.exe").is_file()).then_some(s)
}

/// A versão guardada na pasta de preparo (para o aviso na tela).
pub fn staged_version(stage: &Path) -> String {
    std::fs::read_to_string(stage.join(READY)).unwrap_or_default().trim().to_string()
}

/// Apaga restos de uma troca anterior (`*.exe.old`). Chamar no boot.
pub fn clean_old() {
    if let Some(dir) = exe_dir() {
        for name in ["solas.exe.old", "avora-bridge.exe.old"] {
            let _ = std::fs::remove_file(dir.join(name));
        }
    }
}

/// Troca os arquivos pelos da pasta de preparo. O executável em uso é renomeado para `.old`
/// (permitido no Windows) e some no próximo boot via [`clean_old`]. Com `relaunch`, agenda a
/// abertura da versão nova logo após este processo fechar (evitando a trava de instância única).
pub fn apply(stage: &Path, relaunch: bool) -> Result<(), String> {
    let dir = exe_dir().ok_or("pasta do app não encontrada")?;
    for name in ["solas.exe", "avora-bridge.exe"] {
        let src = stage.join(name);
        if !src.is_file() {
            continue;
        }
        let cur = dir.join(name);
        if cur.exists() {
            let old = dir.join(format!("{name}.old"));
            let _ = std::fs::remove_file(&old);
            std::fs::rename(&cur, &old).map_err(|e| format!("não deu para substituir {name}: {e}"))?;
        }
        // Mesma pasta: rename é atômico; copy é o plano B entre volumes.
        if std::fs::rename(&src, &cur).is_err() {
            std::fs::copy(&src, &cur).map_err(|e| e.to_string())?;
        }
    }
    let _ = std::fs::remove_dir_all(stage);
    if relaunch {
        let exe = dir.join("solas.exe");
        // Espera ESTE processo encerrar (soltando a trava de instância única) e só então abre a
        // versão nova — sem corrida de tempo.
        let script = format!(
            "Wait-Process -Id {} -ErrorAction SilentlyContinue; Start-Process -FilePath '{}'",
            std::process::id(),
            exe.display().to_string().replace('\'', "''"),
        );
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(NO_WINDOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
    Ok(())
}

//! Bloqueio de anúncios: o uBlock Origin de verdade, carregado como extensão do WebView2.
//!
//! - Baixa a última versão do uBO (build chromium) do GitHub e extrai em `shield/ubo`.
//! - Confere atualização a cada 3 dias; a troca é atômica (pasta nova → rename).
//! - A instalação no perfil é feita na thread da interface (`AddBrowserExtension`).

use serde_json::Value;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

const API: &str = "https://api.github.com/repos/gorhill/uBlock/releases/latest";
/// uBO Lite (MV3): usado só se o runtime recusar o uBO clássico (MV2).
const API_LITE: &str = "https://api.github.com/repos/uBlockOrigin/uBOL-home/releases/latest";
const MV2_FAILED: &str = "mv2.failed";

/// Marca que o runtime recusou o MV2; a próxima chamada de `start` usa o uBO Lite.
pub fn mark_mv2_failed(dir: &std::path::Path) {
    let _ = std::fs::write(dir.join(MV2_FAILED), "1");
}
const MAX_AGE: Duration = Duration::from_secs(3 * 24 * 3600);
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Em segundo plano: garante o uBO no disco e chama `on_ready(pasta, atualizado)`.
pub fn start(dir: PathBuf, on_ready: impl Fn(PathBuf, bool) + Send + 'static) {
    let _ = std::thread::Builder::new().name("solas-ubo".into()).spawn(move || {
        let _ = std::fs::create_dir_all(&dir);
        // Restos do motor antigo (adblock-rust).
        for f in ["engine_v2.dat", "engine.dat"] {
            let _ = std::fs::remove_file(dir.join(f));
        }
        let lite = dir.join(MV2_FAILED).is_file();
        let name = if lite { "ubol" } else { "ubo" };
        let target = dir.join(name);
        let have = target.join("manifest.json").is_file();
        let ver_file = dir.join(format!("{name}.version"));
        let fresh = std::fs::metadata(&ver_file)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| SystemTime::now().duration_since(t).ok())
            .map(|a| a < MAX_AGE)
            .unwrap_or(false);
        if have && fresh {
            on_ready(target, false);
            return;
        }
        match update(&dir, name, if lite { API_LITE } else { API }, &ver_file) {
            Ok(changed) if target.join("manifest.json").is_file() => on_ready(target, changed),
            _ if have => on_ready(target, false),
            Err(e) => eprintln!("uBlock: {e}"),
            _ => {}
        }
    });
}

/// Baixa e extrai a última versão se for diferente da instalada. Devolve `true` se trocou.
fn update(dir: &Path, name: &str, api: &str, ver_file: &Path) -> Result<bool, String> {
    let rel: Value = ureq::get(api)
        .set("User-Agent", "Solas")
        .timeout(Duration::from_secs(20))
        .call()
        .map_err(|e| e.to_string())?
        .into_string()
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or("resposta inválida do GitHub")?;
    let tag = rel["tag_name"].as_str().unwrap_or_default().to_string();
    let cur = std::fs::read_to_string(ver_file).unwrap_or_default();
    if !tag.is_empty() && cur.trim() == tag && dir.join(name).join("manifest.json").is_file() {
        let _ = std::fs::write(ver_file, &tag); // renova a data
        return Ok(false);
    }
    let url = rel["assets"]
        .as_array()
        .and_then(|a| {
            a.iter()
                .filter_map(|x| x["browser_download_url"].as_str())
                .find(|u| u.ends_with(".chromium.zip") || u.ends_with(".chromium.mv3.zip"))
        })
        .ok_or("release sem build chromium")?
        .to_string();
    let mut bytes = Vec::new();
    ureq::get(&url)
        .set("User-Agent", "Solas")
        .timeout(Duration::from_secs(120))
        .call()
        .map_err(|e| e.to_string())?
        .into_reader()
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    let zip = dir.join("ubo.zip");
    let tmp = dir.join("ubo.new");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    std::fs::write(&zip, &bytes).map_err(|e| e.to_string())?;
    let tar = std::env::var("SystemRoot").map(|r| format!(r"{r}\System32\tar.exe")).unwrap_or_else(|_| "tar".into());
    let ok = Command::new(tar)
        .arg("-xf")
        .arg(&zip)
        .arg("-C")
        .arg(&tmp)
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let _ = std::fs::remove_file(&zip);
    if !ok {
        return Err("falha ao extrair".into());
    }
    // O zip traz uma pasta raiz (uBlock0.chromium); acha onde está o manifest.
    let root = if tmp.join("manifest.json").is_file() {
        tmp.clone()
    } else {
        std::fs::read_dir(&tmp)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .find(|p| p.join("manifest.json").is_file())
            .ok_or("manifest não encontrado")?
    };
    let target = dir.join(name);
    let old = dir.join(format!("{name}.old"));
    let _ = std::fs::remove_dir_all(&old);
    if target.exists() {
        std::fs::rename(&target, &old).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&root, &target).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&old);
    let _ = std::fs::remove_dir_all(&tmp);
    let _ = std::fs::write(ver_file, &tag);
    Ok(true)
}

use std::io::Read as _;

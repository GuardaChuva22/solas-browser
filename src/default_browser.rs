//! Integração do Solas com os aplicativos padrão do usuário atual.
use std::{fs, path::Path};
use windows::core::{HSTRING, PCWSTR, PWSTR};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;

const CLIENT: &str = r"Software\Clients\StartMenuInternet\Solas";
const PROGID: &str = "SolasHTML";

fn set(path: &str, name: &str, value: &str) -> windows::core::Result<()> {
    let wide: Vec<u16> = value.encode_utf16().chain([0]).collect();
    unsafe {
        let mut key = HKEY::default();
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(path),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
        .ok()?;
        let bytes = std::slice::from_raw_parts(wide.as_ptr().cast(), wide.len() * 2);
        let result = RegSetValueExW(key, &HSTRING::from(name), None, REG_SZ, Some(bytes));
        let _ = RegCloseKey(key);
        result.ok()
    }
}

// O Windows decide as associações. Aqui só anunciamos o aplicativo.
pub fn register() -> windows::core::Result<()> {
    let exe = std::env::current_exe().map_err(|_| windows::core::Error::from_thread())?;
    let quoted = format!(r#""{}""#, exe.display());
    let icon = format!("{quoted},0");
    let caps = format!(r"{CLIENT}\Capabilities");
    let class = format!(r"Software\Classes\{PROGID}");
    set(&class, "", "Documento HTML do Solas")?;
    set(&class, "URL Protocol", "")?;
    set(&format!(r"{class}\DefaultIcon"), "", &icon)?;
    set(
        &format!(r"{class}\shell\open\command"),
        "",
        &format!(r#"{quoted} --open "%1""#),
    )?;
    set(CLIENT, "", "Solas")?;
    set(&format!(r"{CLIENT}\DefaultIcon"), "", &icon)?;
    set(&format!(r"{CLIENT}\shell\open\command"), "", &quoted)?;
    set(&caps, "ApplicationName", "Solas")?;
    set(
        &caps,
        "ApplicationDescription",
        "Navegador Solas para links da web e páginas HTML.",
    )?;
    set(&caps, "ApplicationIcon", &icon)?;
    set(&format!(r"{caps}\Startmenu"), "StartMenuInternet", "Solas")?;
    for protocol in ["http", "https"] {
        set(&format!(r"{caps}\URLAssociations"), protocol, PROGID)?;
    }
    for ext in [".htm", ".html"] {
        set(&format!(r"{caps}\FileAssociations"), ext, PROGID)?;
    }
    set(r"Software\RegisteredApplications", "Solas", &caps)?;
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    Ok(())
}

pub fn is_default() -> bool {
    ["http", "https"].iter().all(|protocol| {
        let mut buf = [0u16; 256];
        let mut len = buf.len() as u32;
        (unsafe {
            AssocQueryStringW(
                ASSOCF_IS_PROTOCOL,
                ASSOCSTR_PROGID,
                &HSTRING::from(*protocol),
                PCWSTR::null(),
                Some(PWSTR(buf.as_mut_ptr())),
                &mut len,
            )
            .is_ok()
        }) && String::from_utf16_lossy(
            &buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())],
        )
        .eq_ignore_ascii_case(PROGID)
    })
}

fn target(raw: &str) -> Option<String> {
    if raw.chars().any(char::is_control) {
        return None;
    }
    let path = Path::new(raw);
    if path.is_absolute() {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        if ext == "torrent" && !raw.starts_with(['\\', '/']) && path.is_file() {
            return Some(raw.into());
        }
        if !matches!(ext.as_str(), "html" | "htm")
            || raw.starts_with(['\\', '/'])
            || !path.is_file()
        {
            return None;
        }
        return url::Url::from_file_path(path).ok().map(Into::into);
    }
    if crate::torrents::is_magnet(raw) {
        return Some(raw.into());
    }
    let url = url::Url::parse(raw).ok()?;
    (matches!(url.scheme(), "http" | "https") && url.has_host()).then(|| url.into())
}

const TORRENT: &str = "SolasTorrent";
const MAGNET_CMD: &str = r"Software\Classes\magnet\shell\open\command";

fn read(path: &str) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut len = std::mem::size_of_val(&buf) as u32;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(path), PCWSTR::null(), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut len)) }.ok().ok()?;
    Some(String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())]))
}

/// Links magnet e arquivos .torrent abrem no Solas (só para este usuário, só quando ele pede).
pub fn register_torrents() -> windows::core::Result<()> {
    let exe = std::env::current_exe().map_err(|_| windows::core::Error::from_thread())?;
    let quoted = format!(r#""{}""#, exe.display());
    let (icon, open) = (format!("{quoted},0"), format!(r#"{quoted} --open "%1""#));
    // Guarda quem cuidava dos .torrent, para devolver se a pessoa desligar.
    let before = read(r"Software\Classes\.torrent").filter(|p| p != TORRENT).unwrap_or_default();
    let class = format!(r"Software\Classes\{TORRENT}");
    set(&class, "", "Arquivo torrent")?;
    if !before.is_empty() {
        set(&format!(r"{class}\Antes"), "", &before)?;
    }
    if let Some(m) = read(MAGNET_CMD).filter(|m| !m.eq_ignore_ascii_case(&open)) {
        set(&format!(r"{class}\AntesMagnet"), "", &m)?;
    }
    set(&format!(r"{class}\DefaultIcon"), "", &icon)?;
    set(&format!(r"{class}\shell\open\command"), "", &open)?;
    set(r"Software\Classes\.torrent", "", TORRENT)?;
    set(r"Software\Classes\magnet", "", "Link magnet")?;
    set(r"Software\Classes\magnet", "URL Protocol", "")?;
    set(MAGNET_CMD, "", &open)?;
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    Ok(())
}

pub fn unregister_torrents() -> windows::core::Result<()> {
    let class = format!(r"Software\Classes\{TORRENT}");
    set(r"Software\Classes\.torrent", "", &read(&format!(r"{class}\Antes")).unwrap_or_default())?;
    match read(&format!(r"{class}\AntesMagnet")) {
        Some(cmd) => set(MAGNET_CMD, "", &cmd)?,
        None => unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(r"Software\Classes\magnet")) }.ok()?,
    }
    let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(class)) };
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    Ok(())
}

pub fn torrents_ours() -> bool {
    let exe = std::env::current_exe().map(|e| e.display().to_string().to_lowercase()).unwrap_or_default();
    !exe.is_empty() && read(MAGNET_CMD).is_some_and(|c| c.to_lowercase().contains(&exe)) && read(r"Software\Classes\.torrent").as_deref() == Some(TORRENT)
}

// A publicação por rename evita ler um link parcial em lançamentos simultâneos.
pub fn enqueue(data: &Path, raw: &str) -> std::io::Result<()> {
    if target(raw).is_none() {
        return Ok(());
    }
    let dir = data.join("open-links");
    fs::create_dir_all(&dir)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let tmp = dir.join(format!("{}-{}.tmp", now.as_nanos(), std::process::id()));
    fs::write(&tmp, raw)?;
    fs::rename(&tmp, tmp.with_extension("link"))
}

pub fn drain(data: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(data.join("open-links")) else {
        return vec![];
    };
    let mut files: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "link"))
        .collect();
    files.sort();
    files
        .into_iter()
        .filter_map(|path| {
            let raw = fs::read_to_string(&path).ok()?;
            fs::remove_file(path).ok()?;
            target(&raw)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_only_web_and_html() {
        let dir = std::env::temp_dir().join(format!("solas-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let page = dir.join("página #1.HTML");
        fs::write(&page, "").unwrap();
        let tor = dir.join("a.torrent");
        fs::write(&tor, "").unwrap();
        for raw in [
            "javascript:alert(1)",
            "file:///C:/secret",
            "--tray",
            "data:text/html,abc",
            "https://",
            "https://example.org/\n",
            "magnet:x",
            "magnet:?xt=a\nb",
            "C:/nao-existe.torrent",
        ] {
            assert!(target(raw).is_none());
        }
        for raw in [
            "https://example.org/a?x=1&y=2#b",
            "http://example.com",
            page.to_str().unwrap(),
            tor.to_str().unwrap(),
            "magnet:?xt=urn:btih:cab507494d02ebb1178b38f2e9d7be299c86b862",
        ] {
            enqueue(&dir, raw).unwrap();
        }
        let urls = drain(&dir);
        assert_eq!(urls[0], "https://example.org/a?x=1&y=2#b");
        assert_eq!(urls[1], "http://example.com/");
        assert!(urls[2].ends_with("p%C3%A1gina%20%231.HTML"));
        assert!(drain(&dir).is_empty());
        assert_eq!(urls[3], tor.to_str().unwrap());
        assert!(urls[4].starts_with("magnet:?"));
        fs::remove_file(tor).unwrap();
        fs::remove_file(page).unwrap();
        fs::remove_dir(dir.join("open-links")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}

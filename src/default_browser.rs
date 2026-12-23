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
        let ext = path.extension()?.to_str()?;
        if !matches!(ext.to_ascii_lowercase().as_str(), "html" | "htm")
            || raw.starts_with(['\\', '/'])
            || !path.is_file()
        {
            return None;
        }
        return url::Url::from_file_path(path).ok().map(Into::into);
    }
    let url = url::Url::parse(raw).ok()?;
    (matches!(url.scheme(), "http" | "https") && url.has_host()).then(|| url.into())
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
        for raw in [
            "javascript:alert(1)",
            "file:///C:/secret",
            "--tray",
            "data:text/html,abc",
            "https://",
            "https://example.org/\n",
        ] {
            assert!(target(raw).is_none());
        }
        for raw in [
            "https://example.org/a?x=1&y=2#b",
            "http://example.com",
            page.to_str().unwrap(),
        ] {
            enqueue(&dir, raw).unwrap();
        }
        let urls = drain(&dir);
        assert_eq!(urls[0], "https://example.org/a?x=1&y=2#b");
        assert_eq!(urls[1], "http://example.com/");
        assert!(urls[2].ends_with("p%C3%A1gina%20%231.HTML"));
        assert!(drain(&dir).is_empty());
        fs::remove_file(page).unwrap();
        fs::remove_dir(dir.join("open-links")).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}

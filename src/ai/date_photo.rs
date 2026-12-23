//! Cópia local das fotos das fichas de contato (bloco `solas-date`, ui/ai-date.js).
//!
//! Links de foto de Tinder e Instagram são assinados e expiram. Na primeira vez que a ficha aparece,
//! a foto vai para `<ai>/files/date-photos/<hash>.<ext>`; daí em diante o card usa a cópia.

use sha2::{Digest, Sha256};
use std::io::Read;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;

const MAX_BYTES: u64 = 12 * 1024 * 1024;
const EXTS: &[&str] = &["jpg", "png", "webp", "gif", "avif"];

/// CDNs em que a query é só a assinatura: a mesma foto com assinatura nova reaproveita a cópia.
const SIGNED_CDNS: &[&str] = &["gotinder.com", "cdninstagram.com", "fbcdn.net", "whatsapp.net"];

fn key(url: &url::Url) -> String {
    let host = url.host_str().unwrap_or("");
    let signed = SIGNED_CDNS.iter().any(|d| host == *d || host.strip_suffix(d).is_some_and(|p| p.ends_with('.')));
    let mut u = url.clone();
    u.set_fragment(None);
    if signed {
        u.set_query(None);
    }
    Sha256::digest(u.as_str().as_bytes()).iter().take(16).map(|b| format!("{b:02x}")).collect()
}

fn image_ext(b: &[u8]) -> Option<&'static str> {
    match b {
        [0xFF, 0xD8, 0xFF, ..] => Some("jpg"),
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        _ if b.len() > 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" => Some("webp"),
        _ if b.len() > 12 && &b[4..8] == b"ftyp" && matches!(&b[8..12], b"avif" | b"avis") => Some("avif"),
        _ => None,
    }
}

fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            !(ip.is_loopback()
                || ip.is_private()
                || ip.is_link_local()
                || a == 0
                || a >= 224
                || (a == 100 && (64..128).contains(&b)))
        }
        IpAddr::V6(ip) => match ip.to_ipv4_mapped() {
            Some(v4) => is_public(IpAddr::V4(v4)),
            None => ip.segments()[0] & 0xe000 == 0x2000,
        },
    }
}

/// Só endereços públicos, inclusive depois de redirecionamento: a ficha pode ter vindo de texto de terceiros.
fn resolve_public(netloc: &str) -> std::io::Result<Vec<SocketAddr>> {
    let v: Vec<_> = netloc.to_socket_addrs()?.filter(|a| is_public(a.ip())).collect();
    if v.is_empty() {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "endereço não permitido"));
    }
    Ok(v)
}

/// Caminho da cópia local, baixando se ainda não houver. `None` = link expirado, bloqueado ou que não é imagem.
pub fn fetch(base_dir: &Path, raw: &str) -> Option<PathBuf> {
    let url = url::Url::parse(raw).ok().filter(|u| u.scheme() == "https")?;
    let dir = base_dir.join("files").join("date-photos");
    let name = key(&url);
    if let Some(p) = EXTS.iter().map(|e| dir.join(format!("{name}.{e}"))).find(|p| p.is_file()) {
        return Some(p);
    }
    let agent = ureq::AgentBuilder::new()
        .https_only(true)
        .redirects(3)
        .resolver(resolve_public)
        .timeout(Duration::from_secs(20))
        .build();
    let mut body = Vec::new();
    agent
        .get(url.as_str())
        .set("Accept", "image/avif,image/webp,image/*")
        .call()
        .ok()?
        .into_reader()
        .take(MAX_BYTES + 1)
        .read_to_end(&mut body)
        .ok()?;
    if body.len() as u64 > MAX_BYTES {
        return None;
    }
    let path = dir.join(format!("{name}.{}", image_ext(&body)?));
    std::fs::create_dir_all(&dir).ok()?;
    // grava ao lado e renomeia: nunca deixa uma foto pela metade como cópia válida
    let tmp = dir.join(format!("{name}.{:?}.tmp", std::thread::current().id()));
    std::fs::write(&tmp, &body).ok()?;
    if std::fs::rename(&tmp, &path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    path.is_file().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn k(u: &str) -> String {
        key(&url::Url::parse(u).unwrap())
    }

    #[test]
    fn assinatura_nova_reaproveita_a_copia() {
        assert_eq!(k("https://images-ssl.gotinder.com/u/a.webp?Signature=1"), k("https://images-ssl.gotinder.com/u/a.webp?Signature=2"));
        assert_ne!(k("https://images-ssl.gotinder.com/u/a.webp"), k("https://images-ssl.gotinder.com/u/b.webp"));
        assert_ne!(k("https://site.com/f?id=1"), k("https://site.com/f?id=2"));
        assert_ne!(k("https://naogotinder.com/f?id=1"), k("https://naogotinder.com/f?id=2"));
    }

    #[test]
    fn so_imagem_e_endereco_publico() {
        assert_eq!(image_ext(b"\xFF\xD8\xFF\xE0"), Some("jpg"));
        assert_eq!(image_ext(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(image_ext(b"<html>expirou</html>"), None);
        for ip in ["127.0.0.1", "192.168.0.1", "169.254.169.254", "::1", "::ffff:10.0.0.1", "fd00::1"] {
            assert!(!is_public(ip.parse().unwrap()), "{ip}");
        }
        assert!(is_public("8.8.8.8".parse().unwrap()));
        let tmp = std::env::temp_dir();
        assert!(fetch(&tmp, "http://site.com/a.jpg").is_none());
        assert!(fetch(&tmp, "https://127.0.0.1/a.jpg").is_none());
    }

    #[test]
    #[ignore = "usa a rede"]
    fn baixa_e_reaproveita() {
        let dir = std::env::temp_dir().join(format!("solas-date-photo-{}", std::process::id()));
        let p = fetch(&dir, "https://www.google.com/images/branding/googlelogo/1x/googlelogo_color_272x92dp.png").unwrap();
        assert_eq!(p.extension().unwrap(), "png");
        assert_eq!(std::fs::read_dir(p.parent().unwrap()).unwrap().count(), 1);
        assert!(fetch(&dir, "https://www.google.com/").is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}

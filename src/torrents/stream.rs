//! Servidor local que toca um arquivo do torrent enquanto ele baixa.
//!
//! Só escuta em 127.0.0.1 e só responde a quem tem a chave sorteada nesta execução. Quando o
//! player pula para um ponto, o motor passa a buscar primeiro as peças de lá.

use super::Torrents;
use anyhow::{anyhow, Result};
use std::io::SeekFrom;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub struct Server {
    port: u16,
    token: String,
}

pub fn mime(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "mp4" | "m4v" => "video/mp4",
        // O Chromium toca Matroska quando os codecs são dele; com outro tipo ele nem tenta.
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "avi" => "video/x-msvideo",
        "ts" | "m2ts" => "video/mp2t",
        "ogv" => "video/ogg",
        "mp3" => "audio/mpeg",
        "m4a" | "m4b" => "audio/mp4",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "ogg" | "opus" | "oga" => "audio/ogg",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    }
}

/// `bytes=a-b`, `bytes=a-` ou `bytes=-n`. `Err` = pediu fora do arquivo.
pub fn range(h: Option<&str>, len: u64) -> std::result::Result<Option<(u64, u64)>, ()> {
    let Some(spec) = h.and_then(|h| h.trim().strip_prefix("bytes=")) else { return Ok(None) };
    // Vários trechos de uma vez: o padrão permite responder com o arquivo inteiro.
    if spec.contains(',') {
        return Ok(None);
    }
    let Some((a, b)) = spec.split_once('-') else { return Ok(None) };
    let (a, b) = (a.trim(), b.trim());
    if len == 0 {
        return Err(());
    }
    let r = if a.is_empty() {
        let n: u64 = b.parse().map_err(|_| ())?;
        if n == 0 {
            return Err(());
        }
        (len.saturating_sub(n), len - 1)
    } else {
        let start: u64 = a.parse().map_err(|_| ())?;
        let end = if b.is_empty() { len - 1 } else { b.parse::<u64>().map_err(|_| ())?.min(len - 1) };
        (start, end)
    };
    if r.0 > r.1 || r.0 >= len { Err(()) } else { Ok(Some(r)) }
}

fn random() -> String {
    use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
    let mut b = [0u8; 20];
    // Sem sorteio não há servidor: a chave é o que separa o Solas de uma página qualquer.
    if unsafe { BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_err() {
        return String::new();
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl Server {
    pub async fn start(app: Arc<Torrents>) -> Result<Self> {
        let token = random();
        if token.is_empty() {
            return Err(anyhow!("O Windows não gerou uma chave para o player."));
        }
        let l = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = l.local_addr()?.port();
        let t = token.clone();
        tokio::spawn(async move {
            loop {
                match l.accept().await {
                    Ok((s, _)) => {
                        let (app, t) = (app.clone(), t.clone());
                        tokio::spawn(async move {
                            let _ = serve(app, s, &t).await;
                        });
                    }
                    Err(_) => tokio::time::sleep(Duration::from_millis(200)).await,
                }
            }
        });
        Ok(Self { port, token })
    }

    pub fn url(&self, hash: &str, file: usize, name: &str) -> String {
        let n: String = url::form_urlencoded::byte_serialize(name.as_bytes()).collect::<String>().replace('+', "%20");
        format!("http://127.0.0.1:{}/{}/{hash}/{file}/{n}", self.port, self.token)
    }
}

async fn head(s: &mut TcpStream) -> Result<String> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    loop {
        let n = tokio::time::timeout(Duration::from_secs(15), s.read(&mut chunk)).await??;
        if n == 0 {
            return Err(anyhow!("fechou"));
        }
        buf.extend_from_slice(&chunk[..n]);
        if buf.windows(4).any(|w| w == b"\r\n\r\n") {
            return Ok(String::from_utf8_lossy(&buf).into_owned());
        }
        if buf.len() > 16 << 10 {
            return Err(anyhow!("cabeçalho enorme"));
        }
    }
}

async fn refuse(s: &mut TcpStream, code: &str, extra: &str) -> Result<()> {
    s.write_all(format!("HTTP/1.1 {code}\r\nContent-Length: 0\r\nConnection: close\r\n{extra}\r\n").as_bytes()).await?;
    Ok(())
}

async fn serve(app: Arc<Torrents>, mut s: TcpStream, token: &str) -> Result<()> {
    let head = head(&mut s).await?;
    let mut lines = head.lines();
    let mut first = lines.next().unwrap_or("").split(' ');
    let (method, path) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    let want = lines.filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case("range")).map(|(_, v)| v.trim().to_string());
    if method != "GET" && method != "HEAD" {
        return refuse(&mut s, "405 Method Not Allowed", "").await;
    }
    let mut parts = path.trim_start_matches('/').splitn(4, '/');
    if parts.next() != Some(token) {
        return refuse(&mut s, "404 Not Found", "").await;
    }
    let (hash, file, name) = (parts.next().unwrap_or(""), parts.next().and_then(|n| n.parse::<usize>().ok()), parts.next().unwrap_or(""));
    let session = app.session().await?;
    let (Ok(h), Some(file)) = (Torrents::find(&session, hash), file) else {
        return refuse(&mut s, "404 Not Found", "").await;
    };
    let mut f = match h.stream(file).await {
        Ok(f) => f,
        Err(_) => return refuse(&mut s, "404 Not Found", "").await,
    };
    let len = f.len();
    let (a, b, partial) = match range(want.as_deref(), len) {
        Ok(Some((a, b))) => (a, b, true),
        Ok(None) => (0, len.saturating_sub(1), false),
        Err(()) => return refuse(&mut s, "416 Range Not Satisfiable", &format!("Content-Range: bytes */{len}\r\n")).await,
    };
    let size = if len == 0 { 0 } else { b - a + 1 };
    let mut h = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {size}\r\nAccept-Ranges: bytes\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n",
        if partial { "206 Partial Content" } else { "200 OK" },
        mime(name),
    );
    if partial {
        h += &format!("Content-Range: bytes {a}-{b}/{len}\r\n");
    }
    s.write_all((h + "\r\n").as_bytes()).await?;
    if method == "HEAD" || size == 0 {
        return Ok(());
    }
    f.seek(SeekFrom::Start(a)).await?;
    let mut left = size;
    let mut buf = vec![0u8; 128 << 10];
    let (mut rd, mut wr) = s.split();
    let mut probe = [0u8; 1];
    while left > 0 {
        let n = (left as usize).min(buf.len());
        // A peça pode demorar: se o player desistir, solta o lugar na fila do motor.
        let got = tokio::select! {
            r = f.read(&mut buf[..n]) => r?,
            r = rd.read(&mut probe) => match r { Ok(0) | Err(_) => return Ok(()), Ok(_) => continue },
        };
        if got == 0 {
            break;
        }
        wr.write_all(&buf[..got]).await?;
        left -= got as u64;
    }
    wr.flush().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trechos_pedidos_pelo_player() {
        assert_eq!(range(None, 100), Ok(None));
        assert_eq!(range(Some("bytes=0-"), 100), Ok(Some((0, 99))));
        assert_eq!(range(Some("bytes=10-19"), 100), Ok(Some((10, 19))));
        assert_eq!(range(Some("bytes=90-500"), 100), Ok(Some((90, 99))));
        assert_eq!(range(Some("bytes=-10"), 100), Ok(Some((90, 99))));
        assert_eq!(range(Some("bytes=-500"), 100), Ok(Some((0, 99))));
        assert_eq!(range(Some("bytes=100-"), 100), Err(()));
        assert_eq!(range(Some("bytes=20-10"), 100), Err(()));
        assert_eq!(range(Some("bytes=x-"), 100), Err(()));
        assert_eq!(range(Some("bytes=0-1,5-6"), 100), Ok(None));
        assert_eq!(range(Some("bytes=0-"), 0), Err(()));
    }

    #[test]
    fn chave_do_player_e_sorteada() {
        let (a, b) = (random(), random());
        assert_eq!(a.len(), 40);
        assert_ne!(a, b);
    }
}

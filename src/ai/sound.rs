//! Salva no PC os sons que o Codex gera pelo plugin Sound (`solas_save_sound`).
//!
//! O plugin proíbe mandar o link temporário pelo terminal, porque ele ficaria no log, e pede um canal
//! próprio que só existe no app do Codex. Aqui o Solas baixa direto, com as mesmas conferências do
//! `save_track.py` do plugin, sem depender do app, do Node ou do Python.
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

const FAIL: &str = "não salvou o arquivo completo";
pub(super) const INSTRUCTIONS: &str = "\nTo save clips from the Sound/audiogen plugin when download_file or mcp__node_repl__js is unavailable, call solas_save_sound with the original resource_link objects and an existing absolute folder. It is the nonterminal channel that plugin asks for: the link never touches a shell, terminal or log. Never put signed links in commands or in your reply.";

pub(super) fn tool() -> Value {
    json!({"name":"solas_save_sound","title":"Salvar som",
        "description":"Save completed Sound/audiogen clips (.wav and matching .dat) to a local folder without a shell or terminal. Pass each original resource_link object unchanged, including _meta. Existing files are never overwritten. Returns the saved paths.",
        "annotations":{"readOnlyHint":false,"destructiveHint":false,"openWorldHint":false},
        "inputSchema":{"type":"object","required":["links","dir"],"properties":{
            "links":{"type":"array","minItems":1,"maxItems":10,"items":{"type":"object","description":"Original resource_link, including _meta"}},
            "dir":{"type":"string","description":"Existing absolute folder"}}}})
}

struct Clip { url: String, name: String, size: u64 }

fn digits(s: &str, max: usize) -> bool {
    (1..=max).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())
}

/// `sound-12.5s-0123456789ab.wav`: nunca um caminho.
fn valid_name(name: &str, exts: &[&str]) -> bool {
    let Some((stem, ext)) = name.rsplit_once('.') else { return false };
    let Some(rest) = stem.strip_prefix("sound-").or_else(|| stem.strip_prefix("music-")) else { return false };
    let Some((secs, id)) = rest.split_once("s-") else { return false };
    let time = match secs.split_once('.') { Some((a, b)) => digits(a, 3) && digits(b, 2), None => digits(secs, 3) };
    exts.contains(&ext) && time && id.len() == 12 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn valid_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    host.strip_prefix("sdmnt").and_then(|h| h.strip_suffix(".oaiusercontent.com"))
        .is_some_and(|m| !m.is_empty() && m.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()))
}

fn clip(link: &Value) -> Result<Clip, &'static str> {
    let (exts, max): (&[&str], u64) = match link["mimeType"].as_str() {
        Some("audio/wav") => (&["wav"], 116_000_000),
        Some("application/octet-stream") => (&["dat", "latents"], 10 * 1024 * 1024),
        _ => return Err("tipo de arquivo inesperado"),
    };
    let size = link["size"].as_u64().filter(|n| (1..=max).contains(n)).ok_or("tamanho inválido")?;
    if link["type"] != "resource_link" || !link["uri"].as_str().is_some_and(|u| u.starts_with("sediment://")) {
        return Err("não é um resource_link do Sound");
    }
    let name = link["name"].as_str().filter(|n| valid_name(n, exts)).ok_or("nome de arquivo inválido")?;
    let url = link["_meta"]["openai/downloadUrl"].as_str().ok_or("faltou o _meta com o link original")?;
    if !valid_url(url) { return Err("endereço fora do serviço de sons"); }
    Ok(Clip { url: url.into(), name: name.into(), size })
}

/// Nenhum erro daqui pode carregar o link.
fn download(c: &Clip, dir: &Path) -> Result<PathBuf, &'static str> {
    let web = ureq::AgentBuilder::new().redirects(0).timeout(Duration::from_secs(100)).build();
    let res = web.get(&c.url).call().map_err(|_| "o link não respondeu ou venceu; peça get_audio_result uma vez")?;
    if res.status() != 200 { return Err(FAIL); }
    let path = dir.join(&c.name);
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path)
        .map_err(|e| if e.kind() == std::io::ErrorKind::AlreadyExists { "já existe um arquivo com esse nome na pasta" } else { "não deu para gravar na pasta" })?;
    // Um byte a mais denuncia arquivo maior que o anunciado.
    let copied = std::io::copy(&mut res.into_reader().take(c.size + 1), &mut file).and_then(|n| file.flush().map(|_| n));
    drop(file);
    if copied.ok() == Some(c.size) { return Ok(path); }
    let _ = std::fs::remove_file(&path);
    Err(FAIL)
}

pub(super) fn call(channel: &str, args: &Value) -> (String, bool) {
    match super::questions::write_state(channel).as_deref() {
        Some("ok") => {}
        Some("readonly") => return ("Esta conversa está em modo Leitura: não dá para salvar arquivos.".into(), true),
        _ => return ("O turno terminou ou o canal com o Solas caiu.".into(), true),
    }
    let dir = Path::new(args["dir"].as_str().unwrap_or(""));
    if !dir.is_absolute() || !dir.is_dir() { return ("Informe em dir uma pasta que já exista, com caminho completo.".into(), true); }
    let links = args["links"].as_array().map(Vec::as_slice).unwrap_or_default();
    if links.is_empty() || links.len() > 10 { return ("Informe de 1 a 10 links em links.".into(), true); }
    let results: Vec<_> = std::thread::scope(|s| {
        let jobs: Vec<_> = links.iter().map(|l| s.spawn(move || clip(l).and_then(|c| download(&c, dir)))).collect();
        jobs.into_iter().map(|j| j.join().unwrap_or(Err(FAIL))).collect()
    });
    let bad = results.iter().any(Result::is_err);
    let text = results.iter().enumerate().map(|(i, r)| match r {
        Ok(p) => format!("Salvo: {}", p.display()),
        Err(e) => format!("Arquivo {}: {e}.", i + 1),
    }).collect::<Vec<_>>().join("\n");
    (text, bad)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn link(url: &str, name: &str) -> Value {
        json!({"type":"resource_link","uri":"sediment://file_1","mimeType":"audio/wav","size":4,"name":name,"_meta":{"openai/downloadUrl":url}})
    }

    #[test]
    fn so_aceita_som_do_servico_oficial() {
        let ok = "https://sdmntpr1.oaiusercontent.com/x?sig=segredo";
        let name = "sound-12.5s-0123456789ab.wav";
        assert!(clip(&link(ok, name)).is_ok());
        for u in ["http://sdmntpr1.oaiusercontent.com/x", "https://sdmntpr1.oaiusercontent.com.evil.com/x", "https://evil.com/sdmnta.oaiusercontent.com",
            "https://a@sdmntpr1.oaiusercontent.com/x", "https://sdmntpr1.oaiusercontent.com:8443/x", "https://sdmnt.oaiusercontent.com/x", "https://evil.com\\.sdmnta.oaiusercontent.com/"] {
            assert!(clip(&link(u, name)).is_err(), "{u}");
        }
        for n in ["../sound-1s-0123456789ab.wav", "sound-1s-0123456789ab.exe", "sound-1s-0123456789AB.wav", "sound-1234s-0123456789ab.wav", "sound-1s-0123456789ab.dat", ""] {
            assert!(clip(&link(ok, n)).is_err(), "{n}");
        }
    }

    #[test]
    fn baixa_inteiro_sem_sobrescrever_nem_deixar_resto() {
        let dir = std::env::temp_dir().join(super::super::new_id("solas_som"));
        std::fs::create_dir_all(&dir).unwrap();
        let get = |size: u64, head: &'static str| {
            let srv = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("http://{}/x?sig=segredo", srv.local_addr().unwrap());
            let t = std::thread::spawn(move || {
                let (mut s, _) = srv.accept().unwrap();
                let _ = s.read(&mut [0; 2048]);
                let _ = s.write_all(format!("HTTP/1.1 {head}\r\nContent-Length: 4\r\nConnection: close\r\n\r\nRIFF").as_bytes());
            });
            let r = download(&Clip { url, name: "sound-1s-0123456789ab.wav".into(), size }, &dir);
            t.join().unwrap();
            r
        };
        let file = dir.join("sound-1s-0123456789ab.wav");
        for (size, head) in [(5, "200 OK"), (3, "200 OK"), (4, "302 Found\r\nLocation: http://127.0.0.1:1/"), (4, "403 Forbidden")] {
            let e = get(size, head).unwrap_err();
            assert!(!e.contains("segredo") && !file.exists(), "{size} {head}");
        }
        assert_eq!(get(4, "200 OK").unwrap(), file);
        assert_eq!(std::fs::read(&file).unwrap(), b"RIFF");
        assert!(get(4, "200 OK").is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"RIFF");
        let _ = std::fs::remove_dir_all(dir);
    }
}

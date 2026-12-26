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
use std::sync::Mutex;
use std::time::Duration;

const REPO: &str = "GuardaChuva22/solas-browser";
const UA: &str = concat!("Solas/", env!("CARGO_PKG_VERSION"));
const NO_WINDOW: u32 = 0x0800_0000;
/// Marca que a pasta de preparo está completa: a versão na primeira linha e depois `sha256 nome` de cada arquivo.
const READY: &str = "ready";
const FILES: [&str; 2] = ["solas.exe", "avora-bridge.exe"];
/// Um download por vez: o automático e o "Checar agora" usam a mesma pasta.
static BUSY: Mutex<()> = Mutex::new(());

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
    f.sync_all().map_err(|e| e.to_string())?;
    Ok(hs.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// SHA-256 do que está mesmo no disco.
fn sha_of(path: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    let mut f = std::fs::File::open(path)?;
    let (mut hs, mut buf) = (Sha256::new(), vec![0u8; 1 << 20]);
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            return Ok(hs.finalize().iter().map(|b| format!("{b:02x}")).collect());
        }
        hs.update(&buf[..n]);
    }
}

/// O Windows abriria este arquivo? Executável de 64 bits com todas as seções presentes.
/// Um arquivo cortado ou zerado dá "Este aplicativo não pode ser executado em seu PC".
pub fn valid_exe(path: &Path) -> bool {
    let look = || -> Option<bool> {
        let mut f = std::fs::File::open(path).ok()?;
        let len = f.metadata().ok()?.len();
        let mut head = Vec::new();
        (&mut f).take(8192).read_to_end(&mut head).ok()?;
        let u16_at = |i: usize| Some(u16::from_le_bytes(head.get(i..i + 2)?.try_into().ok()?));
        let u32_at = |i: usize| Some(u32::from_le_bytes(head.get(i..i + 4)?.try_into().ok()?));
        let pe = u32_at(60)? as usize;
        if head.get(..2)? != b"MZ" || head.get(pe..pe.checked_add(4)?)? != b"PE\0\0" || u16_at(pe + 4)? != 0x8664 {
            return Some(false);
        }
        let (count, table) = (u16_at(pe + 6)? as usize, pe + 24 + u16_at(pe + 20)? as usize);
        let mut end = 0u64;
        for i in 0..count {
            end = end.max(u32_at(table + 40 * i + 16)? as u64 + u32_at(table + 40 * i + 20)? as u64);
        }
        Some(count > 0 && end <= len)
    };
    look().unwrap_or(false)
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

/// Há um download de atualização em andamento?
pub fn downloading() -> bool {
    BUSY.try_lock().is_err()
}

/// Baixa e verifica a atualização, deixando `solas.exe` (e `avora-bridge.exe`, se vier no .zip)
/// prontos em `.solas-update`. Não troca nada ainda. Devolve a pasta de preparo.
pub fn download_and_stage(u: &Update) -> Result<PathBuf, String> {
    stage_into(u, &stage_dir().ok_or("não foi possível localizar a pasta do app")?)
}

/// Monta tudo numa pasta à parte, que só ganha o nome definitivo quando está completa e conferida.
fn stage_into(u: &Update, stage: &Path) -> Result<PathBuf, String> {
    let _one = BUSY.try_lock().map_err(|_| "a atualização já está sendo baixada")?;
    let work = stage.with_extension("tmp");
    let _ = std::fs::remove_dir_all(&work);
    let made = fill(u, &work).and_then(|()| {
        let _ = std::fs::remove_dir_all(stage);
        std::fs::rename(&work, stage).map_err(|e| e.to_string())
    });
    if made.is_err() {
        let _ = std::fs::remove_dir_all(&work);
    }
    made.map(|()| stage.to_path_buf())
}

fn fill(u: &Update, work: &Path) -> Result<(), String> {
    let txt = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(work).map_err(|e| format!("sem permissão de escrita na pasta do app: {e}"))?;
    let dl = work.join(if u.is_zip { "pkg.zip" } else { "solas.exe" });
    if download(&u.url, &dl)? != u.sha || sha_of(&dl).map_err(txt)? != u.sha {
        return Err("o download não bateu com o checksum publicado; descartado".into());
    }
    if u.is_zip {
        let raw = work.join("raw");
        if !unzip(&dl, &raw) {
            return Err("falha ao descompactar o pacote".into());
        }
        for name in FILES {
            if let Some(src) = find_file(&raw, name) {
                std::fs::rename(&src, work.join(name)).map_err(txt)?;
            }
        }
        let _ = std::fs::remove_file(&dl);
        let _ = std::fs::remove_dir_all(&raw);
    }
    let mut list = format!("{}\n", u.version);
    for name in FILES {
        let p = work.join(name);
        if !p.is_file() {
            if name == "solas.exe" {
                return Err("o pacote não trouxe o solas.exe".into());
            }
            continue;
        }
        if !valid_exe(&p) {
            return Err(format!("o {name} do pacote veio incompleto; descartado"));
        }
        std::fs::OpenOptions::new().write(true).open(&p).and_then(|f| f.sync_all()).map_err(txt)?;
        list += &format!("{} {name}\n", sha_of(&p).map_err(txt)?);
    }
    let mut f = std::fs::File::create(work.join(READY)).map_err(txt)?;
    f.write_all(list.as_bytes()).and_then(|()| f.sync_all()).map_err(txt)
}

/// Os arquivos prontos e o hash de cada um. Vazio quando a pasta veio de uma versão sem essa lista.
fn manifest(stage: &Path) -> Vec<(String, String)> {
    let text = std::fs::read_to_string(stage.join(READY)).unwrap_or_default();
    text.lines().skip(1).filter_map(|l| l.split_once(' ')).filter(|(_, n)| FILES.contains(n)).map(|(h, n)| (h.into(), n.into())).collect()
}

/// Se já existe uma atualização preparada (desta ou de uma sessão anterior), devolve a pasta.
pub fn staged() -> Option<PathBuf> {
    let s = stage_dir()?;
    (s.join("solas.exe").is_file() && manifest(&s).iter().any(|(_, n)| n == "solas.exe")).then_some(s)
}

/// A versão guardada na pasta de preparo (para o aviso na tela).
pub fn staged_version(stage: &Path) -> String {
    std::fs::read_to_string(stage.join(READY)).unwrap_or_default().lines().next().unwrap_or_default().trim().to_string()
}

/// Apaga restos de uma troca anterior (`*.exe.old`). Chamar no boot.
pub fn clean_old() {
    if let Some(dir) = exe_dir() {
        for name in ["solas.exe.old", "avora-bridge.exe.old"] {
            let _ = std::fs::remove_file(dir.join(name));
        }
    }
}

/// Confere tudo antes de mexer em qualquer arquivo e, se uma troca falhar, devolve os anteriores.
fn swap(stage: &Path, dir: &Path) -> Result<(), String> {
    let list = manifest(stage);
    let whole = list.iter().any(|(_, n)| n == "solas.exe")
        && list.iter().all(|(h, n)| sha_of(&stage.join(n)).is_ok_and(|x| x == *h) && valid_exe(&stage.join(n)));
    if !whole {
        let _ = std::fs::remove_dir_all(stage);
        return Err("a atualização baixada estava incompleta e foi descartada".into());
    }
    let old = |n: &str| dir.join(format!("{n}.old"));
    let mut done: Vec<&str> = Vec::new();
    let mut failed = None;
    for (hash, name) in &list {
        let (src, cur) = (stage.join(name), dir.join(name));
        let had = cur.exists();
        if had {
            let _ = std::fs::remove_file(old(name));
            if let Err(e) = std::fs::rename(&cur, old(name)) {
                failed = Some(format!("não deu para substituir {name}: {e}"));
                break;
            }
        }
        done.push(name);
        // Mesma pasta: rename é atômico; copy é o plano B entre volumes, e por isso é conferido.
        let put = std::fs::rename(&src, &cur).or_else(|_| std::fs::copy(&src, &cur).map(|_| ()));
        if put.is_err() || !sha_of(&cur).is_ok_and(|x| x == *hash) {
            failed = Some(format!("não deu para gravar o {name} novo"));
            break;
        }
    }
    if let Some(e) = failed {
        for name in done {
            if old(name).is_file() {
                let _ = std::fs::remove_file(dir.join(name));
                let _ = std::fs::rename(old(name), dir.join(name));
            }
        }
        return Err(format!("{e}; a versão atual foi mantida"));
    }
    let _ = std::fs::remove_dir_all(stage);
    Ok(())
}

/// Troca os arquivos pelos da pasta de preparo. O executável em uso é renomeado para `.old`
/// (permitido no Windows) e some no próximo boot via [`clean_old`]. Com `relaunch`, agenda a
/// abertura da versão nova logo após este processo fechar (evitando a trava de instância única).
pub fn apply(stage: &Path, relaunch: bool) -> Result<(), String> {
    let dir = exe_dir().ok_or("pasta do app não encontrada")?;
    swap(stage, &dir)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Servidor local que entrega `body` devagar, para dois downloads se cruzarem.
    fn slow_server(body: Vec<u8>, step: Duration) -> String {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/solas.exe", l.local_addr().unwrap());
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let body = body.clone();
                std::thread::spawn(move || {
                    let mut s = s;
                    let _ = s.read(&mut [0u8; 2048]);
                    let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    for part in body.chunks(body.len() / 10 + 1) {
                        if s.write_all(part).is_err() { return; }
                        std::thread::sleep(step);
                    }
                });
            }
        });
        url
    }

    fn sha(b: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect()
    }

    /// O menor cabeçalho que o Windows aceitaria: uma seção que vai até o fim do arquivo.
    fn fake_exe(len: usize, fill: u8) -> Vec<u8> {
        let mut b = vec![fill; len];
        b[..512].fill(0);
        b[..2].copy_from_slice(b"MZ");
        b[60] = 64;
        b[64..68].copy_from_slice(b"PE\0\0");
        b[68..70].copy_from_slice(&0x8664u16.to_le_bytes());
        b[70] = 1;
        b[84..86].copy_from_slice(&240u16.to_le_bytes());
        b[344..348].copy_from_slice(&(len as u32 - 512).to_le_bytes());
        b[348..352].copy_from_slice(&512u32.to_le_bytes());
        b
    }

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("solas-upd-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Pasta de preparo pronta e uma instalação antiga ao lado.
    fn ready(name: &str) -> (PathBuf, PathBuf) {
        let dir = folder(name);
        let stage = dir.join(".solas-update");
        std::fs::create_dir_all(&stage).unwrap();
        let mut list = String::from("9.9.9\n");
        for n in FILES {
            std::fs::write(dir.join(n), fake_exe(2000, 1)).unwrap();
            std::fs::write(stage.join(n), fake_exe(3000, 2)).unwrap();
            list += &format!("{} {n}\n", sha(&fake_exe(3000, 2)));
        }
        std::fs::write(stage.join(READY), list).unwrap();
        (dir, stage)
    }

    #[test]
    fn reconhece_exe_cortado() {
        let d = folder("pe");
        let ok = |b: &[u8]| { std::fs::write(d.join("a.exe"), b).unwrap(); valid_exe(&d.join("a.exe")) };
        let exe = fake_exe(5000, 1);
        assert!(ok(&exe));
        for bad in [&exe[..4999], &exe[..300], &[][..], &[0u8; 5000][..], b"MZ"] { assert!(!ok(bad)); }
        assert!(valid_exe(&std::env::current_exe().unwrap()));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn troca_completa_e_guarda_a_anterior() {
        let (dir, stage) = ready("ok");
        assert_eq!(staged_version(&stage), "9.9.9");
        swap(&stage, &dir).unwrap();
        for n in FILES {
            assert_eq!(std::fs::read(dir.join(n)).unwrap(), fake_exe(3000, 2));
            assert_eq!(std::fs::read(dir.join(format!("{n}.old"))).unwrap(), fake_exe(2000, 1));
        }
        assert!(!stage.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn preparo_estragado_nao_toca_na_instalacao() {
        for (name, break_it) in [
            ("cortado", (|s: &Path| std::fs::write(s.join("avora-bridge.exe"), &fake_exe(3000, 2)[..900]).unwrap()) as fn(&Path)),
            ("sem-lista", |s| std::fs::write(s.join(READY), "9.9.9").unwrap()),
            ("sem-exe", |s| std::fs::remove_file(s.join("solas.exe")).unwrap()),
        ] {
            let (dir, stage) = ready(name);
            break_it(&stage);
            assert!(swap(&stage, &dir).is_err(), "{name}");
            for n in FILES { assert_eq!(std::fs::read(dir.join(n)).unwrap(), fake_exe(2000, 1), "{name}/{n}"); }
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn falha_no_meio_devolve_os_dois_arquivos() {
        use std::os::windows::fs::OpenOptionsExt;
        let (dir, stage) = ready("meio");
        // Aberto sem compartilhar: o segundo arquivo não pode ser renomeado.
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(dir.join("avora-bridge.exe")).unwrap();
        assert!(swap(&stage, &dir).is_err());
        drop(held);
        for n in FILES { assert_eq!(std::fs::read(dir.join(n)).unwrap(), fake_exe(2000, 1), "{n}"); }
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Baixa os dois pacotes da última release e atualiza uma pasta descartável com cada um.
    #[test]
    #[ignore]
    fn pacote_publicado_atualiza() {
        let raw = agent().get(&format!("https://api.github.com/repos/{REPO}/releases/latest")).call().unwrap().into_string().unwrap();
        let v: Value = serde_json::from_str(&raw).unwrap();
        for a in v["assets"].as_array().unwrap() {
            let name = a["name"].as_str().unwrap();
            let u = Update {
                version: v["tag_name"].as_str().unwrap().into(),
                url: a["browser_download_url"].as_str().unwrap().into(),
                sha: a["digest"].as_str().unwrap().trim_start_matches("sha256:").into(),
                is_zip: name.ends_with(".zip"),
            };
            let dir = folder("publicado");
            for n in FILES { std::fs::write(dir.join(n), fake_exe(2000, 1)).unwrap(); }
            let stage = stage_into(&u, &dir.join(".solas-update")).unwrap();
            swap(&stage, &dir).unwrap();
            assert!(valid_exe(&dir.join("solas.exe")) && std::fs::metadata(dir.join("solas.exe")).unwrap().len() > 30_000_000, "{name}");
            assert_eq!(std::fs::metadata(dir.join("avora-bridge.exe")).unwrap().len() > 2000, u.is_zip, "{name}");
            println!("{name} ok");
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn dois_downloads_cruzados_nunca_deixam_exe_pela_metade() {
        let body = fake_exe(1_600_000, 1);
        let dir = folder("cruzado");
        let stage = dir.join(".solas-update");
        let url = slow_server(body.clone(), Duration::from_millis(60));
        let one = |wait: u64| {
            let u = Update { version: "9.9.9".into(), url: url.clone(), sha: sha(&body), is_zip: false };
            let stage = stage.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(wait));
                stage_into(&u, &stage).map(|d| std::fs::read(d.join("solas.exe")).unwrap_or_default().len())
            })
        };
        let (a, b) = (one(0), one(300));
        let sizes = [a.join().unwrap(), b.join().unwrap()];
        assert!(sizes.iter().flatten().all(|n| *n == body.len()), "instalaria um exe cortado: {sizes:?}");
        assert!(sizes.iter().any(Result::is_ok), "{sizes:?}");
        std::fs::remove_dir_all(dir).unwrap();
    }
}

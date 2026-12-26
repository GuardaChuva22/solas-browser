use super::*;
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc;

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("solas-fast-{}-{}-{name}", std::process::id(), crate::downloads::now_ms()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Servidor de mentira com os defeitos dos de verdade.
#[derive(Default)]
struct Srv {
    body: Vec<u8>,
    ranges: bool,
    /// derruba cada conexão depois de tantos bytes
    cut: usize,
    /// aceita só tantas conexões ao mesmo tempo (as outras levam 429)
    max: usize,
    /// ms de pausa a cada 64 KB
    slow: u64,
    /// tantas conexões entregam 256 KB e ficam mudas, sem fechar
    mute: AtomicUsize,
    tag: Mutex<String>,
    open: AtomicUsize,
    peak: AtomicUsize,
    cookies: Mutex<Vec<String>>,
}

fn serve(s: Srv) -> (Arc<Srv>, String) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://127.0.0.1:{}/pasta/arquivo%20grande.bin?x=1", l.local_addr().unwrap().port());
    let s = Arc::new(s);
    let out = s.clone();
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            let s = s.clone();
            std::thread::spawn(move || {
                let _ = answer(&s, c);
            });
        }
    });
    (out, url)
}

fn answer(s: &Srv, mut c: TcpStream) -> std::io::Result<()> {
    let mut buf = vec![];
    let mut b = [0u8; 1024];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = c.read(&mut b)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&b[..n]);
    }
    let head = String::from_utf8_lossy(&buf).to_string();
    let get = |k: &str| head.lines().find_map(|l| l.split_once(':').filter(|x| x.0.eq_ignore_ascii_case(k)).map(|x| x.1.trim().to_string()));
    s.cookies.lock().unwrap().push(get("cookie").unwrap_or_default());
    let n = s.open.fetch_add(1, Ordering::SeqCst) + 1;
    s.peak.fetch_max(n, Ordering::SeqCst);
    let r = (|| {
        let want = get("range").filter(|_| s.ranges);
        let small = want.as_deref() == Some("bytes=0-0");
        if s.max > 0 && n > s.max && !small {
            return c.write_all(b"HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
        let tag = s.tag.lock().unwrap().clone();
        let total = s.body.len();
        let (a, z) = match &want {
            Some(w) => {
                let (a, z) = w.trim_start_matches("bytes=").split_once('-').unwrap();
                (a.parse::<usize>().unwrap(), z.parse::<usize>().unwrap_or(total - 1).min(total - 1) + 1)
            }
            None => (0, total),
        };
        let mut h = if want.is_some() { format!("HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {a}-{}/{total}\r\n", z - 1) } else { "HTTP/1.1 200 OK\r\n".into() };
        h += &format!("Content-Length: {}\r\nETag: \"{tag}\"\r\nContent-Type: application/zip\r\nConnection: close\r\n\r\n", z - a);
        c.write_all(h.as_bytes())?;
        let mute = !small && s.mute.try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1)).is_ok();
        let mut sent = 0;
        for part in s.body[a..z].chunks(64 << 10) {
            c.write_all(part)?;
            sent += part.len();
            if s.cut > 0 && sent >= s.cut {
                return Ok(());
            }
            if mute && sent >= 256 << 10 {
                std::thread::sleep(Duration::from_secs(25));
                return Ok(());
            }
            if s.slow > 0 {
                std::thread::sleep(Duration::from_millis(s.slow));
            }
        }
        Ok(())
    })();
    s.open.fetch_sub(1, Ordering::SeqCst);
    r
}

fn body(n: usize) -> Vec<u8> {
    (0..n).map(|i| ((i * 7) ^ (i >> 8) ^ (i >> 16)) as u8).collect()
}

enum Got {
    Ui(Value),
    Commit,
    Back,
}

fn fast(dir: &Path, cfg: Cfg) -> (Arc<Fast>, mpsc::Receiver<Got>) {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let f = Fast::new(dir.join("estado"), cfg, Arc::new(move |o| {
        let _ = tx.lock().unwrap().send(match o {
            Out::Ui(v) => Got::Ui(v),
            Out::Commit(_) => Got::Commit,
            Out::Back(..) => Got::Back,
        });
    }));
    (f, rx)
}

fn until(rx: &mpsc::Receiver<Got>, state: &str) -> Value {
    let end = Instant::now() + Duration::from_secs(40);
    let mut last = Value::Null;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(left) {
            Ok(Got::Ui(v)) if v["ev"] == "state" && v["state"] == state => return v,
            Ok(Got::Ui(v)) => last = v,
            Ok(_) => {}
            Err(_) => break,
        }
    }
    panic!("não chegou em {state}; último: {last}");
}

fn origin(url: &str) -> Origin {
    Origin { url: url.into(), cookies: "sessao=1".into(), ..Default::default() }
}

#[test]
fn varias_conexoes_remontam_o_arquivo_exato() {
    let dir = temp("varias");
    let data = body(40 << 20);
    let (srv, url) = serve(Srv { body: data.clone(), ranges: true, slow: 2, ..Default::default() });
    let p = probe(&origin(&url)).unwrap();
    assert_eq!((p.total, p.ranges, p.name.as_str(), p.mime.as_str()), (40 << 20, true, "arquivo grande.bin", "application/zip"));
    let (f, rx) = fast(&dir, Cfg { conns: 6, ..Default::default() });
    let path = free_path(&dir, &p.name);
    f.start("a".into(), origin(&url), p, path.clone(), 1, false);
    let v = until(&rx, "completed");
    assert_eq!(v["received"], v["total"]);
    assert!(std::fs::read(&path).unwrap() == data, "o arquivo tem de ser idêntico");
    assert!(srv.peak.load(Ordering::SeqCst) >= 4, "abriu só {}", srv.peak.load(Ordering::SeqCst));
    assert!(srv.cookies.lock().unwrap().iter().all(|c| c == "sessao=1"));
    assert!(!part_of(&path).exists() && !f.has("a") && f.saved().is_empty());
    assert_eq!(free_path(&dir, "arquivo grande.bin").file_name().unwrap(), "arquivo grande (1).bin");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn conexao_que_cai_e_servidor_que_limita() {
    let dir = temp("cai");
    let data = body(24 << 20);
    let (srv, url) = serve(Srv { body: data.clone(), ranges: true, cut: 3 << 20, max: 3, slow: 8, ..Default::default() });
    let p = probe(&origin(&url)).unwrap();
    let (f, rx) = fast(&dir, Cfg { conns: 8, ..Default::default() });
    let path = dir.join("x.bin");
    f.start("a".into(), origin(&url), p, path.clone(), 1, false);
    until(&rx, "completed");
    assert!(std::fs::read(&path).unwrap() == data);
    assert!(srv.peak.load(Ordering::SeqCst) > 3, "o limite nem foi testado");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn pausa_fecha_o_solas_e_continua_do_ponto() {
    let dir = temp("pausa");
    let data = body(30 << 20);
    let (srv, url) = serve(Srv { body: data.clone(), ranges: true, slow: 12, tag: Mutex::new("v1".into()), ..Default::default() });
    let p = probe(&origin(&url)).unwrap();
    let (f, rx) = fast(&dir, Cfg { conns: 4, ..Default::default() });
    let path = dir.join("x.bin");
    f.start("a".into(), origin(&url), p, path.clone(), 1, false);
    until(&rx, "in_progress");
    std::thread::sleep(Duration::from_millis(900));
    f.pause("a");
    let v = until(&rx, "paused");
    let got = v["received"].as_u64().unwrap();
    assert!(got > 0 && got < 30 << 20 && !path.exists());
    assert!(!std::fs::read_to_string(dir.join("estado").join("a.json")).unwrap().contains("sessao"), "cookie não vai para o disco");
    f.shutdown();
    drop(f);

    let (f, rx) = fast(&dir, Cfg { conns: 4, ..Default::default() });
    assert_eq!(f.saved(), vec![("a".to_string(), url.clone())]);
    f.boot(HashMap::new());
    assert_eq!(f.live()[0]["received"].as_u64().unwrap(), got, "pausado de propósito não volta sozinho nem perde nada");
    assert!(!f.busy());
    f.resume("a", Some("sessao=2".into()));
    until(&rx, "completed");
    assert!(std::fs::read(&path).unwrap() == data);
    assert_eq!(srv.cookies.lock().unwrap().last().unwrap(), "sessao=2");

    // O arquivo mudou no servidor: não mistura duas versões.
    let p = probe(&origin(&url)).unwrap();
    let path = dir.join("y.bin");
    f.start("b".into(), origin(&url), p, path.clone(), 1, false);
    until(&rx, "in_progress");
    std::thread::sleep(Duration::from_millis(500));
    f.pause("b");
    until(&rx, "paused");
    *srv.tag.lock().unwrap() = "v2".into();
    f.resume("b", None);
    let v = until(&rx, "interrupted");
    assert!(v["reason"].as_str().unwrap().contains("mudou"), "{v}");
    f.cancel("b");
    until(&rx, "cancelled");
    assert!(!path.exists() && !part_of(&path).exists());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn conexao_muda_e_trocada_e_pausar_nao_espera() {
    let b = body(24 << 20);
    let dir = temp("muda");
    let (_s, url) = serve(Srv { body: b.clone(), ranges: true, slow: 2, mute: AtomicUsize::new(6), ..Default::default() });
    let (f, rx) = fast(&dir, Cfg { conns: 4, ..Default::default() });
    let p = probe(&origin(&url)).unwrap();
    let to = dir.join("a.bin");
    let t = Instant::now();
    f.start("m".into(), origin(&url), p, to.clone(), 1, false);
    until(&rx, "in_progress");
    std::thread::sleep(Duration::from_millis(1500));
    let stop = Instant::now();
    f.pause("m");
    until(&rx, "paused");
    assert!(stop.elapsed() < Duration::from_secs(2), "pausar esperou {:?}", stop.elapsed());
    f.resume("m", None);
    until(&rx, "completed");
    assert!(t.elapsed() > Duration::from_secs(6), "nenhuma ficou muda");
    assert!(t.elapsed() < Duration::from_secs(20), "esperou a conexão muda: {:?}", t.elapsed());
    assert!(std::fs::read(&to).unwrap() == b, "arquivo diferente");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn sem_pedacos_baixa_por_uma_conexao_so() {
    let dir = temp("um");
    let data = body(3 << 20);
    let (srv, url) = serve(Srv { body: data.clone(), ..Default::default() });
    let p = probe(&origin(&url)).unwrap();
    assert!(!p.ranges);
    let (f, rx) = fast(&dir, Cfg::default());
    f.start("a".into(), origin(&url), p, dir.join("x.bin"), 1, false);
    until(&rx, "completed");
    assert!(std::fs::read(dir.join("x.bin")).unwrap() == data);
    assert_eq!(srv.peak.load(Ordering::SeqCst), 1);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn assumir_do_navegador_ou_devolver() {
    let dir = temp("trial");
    let data = body(20 << 20);
    let (_s, url) = serve(Srv { body: data.clone(), ranges: true, slow: 1, ..Default::default() });
    let p = probe(&origin(&url)).unwrap();
    let (f, rx) = fast(&dir, Cfg::default());
    f.start("a".into(), origin(&url), p.clone(), dir.join("x.bin"), 1, true);
    let mut commit = false;
    loop {
        match rx.recv_timeout(Duration::from_secs(30)).unwrap() {
            Got::Commit => commit = true,
            Got::Back => panic!("devolveu sem motivo"),
            Got::Ui(v) if v["state"] == "completed" => break,
            Got::Ui(_) => {}
        }
    }
    assert!(commit && std::fs::read(dir.join("x.bin")).unwrap() == data);
    // Servidor que só responde à sondagem: o do navegador segue sem que a tela veja erro.
    let (_s, bad) = serve(Srv { body: data, ranges: true, tag: Mutex::new("outro".into()), ..Default::default() });
    f.start("b".into(), origin(&bad), Probe { tag: "\"x\"".into(), ..p }, dir.join("y.bin"), 1, true);
    loop {
        match rx.recv_timeout(Duration::from_secs(30)).unwrap() {
            Got::Back => break,
            Got::Ui(v) => assert_ne!(v["ev"], "state", "{v}"),
            Got::Commit => panic!("confirmou o que não funcionou"),
        }
    }
    assert!(!part_of(&dir.join("y.bin")).exists() && f.saved().is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn limite_de_velocidade_segura_mesmo() {
    let dir = temp("limite");
    let (_s, url) = serve(Srv { body: body(6 << 20), ranges: true, ..Default::default() });
    let p = probe(&origin(&url)).unwrap();
    let (f, rx) = fast(&dir, Cfg { limit: 2048, ..Default::default() });
    let t = Instant::now();
    f.start("a".into(), origin(&url), p, dir.join("x.bin"), 1, false);
    until(&rx, "completed");
    let s = t.elapsed().as_secs_f64();
    assert!((2.0..6.0).contains(&s), "6 MB a 2 MB/s levaram {s:.1} s");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn cabecalhos() {
    assert_eq!(content_range("bytes 0-0/1234"), Some((0, 0, 1234)));
    assert_eq!(content_range("bytes 0-0/*"), None);
    assert_eq!(disposition("attachment; filename=\"a b.zip\"").as_deref(), Some("a b.zip"));
    assert_eq!(disposition("attachment; filename=x.zip; filename*=UTF-8''r%C3%A9sum%C3%A9.zip").as_deref(), Some("résumé.zip"));
    assert_eq!(disposition("attachment; filename=\"..\\..\\a.exe\"").as_deref(), Some(".._.._a.exe"));
    assert_eq!(disposition("inline"), None);
}

#[test]
fn divide_sempre_o_maior() {
    let mb = 1u64 << 20;
    let mut s = vec![Seg { start: 0, pos: 0, end: 16 * mb, busy: false }];
    assert_eq!(take(&mut s), Some(0));
    assert_eq!(take(&mut s), Some(1));
    assert_eq!((s[0].end, s[1].start, s[1].end), (8 * mb, 8 * mb, 16 * mb));
    s[0].pos = 7 * mb;
    assert_eq!(take(&mut s), Some(2));
    assert_eq!((s[1].end, s[2].start), (12 * mb, 12 * mb), "racha o que mais falta");
    let mut small = vec![Seg { start: 0, pos: 0, end: mb, busy: true }];
    assert_eq!(take(&mut small), None);
}

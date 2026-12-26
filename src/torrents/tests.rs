use super::*;
use std::sync::mpsc;

#[test]
fn horario_alternativo_atravessa_a_meia_noite() {
    assert!(in_window(480, 1080, 480) && in_window(480, 1080, 1079));
    assert!(!in_window(480, 1080, 1080) && !in_window(480, 1080, 0));
    assert!(in_window(1320, 420, 1400) && in_window(1320, 420, 10));
    assert!(!in_window(1320, 420, 700));
    assert!(in_window(600, 600, 3));
}

#[test]
fn limites_do_horario_valem_so_nele() {
    let c = Cfg { down: 0, up: 500, alt_sched: true, alt_from: 480, alt_to: 1080, alt_down: 100, alt_up: 10, ..Default::default() };
    assert_eq!(c.limits(600), (100, 10, true));
    assert_eq!(c.limits(1200), (0, 500, false));
    assert_eq!(Cfg { alt_on: true, ..c }.limits(1200), (100, 10, true));
    assert_eq!(bps(0), None);
    assert_eq!(bps(2).unwrap().get(), 2048);
    assert_eq!(bps(u32::MAX).unwrap().get(), u32::MAX);
}

#[test]
fn configuracao_estranha_volta_ao_normal() {
    let c = Cfg { ratio: f32::NAN, seed: "x".into(), alt_from: 9999, peers: 0, max_active: 900, ..Default::default() }.sane();
    assert_eq!((c.ratio, c.seed.as_str(), c.alt_from, c.peers, c.max_active), (1.0, "ratio", 1439, 20, 50));
}

#[test]
fn magnets() {
    let ok = "magnet:?xt=urn:btih:cab507494d02ebb1178b38f2e9d7be299c86b862&dn=Debian%20ISO&tr=udp%3A%2F%2Fa.b%3A1%2Fannounce";
    assert!(is_magnet(ok) && is_magnet("MAGNET:?xt=urn:btih:x"));
    assert!(!is_magnet("magnet:?a\nb") && !is_magnet("http://x/magnet:?") && !is_magnet("mágnet:"));
    let (h, n, t) = magnet(ok).unwrap();
    assert_eq!((h.as_str(), n.as_str(), t.len()), ("cab507494d02ebb1178b38f2e9d7be299c86b862", "Debian ISO", 1));
    assert_eq!(magnet(&magnet_of(&h, &n, &t)).unwrap(), (h, n, t));
    assert!(magnet("magnet:?dn=nada").is_err());
}

#[test]
fn mapa_de_pecas_nao_mente() {
    assert_eq!(piece_map(0, |_| true), "");
    assert_eq!(piece_map(4, |i| i < 2), "9900");
    let m = piece_map(1600, |i| i != 0);
    assert_eq!((m.len(), &m[..2]), (160, "79"), "faixa com um buraco não aparece cheia");
    assert!(piece_map(1600, |i| i == 5).starts_with("10"));
}

fn temp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("solas-tor-{}-{}-{name}", std::process::id(), now()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn mover_leva_so_o_que_e_do_torrent() {
    let root = temp("mover");
    let (a, b) = (root.join("a"), root.join("b"));
    std::fs::create_dir_all(a.join("sub")).unwrap();
    for (f, c) in [("1.txt", "um"), ("sub/2.txt", "dois"), ("meu.txt", "do dono")] {
        std::fs::write(a.join(f), c).unwrap();
    }
    let files = vec![PathBuf::from("1.txt"), PathBuf::from("sub").join("2.txt"), PathBuf::from("falta.txt")];
    move_files(&a, &b, &files).unwrap();
    assert_eq!(std::fs::read_to_string(b.join("sub").join("2.txt")).unwrap(), "dois");
    assert!(a.join("meu.txt").is_file() && !a.join("sub").exists());
    // Não passa por cima do que já existe do outro lado.
    std::fs::write(a.join("1.txt"), "novo").unwrap();
    assert!(move_files(&a, &b, &files).is_err());
    assert_eq!(std::fs::read_to_string(b.join("1.txt")).unwrap(), "um");
    std::fs::remove_dir_all(root).unwrap();
}

type Rx = mpsc::Receiver<Value>;

fn client(dir: &Path, dl: &Path) -> (Arc<Torrents>, Rx) {
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let t = Torrents::new(dir.to_path_buf(), dl.to_path_buf(), Arc::new(move |v| {
        let _ = tx.lock().unwrap().send(v);
    }))
    .unwrap();
    (t, rx)
}

fn wait(rx: &Rx, secs: u64, what: &str, f: impl Fn(&Value) -> bool) -> Value {
    let end = Instant::now() + Duration::from_secs(secs);
    let mut last = Value::Null;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        match rx.recv_timeout(left) {
            Ok(v) if f(&v) => return v,
            Ok(v) => last = v,
            Err(_) => break,
        }
    }
    panic!("não chegou: {what}; último: {last}");
}

fn item<'a>(v: &'a Value, id: &str) -> Option<&'a Value> {
    v["items"].as_array()?.iter().find(|i| i["id"] == id)
}

/// Dois clientes de verdade na mesma máquina: um semeia, o outro escolhe arquivos, baixa, toca
/// pelo servidor local, reinicia, muda de pasta e remove. Sem internet.
#[test]
fn torrent_de_ponta_a_ponta() {
    // SAFETY: só este teste lê a variável, e ela não muda depois.
    unsafe { std::env::set_var("SOLAS_TOR_LOCAL", "1") };
    let root = temp("e2e");
    let src = root.join("origem").join("Pacote de teste");
    std::fs::create_dir_all(src.join("sub")).unwrap();
    let big: Vec<u8> = (0..24usize << 20).map(|i| ((i * 31) ^ (i >> 9) ^ (i >> 17)) as u8).collect();
    std::fs::write(src.join("video.mp4"), &big).unwrap();
    std::fs::write(src.join("sub").join("leia.txt"), "olá").unwrap();
    std::fs::write(src.join("extra.bin"), vec![7u8; 3 << 20]).unwrap();

    let rt = runtime().unwrap();
    let _dentro = rt.enter();
    let made = rt
        .block_on(librqbit::create_torrent(&src, librqbit::CreateTorrentOptions { name: Some("Pacote de teste"), piece_length: Some(1 << 18), ..Default::default() }, &librqbit::spawn_utils::BlockingSpawner::new(4)))
        .unwrap();
    let bytes = made.as_bytes().unwrap().to_vec();
    let hash = made.info_hash().as_string();

    // Quem semeia: aponta para a pasta que já tem tudo.
    let (seed, srx) = client(&root.join("s"), &root.join("origem"));
    seed.handle(json!({"op":"cfg","cfg":{"seed":"forever","extraTrackers":false}}));
    let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
    seed.handle(json!({"op":"add","key":"k","data":data,"src":"x.torrent"}));
    let r = wait(&srx, 20, "lista de quem semeia", |v| v["ev"] == "add" && v["state"] == "ready");
    assert_eq!(r["files"].as_array().unwrap().len(), 3);
    seed.handle(json!({"op":"start","key":"k","folder":root.join("origem")}));
    let l = wait(&srx, 30, "semeando", |v| v["ev"] == "list" && item(v, &hash).is_some_and(|i| i["state"] == "seeding"));
    let port = l["port"].as_u64().unwrap() as u16;
    assert!(port > 0);

    // Quem baixa: sem o arquivo extra.
    let dl = root.join("baixados");
    let (leech, lrx) = client(&root.join("l"), &dl);
    leech.handle(json!({"op":"cfg","cfg":{"seed":"stop","extraTrackers":false}}));
    leech.handle(json!({"op":"add","key":"k","data":data,"src":"x.torrent"}));
    let r = wait(&lrx, 20, "lista de quem baixa", |v| v["ev"] == "add" && v["state"] == "ready");
    let files = r["files"].as_array().unwrap().clone();
    let id = |n: &str| files.iter().find(|f| f[1] == n).unwrap_or_else(|| panic!("{n} não está em {files:?}"))[0].as_u64().unwrap();
    let (video, extra) = (id("video.mp4"), id("extra.bin"));
    let only: Vec<u64> = files.iter().map(|f| f[0].as_u64().unwrap()).filter(|i| *i != extra).collect();
    leech.pending.lock().unwrap().get_mut("k").unwrap().found.as_mut().unwrap().peers = vec![(Ipv4Addr::LOCALHOST, port).into()];
    leech.handle(json!({"op":"start","key":"k","folder":dl,"only":only}));
    let d = wait(&lrx, 60, "concluído", |v| v["ev"] == "done");
    let folder = dl.join("Pacote de teste");
    assert_eq!(d["path"].as_str().map(PathBuf::from), Some(folder.clone()));
    assert_eq!(std::fs::read(folder.join("video.mp4")).unwrap(), big);
    assert_eq!(std::fs::read_to_string(folder.join("sub").join("leia.txt")).unwrap(), "olá");
    wait(&lrx, 20, "parado na meta", |v| v["ev"] == "list" && item(v, &hash).is_some_and(|i| i["state"] == "done"));

    // Detalhes e mapa.
    leech.handle(json!({"op":"detail","id":hash}));
    let det = wait(&lrx, 10, "detalhes", |v| v["ev"] == "detail");
    assert_eq!(det["files"].as_array().unwrap().iter().filter(|f| f[4] == true).count(), 2);
    assert!(det["magnet"].as_str().unwrap().contains(&hash));

    // O player pede um trecho e recebe exatamente aqueles bytes; sem a chave, nada.
    leech.handle(json!({"op":"play","id":hash,"file":video}));
    let url = wait(&lrx, 10, "player", |v| v["ev"] == "play")["url"].as_str().unwrap().to_string();
    let res = ureq::get(&url).set("Range", "bytes=1000000-1000999").call().unwrap();
    assert_eq!((res.status(), res.header("content-type")), (206, Some("video/mp4")));
    let mut got = vec![];
    std::io::Read::read_to_end(&mut res.into_reader(), &mut got).unwrap();
    assert_eq!(got, &big[1_000_000..1_001_000]);
    let bad = url.replacen(url.split('/').nth(3).unwrap(), "chave-errada", 1);
    assert!(matches!(ureq::get(&bad).call(), Err(ureq::Error::Status(404, _))));

    // Reabrir: volta com tudo no lugar, sem baixar de novo.
    leech.shutdown();
    drop(leech);
    let (leech, lrx) = client(&root.join("l"), &dl);
    leech.boot();
    let l = wait(&lrx, 30, "de volta", |v| v["ev"] == "list" && item(v, &hash).is_some_and(|i| i["state"] == "done"));
    let it = item(&l, &hash).unwrap();
    assert_eq!((it["name"].as_str(), it["received"] == it["total"]), (Some("Pacote de teste"), true));

    // Mover de pasta e conferir lá.
    let other = root.join("outro lugar");
    leech.handle(json!({"op":"move","id":hash,"folder":other}));
    let moved = other.join("Pacote de teste");
    wait(&lrx, 40, "na pasta nova", |v| {
        v["ev"] == "list" && item(v, &hash).is_some_and(|i| i["state"] == "done" && i["folder"].as_str().map(PathBuf::from) == Some(moved.clone()))
    });
    assert!(moved.join("video.mp4").is_file() && !folder.join("video.mp4").exists());

    // Remover só da lista deixa os arquivos.
    leech.handle(json!({"op":"remove","ids":[hash]}));
    wait(&lrx, 20, "lista vazia", |v| v["ev"] == "list" && v["items"].as_array().is_some_and(|a| a.is_empty()));
    assert!(moved.join("video.mp4").is_file());
    leech.shutdown();
    seed.shutdown();
    let _ = std::fs::remove_dir_all(root);
}

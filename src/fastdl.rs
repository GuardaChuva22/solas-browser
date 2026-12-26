//! Acelerador: baixa um arquivo grande por várias conexões ao mesmo tempo.
//!
//! O navegador começa o download como sempre. Em paralelo perguntamos ao servidor se ele entrega
//! pedaços; se sim, o do navegador pausa, os pedaços assumem e só depois de provarem que funcionam
//! é que o original é cancelado. Qualquer tropeço antes disso devolve tudo ao navegador.
//!
//! O estado fica em `<dados>/downloads/<id>.json`, sem cookies: ao reabrir, o download continua do
//! ponto em que estava.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::windows::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub type Sink = Arc<dyn Fn(Out) + Send + Sync>;

/// O que o acelerador conta para o resto do Solas.
#[derive(Debug)]
pub enum Out {
    /// evento para a tela (mesmo formato dos downloads do navegador)
    Ui(Value),
    /// os pedaços funcionam: o download original pode ser cancelado
    Commit(String),
    /// não deu: o original continua de onde estava (ou pausado, se foi a pessoa que parou)
    Back(String, bool),
}

pub const NO_HOST: &str = "Não achei esse servidor.";
/// Abaixo disto uma conexão só dá conta.
pub const MIN_SIZE: u64 = 16 << 20;
/// Conexão aberta que fica tanto tempo sem entregar nada é trocada por outra.
const MUTE: Duration = Duration::from_secs(6);
/// Nenhuma conexão entregou nada por todo esse tempo: desiste e deixa retomar.
const SILENCE: Duration = Duration::from_secs(120);
/// Um pedaço menor que o dobro disto não é mais dividido.
const MIN_SPLIT: u64 = 1 << 20;
/// Quanto os pedaços precisam trazer para o original ser cancelado.
const PROOF: u64 = 2 << 20;
/// Depois de fechar sem avisar, recua um pouco: o disco pode não ter gravado o fim.
const REWIND: u64 = 1 << 20;
const TRIES: u32 = 6;

const RUN: u8 = 0;
const PAUSE: u8 = 1;
const CANCEL: u8 = 2;

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default)]
pub struct Cfg {
    #[serde(rename = "accel")]
    pub on: bool,
    pub conns: u32,
    /// acelerados ao mesmo tempo; os demais esperam
    pub max: u32,
    /// KB/s somando todos os acelerados; 0 = sem limite
    pub limit: u32,
}

impl Default for Cfg {
    fn default() -> Self {
        Self { on: true, conns: 8, max: 4, limit: 0 }
    }
}

impl Cfg {
    pub fn from(v: &Value) -> Self {
        let c: Self = serde_json::from_value(v.clone()).unwrap_or_default();
        Self { conns: c.conns.clamp(1, 16), max: c.max.clamp(1, 20), ..c }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
struct Seg {
    start: u64,
    pos: u64,
    end: u64,
    #[serde(skip)]
    busy: bool,
}

/// Divide o que falta entre quem está livre: pega um pedaço parado ou racha o maior em dois.
fn take(segs: &mut Vec<Seg>) -> Option<usize> {
    if let Some(i) = segs.iter().position(|s| !s.busy && s.pos < s.end) {
        segs[i].busy = true;
        return Some(i);
    }
    let (i, left) = segs.iter().enumerate().map(|(i, s)| (i, s.end.saturating_sub(s.pos))).max_by_key(|x| x.1)?;
    if left < MIN_SPLIT * 2 {
        return None;
    }
    let mid = segs[i].pos + left / 2;
    let end = segs[i].end;
    segs[i].end = mid;
    segs.push(Seg { start: mid, pos: mid, end, busy: true });
    Some(segs.len() - 1)
}

/// De onde vem o arquivo e como pedir.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Origin {
    pub url: String,
    pub referrer: String,
    pub ua: String,
    #[serde(skip)]
    pub cookies: String,
}

impl std::fmt::Debug for Origin {
    // Cookies e endereço nunca vão para um registro de erro.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Origin")
    }
}

#[derive(Clone, Default, Debug)]
pub struct Probe {
    /// endereço final, depois dos desvios
    pub url: String,
    pub total: u64,
    pub ranges: bool,
    pub tag: String,
    pub mime: String,
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone)]
struct Saved {
    id: String,
    origin: Origin,
    path: PathBuf,
    name: String,
    mime: String,
    total: u64,
    tag: String,
    ranges: bool,
    segs: Vec<Seg>,
    ts: u64,
    paused: bool,
    clean: bool,
}

struct Job {
    id: String,
    origin: Mutex<Origin>,
    path: PathBuf,
    name: String,
    mime: String,
    total: AtomicU64,
    tag: Mutex<String>,
    ranges: bool,
    segs: Mutex<Vec<Seg>>,
    got: AtomicU64,
    ts: u64,
    order: AtomicU8,
    conns: AtomicUsize,
    /// tentativa sobre um download do navegador, ainda não confirmada
    trial: AtomicBool,
    fatal: Mutex<Option<String>>,
    /// já terminou de rodar (pausado, na fila ou esperando a pessoa)
    idle: AtomicBool,
}

/// Licença de uma conexão sobre um pedaço. Sem ela, o que ainda chegar é descartado.
struct Lease {
    seg: usize,
    on: AtomicBool,
    born: Instant,
    /// ms desde `born` do último sinal de vida
    beat: AtomicU64,
    /// já recebeu a resposta e está baixando
    flowing: AtomicBool,
}

impl Lease {
    fn alive(&self) {
        self.beat.store(self.born.elapsed().as_millis() as u64, Ordering::Relaxed);
    }
    fn mute(&self) -> Duration {
        self.born.elapsed().saturating_sub(Duration::from_millis(self.beat.load(Ordering::Relaxed)))
    }
}

impl Job {
    /// Tira a licença e libera o pedaço para outra conexão. Sempre com `segs` travado, a mesma trava de quem conta bytes.
    fn revoke(&self, l: &Lease) {
        let mut g = self.segs.lock().unwrap();
        if l.on.swap(false, Ordering::Relaxed) {
            g[l.seg].busy = false;
            self.conns.fetch_sub(1, Ordering::Relaxed);
        }
    }
    fn off(&self, l: &Lease) -> bool {
        !l.on.load(Ordering::Relaxed) || self.stopped()
    }
    fn part(&self) -> PathBuf {
        part_of(&self.path)
    }
    fn stopped(&self) -> bool {
        self.order.load(Ordering::Relaxed) != RUN || self.fatal.lock().unwrap().is_some()
    }
    fn fail(&self, m: impl Into<String>) {
        self.fatal.lock().unwrap().get_or_insert(m.into());
    }
}

fn part_of(path: &Path) -> PathBuf {
    let mut p = path.as_os_str().to_os_string();
    p.push(".solaspart");
    p.into()
}

/// Balde de fichas: um limite só, dividido por todas as conexões.
#[derive(Default)]
struct Bucket {
    state: Mutex<(f64, Option<Instant>)>,
    rate: AtomicU64,
}

impl Bucket {
    fn wait(&self, n: usize) {
        let rate = self.rate.load(Ordering::Relaxed) as f64;
        if rate <= 0.0 {
            return;
        }
        let debt = {
            let mut g = self.state.lock().unwrap();
            let now = Instant::now();
            let gain = g.1.map_or(0.0, |t| now.duration_since(t).as_secs_f64() * rate);
            g.0 = (g.0 + gain).min(rate * 0.25) - n as f64;
            g.1 = Some(now);
            g.0
        };
        if debt < 0.0 {
            // Dorme no máximo 1 s por vez: pausar e mudar o limite continuam rápidos.
            std::thread::sleep(Duration::from_secs_f64((-debt / rate).min(1.0)));
        }
    }
}

pub struct Fast {
    dir: PathBuf,
    sink: Sink,
    jobs: Mutex<HashMap<String, Arc<Job>>>,
    /// na fila, em ordem
    queue: Mutex<Vec<String>>,
    cfg: Mutex<Cfg>,
    bucket: Bucket,
    wake: (Mutex<()>, Condvar),
}

/// Em muita rede doméstica o IPv6 conecta e depois não entrega nada: ele fica de reserva.
fn ipv4_first(host: &str) -> std::io::Result<Vec<std::net::SocketAddr>> {
    let mut l: Vec<_> = std::net::ToSocketAddrs::to_socket_addrs(host)?.collect();
    l.sort_by_key(|a| a.is_ipv6());
    Ok(l)
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .resolver(ipv4_first)
        .timeout_read(Duration::from_secs(30))
        .timeout_write(Duration::from_secs(15))
        .redirects(0)
        .build()
}

fn ask(a: &ureq::Agent, o: &Origin, url: &str, range: Option<(u64, u64)>, tag: &str) -> Result<ureq::Response, ureq::Error> {
    let mut r = a.get(url).set("Accept", "*/*").set("Accept-Encoding", "identity");
    if !o.ua.is_empty() {
        r = r.set("User-Agent", &o.ua);
    }
    if !o.referrer.is_empty() {
        r = r.set("Referer", &o.referrer);
    }
    // Cookie é do site que o entregou: num desvio para outro endereço ele fica.
    if !o.cookies.is_empty() && host(url).is_some() && host(url) == host(&o.url) {
        r = r.set("Cookie", &o.cookies);
    }
    if let Some((a, b)) = range {
        r = r.set("Range", &format!("bytes={a}-{b}"));
        if !tag.is_empty() {
            r = r.set("If-Range", tag);
        }
    }
    r.call()
}

fn host(u: &str) -> Option<String> {
    let u = url::Url::parse(u).ok()?;
    Some(format!("{}://{}:{}", u.scheme(), u.host_str()?, u.port_or_known_default()?))
}

/// `bytes 0-0/1234` → (0, 0, 1234)
fn content_range(h: &str) -> Option<(u64, u64, u64)> {
    let (r, total) = h.trim().strip_prefix("bytes")?.trim().split_once('/')?;
    let (a, b) = r.split_once('-')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?, total.trim().parse().ok()?))
}

/// Nome sugerido pelo servidor (`filename*` ganha de `filename`).
fn disposition(h: &str) -> Option<String> {
    let mut plain = None;
    for part in h.split(';').skip(1) {
        let Some((k, v)) = part.split_once('=') else { continue };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim().trim_matches('"'));
        if k == "filename*" {
            let raw = v.splitn(3, '\'').nth(2).unwrap_or(v);
            let dec = percent(raw);
            if !dec.is_empty() {
                return Some(dec);
            }
        } else if k == "filename" && !v.is_empty() {
            plain = Some(percent(v));
        }
    }
    plain
}

fn percent(s: &str) -> String {
    crate::downloads::filename_from("", &format!("x/{}", s.replace(['/', '\\', '?', '#'], "_")))
}

/// Segue os desvios e descobre tamanho, nome e se dá para baixar em pedaços.
pub fn probe(o: &Origin) -> Result<Probe, String> {
    let a = agent();
    let mut url = o.url.clone();
    for _ in 0..10 {
        let r = match ask(&a, o, &url, Some((0, 0)), "") {
            Ok(r) => r,
            Err(ureq::Error::Status(416, _)) => return Err("vazio".into()),
            Err(ureq::Error::Status(c, _)) => return Err(status_text(c)),
            Err(e) => return Err(net_text(&e)),
        };
        if (300..400).contains(&r.status()) {
            let to = r.header("location").ok_or("O servidor desviou para lugar nenhum.")?;
            let next = url::Url::parse(&url).and_then(|b| b.join(to)).map_err(|_| "O servidor desviou para um endereço inválido.")?;
            if !matches!(next.scheme(), "http" | "https") || (url.starts_with("https:") && next.scheme() == "http") {
                return Err("O servidor desviou para um endereço inseguro.".into());
            }
            url = next.into();
            continue;
        }
        let cr = r.header("content-range").and_then(content_range);
        let ranges = r.status() == 206 && cr.is_some_and(|c| c.0 == 0 && c.1 == 0) && r.header("content-encoding").is_none_or(|e| e == "identity");
        let total = cr.map(|c| c.2).filter(|_| ranges).or_else(|| r.header("content-length").and_then(|n| n.parse().ok()).filter(|_| r.status() == 200)).unwrap_or(0);
        // ETag fraco não garante os mesmos bytes; a data serve.
        let tag = r.header("etag").filter(|t| !t.starts_with("W/")).or_else(|| r.header("last-modified")).unwrap_or("").to_string();
        let mime = r.content_type().to_string();
        let name = r.header("content-disposition").and_then(disposition).unwrap_or_else(|| crate::downloads::filename_from("", &url));
        return Ok(Probe { url, total, ranges, tag, mime, name });
    }
    Err("O servidor desviou vezes demais.".into())
}

fn status_text(c: u16) -> String {
    match c {
        401 | 403 => "O site recusou este link. Baixe de novo pela página dele.".into(),
        404 | 410 => "Este arquivo não está mais no servidor.".into(),
        429 | 503 => "O servidor está limitando os downloads. Tente daqui a pouco.".into(),
        c if c >= 500 => format!("O servidor falhou ({c})."),
        c => format!("O servidor respondeu {c}."),
    }
}

fn net_text(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Status(c, _) => status_text(*c),
        ureq::Error::Transport(t) => {
            if cfg!(debug_assertions) {
                eprintln!("[acelerador] {:?} {:?}", t.kind(), std::error::Error::source(t));
            }
            match t.kind() {
                ureq::ErrorKind::Dns => NO_HOST.into(),
                _ => "Sem conexão com o servidor.".into(),
            }
        }
    }
}

/// Proxy do Windows ligado: o acelerador sairia por fora dele, então não entra.
pub fn system_proxy() -> bool {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings");
    unsafe {
        let (mut on, mut n) = (0u32, 4u32);
        let manual = RegGetValueW(HKEY_CURRENT_USER, key, w!("ProxyEnable"), RRF_RT_REG_DWORD, None, Some(&mut on as *mut _ as *mut _), Some(&mut n)).is_ok() && on != 0;
        let mut len = 0u32;
        let auto = RegGetValueW(HKEY_CURRENT_USER, key, w!("AutoConfigURL"), RRF_RT_REG_SZ, None, None, Some(&mut len)).is_ok() && len > 4;
        manual || auto
    }
}

/// Primeiro nome livre: `foto.png`, `foto (1).png`… Conta também os que ainda estão baixando.
pub fn free_path(dir: &Path, name: &str) -> PathBuf {
    let name = crate::torrents::paths::component(name);
    let p = Path::new(&name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("arquivo").to_string();
    let ext = p.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    (0..10_000)
        .map(|i| dir.join(if i == 0 { name.clone() } else { format!("{stem} ({i}){ext}") }))
        .find(|c| !c.exists() && !part_of(c).exists() && !crate::downloads::has_temp_sibling(&c.to_string_lossy()))
        .unwrap_or_else(|| dir.join(name))
}

/// Buracos do arquivo não ocupam disco nem fazem o Windows gravar zeros até chegar no pedaço.
fn mark_sparse(f: &File) {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Ioctl::FSCTL_SET_SPARSE;
    use windows::Win32::System::IO::DeviceIoControl;
    let mut n = 0u32;
    unsafe {
        let _ = DeviceIoControl(HANDLE(f.as_raw_handle()), FSCTL_SET_SPARSE, None, 0, None, 0, Some(&mut n), None);
    }
}

impl Fast {
    pub fn new(dir: PathBuf, cfg: Cfg, sink: Sink) -> Arc<Self> {
        let me = Arc::new(Self {
            dir,
            sink,
            jobs: Default::default(),
            queue: Default::default(),
            cfg: Mutex::new(cfg),
            bucket: Bucket::default(),
            wake: Default::default(),
        });
        me.apply_limit();
        me
    }

    pub fn cfg(&self) -> Cfg {
        self.cfg.lock().unwrap().clone()
    }

    pub fn configure(self: &Arc<Self>, cfg: Cfg) {
        *self.cfg.lock().unwrap() = cfg;
        self.apply_limit();
        self.pump();
    }

    fn apply_limit(&self) {
        self.bucket.rate.store(self.cfg.lock().unwrap().limit as u64 * 1024, Ordering::Relaxed);
    }

    pub fn has(&self, id: &str) -> bool {
        self.jobs.lock().unwrap().contains_key(id)
    }

    pub fn busy(&self) -> bool {
        self.jobs.lock().unwrap().values().any(|j| !j.idle.load(Ordering::Relaxed))
    }

    fn ui(&self, v: Value) {
        (self.sink)(Out::Ui(v))
    }

    /// Endereços dos downloads guardados, para o laço principal buscar os cookies deles.
    pub fn saved(&self) -> Vec<(String, String)> {
        self.load().into_iter().map(|s| (s.id, s.origin.url)).collect()
    }

    fn load(&self) -> Vec<Saved> {
        let Ok(rd) = std::fs::read_dir(&self.dir) else { return vec![] };
        let mut v: Vec<Saved> = rd
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok())
            .collect();
        v.sort_by_key(|s| s.ts);
        v
    }

    /// Reabre o que ficou pela metade. `cookies` = por id.
    pub fn boot(self: &Arc<Self>, mut cookies: HashMap<String, String>) {
        for mut s in self.load() {
            if self.has(&s.id) {
                continue;
            }
            // Sem o pedaço no disco não há o que retomar: começa do zero se a pessoa quiser.
            let there = part_of(&s.path).is_file();
            for g in &mut s.segs {
                if !there {
                    g.pos = g.start;
                } else if !s.clean {
                    g.pos = g.pos.saturating_sub(REWIND).max(g.start);
                }
            }
            s.origin.cookies = cookies.remove(&s.id).unwrap_or_default();
            let got = s.segs.iter().map(|g| g.pos - g.start).sum();
            let job = Arc::new(Job {
                id: s.id.clone(),
                origin: Mutex::new(s.origin),
                path: s.path,
                name: s.name,
                mime: s.mime,
                total: s.total.into(),
                tag: Mutex::new(s.tag),
                ranges: s.ranges,
                segs: Mutex::new(s.segs),
                got: AtomicU64::new(got),
                ts: s.ts,
                order: AtomicU8::new(if s.paused { PAUSE } else { RUN }),
                conns: Default::default(),
                trial: false.into(),
                fatal: Default::default(),
                idle: true.into(),
            });
            self.jobs.lock().unwrap().insert(s.id.clone(), job.clone());
            self.ui(self.start_event(&job, if s.paused { "paused" } else { "queued" }));
            if !s.paused {
                self.queue.lock().unwrap().push(s.id);
            }
        }
        self.pump();
    }

    fn start_event(&self, j: &Job, state: &str) -> Value {
        json!({
            "t":"bdl","ev":"start","id":j.id,"name":j.name,"path":j.path,"url":j.origin.lock().unwrap().url,"mime":j.mime,
            "received":j.got.load(Ordering::Relaxed),"total":j.total.load(Ordering::Relaxed),"state":state,"ts":j.ts,"source":"fast","canResume":true,
        })
    }

    /// Começa um download novo. `trial` = assume um que o navegador já começou.
    #[allow(clippy::too_many_arguments)]
    pub fn start(self: &Arc<Self>, id: String, origin: Origin, p: Probe, path: PathBuf, ts: u64, trial: bool) {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.name.clone());
        let job = Arc::new(Job {
            id: id.clone(),
            origin: Mutex::new(origin),
            path,
            name,
            mime: p.mime,
            total: p.total.into(),
            tag: Mutex::new(p.tag),
            ranges: p.ranges && p.total > 0,
            segs: Mutex::new(vec![Seg { start: 0, pos: 0, end: if p.total > 0 { p.total } else { u64::MAX }, busy: false }]),
            got: 0.into(),
            ts,
            order: RUN.into(),
            conns: Default::default(),
            trial: trial.into(),
            fatal: Default::default(),
            idle: true.into(),
        });
        self.jobs.lock().unwrap().insert(id.clone(), job.clone());
        if trial {
            // O navegador já mostrou este na lista e ele não espera fila.
            self.launch(job);
        } else {
            self.ui(self.start_event(&job, "queued"));
            self.queue.lock().unwrap().push(id);
            self.pump();
        }
    }

    /// Solta da fila quantos couberem.
    fn pump(self: &Arc<Self>) {
        loop {
            let job = {
                let jobs = self.jobs.lock().unwrap();
                let running = jobs.values().filter(|j| !j.idle.load(Ordering::Relaxed)).count();
                if running >= self.cfg.lock().unwrap().max as usize {
                    return;
                }
                let mut q = self.queue.lock().unwrap();
                if q.is_empty() {
                    return;
                }
                let id = q.remove(0);
                match jobs.get(&id) {
                    Some(j) if j.idle.load(Ordering::Relaxed) => {
                        // Marca já: a próxima volta conta este como rodando.
                        j.idle.store(false, Ordering::Relaxed);
                        j.clone()
                    }
                    _ => continue,
                }
            };
            self.launch(job);
        }
    }

    fn launch(self: &Arc<Self>, job: Arc<Job>) {
        job.idle.store(false, Ordering::Relaxed);
        let me = self.clone();
        std::thread::spawn(move || {
            me.run(&job);
            job.idle.store(true, Ordering::Relaxed);
            me.pump();
        });
    }

    fn state_event(&self, j: &Job, state: &str, reason: &str, resume: bool) -> Value {
        json!({
            "t":"bdl","ev":"state","id":j.id,"state":state,"received":j.got.load(Ordering::Relaxed),"total":j.total.load(Ordering::Relaxed),
            "reason":reason,"canResume":resume,"path":j.path,"name":j.name,"source":"fast",
        })
    }

    fn save(&self, j: &Job, clean: bool) {
        // Quem baixa e quem pausa gravam o mesmo arquivo.
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock();
        let s = Saved {
            id: j.id.clone(),
            origin: j.origin.lock().unwrap().clone(),
            path: j.path.clone(),
            name: j.name.clone(),
            mime: j.mime.clone(),
            total: j.total.load(Ordering::Relaxed),
            tag: j.tag.lock().unwrap().clone(),
            ranges: j.ranges,
            segs: j.segs.lock().unwrap().clone(),
            ts: j.ts,
            paused: j.order.load(Ordering::Relaxed) == PAUSE,
            clean,
        };
        let _ = std::fs::create_dir_all(&self.dir);
        let (tmp, to) = (self.dir.join(format!("{}.tmp", j.id)), self.file(&j.id));
        if serde_json::to_vec(&s).is_ok_and(|b| std::fs::write(&tmp, b).is_ok()) {
            let _ = std::fs::rename(tmp, to);
        }
    }

    fn file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    fn forget(&self, id: &str) {
        self.jobs.lock().unwrap().remove(id);
        self.queue.lock().unwrap().retain(|q| q != id);
        let _ = std::fs::remove_file(self.file(id));
    }

    fn run(self: &Arc<Self>, j: &Arc<Job>) {
        let trial = j.trial.load(Ordering::Relaxed);
        *j.fatal.lock().unwrap() = None;
        for s in j.segs.lock().unwrap().iter_mut() {
            s.busy = false;
        }
        let r = self.fetch(j, trial);
        let order = j.order.load(Ordering::Relaxed);
        let part = j.part();
        // Ainda não provou nada e tropeçou: o navegador segue com o dele.
        if j.trial.load(Ordering::Relaxed) && order != CANCEL && r != Ok(true) {
            let _ = std::fs::remove_file(&part);
            self.forget(&j.id);
            (self.sink)(Out::Back(j.id.clone(), order == PAUSE));
            return;
        }
        if order == CANCEL {
            // O do navegador está pausado esperando: cai junto.
            if j.trial.load(Ordering::Relaxed) {
                (self.sink)(Out::Commit(j.id.clone()));
            }
            self.forget(&j.id);
            let _ = std::fs::remove_file(&part);
            self.ui(self.state_event(j, "cancelled", "Cancelado", false));
            return;
        }
        match r {
            Ok(true) => {
                if j.trial.swap(false, Ordering::Relaxed) {
                    (self.sink)(Out::Commit(j.id.clone()));
                    // O navegador precisa largar o nome antes de o arquivo pronto assumir.
                    std::thread::sleep(Duration::from_millis(400));
                }
                let mut to = j.path.clone();
                if to.exists() && std::fs::metadata(&to).is_ok_and(|m| m.len() > 0) {
                    let dir = to.parent().map(Path::to_path_buf).unwrap_or_default();
                    to = (1..10_000)
                        .map(|i| dir.join(numbered(&j.name, i)))
                        .find(|p| !p.exists())
                        .unwrap_or(to);
                }
                let mut done = Err(std::io::Error::other("não renomeou"));
                // O antivírus costuma segurar o arquivo recém-gravado por um instante.
                for wait in [0u64, 200, 600, 1500, 3000] {
                    std::thread::sleep(Duration::from_millis(wait));
                    done = std::fs::rename(&part, &to);
                    if done.is_ok() {
                        break;
                    }
                }
                if let Err(e) = done {
                    self.save(j, true);
                    self.ui(self.state_event(j, "interrupted", &format!("Baixou, mas o Windows não deixou dar o nome final: {e}"), true));
                    return;
                }
                crate::shellfx::mark_web(&to, &j.origin.lock().unwrap().url);
                self.forget(&j.id);
                let mut ev = self.state_event(j, "completed", "", false);
                ev["path"] = json!(to);
                ev["name"] = json!(to.file_name().map(|n| n.to_string_lossy().into_owned()));
                self.ui(ev);
            }
            Ok(false) => {
                self.save(j, true);
                self.ui(self.state_event(j, "paused", "Pausado", true));
            }
            Err(why) => {
                // Fica guardado como pausado: reabrir o Solas não insiste num link que falhou.
                j.order.store(PAUSE, Ordering::Relaxed);
                self.save(j, true);
                self.ui(self.state_event(j, "interrupted", &why, true));
            }
        }
    }

    /// `Ok(true)` = completo, `Ok(false)` = a pessoa parou.
    fn fetch(self: &Arc<Self>, j: &Arc<Job>, trial: bool) -> Result<bool, String> {
        let part = j.part();
        if let Some(d) = part.parent() {
            std::fs::create_dir_all(d).map_err(disk)?;
        }
        let file = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&part).map_err(disk)?;
        let total = j.total.load(Ordering::Relaxed);
        if j.ranges {
            if let Some(free) = crate::torrents::free_space(&part) {
                if free < total.saturating_sub(j.got.load(Ordering::Relaxed)) {
                    return Err("Não cabe no disco. Libere espaço e retome.".into());
                }
            }
            mark_sparse(&file);
            file.set_len(total).map_err(disk)?;
        } else {
            // Sem pedaços não há como continuar do meio.
            let mut s = j.segs.lock().unwrap();
            *s = vec![Seg { start: 0, pos: 0, end: if total > 0 { total } else { u64::MAX }, busy: false }];
            j.got.store(0, Ordering::Relaxed);
            file.set_len(0).map_err(disk)?;
        }
        if !trial {
            self.ui(self.state_event(j, "in_progress", "", true));
        }
        // O link pode desviar para outro lugar a cada dia: descobre de novo antes de abrir as conexões.
        let origin = j.origin.lock().unwrap().clone();
        let url = if j.ranges {
            let mut tries = 0;
            let p = loop {
                match probe(&origin) {
                    Ok(p) => break p,
                    Err(e) if trial || tries >= 3 || j.stopped() => return if j.stopped() { Ok(false) } else { Err(e) },
                    Err(_) => {
                        tries += 1;
                        self.nap(j, Duration::from_secs(1 << tries));
                    }
                }
            };
            let tag = j.tag.lock().unwrap().clone();
            if !p.ranges || p.total != total || (!tag.is_empty() && !p.tag.is_empty() && p.tag != tag) {
                return Err("O arquivo mudou no servidor. Baixe de novo do começo.".into());
            }
            p.url
        } else {
            origin.url.clone()
        };
        let want = {
            let c = self.cfg.lock().unwrap();
            if j.ranges && c.on { c.conns as usize } else { 1 }
        };
        let ag = agent();
        let file = Arc::new(file);
        let mut hands: Vec<Arc<Lease>> = vec![];
        let begun = Instant::now();
        let base = j.got.load(Ordering::Relaxed);
        let (mut saved, mut told, mut last) = (Instant::now(), Instant::now(), 0u64);
        // Quantas conexões o servidor aceita: começa pedindo todas, recua se ele reclamar.
        let cap = Arc::new(AtomicUsize::new(want));
        let mut opened = 0usize;
        // De tempos em tempos tenta mais uma; se o servidor recusar de novo, espera o dobro.
        let (mut limit, mut since, mut calm) = (want, Instant::now(), Duration::from_secs(8));
        let mut moved = (base, Instant::now());
        loop {
            hands.retain(|h| {
                if h.on.load(Ordering::Relaxed) && h.mute() > if h.flowing.load(Ordering::Relaxed) { MUTE } else { MUTE * 3 } {
                    j.revoke(h);
                }
                h.on.load(Ordering::Relaxed)
            });
            let now = cap.load(Ordering::Relaxed);
            if now != limit {
                (limit, since) = (now, Instant::now());
            } else if now < want && since.elapsed() > calm {
                (limit, since) = (now + 1, Instant::now());
                calm = (calm * 2).min(Duration::from_secs(120));
                cap.store(limit, Ordering::Relaxed);
            }
            let left = j.segs.lock().unwrap().iter().any(|s| s.pos < s.end);
            if j.stopped() || !left {
                break;
            }
            // Abre uma por vez, com um respiro, para não parecer ataque ao servidor.
            let ramp = 1 + (begun.elapsed().as_millis() / 120) as usize;
            if hands.len() < cap.load(Ordering::Relaxed).min(ramp) {
                let i = take(&mut j.segs.lock().unwrap());
                if let Some(i) = i {
                    let l = Arc::new(Lease { seg: i, on: AtomicBool::new(true), born: Instant::now(), beat: AtomicU64::new(0), flowing: AtomicBool::new(false) });
                    hands.push(l.clone());
                    let (me, j, ag, url, origin, file, cap) = (self.clone(), j.clone(), ag.clone(), url.clone(), origin.clone(), file.clone(), cap.clone());
                    opened += 1;
                    j.conns.fetch_add(1, Ordering::Relaxed);
                    std::thread::spawn(move || {
                        me.pull(&j, &l, &ag, &origin, &url, &file, &cap);
                        j.revoke(&l);
                        me.wake.1.notify_all();
                    });
                    if opened < want {
                        continue;
                    }
                } else if hands.is_empty() {
                    break;
                }
            }
            let got = j.got.load(Ordering::Relaxed);
            if j.trial.load(Ordering::Relaxed) && got - base >= PROOF.min(total / 2) {
                j.trial.store(false, Ordering::Relaxed);
                (self.sink)(Out::Commit(j.id.clone()));
            }
            if got != moved.0 {
                moved = (got, Instant::now());
            } else if moved.1.elapsed() > SILENCE {
                j.fail("O servidor parou de responder.");
            }
            // Parado também avisa, uma vez por segundo: a velocidade na tela tem de cair a zero.
            if told.elapsed() >= Duration::from_millis(if got != last { 250 } else { 1000 }) {
                told = Instant::now();
                last = got;
                let segs: Vec<[u64; 3]> = if j.ranges { j.segs.lock().unwrap().iter().map(|s| [s.start, s.pos, s.end]).collect() } else { vec![] };
                self.ui(json!({
                    "t":"bdl","ev":"progress","id":j.id,"received":got,"total":j.total.load(Ordering::Relaxed),
                    "conns":j.conns.load(Ordering::Relaxed),"segs":segs,
                }));
            }
            if saved.elapsed() >= Duration::from_secs(3) && !j.trial.load(Ordering::Relaxed) {
                saved = Instant::now();
                self.save(j, false);
            }
            self.nap(j, Duration::from_millis(100));
        }
        // Não espera ninguém: conexão muda levaria até 30 s para largar.
        for h in &hands {
            j.revoke(h);
        }
        if let Some(e) = j.fatal.lock().unwrap().clone() {
            return Err(e);
        }
        match j.order.load(Ordering::Relaxed) {
            RUN => {}
            // Vai ser apagado: não há por que esperar o disco.
            CANCEL => return Ok(false),
            _ => {
                let _ = file.sync_data();
                return Ok(false);
            }
        }
        let segs = j.segs.lock().unwrap().clone();
        if total > 0 {
            // A soma tem de fechar byte a byte antes de chamar de pronto.
            let sum: u64 = segs.iter().map(|s| s.pos - s.start).sum();
            if sum != total || segs.iter().any(|s| s.pos < s.end) {
                return Err("O download terminou incompleto. Retome para buscar o que falta.".into());
            }
        }
        file.sync_data().map_err(disk)?;
        Ok(true)
    }

    /// Espera, mas acorda se algo mudar.
    fn nap(&self, j: &Job, d: Duration) {
        if !j.stopped() {
            if let Ok(g) = self.wake.0.lock() {
                let _ = self.wake.1.wait_timeout(g, d);
            }
        }
    }

    /// Uma conexão cuidando de um pedaço.
    #[allow(clippy::too_many_arguments)]
    fn pull(&self, j: &Job, l: &Lease, ag: &ureq::Agent, o: &Origin, url: &str, file: &File, cap: &AtomicUsize) {
        let i = l.seg;
        let mut buf = vec![0u8; 256 << 10];
        let mut tries = 0u32;
        loop {
            let (pos, end) = {
                let s = j.segs.lock().unwrap()[i];
                (s.pos, s.end)
            };
            if pos >= end || j.off(l) {
                return;
            }
            let tag = j.tag.lock().unwrap().clone();
            l.flowing.store(false, Ordering::Relaxed);
            l.alive();
            let r = ask(ag, o, url, j.ranges.then_some((pos, end - 1)), &tag);
            if j.off(l) {
                return;
            }
            l.alive();
            l.flowing.store(true, Ordering::Relaxed);
            let why = match r {
                Ok(r) if j.ranges => {
                    let fits = r.status() == 206
                        && r.header("content-range").and_then(content_range).is_some_and(|c| c.0 == pos && c.2 == j.total.load(Ordering::Relaxed));
                    if !fits {
                        return j.fail("O arquivo mudou no servidor. Baixe de novo do começo.");
                    }
                    self.copy(j, l, r, &mut buf, file, &mut tries)
                }
                Ok(r) if (300..400).contains(&r.status()) => return j.fail("O servidor mudou o endereço do arquivo."),
                Ok(r) => {
                    if j.total.load(Ordering::Relaxed) == 0 {
                        if let Some(n) = r.header("content-length").and_then(|n| n.parse::<u64>().ok()).filter(|n| *n > 0) {
                            j.total.store(n, Ordering::Relaxed);
                            j.segs.lock().unwrap()[i].end = n;
                        }
                    }
                    match self.copy(j, l, r, &mut buf, file, &mut tries) {
                        // Tamanho desconhecido: o fim da conexão é o fim do arquivo.
                        None if j.segs.lock().unwrap()[i].end == u64::MAX && !j.off(l) => {
                            let mut g = j.segs.lock().unwrap();
                            g[i].end = g[i].pos;
                            j.total.store(g[i].pos, Ordering::Relaxed);
                            return;
                        }
                        None => None,
                        // Sem pedaços não dá para continuar do meio.
                        Some(_) => return j.fail("A conexão caiu e este servidor não deixa continuar do meio."),
                    }
                }
                Err(ureq::Error::Status(c, _)) => {
                    // Servidor que limita conexões: esta se despede e as outras seguem.
                    if j.conns.load(Ordering::Relaxed) > 1 && matches!(c, 403 | 429 | 500..=599) {
                        let _ = cap.try_update(Ordering::Relaxed, Ordering::Relaxed, |n| Some(n.saturating_sub(1).max(1)));
                        return;
                    }
                    if matches!(c, 401 | 403 | 404 | 410 | 416) {
                        return j.fail(status_text(c));
                    }
                    Some(status_text(c))
                }
                Err(e) => Some(net_text(&e)),
            };
            if let Some(why) = why {
                if j.off(l) {
                    return;
                }
                tries += 1;
                if tries > TRIES {
                    return j.fail(why);
                }
                self.nap_firm(j, l, Duration::from_millis(400 << tries.min(6)));
            }
        }
    }

    /// Como `nap`, mas não encurta quando outra conexão termina.
    fn nap_firm(&self, j: &Job, l: &Lease, d: Duration) {
        let end = Instant::now() + d;
        while Instant::now() < end && !j.off(l) {
            l.alive();
            std::thread::sleep(Duration::from_millis(100).min(end.saturating_duration_since(Instant::now())));
        }
    }

    /// Grava o que chega. `None` = acabou bem ou mandaram parar.
    fn copy(&self, j: &Job, l: &Lease, r: ureq::Response, buf: &mut [u8], file: &File, tries: &mut u32) -> Option<String> {
        let i = l.seg;
        let mut rd = r.into_reader();
        loop {
            if j.off(l) {
                return None;
            }
            let n = match rd.read(buf) {
                Ok(0) => {
                    let s = j.segs.lock().unwrap()[i];
                    return (s.pos < s.end && s.end != u64::MAX).then(|| "A conexão caiu.".to_string());
                }
                Ok(n) => n,
                Err(_) => return Some("A conexão caiu.".into()),
            };
            l.alive();
            self.bucket.wait(n);
            l.alive();
            if j.off(l) {
                return None;
            }
            // O fim pode ter recuado: outra conexão assumiu a metade de trás.
            let (pos, end) = {
                let s = j.segs.lock().unwrap()[i];
                (s.pos, s.end)
            };
            let n = (n as u64).min(end.saturating_sub(pos)) as usize;
            let mut off = 0;
            while off < n {
                match file.seek_write(&buf[off..n], pos + off as u64) {
                    Ok(0) => {
                        j.fail("O disco parou de gravar.");
                        return None;
                    }
                    Ok(w) => off += w,
                    Err(e) => {
                        j.fail(disk(e));
                        return None;
                    }
                }
            }
            let over = {
                let mut g = j.segs.lock().unwrap();
                if !l.on.load(Ordering::Relaxed) {
                    return None;
                }
                // Rachado enquanto gravava: a sobra é de quem ficou com ela, não conta duas vezes.
                let counted = (n as u64).min(g[i].end.saturating_sub(pos));
                g[i].pos = pos + counted;
                j.got.fetch_add(counted, Ordering::Relaxed);
                g[i].pos >= g[i].end
            };
            *tries = 0;
            if over {
                return None;
            }
        }
    }

    pub fn pause(self: &Arc<Self>, id: &str) {
        let Some(j) = self.jobs.lock().unwrap().get(id).cloned() else { return };
        j.order.store(PAUSE, Ordering::Relaxed);
        self.wake.1.notify_all();
        self.queue.lock().unwrap().retain(|q| q != id);
        // A tela responde na hora; levar ao disco o que está na memória pode custar segundos, e isso fica para quem está baixando.
        if !j.trial.load(Ordering::Relaxed) {
            self.save(&j, j.idle.load(Ordering::Relaxed));
            self.ui(self.state_event(&j, "paused", "Pausado", true));
        }
    }

    pub fn resume(self: &Arc<Self>, id: &str, cookies: Option<String>) {
        let Some(j) = self.jobs.lock().unwrap().get(id).cloned() else { return };
        if let Some(c) = cookies {
            j.origin.lock().unwrap().cookies = c;
        }
        let me = self.clone();
        let id = id.to_string();
        std::thread::spawn(move || {
            // Pausou e retomou na sequência: espera as conexões antigas largarem.
            for _ in 0..350 {
                if j.idle.load(Ordering::Relaxed) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            j.order.store(RUN, Ordering::Relaxed);
            {
                let mut q = me.queue.lock().unwrap();
                if !q.contains(&id) {
                    q.push(id);
                }
            }
            me.ui(me.state_event(&j, "queued", "", true));
            me.pump();
        });
    }

    pub fn cancel(self: &Arc<Self>, id: &str) {
        let Some(j) = self.jobs.lock().unwrap().get(id).cloned() else { return };
        j.order.store(CANCEL, Ordering::Relaxed);
        self.wake.1.notify_all();
        if j.idle.load(Ordering::Relaxed) {
            self.forget(id);
            let _ = std::fs::remove_file(j.part());
        }
        if !j.trial.load(Ordering::Relaxed) {
            self.ui(self.state_event(&j, "cancelled", "Cancelado", false));
        }
    }

    pub fn url_of(&self, id: &str) -> Option<String> {
        self.jobs.lock().unwrap().get(id).map(|j| j.origin.lock().unwrap().url.clone())
    }

    /// Ao fechar: guarda o ponto exato. Quem estava baixando continua sozinho ao reabrir.
    pub fn shutdown(&self) {
        let jobs: Vec<_> = self.jobs.lock().unwrap().values().cloned().collect();
        // Quem acabou de pausar está levando ao disco o que baixou: um instante aqui evita baixar o final de novo.
        let end = Instant::now() + Duration::from_secs(2);
        for j in jobs {
            while j.order.load(Ordering::Relaxed) == PAUSE && !j.idle.load(Ordering::Relaxed) && Instant::now() < end {
                std::thread::sleep(Duration::from_millis(20));
            }
            if !j.trial.load(Ordering::Relaxed) {
                self.save(&j, j.idle.load(Ordering::Relaxed));
            }
        }
    }

    /// O que está vivo, para a tela que acabou de abrir.
    pub fn live(&self) -> Vec<Value> {
        self.jobs
            .lock()
            .unwrap()
            .values()
            .filter(|j| !j.trial.load(Ordering::Relaxed))
            .map(|j| {
                let state = match (j.order.load(Ordering::Relaxed), j.idle.load(Ordering::Relaxed)) {
                    (RUN, false) => "in_progress",
                    (RUN, true) => "queued",
                    _ => "paused",
                };
                self.start_event(j, state)
            })
            .collect()
    }
}

fn numbered(name: &str, i: u32) -> String {
    let p = Path::new(name);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(name);
    let ext = p.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    format!("{stem} ({i}){ext}")
}

fn disk(e: std::io::Error) -> String {
    match e.raw_os_error() {
        Some(112) => "O disco encheu. Libere espaço e retome.".into(),
        Some(5) => "O Windows não deixou gravar nesta pasta.".into(),
        Some(3) => "A pasta de destino não está mais lá.".into(),
        _ => format!("Erro ao gravar no disco: {e}"),
    }
}

#[cfg(test)]
mod tests;

//! Cliente de torrent do Solas (motor: librqbit, em processo).
//!
//! O motor cuida do protocolo (DHT, PEX, µTP, UPnP, conferência de peças). Aqui fica o que faz
//! dele um cliente: fila, limites por horário, meta de semeadura, escolha de arquivos antes de
//! baixar, retomada depois de reiniciar e o servidor local que toca o vídeo durante o download.
//!
//! Nada liga sozinho: sem torrent na lista, não há porta aberta nem conversa com a rede.

pub mod paths;
mod stream;

use anyhow::{anyhow, bail, Context as _, Result};
use base64::Engine as _;
use librqbit::api::TorrentIdOrHash;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, ConnectionOptions, DhtSessionConfig, ListenerMode,
    ListenerOptions, Magnet, ManagedTorrent, Session, SessionOptions, SessionPersistenceConfig,
    TorrentStatsState as St,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub type Sink = Arc<dyn Fn(Value) + Send + Sync>;
type Handle = Arc<ManagedTorrent>;

/// Rastreadores públicos somados aos torrents públicos: mais gente encontrada, mais rápido.
/// Nunca entram em torrent privado (o rastreador do dono é a regra lá).
const EXTRA_TRACKERS: [&str; 6] = [
    "udp://tracker.opentrackr.org:1337/announce",
    "udp://open.demonii.com:1337/announce",
    "udp://open.stealth.si:80/announce",
    "udp://tracker.torrent.eu.org:451/announce",
    "udp://exodus.desync.com:6969/announce",
    "udp://explodie.org:6969/announce",
];
/// Metadados de um magnet: depois disso avisamos, mas a pessoa pode tentar de novo.
const RESOLVE_LIMIT: Duration = Duration::from_secs(180);

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
#[serde(default, rename_all = "camelCase")]
pub struct Cfg {
    /// KB/s; 0 = sem limite
    pub down: u32,
    pub up: u32,
    pub alt_on: bool,
    pub alt_sched: bool,
    /// minutos desde a meia-noite
    pub alt_from: u16,
    pub alt_to: u16,
    pub alt_down: u32,
    pub alt_up: u32,
    /// torrents baixando ao mesmo tempo; 0 = todos
    pub max_active: u32,
    /// "stop" (para ao concluir), "ratio" (até a proporção) ou "forever"
    pub seed: String,
    pub ratio: f32,
    pub port: u16,
    pub upnp: bool,
    pub extra_trackers: bool,
    /// socks5://…
    pub proxy: String,
    pub peers: u32,
}

impl Default for Cfg {
    fn default() -> Self {
        Self {
            down: 0,
            up: 0,
            alt_on: false,
            alt_sched: false,
            alt_from: 8 * 60,
            alt_to: 18 * 60,
            alt_down: 1024,
            alt_up: 128,
            max_active: 5,
            seed: "ratio".into(),
            ratio: 1.0,
            port: 0,
            upnp: true,
            extra_trackers: true,
            proxy: String::new(),
            peers: 200,
        }
    }
}

impl Cfg {
    fn sane(mut self) -> Self {
        self.alt_from = self.alt_from.min(1439);
        self.alt_to = self.alt_to.min(1439);
        self.max_active = self.max_active.min(50);
        self.ratio = if self.ratio.is_finite() { self.ratio.clamp(0.0, 100.0) } else { 1.0 };
        self.peers = self.peers.clamp(20, 1000);
        if !matches!(self.seed.as_str(), "stop" | "ratio" | "forever") {
            self.seed = "ratio".into();
        }
        self.proxy = self.proxy.trim().to_string();
        self
    }

    /// Limites que valem agora: (baixar, enviar, é o alternativo).
    fn limits(&self, minute: u16) -> (u32, u32, bool) {
        let alt = self.alt_on || (self.alt_sched && in_window(self.alt_from, self.alt_to, minute));
        if alt { (self.alt_down, self.alt_up, true) } else { (self.down, self.up, false) }
    }

    /// Mudou algo que só vale religando o motor?
    fn needs_restart(&self, old: &Self) -> bool {
        self.port != old.port || self.upnp != old.upnp || self.proxy != old.proxy
    }
}

/// O horário pode atravessar a meia-noite (22:00 às 07:00). Início igual ao fim = o dia todo.
fn in_window(from: u16, to: u16, now: u16) -> bool {
    if from == to {
        true
    } else if from < to {
        (from..to).contains(&now)
    } else {
        now >= from || now < to
    }
}

fn bps(kb: u32) -> Option<NonZeroU32> {
    NonZeroU32::new(kb.saturating_mul(1024))
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default, rename_all = "camelCase")]
struct Meta {
    name: String,
    added: u64,
    /// quando terminou (0 = ainda não)
    done: u64,
    /// total enviado em todas as sessões
    up: u64,
    /// pausado pela pessoa (diferente de "na fila")
    stopped: bool,
    /// a meta de semeadura foi alcançada
    goal: bool,
    /// posição na fila: menor primeiro
    order: i64,
    /// semear para sempre, só este
    keep: bool,
    /// já apareceu como concluído ao entrar (arquivos que já estavam no disco)
    seen: bool,
}

/// Magnet aceito antes de a lista de arquivos chegar: sobrevive a reiniciar.
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Waiting {
    key: String,
    src: String,
    folder: String,
    added: u64,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Store {
    cfg: Cfg,
    items: BTreeMap<String, Meta>,
    waiting: Vec<Waiting>,
}

#[derive(Clone, Default)]
struct Start {
    folder: String,
    only: Option<Vec<usize>>,
    paused: bool,
}

struct Found {
    bytes: Vec<u8>,
    peers: Vec<SocketAddr>,
    trackers: Vec<String>,
    files: Vec<(PathBuf, u64, bool)>,
    name: String,
    hash: String,
    private: bool,
}

struct Pending {
    name: String,
    src: String,
    found: Option<Found>,
    start: Option<Start>,
    task: Option<tokio::task::AbortHandle>,
    added: u64,
}

#[derive(Default)]
struct Live {
    /// contador do motor na última conferida (ele zera quando o torrent para)
    up_seen: u64,
    /// velocidade suavizada, para o tempo restante não pular
    ema: f64,
    error: String,
}

pub struct Torrents {
    dir: PathBuf,
    sink: Sink,
    rt: tokio::runtime::Handle,
    session: tokio::sync::Mutex<Option<Arc<Session>>>,
    store: Mutex<Store>,
    pending: Mutex<HashMap<String, Pending>>,
    live: Mutex<HashMap<String, Live>>,
    stream: tokio::sync::OnceCell<stream::Server>,
    kick: tokio::sync::Notify,
    running: AtomicBool,
    dirty: AtomicBool,
    seq: AtomicU64,
    last: Mutex<String>,
    downloads: Mutex<PathBuf>,
    /// apagar arquivos e começar um torrent nunca acontecem juntos: o mesmo torrent de volta perderia os arquivos novos
    disk: tokio::sync::Mutex<()>,
    /// bytes/s de todos os torrents, para o resto do Solas (não dormir, resumo)
    pub busy: AtomicBool,
}

fn runtime() -> Option<tokio::runtime::Handle> {
    static RT: std::sync::OnceLock<Option<tokio::runtime::Runtime>> = std::sync::OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(std::thread::available_parallelism().map_or(4, |n| n.get().clamp(2, 8)))
            .thread_name("solas-torrent")
            .enable_all()
            .build()
            .ok()
    })
    .as_ref()
    .map(|r| r.handle().clone())
}

fn now() -> u64 {
    crate::downloads::now_ms()
}

pub fn is_magnet(s: &str) -> bool {
    s.get(..8).is_some_and(|p| p.eq_ignore_ascii_case("magnet:?")) && s.len() < 16_384 && !s.chars().any(char::is_control)
}

/// Magnet aceito e o motivo em português quando não dá.
fn magnet(src: &str) -> Result<(String, String, Vec<String>)> {
    let m = Magnet::parse(src).map_err(|_| anyhow!("Este link magnet está incompleto ou com erro."))?;
    let Some(id) = m.as_id20() else { bail!("Este magnet é só BitTorrent v2, que o Solas ainda não baixa. Procure a versão v1 ou híbrida.") };
    Ok((id.as_string(), m.name.clone().unwrap_or_default(), m.trackers.clone()))
}

fn magnet_of(hash: &str, name: &str, trackers: &[String]) -> String {
    let enc = |s: &str| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>().replace('+', "%20");
    let mut out = format!("magnet:?xt=urn:btih:{hash}");
    if !name.is_empty() {
        out += &format!("&dn={}", enc(name));
    }
    for t in trackers {
        out += &format!("&tr={}", enc(t));
    }
    out
}

/// Erro do motor em português; o resto passa como veio, sem o rastro de pilha.
fn explain(e: &str) -> String {
    let l = e.to_lowercase();
    let first = || e.lines().next().unwrap_or(e).chars().take(220).collect::<String>();
    if l.contains("os error 112") || l.contains("not enough space") || l.contains("no space left") {
        "O disco encheu. Libere espaço e retome.".into()
    } else if l.contains("os error 5)") || l.contains("access is denied") || l.contains("acesso negado") {
        "O Windows não deixou gravar nesta pasta. Escolha outra.".into()
    } else if l.contains("os error 32)") {
        "Outro programa está usando o arquivo. Feche-o e retome.".into()
    } else if l.contains("os error 3)") || l.contains("os error 2)") {
        "A pasta ou o disco deste torrent não está mais lá.".into()
    } else if l.contains("deserial") || l.contains("bencode") || l.contains("torrent file") {
        "Este arquivo .torrent está danificado ou não é um torrent.".into()
    } else if l.contains("dns") || l.contains("connect") {
        format!("Sem conexão com a origem deste torrent. ({})", first())
    } else {
        first()
    }
}

/// Espaço livre no disco da pasta (sobe até achar uma que exista).
pub fn free_space(dir: &Path) -> Option<u64> {
    use windows::core::HSTRING;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut d = dir;
    while !d.exists() {
        d = d.parent()?;
    }
    let mut free = 0u64;
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(d.as_os_str()), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

fn minute_now() -> u16 {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    t.wHour * 60 + t.wMinute
}

/// Onde o torrent mora: pasta com o nome dele, ou a pasta escolhida quando é um arquivo só.
fn folder_for(base: &Path, name: &str, files: usize) -> PathBuf {
    if files > 1 { base.join(paths::component(name)) } else { base.to_path_buf() }
}

fn hash_of(h: &Handle) -> String {
    h.info_hash().as_string()
}

impl Torrents {
    /// `None` só quando o Windows não deixa criar as linhas de execução.
    pub fn new(dir: PathBuf, downloads: PathBuf, sink: Sink) -> Option<Arc<Self>> {
        let store: Store = std::fs::read(dir.join("solas.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        Some(Arc::new(Self {
            dir,
            sink,
            rt: runtime()?,
            session: Default::default(),
            store: Mutex::new(Store { cfg: store.cfg.clone().sane(), ..store }),
            pending: Default::default(),
            live: Default::default(),
            stream: Default::default(),
            kick: Default::default(),
            disk: Default::default(),
            running: Default::default(),
            dirty: Default::default(),
            seq: Default::default(),
            last: Default::default(),
            downloads: Mutex::new(downloads),
            busy: Default::default(),
        }))
    }

    pub fn set_downloads(&self, dir: PathBuf) {
        *self.downloads.lock().unwrap() = dir;
    }

    /// Volta de onde parou, se havia algo na lista.
    pub fn boot(self: &Arc<Self>) {
        let waiting = {
            let s = self.store.lock().unwrap();
            if s.items.is_empty() && s.waiting.is_empty() {
                return;
            }
            s.waiting.clone()
        };
        let me = self.clone();
        self.rt.spawn(async move {
            if let Err(e) = me.session().await {
                me.fail(&format!("{e:#}"));
                return;
            }
            for w in waiting {
                me.resolve(w.key, w.src, None, Some(Start { folder: w.folder, ..Default::default() }), w.added);
            }
        });
    }

    fn emit(&self, v: Value) {
        (self.sink)(v)
    }

    fn fail(&self, e: &str) {
        self.emit(json!({"t":"tor","ev":"error","message":explain(e)}));
    }

    fn save(&self) {
        let body = serde_json::to_vec(&*self.store.lock().unwrap()).unwrap_or_default();
        let _ = std::fs::create_dir_all(&self.dir);
        let tmp = self.dir.join("solas.json.tmp");
        if std::fs::write(&tmp, body).is_ok() {
            let _ = std::fs::rename(&tmp, self.dir.join("solas.json"));
        }
        self.dirty.store(false, Ordering::Relaxed);
    }

    async fn session(self: &Arc<Self>) -> Result<Arc<Session>> {
        let mut slot = self.session.lock().await;
        if let Some(s) = &*slot {
            return Ok(s.clone());
        }
        let cfg = {
            let mut st = self.store.lock().unwrap();
            if st.cfg.port == 0 {
                // Uma porta só dele, fixa: roteador e firewall lembram da liberação.
                st.cfg.port = 49_200 + (now() % 15_000) as u16;
            }
            st.cfg.clone()
        };
        let local = cfg!(debug_assertions) && std::env::var_os("SOLAS_TOR_LOCAL").is_some();
        let build = |port: u16, v4: bool| SessionOptions {
            dht: (!local).then(|| DhtSessionConfig {
                bootstrap_addrs: None,
                port: None,
                persistence: Some(librqbit::dht::DhtPersistenceConfig {
                    dump_interval: None,
                    config_filename: Some(self.dir.join("dht.json")),
                }),
            }),
            fastresume: true,
            persistence: Some(SessionPersistenceConfig::Json { folder: Some(self.dir.join("sessao")) }),
            default_storage_factory: Some(librqbit::storage::StorageFactoryExt::boxed(paths::SafeFs)),
            listen: Some(ListenerOptions {
                mode: ListenerMode::TcpAndUtp,
                listen_addr: match (local, v4) {
                    (true, _) => (Ipv4Addr::LOCALHOST, port).into(),
                    (_, true) => (Ipv4Addr::UNSPECIFIED, port).into(),
                    _ => (Ipv6Addr::UNSPECIFIED, port).into(),
                },
                enable_upnp_port_forwarding: cfg.upnp && !local && cfg.proxy.is_empty(),
                ipv4_only: v4,
                ..Default::default()
            }),
            connect: Some(ConnectionOptions {
                proxy_url: (!cfg.proxy.is_empty()).then(|| cfg.proxy.clone()),
                ..Default::default()
            }),
            concurrent_init_limit: Some(2),
            peer_limit: Some(cfg.peers as usize),
            disable_local_service_discovery: local,
            ipv4_only: v4,
            ..Default::default()
        };
        std::fs::create_dir_all(self.dir.join("sessao"))?;
        let base = self.downloads.lock().unwrap().clone();
        // Porta ocupada ou PC sem IPv6 não podem impedir o motor de ligar.
        let mut last = anyhow!("o motor de torrent não ligou");
        for (port, v4) in [(cfg.port, false), (cfg.port, true), (0, false), (0, true)] {
            match Session::new_with_opts(base.clone(), build(port, v4)).await {
                Ok(s) => {
                    *slot = Some(s.clone());
                    self.apply_limits(&s);
                    self.save();
                    if !self.running.swap(true, Ordering::SeqCst) {
                        let me = self.clone();
                        self.rt.spawn(async move { me.run().await });
                    }
                    return Ok(s);
                }
                Err(e) => last = e,
            }
        }
        Err(last.context("O motor de torrent não ligou"))
    }

    fn apply_limits(&self, s: &Session) -> bool {
        let (down, up, alt) = self.store.lock().unwrap().cfg.limits(minute_now());
        if s.ratelimits.get_download_bps() != bps(down) {
            s.ratelimits.set_download_bps(bps(down));
        }
        if s.ratelimits.get_upload_bps() != bps(up) {
            s.ratelimits.set_upload_bps(bps(up));
        }
        alt
    }

    /// O pulso: fila, metas, limites e o retrato para a tela.
    async fn run(self: Arc<Self>) {
        let mut saved = Instant::now();
        loop {
            let active = match self.session.lock().await.clone() {
                Some(s) => self.tick(&s).await,
                None => false,
            };
            if self.dirty.load(Ordering::Relaxed) && saved.elapsed() > Duration::from_secs(20) {
                self.save();
                saved = Instant::now();
            }
            let wait = Duration::from_millis(if active { 1000 } else { 4000 });
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
                // Várias ordens seguidas viram um pulso só.
                _ = self.kick.notified() => tokio::time::sleep(Duration::from_millis(60)).await,
            }
        }
    }

    fn handles(s: &Session) -> Vec<Handle> {
        s.with_torrents(|it| it.map(|(_, h)| h.clone()).collect())
    }

    fn find(s: &Session, hash: &str) -> Result<Handle> {
        Self::handles(s).into_iter().find(|h| hash_of(h) == hash).context("Este torrent não está mais na lista.")
    }

    async fn tick(self: &Arc<Self>, s: &Arc<Session>) -> bool {
        let alt = self.apply_limits(s);
        let handles = Self::handles(s);
        let mut out = vec![];
        let mut finished = vec![];
        let mut orders: Vec<(Handle, bool)> = vec![];
        let (mut down, mut up, mut busy) = (0u64, 0u64, false);
        {
            let mut st = self.store.lock().unwrap();
            let mut live = self.live.lock().unwrap();
            let cfg = st.cfg.clone();
            let known: HashSet<String> = handles.iter().map(hash_of).collect();
            if st.items.keys().any(|k| !known.contains(k)) {
                st.items.retain(|k, _| known.contains(k));
                self.dirty.store(true, Ordering::Relaxed);
            }
            live.retain(|k, _| known.contains(k));
            let mut rows: Vec<_> = handles.iter().map(|h| (hash_of(h), h, h.stats())).collect();
            for (hash, h, _) in &rows {
                let next = st.items.values().map(|m| m.order).max().unwrap_or(0) + 1;
                st.items.entry(hash.clone()).or_insert_with(|| Meta {
                    name: h.name().unwrap_or_default(),
                    added: now(),
                    order: next,
                    stopped: h.is_paused(),
                    ..Default::default()
                });
            }
            rows.sort_by_key(|(k, ..)| st.items.get(k).map_or(0, |m| m.order));
            let mut slots = if cfg.max_active == 0 { u32::MAX } else { cfg.max_active };
            for (hash, h, stats) in rows {
                let m = st.items.get_mut(&hash).expect("acabou de entrar");
                let l = live.entry(hash.clone()).or_default();
                // O contador do motor zera ao parar: soma só o que avançou.
                if stats.uploaded_bytes < l.up_seen {
                    l.up_seen = 0;
                }
                if stats.uploaded_bytes > l.up_seen {
                    m.up += stats.uploaded_bytes - l.up_seen;
                    l.up_seen = stats.uploaded_bytes;
                    self.dirty.store(true, Ordering::Relaxed);
                }
                let checking = matches!(stats.state, St::Initializing { .. });
                let failed = matches!(stats.state, St::Error);
                if stats.finished && !checking && m.done == 0 {
                    m.done = now();
                    self.dirty.store(true, Ordering::Relaxed);
                    finished.push((hash.clone(), h.clone(), m.seen));
                } else if !stats.finished && !checking && !failed && m.done != 0 {
                    // Escolheu mais arquivos depois de concluir.
                    m.done = 0;
                    m.goal = false;
                }
                if !checking && !failed {
                    m.seen = true;
                }
                let ratio = if stats.total_bytes > 0 { m.up as f64 / stats.total_bytes as f64 } else { 0.0 };
                if stats.finished && !m.keep {
                    m.goal = match cfg.seed.as_str() {
                        "stop" => true,
                        "ratio" => ratio >= cfg.ratio as f64,
                        _ => false,
                    };
                } else if m.keep {
                    m.goal = false;
                }
                let queued = !m.stopped && !stats.finished && !failed && slots == 0;
                if !m.stopped && !stats.finished && !failed {
                    slots = slots.saturating_sub(1);
                }
                let run = !m.stopped && !queued && !(stats.finished && m.goal);
                if !checking && !failed && run == h.is_paused() {
                    orders.push((h.clone(), run));
                }
                let (d, u, eta, live_peers, seen_peers) = match &stats.live {
                    Some(v) => {
                        // a média do motor demora a zerar: quem já terminou não está mais baixando
                        let d = if stats.finished { 0 } else { v.download_speed.as_bytes() };
                        l.ema = if l.ema == 0.0 { d as f64 } else { l.ema * 0.85 + d as f64 * 0.15 };
                        let left = stats.total_bytes.saturating_sub(stats.progress_bytes);
                        let eta = (left > 0 && l.ema > 1024.0).then(|| (left as f64 / l.ema) as u64);
                        (d, v.upload_speed.as_bytes(), eta, v.snapshot.peer_stats.live, v.snapshot.peer_stats.seen)
                    }
                    None => {
                        l.ema = 0.0;
                        (0, 0, None, 0, 0)
                    }
                };
                down += d;
                up += u;
                let state = if failed {
                    "error"
                } else if checking {
                    "checking"
                } else if stats.finished {
                    if run { "seeding" } else { "done" }
                } else if m.stopped {
                    "paused"
                } else if queued {
                    "queued"
                } else if d > 0 {
                    "downloading"
                } else {
                    "stalled"
                };
                busy |= matches!(state, "downloading" | "stalled" | "checking");
                l.error = stats.error.as_deref().map(explain).unwrap_or_default();
                let files = h.with_metadata(|x| paths::of(&x.info)).unwrap_or_default();
                let folder = h.output_folder();
                let path = if files.len() == 1 { folder.join(&files[0]) } else { folder.to_path_buf() };
                if m.name.is_empty() {
                    m.name = h.name().unwrap_or_else(|| hash.clone());
                }
                out.push(json!({
                    "id": hash, "name": m.name, "state": state, "received": stats.progress_bytes, "total": stats.total_bytes,
                    "down": d, "up": u, "eta": eta, "peers": live_peers, "seen": seen_peers, "sent": m.up,
                    "ratio": (ratio * 100.0).round() / 100.0, "ts": m.added, "doneAt": m.done, "path": path, "folder": folder,
                    "files": files.len(), "order": m.order, "keep": m.keep, "error": l.error,
                }));
            }
        }
        for (h, run) in orders {
            let r = if run { s.unpause(&h).await } else { s.pause(&h).await };
            if let Err(e) = r {
                self.live.lock().unwrap().entry(hash_of(&h)).or_default().error = explain(&format!("{e:#}"));
            }
            self.kick.notify_one();
        }
        for (hash, h, seen) in finished {
            self.finish(&hash, &h, seen);
        }
        for (key, p) in self.pending.lock().unwrap().iter().filter(|(_, p)| p.start.is_some()) {
            busy = true;
            out.push(json!({"id": key, "name": p.name, "state": "meta", "received": 0, "total": 0, "ts": p.added, "files": 0, "pending": true, "path": "", "folder": p.start.as_ref().map(|s| s.folder.clone())}));
        }
        self.busy.store(busy, Ordering::Relaxed);
        let nodes = s.get_dht().map_or(0, |d| d.stats().routing_table_size);
        let idle = !busy && up == 0;
        let v = json!({"t":"tor","ev":"list","items":out,"down":down,"up":up,"alt":alt,"nodes":nodes,"port":s.listen_addr().map(|a| a.port())});
        let text = v.to_string();
        let changed = {
            let mut last = self.last.lock().unwrap();
            let c = *last != text;
            *last = text;
            c
        };
        if changed {
            self.emit(v);
        }
        !idle
    }

    fn finish(&self, hash: &str, h: &Handle, announce: bool) {
        let files = h.with_metadata(|m| paths::of(&m.info)).unwrap_or_default();
        let folder = h.output_folder().to_path_buf();
        let only: Option<HashSet<usize>> = h.only_files().map(|v| v.into_iter().collect());
        for (i, f) in files.iter().enumerate() {
            if only.as_ref().is_none_or(|o| o.contains(&i)) {
                crate::shellfx::mark_web(&folder.join(f), "about:internet");
            }
        }
        // Já estava completo quando entrou: não é notícia.
        if announce {
            let name = self.store.lock().unwrap().items.get(hash).map(|m| m.name.clone()).unwrap_or_default();
            let path = if files.len() == 1 { folder.join(&files[0]) } else { folder };
            self.emit(json!({"t":"tor","ev":"done","id":hash,"name":name,"path":path}));
        }
    }

    /// Descobre o que há dentro (magnet, link ou arquivo), sem baixar nada ainda.
    fn resolve(self: &Arc<Self>, key: String, src: String, bytes: Option<Vec<u8>>, start: Option<Start>, added: u64) {
        let name = magnet(&src).map(|m| m.1).ok().filter(|n| !n.is_empty()).unwrap_or_else(|| {
            if is_magnet(&src) { "Magnet".into() } else { src.rsplit(['/', '\\']).next().unwrap_or("Torrent").chars().take(120).collect() }
        });
        let auto = start.is_some();
        self.pending.lock().unwrap().insert(key.clone(), Pending { name: name.clone(), src: src.clone(), found: None, start, task: None, added });
        if !auto {
            self.emit(json!({"t":"tor","ev":"add","key":key,"state":"resolving","name":name}));
        }
        let me = self.clone();
        let k = key.clone();
        let task = self.rt.spawn(async move {
            let r = match tokio::time::timeout(RESOLVE_LIMIT, me.look(&src, bytes)).await {
                Ok(r) => r,
                Err(_) => Err(anyhow!("Ninguém respondeu com a lista de arquivos deste magnet. Pode não haver mais ninguém compartilhando.")),
            };
            me.resolved(&k, r).await;
        });
        if let Some(p) = self.pending.lock().unwrap().get_mut(&key) {
            p.task = Some(task.abort_handle());
        }
        self.kick.notify_one();
    }

    async fn look(self: &Arc<Self>, src: &str, bytes: Option<Vec<u8>>) -> Result<Found> {
        let mut trackers = vec![];
        let add = if let Some(b) = bytes {
            AddTorrent::from_bytes(b)
        } else if is_magnet(src) {
            let (_, _, t) = magnet(src)?;
            trackers = t;
            if self.store.lock().unwrap().cfg.extra_trackers {
                trackers.extend(EXTRA_TRACKERS.iter().map(|s| s.to_string()));
            }
            AddTorrent::from_url(src.to_string())
        } else if src.starts_with("http://") || src.starts_with("https://") {
            AddTorrent::from_url(src.to_string())
        } else {
            let p = PathBuf::from(src);
            let len = std::fs::metadata(&p).context("O arquivo .torrent não está mais lá.")?.len();
            if len > 32 << 20 {
                bail!("Este arquivo é grande demais para ser um .torrent.");
            }
            AddTorrent::from_bytes(std::fs::read(&p)?)
        };
        let s = self.session().await?;
        let opts = AddTorrentOptions { list_only: true, trackers: (!trackers.is_empty()).then(|| trackers.clone()), ..Default::default() };
        match s.add_torrent(add, Some(opts)).await? {
            AddTorrentResponse::ListOnly(r) => {
                let files = paths::of(&r.info)
                    .into_iter()
                    .zip(r.info.iter_file_details_ext().map(|f| (f.details.len, f.details.attrs().padding)))
                    .map(|(p, (len, pad))| (p, len, pad))
                    .collect();
                Ok(Found {
                    bytes: r.torrent_bytes.to_vec(),
                    peers: r.seen_peers,
                    trackers,
                    files,
                    name: r.info.name().map(|n| n.to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Torrent".into()),
                    hash: r.info_hash.as_string(),
                    private: r.info.info().private,
                })
            }
            AddTorrentResponse::AlreadyManaged(_, h) => bail!("dup:{}", hash_of(&h)),
            AddTorrentResponse::Added(..) => bail!("o motor começou sem perguntar"),
        }
    }

    async fn resolved(self: &Arc<Self>, key: &str, r: Result<Found>) {
        let found = match r {
            Ok(f) => f,
            Err(e) => {
                let raw = format!("{e:#}");
                let was = self.pending.lock().unwrap().remove(key);
                self.forget_waiting(key);
                self.kick.notify_one();
                if let Some(hash) = raw.split("dup:").nth(1) {
                    self.emit(json!({"t":"tor","ev":"add","key":key,"state":"dup","hash":hash.trim()}));
                } else if let Some(p) = was {
                    self.emit(json!({"t":"tor","ev":"add","key":key,"state":"error","name":p.name,"src":p.src,"auto":p.start.is_some(),"message":explain(&raw)}));
                }
                return;
            }
        };
        let dup = match self.session().await {
            Ok(s) => Self::find(&s, &found.hash).is_ok(),
            Err(_) => false,
        };
        if dup {
            self.pending.lock().unwrap().remove(key);
            self.forget_waiting(key);
            self.emit(json!({"t":"tor","ev":"add","key":key,"state":"dup","hash":found.hash,"name":found.name}));
            return;
        }
        let (start, msg) = {
            let mut g = self.pending.lock().unwrap();
            let Some(p) = g.get_mut(key) else { return };
            p.name = found.name.clone();
            let base = self.downloads.lock().unwrap().clone();
            let files: Vec<Value> = found.files.iter().enumerate().filter(|(_, f)| !f.2).map(|(i, f)| json!([i, f.0.to_string_lossy().replace('\\', "/"), f.1])).collect();
            let msg = json!({
                "t":"tor","ev":"add","key":key,"state":"ready","name":found.name,"hash":found.hash,"private":found.private,
                "total": found.files.iter().filter(|f| !f.2).map(|f| f.1).sum::<u64>(), "files": files, "folder": base, "free": free_space(&base),
                "peers": found.peers.len(),
            });
            p.found = Some(found);
            (p.start.clone(), msg)
        };
        match start {
            Some(st) => {
                if let Err(e) = self.begin(key, st).await {
                    self.fail(&format!("{e:#}"));
                }
            }
            None => self.emit(msg),
        }
    }

    fn forget_waiting(&self, key: &str) {
        let had = {
            let mut s = self.store.lock().unwrap();
            let n = s.waiting.len();
            s.waiting.retain(|w| w.key != key);
            n != s.waiting.len()
        };
        if had {
            self.save();
        }
    }

    /// A pessoa confirmou. Se a lista de arquivos ainda não chegou, começa assim que chegar.
    async fn begin(self: &Arc<Self>, key: &str, st: Start) -> Result<()> {
        let found = {
            let mut g = self.pending.lock().unwrap();
            let p = g.get_mut(key).context("Este torrent já saiu da lista.")?;
            match p.found.take() {
                Some(f) => {
                    let added = p.added;
                    g.remove(key);
                    Some((f, added))
                }
                None => {
                    p.start = Some(st.clone());
                    // Magnet e link voltam sozinhos ao reabrir; arquivo solto resolve na hora.
                    if is_magnet(&p.src) || p.src.starts_with("http") {
                        let w = Waiting { key: key.into(), src: p.src.clone(), folder: st.folder.clone(), added: p.added };
                        let mut s = self.store.lock().unwrap();
                        s.waiting.retain(|x| x.key != key);
                        s.waiting.push(w);
                    }
                    None
                }
            }
        };
        let Some((f, added)) = found else {
            self.save();
            self.kick.notify_one();
            return Ok(());
        };
        self.forget_waiting(key);
        let base = if st.folder.is_empty() { self.downloads.lock().unwrap().clone() } else { PathBuf::from(&st.folder) };
        let folder = folder_for(&base, &f.name, f.files.len());
        self.insert(f.bytes, folder, st.only, f.trackers, f.peers, f.private, Meta { name: f.name, added, stopped: st.paused, ..Default::default() }).await
    }

    #[allow(clippy::too_many_arguments)]
    async fn insert(self: &Arc<Self>, bytes: Vec<u8>, folder: PathBuf, only: Option<Vec<usize>>, mut trackers: Vec<String>, peers: Vec<SocketAddr>, private: bool, mut meta: Meta) -> Result<()> {
        let s = self.session().await?;
        let (extra, limit) = {
            let st = self.store.lock().unwrap();
            if meta.order == 0 {
                meta.order = st.items.values().map(|m| m.order).max().unwrap_or(0) + 1;
            }
            (st.cfg.extra_trackers, st.cfg.peers as usize)
        };
        if extra && !private {
            trackers.extend(EXTRA_TRACKERS.iter().map(|s| s.to_string()));
        } else if private {
            trackers.retain(|t| !EXTRA_TRACKERS.contains(&t.as_str()));
        }
        trackers.sort();
        trackers.dedup();
        std::fs::create_dir_all(&folder).with_context(|| format!("{}", folder.display()))?;
        let opts = AddTorrentOptions {
            paused: meta.stopped,
            only_files: only,
            // Arquivo que já está lá é conferido e aproveitado, nunca zerado.
            overwrite: true,
            output_folder: Some(folder.to_string_lossy().into_owned()),
            initial_peers: (!peers.is_empty()).then_some(peers),
            peer_limit: Some(limit),
            trackers: (!trackers.is_empty()).then_some(trackers),
            ..Default::default()
        };
        let _disk = self.disk.lock().await;
        match s.add_torrent(AddTorrent::from_bytes(bytes), Some(opts)).await? {
            AddTorrentResponse::Added(_, h) => {
                let hash = hash_of(&h);
                self.live.lock().unwrap().remove(&hash);
                self.store.lock().unwrap().items.insert(hash, meta);
                self.save();
                self.kick.notify_one();
                Ok(())
            }
            _ => bail!("Este torrent já está na lista."),
        }
    }

    /// Tira do motor e põe de volta: confere tudo de novo, na mesma pasta ou em outra.
    async fn readd(self: &Arc<Self>, hash: &str, to: Option<PathBuf>) -> Result<()> {
        let s = self.session().await?;
        let h = Self::find(&s, hash)?;
        let (bytes, files, private) = h.with_metadata(|m| (m.torrent_bytes.to_vec(), paths::of(&m.info), m.info.info().private))?;
        let trackers: Vec<String> = h.shared().trackers.iter().map(|t| t.to_string()).collect();
        let from = h.output_folder().to_path_buf();
        let only = h.only_files();
        let name = h.name().unwrap_or_default();
        let mut meta = self.store.lock().unwrap().items.get(hash).cloned().unwrap_or_default();
        meta.done = 0;
        meta.seen = false;
        s.delete(TorrentIdOrHash::Hash(h.info_hash()), false).await?;
        drop(h);
        let mut folder = from.clone();
        let mut moved = Ok(());
        if let Some(base) = to {
            let target = folder_for(&base, &name, files.len());
            if target != from {
                let (a, b, f) = (from.clone(), target.clone(), files.clone());
                moved = tokio::task::spawn_blocking(move || move_files(&a, &b, &f)).await.map_err(|e| anyhow!("{e}"))?;
                if moved.is_ok() {
                    folder = target;
                }
            }
        }
        // Mesmo se a mudança falhar, o torrent volta para a lista onde estava.
        self.insert(bytes, folder, only, trackers, vec![], private, meta).await?;
        moved
    }

    async fn remove(self: &Arc<Self>, hash: &str, files_too: bool) -> Result<()> {
        if let Some(p) = self.pending.lock().unwrap().remove(hash) {
            if let Some(t) = p.task {
                t.abort();
            }
            self.forget_waiting(hash);
            self.kick.notify_one();
            return Ok(());
        }
        let s = self.session().await?;
        let h = Self::find(&s, hash)?;
        let files = h.with_metadata(|m| paths::of(&m.info)).unwrap_or_default();
        let folder = h.output_folder().to_path_buf();
        let _disk = self.disk.lock().await;
        s.delete(TorrentIdOrHash::Hash(h.info_hash()), false).await?;
        drop(h);
        self.store.lock().unwrap().items.remove(hash);
        self.save();
        self.kick.notify_one();
        self.emit(json!({"t":"tor","ev":"removed","id":hash}));
        if files_too {
            tokio::task::spawn_blocking(move || trash(&folder, &files)).await.map_err(|e| anyhow!("{e}"))??;
        }
        Ok(())
    }

    fn detail(&self, s: &Arc<Session>, hash: &str) -> Result<Value> {
        let h = Self::find(s, hash)?;
        let stats = h.stats();
        let only: Option<HashSet<usize>> = h.only_files().map(|v| v.into_iter().collect());
        let (files, piece, private, comment) = h.with_metadata(|m| {
            let names = paths::of(&m.info);
            let files: Vec<Value> = m
                .file_infos
                .iter()
                .zip(names)
                .enumerate()
                .filter(|(_, (f, _))| !f.attrs.padding)
                .map(|(i, (f, n))| {
                    json!([i, n.to_string_lossy().replace('\\', "/"), f.len, stats.file_progress.get(i).copied().unwrap_or(0), only.as_ref().is_none_or(|o| o.contains(&i))])
                })
                .collect();
            (files, m.info.info().piece_length, m.info.info().private, String::new())
        })?;
        let mut peers: Vec<Value> = vec![];
        if let Some(l) = h.live() {
            let snap = l.per_peer_stats_snapshot(Default::default());
            peers = snap
                .peers
                .into_iter()
                .map(|(addr, p)| json!([addr, p.client_name.unwrap_or_default(), p.conn_kind.map(|k| k.to_string()).unwrap_or_default(), p.counters.fetched_bytes, p.counters.uploaded_bytes]))
                .collect();
        }
        let (map, pieces) = librqbit::Api::new(s.clone(), None)
            .api_dump_haves(TorrentIdOrHash::Hash(h.info_hash()))
            .map(|(bf, n)| (piece_map(n as usize, |i| bf.get(i).is_some_and(|b| *b)), n))
            .unwrap_or_default();
        let trackers: Vec<String> = h.shared().trackers.iter().map(|t| t.to_string()).collect();
        let magnet_trackers: Vec<String> = trackers.iter().filter(|t| !EXTRA_TRACKERS.contains(&t.as_str())).cloned().collect();
        let name = self.store.lock().unwrap().items.get(hash).map(|m| m.name.clone()).unwrap_or_default();
        Ok(json!({
            "t":"tor","ev":"detail","id":hash,"files":files,"peers":peers,"trackers":trackers,"map":map,"pieces":pieces,
            "pieceLen":piece,"private":private,"comment":comment,"folder":h.output_folder(),"magnet":magnet_of(hash, &name, &magnet_trackers),
        }))
    }

    /// Endereço local que toca um arquivo do torrent, mesmo pela metade.
    async fn play(self: &Arc<Self>, hash: &str, file: usize, outside: bool) -> Result<()> {
        let s = self.session().await?;
        let h = Self::find(&s, hash)?;
        let name = h.with_metadata(|m| paths::of(&m.info).get(file).cloned())?.context("Este arquivo não existe no torrent.")?;
        let title = name.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        // Arquivo desmarcado entra na lista: não dá para tocar o que não está vindo.
        if let Some(mut only) = h.only_files() {
            if !only.contains(&file) {
                only.push(file);
                s.update_only_files(&h, &only.into_iter().collect()).await?;
            }
        }
        if !h.stats().finished {
            if let Some(m) = self.store.lock().unwrap().items.get_mut(hash) {
                m.stopped = false;
                m.order = m.order.min(0) - 1;
            }
            self.kick.notify_one();
        }
        let me = self.clone();
        let srv = self.stream.get_or_try_init(|| stream::Server::start(me)).await?;
        let url = srv.url(hash, file, &title);
        if outside {
            let list = self.dir.join("assistir.m3u8");
            std::fs::write(&list, format!("#EXTM3U\n#EXTINF:-1,{title}\n{url}\n"))?;
            crate::system::open_path(&list.to_string_lossy());
        } else {
            self.emit(json!({"t":"tor","ev":"play","id":hash,"file":file,"name":title,"url":url,"mime":stream::mime(&title)}));
        }
        Ok(())
    }

    async fn configure(self: &Arc<Self>, v: Value) -> Result<()> {
        let (old, new) = {
            let mut s = self.store.lock().unwrap();
            let old = s.cfg.clone();
            let mut cur = serde_json::to_value(&old)?;
            if let (Some(c), Some(n)) = (cur.as_object_mut(), v.as_object()) {
                for (k, x) in n {
                    c.insert(k.clone(), x.clone());
                }
            }
            let new: Cfg = serde_json::from_value::<Cfg>(cur).map_err(|_| anyhow!("Valor inválido."))?.sane();
            if !new.proxy.is_empty() && !(new.proxy.starts_with("socks5://") && url::Url::parse(&new.proxy).is_ok_and(|u| u.has_host() && u.port().is_some())) {
                bail!("O proxy precisa ser assim: socks5://endereço:porta");
            }
            s.cfg = new.clone();
            (old, new)
        };
        self.save();
        self.emit(self.config());
        let mut slot = self.session.lock().await;
        if let Some(s) = slot.clone() {
            if new.needs_restart(&old) {
                slot.take();
                // Encerra de verdade antes de religar: a porta e os arquivos precisam soltar.
                s.stop().await;
                drop(s);
                drop(slot);
                self.live.lock().unwrap().clear();
                self.session().await?;
            } else {
                self.apply_limits(&s);
            }
        }
        self.kick.notify_one();
        Ok(())
    }

    pub fn config(&self) -> Value {
        json!({"t":"tor","ev":"cfg","cfg":self.store.lock().unwrap().cfg})
    }

    pub fn handle(self: &Arc<Self>, v: Value) {
        let me = self.clone();
        self.rt.spawn(async move {
            if let Err(e) = me.op(&v).await {
                me.fail(&format!("{e:#}"));
            }
        });
    }

    async fn op(self: &Arc<Self>, v: &Value) -> Result<()> {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let ids = || -> Vec<String> {
            v["ids"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_else(|| vec![s("id")])
        };
        match v["op"].as_str().unwrap_or("") {
            // magnet, link http ou caminho de um .torrent; `data` = o arquivo em base64
            "add" => {
                let data = v["data"].as_str().map(|d| base64::engine::general_purpose::STANDARD.decode(d)).transpose().map_err(|_| anyhow!("Arquivo .torrent ilegível."))?;
                let src = s("src").trim().to_string();
                if data.is_none() && !is_magnet(&src) && !src.starts_with("http://") && !src.starts_with("https://") && !src.to_lowercase().ends_with(".torrent") {
                    bail!("Isto não é um magnet, um link nem um arquivo .torrent.");
                }
                if is_magnet(&src) {
                    let (hash, ..) = magnet(&src)?;
                    let has = self.store.lock().unwrap().items.contains_key(&hash);
                    if has {
                        self.emit(json!({"t":"tor","ev":"add","key":s("key"),"state":"dup","hash":hash}));
                        return Ok(());
                    }
                }
                let key = if s("key").is_empty() { format!("t{}-{}", now(), self.seq.fetch_add(1, Ordering::Relaxed)) } else { s("key") };
                self.resolve(key, src, data, None, now());
                Ok(())
            }
            "start" => {
                let only = v["only"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect());
                self.begin(&s("key"), Start { folder: s("folder"), only, paused: v["paused"].as_bool().unwrap_or(false) }).await
            }
            "drop" => {
                // Fechou a janela de adicionar sem confirmar.
                let mut g = self.pending.lock().unwrap();
                if g.get(&s("key")).is_some_and(|p| p.start.is_none()) {
                    if let Some(t) = g.remove(&s("key")).and_then(|p| p.task) {
                        t.abort();
                    }
                }
                Ok(())
            }
            "space" => {
                let dir = PathBuf::from(s("folder"));
                self.emit(json!({"t":"tor","ev":"space","folder":s("folder"),"free":free_space(&dir)}));
                Ok(())
            }
            op @ ("pause" | "resume" | "keep" | "top") => {
                {
                    let mut st = self.store.lock().unwrap();
                    let min = st.items.values().map(|m| m.order).min().unwrap_or(0);
                    for (i, id) in ids().iter().enumerate() {
                        if let Some(m) = st.items.get_mut(id) {
                            match op {
                                "pause" => m.stopped = true,
                                "resume" => {
                                    m.stopped = false;
                                    // Retomar um concluído = continuar semeando.
                                    m.keep = m.keep || (m.done != 0 && m.goal);
                                }
                                "keep" => m.keep = v["on"].as_bool().unwrap_or(!m.keep),
                                _ => m.order = min - 1 - i as i64,
                            }
                        }
                    }
                }
                self.save();
                if op == "resume" {
                    // Um torrent com erro só volta pela mão da pessoa.
                    let s = self.session().await?;
                    for id in ids() {
                        if let Ok(h) = Self::find(&s, &id) {
                            if matches!(h.stats().state, St::Error) {
                                s.unpause(&h).await?;
                            }
                        }
                    }
                }
                self.kick.notify_one();
                Ok(())
            }
            "remove" => {
                for id in ids() {
                    self.remove(&id, v["files"].as_bool().unwrap_or(false)).await?;
                }
                Ok(())
            }
            "only" => {
                let only: HashSet<usize> = v["only"].as_array().map(|a| a.iter().filter_map(|x| x.as_u64().map(|n| n as usize)).collect()).unwrap_or_default();
                if only.is_empty() {
                    bail!("Deixe pelo menos um arquivo marcado.");
                }
                let ses = self.session().await?;
                let h = Self::find(&ses, &s("id"))?;
                ses.update_only_files(&h, &only).await?;
                self.kick.notify_one();
                self.emit(self.detail(&ses, &s("id"))?);
                Ok(())
            }
            "recheck" => self.readd(&s("id"), None).await,
            "move" => self.readd(&s("id"), Some(PathBuf::from(s("folder")))).await,
            "detail" => {
                let ses = self.session().await?;
                self.emit(self.detail(&ses, &s("id"))?);
                Ok(())
            }
            "play" => self.play(&s("id"), v["file"].as_u64().unwrap_or(0) as usize, v["outside"].as_bool().unwrap_or(false)).await,
            "cfg" => self.configure(v["cfg"].clone()).await,
            "sync" => {
                self.last.lock().unwrap().clear();
                self.emit(self.config());
                self.kick.notify_one();
                Ok(())
            }
            _ => Ok(()),
        }
    }

    /// Ao fechar o Solas: guarda tudo e avisa os pares, sem segurar a saída.
    pub fn shutdown(&self) {
        if !self.running.load(Ordering::Relaxed) {
            return;
        }
        self.save();
        let (tx, rx) = std::sync::mpsc::channel();
        let slot = self.session.try_lock().ok().and_then(|mut g| g.take());
        if let Some(s) = slot {
            self.rt.spawn(async move {
                s.stop().await;
                let _ = tx.send(());
            });
            let _ = rx.recv_timeout(Duration::from_millis(1500));
        }
    }
}

/// O mapa de peças em 160 faixas: quanto de cada uma já chegou (0 a 9, um dígito por faixa).
fn piece_map(total: usize, have: impl Fn(usize) -> bool) -> String {
    let n = total.min(160);
    (0..n)
        .map(|b| {
            let (a, z) = (b * total / n, ((b + 1) * total / n).max(b * total / n + 1));
            let got = (a..z).filter(|i| have(*i)).count();
            let full = got == z - a;
            let d = if full { 9 } else if got == 0 { 0 } else { (got * 8 / (z - a)).clamp(1, 8) };
            char::from(b'0' + d as u8)
        })
        .collect()
}

fn move_files(from: &Path, to: &Path, files: &[PathBuf]) -> Result<()> {
    for f in files {
        let (a, b) = (from.join(f), to.join(f));
        if !a.is_file() {
            continue;
        }
        if b.exists() {
            bail!("Já existe “{}” na pasta escolhida.", f.display());
        }
    }
    let mut done: Vec<&PathBuf> = vec![];
    for f in files {
        let (a, b) = (from.join(f), to.join(f));
        if !a.is_file() {
            continue;
        }
        if let Some(p) = b.parent() {
            std::fs::create_dir_all(p)?;
        }
        // Entre discos não há como renomear: copia, confere o tamanho e só então apaga.
        let r = std::fs::rename(&a, &b).or_else(|_| {
            let n = std::fs::copy(&a, &b)?;
            if n != std::fs::metadata(&a)?.len() {
                return Err(std::io::Error::other("cópia incompleta"));
            }
            std::fs::remove_file(&a)
        });
        if let Err(e) = r {
            for d in done {
                let _ = std::fs::rename(to.join(d), from.join(d));
            }
            return Err(anyhow!(e).context("Não deu para mover os arquivos"));
        }
        done.push(f);
    }
    clean_dirs(from, files);
    Ok(())
}

/// Tira só as pastas que ficaram vazias, da mais funda para a mais rasa.
fn clean_dirs(root: &Path, files: &[PathBuf]) {
    if files.len() < 2 {
        return;
    }
    let mut dirs: Vec<PathBuf> = files.iter().flat_map(|f| f.ancestors().skip(1).map(|a| root.join(a)).collect::<Vec<_>>()).collect();
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    dirs.dedup();
    for d in dirs {
        // remove_dir falha com a pasta ocupada: é o que queremos.
        let _ = std::fs::remove_dir(d);
    }
}

/// Manda os arquivos do torrent para a Lixeira. O que não é dele fica.
fn trash(folder: &Path, files: &[PathBuf]) -> Result<()> {
    let mine: HashSet<String> = files.iter().map(|f| folder.join(f).to_string_lossy().to_lowercase()).collect();
    let list: Vec<PathBuf> = files.iter().map(|f| folder.join(f)).filter(|p| p.is_file()).collect();
    if list.is_empty() {
        clean_dirs(folder, files);
        return Ok(());
    }
    let only_mine = files.len() > 1 && all_inside(folder, &mine, 0);
    let what = if only_mine { vec![folder.to_path_buf()] } else { list };
    // O motor solta os arquivos logo depois de sair da lista; espera um pouco se preciso.
    let mut last = Ok(());
    for wait in [0u64, 400, 1200] {
        std::thread::sleep(Duration::from_millis(wait));
        last = crate::shellfx::recycle(&what);
        if last.is_ok() {
            break;
        }
    }
    clean_dirs(folder, files);
    last.map_err(|e| anyhow!("Os arquivos saíram da lista, mas não foram para a Lixeira: {e}"))
}

fn all_inside(dir: &Path, mine: &HashSet<String>, depth: u8) -> bool {
    let Ok(rd) = std::fs::read_dir(dir) else { return false };
    depth < 32
        && rd.flatten().all(|e| {
            let p = e.path();
            match e.file_type() {
                Ok(t) if t.is_dir() => all_inside(&p, mine, depth + 1),
                Ok(t) if t.is_file() => mine.contains(&p.to_string_lossy().to_lowercase()),
                _ => false,
            }
        })
}

#[cfg(test)]
mod tests;

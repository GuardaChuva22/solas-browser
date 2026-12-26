//! Solas — navegador leve com interface de vidro.
//!
//! Arquitetura:
//! - Rust é o "adaptador de motor": janela nativa (Mica), uma WebView por aba,
//!   bloqueio de rede, captura de quadros, atalhos e persistência.
//! - A moldura (abas, workspaces, endereço, painéis) é uma camada HTML
//!   transparente sobre o Mica. Ela é a dona do estado de organização e fala
//!   com o Rust por mensagens JSON. Trocar o motor (ex.: Servo) não muda a UI.
//!
//! Técnicas de economia de memória:
//! - Um único ambiente WebView2 para tudo: um processo de navegador, um de GPU
//!   e um de rede compartilhados entre interface e abas.
//! - Abas novas e abas restauradas não têm WebView até receberem uma URL /
//!   serem abertas (a página inicial é desenhada pela própria moldura).
//! - Abas ocultas recebem `MemoryUsageTargetLevel::Low` (o motor apara caches
//!   sem congelar a página) e voltam ao normal ao aparecer.
//! - `--process-per-site`: abas do mesmo site dividem um processo.
//! - Bloqueio de anúncios antes da rede corta scripts, imagens e iframes inteiros.
//! - Motor de filtros compilado e serializado em disco (partida sem recompilar).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod capture;
mod browser;
mod comp;
mod ai;
mod discord;
mod dlhub;
mod downloads;
mod fastdl;
mod shellfx;
mod torrents;
mod extensions;
mod importer;
mod cookies;
mod updater;
mod install;
mod addresses;
mod eyedrop;
mod media;
mod passwords;
mod cofre;
mod geo;
mod popup;
mod power;
mod shield;
mod site;
mod backup;
mod page;
mod store;
mod system;
mod default_browser;
mod webfetch;
mod wa_web;
#[cfg(test)]
mod ui_vidro;

use base64::Engine as _;
use serde_json::{json, Value};
use std::borrow::Cow;
use std::cell::{Cell, LazyCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, DeviceEventFilter, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::platform::windows::WindowBuilderExtWindows;
use tao::window::{Fullscreen, ResizeDirection, Window, WindowBuilder};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{Interface, HSTRING, PWSTR};
use windows::Win32::System::Com::IStream;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::Shell::SHCreateMemStream;
use wry::http::{Request, Response};
use wry::{Rect, WebView, WebViewBuilder, WebViewBuilderExtWindows};

// ───────────────────────────── eventos ─────────────────────────────

#[derive(Debug)]
enum Ev {
    Browser(browser::Request),
    /// pedido do proxy local de fetch pelo navegador (conectores atrás de anti-robô)
    WebFetch(webfetch::Req),
    WebFetchReady(usize),
    /// documento exportado: página oculta carregou / PDF gravado
    PdfReady,
    PdfDone(bool),
    Ipc(String),
    Tab(String, TabEv),
    ShieldReady(PathBuf, bool),
    UboReady(String),
    /// extensão baixada, esperando o dono confirmar as permissões (ou o motivo de não dar)
    ExtStaged(String, std::result::Result<extensions::Ext, String>),
    /// extensões prontas para entrar no perfil sem o dono pedir uma a uma (importação, atualização)
    ExtInstall(Vec<extensions::Ext>),
    /// o motor terminou: (nome, erro)
    ExtDone(String, Option<String>),
    /// abrir o popup de uma extensão: id e ponto físico (canto superior direito)
    ExtPopup(String, i32, i32),
    ExtIpc(String),
    /// uma extensão abriu uma página fora do Solas (alvo do DevTools, endereço, vezes conferida)
    ExtPage(String, String, u8),
    /// o motor destruiu a página (ex.: `chrome.windows.remove`): fecha a aba dela, se ainda existir
    TargetGone(String),
    /// há pedido de janela nova na fila (ver `popup.rs`)
    Popup,
    /// a faixa do endereço de um pop-up carregou
    PopBar,
    /// download grande no navegador: dá para acelerar? (id, origem, tamanho)
    FastTry(String, fastdl::Origin, u64),
    FastGo(String, fastdl::Origin, fastdl::Probe),
    FastOut(fastdl::Out),
    /// endereço, aba de origem, em segundo plano
    OpenUrl(String, Option<String>, bool),
    Tick,
    Suspended(String, bool),
    /// outra instância pediu para aparecer / clique na bandeja
    ShowMain,
    /// abrir a tela congelada: "quick" (print rápido), "edit" (editor) ou "color" (seletor de cor)
    Capture(&'static str),
    /// mostrar o painel de cores (com uma cor nova, ou como estava)
    Picker(Option<String>),
    PickerIpc(String),
    /// clique direito na bandeja (posição física)
    TrayMenu(i32, i32),
    /// mensagens das janelas auxiliares (captura e cards)
    CapIpc(String),
    FloatIpc(String),
    /// captura finalizada: (copiou, caminho salvo)
    CapDone(bool, Option<String>),
    /// card de notificação do sistema (JSON)
    Toast(String),
    /// a interface não respondeu ao pedido de saída
    ForceQuit,
    /// texto novo na área de transferência (vigia) / pedido explícito de baixar o link copiado
    Clip(String),
    ClipForce(String),
    /// notícias de um download de vídeo (sondagem, progresso, fim…)
    Dl(u64, Value),
    MediaIpc(String),
    /// a janela de cards mudou de monitor/DPI: recoloca no lugar e tamanho certos
    Replace(bool),
    /// clique fora do menu da bandeja
    MenuOutside,
    /// conta-gotas ao vivo: clique/tecla, pixels em volta do cursor, mensagens da lente
    PickIn(eyedrop::Input),
    PickFrame(Vec<u8>),
    LensIpc(String),
    /// eventos do cliente Discord nativo em Rust
    Discord(Value),
    /// atalho global do Windows acionado para o Discord (Mute, Deafen, Disconnect, Toggle)
    DiscordHotkey(String),
    /// WhatsApp Web na gaveta (webview, agentes e notificações)
    Wa(wa_web::Msg),
    /// eventos da Área de IA Agêntica em Rust
    Ai(Value),
    WinActive(bool),
    /// recado pronto para a interface, vindo de outra thread
    Ui(Value),
    /// clique numa das páginas da tela dividida (`true` = a da direita)
    Pane(bool),
    /// resultados das senhas/importação (rodam fora da thread da interface)
    Pw(Value),
    /// cookies (contas logadas) trazidos de outro navegador, para injetar na sessão do WebView2
    ImportCookies(Vec<cookies::Cookie>),
    /// atualização baixada e verificada (pasta de preparo, versão): guarda e avisa na tela
    UpdateReady(PathBuf, String),
    /// eventos de downloads do navegador (WebView2 DownloadOperation)
    BrowserDl(Value),
    /// polling periódico dos downloads ativos (400 ms enquanto houver download em andamento)
    BrowserDlPoll,
    /// mudança de estado de um download específico do WebView2
    BrowserDlState(String),
    /// resultados assíncronos de busca/geocodificação reversa do spoofer de localização
    Geo(Value),
    /// falha de processo na WebView da interface (frame isolado, GPU ou renderer)
    UiProcessFailed(&'static str),
}

#[derive(Debug)]
enum TabEv {
    Title(String),
    /// endereço novo; `false` = navegação interna (pushState), sem documento novo
    Url(String, bool),
    /// destino do link sob o mouse
    Status(String),
    Loading(bool),
    Favicon(String),
    History,
    Audio(bool),
    Fullscreen(bool),
    Crashed(String),
    Blocked,
    Accel(String),
    CloseReq,
    NavDone(bool, i32),
    Find(i32, i32),
    /// zoom mudado pelo usuário na página + endereço dela
    Zoom(f64, String),
    /// mensagem do script de senhas da página + endereço real dela
    Pw(Value, String),
    /// "Adicionar ao Solas" clicado numa página da Chrome Web Store
    ExtAdd(String),
    /// campo de endereço em foco, ou endereço escolhido
    Addr(Value, String),
    /// ação do Solas escolhida no menu do botão direito
    Menu(&'static str, Value),
    /// modo leitura: preferência mudada na barra dele, ou fechado
    Reader(Value),
}

/// Popup de extensão: mede o conteúdo (como o Chrome faz) e fecha com Esc.
const EXT_POPUP_JS: &str = r#"(()=>{if(window.top!==window||location.pathname==='/solas-click.html')return;const P=m=>window.ipc.postMessage(JSON.stringify(m));let lw=0,lh=0,q=0;
const meas=()=>{q=0;const d=document.documentElement,b=document.body;if(!b)return;const o=d.style.width;d.style.width='max-content';const cs=getComputedStyle(b);
let w=Math.max(b.getBoundingClientRect().width+parseFloat(cs.marginLeft)+parseFloat(cs.marginRight),b.scrollWidth);d.style.width=o;if(d.scrollWidth>innerWidth)w=Math.max(w,d.scrollWidth);if(w<200)w=380;
const h=Math.max(d.offsetHeight,b.scrollHeight>innerHeight?b.scrollHeight:0,b.offsetHeight);const W=Math.ceil(w),H=Math.ceil(h);
if(W!==lw||H!==lh){lw=W;lh=H;P({t:'size',w:W,h:H})}};
const ask=()=>{if(!q)q=setTimeout(meas,50)};addEventListener('DOMContentLoaded',()=>{ask();new ResizeObserver(ask).observe(document.body);new MutationObserver(ask).observe(document.body,{childList:true,subtree:true})});
addEventListener('load',()=>{ask();setTimeout(ask,400);setTimeout(ask,1200)});addEventListener('keydown',e=>{if(e.key==='Escape'&&!e.defaultPrevented)P({t:'close'})})})();"#;

// ───────────────────────────── diretórios ─────────────────────────────

/// Um login enviado numa página.
struct PwSent {
    origin: String,
    url: String,
    user: String,
    pass: String,
    /// contas já salvas que ficaram com a senha velha (vazio = conta nova)
    update: Vec<String>,
    /// formulário de cadastro ou troca de senha
    nw: bool,
    at: Instant,
}

struct Dirs {
    web: PathBuf,
    data: PathBuf,
    shield: PathBuf,
}

impl Dirs {
    fn new() -> Self {
        let base = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Solas");
        let d = Dirs { web: base.join("web"), data: base.join("data"), shield: base.join("shield") };
        for p in [&d.web, &d.data, &d.shield] {
            let _ = std::fs::create_dir_all(p);
        }
        d
    }
    fn read(&self, key: &str) -> Value {
        store::read(&self.data.join(format!("{key}.json")))
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(Value::Null)
    }
}

/// Janela anônima: processo separado, perfil WebView2 temporário e nada gravado em disco.
static INCOGNITO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn incognito() -> bool {
    INCOGNITO.load(std::sync::atomic::Ordering::Relaxed)
}

const SAVE_KEYS: &[&str] = &["session", "history", "bookmarks", "settings", "downloads", "readlater"];

// ───────────────────────────── estado ─────────────────────────────

struct TabShared {
    /// alvo desta WebView no motor (ver `ext_watch_pages`)
    target: RefCell<String>,
    /// pop-up em janela própria do sistema, fora das abas (ver `popup.rs`)
    own_window: bool,
    access: browser::Access,
    main_url: RefCell<String>,
    blocked: Cell<u32>,
    find_hooked: Cell<bool>,
    audio: Cell<bool>,
    /// desde quando a aba está escondida (None = visível)
    hidden_at: Cell<Option<Instant>>,
    suspended: Cell<bool>,
    /// última simulação de localização aplicada via CDP nesta aba
    geo_applied: RefCell<Option<geo::AppliedGeo>>,
    /// referência ao repositório de regras de localização
    geo: Rc<RefCell<geo::GeoStore>>,
    /// zoom que o Solas aplicou por último (diferente disso = o usuário mexeu)
    zoom: Cell<f64>,
    /// id do script que repõe o volume da aba a cada documento novo
    vol_script: RefCell<Option<String>>,
}

struct Tab {
    wv: comp::CompWebView,
    sh: Rc<TabShared>,
}

const VOLUME_JS: &str = include_str!("tab_volume.js");

unsafe fn add_volume_js(core: &ICoreWebView2) {
    let _ = core.AddScriptToExecuteOnDocumentCreated(
        &HSTRING::from(VOLUME_JS),
        &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(()))),
    );
}

/// Aplica o volume na página atual; com `keep`, também nas próximas que a aba abrir.
unsafe fn set_tab_volume(core: &ICoreWebView2, sh: &Rc<TabShared>, vol: f64, keep: bool) {
    let js = HSTRING::from(format!("window.__solasVol&&__solasVol({vol})"));
    let _ = core.ExecuteScript(&js, &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))));
    if keep {
        let (c, sh) = (core.clone(), sh.clone());
        let _ = core.AddScriptToExecuteOnDocumentCreated(
            &js,
            &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |err, id| {
                err?;
                if let Some(old) = sh.vol_script.replace(Some(id)) {
                    let _ = c.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(old));
                }
                Ok(())
            })),
        );
    }
}

/// Chave do zoom salvo: o site (sem `www.`), como nos outros navegadores.
fn zoom_host(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    let h = u.host_str()?;
    Some(h.strip_prefix("www.").unwrap_or(h).to_string())
}

/// Página fechada que segue viva, oculta, até o download dela terminar.
#[allow(dead_code)] // mantido vivo: soltar cancela o download
enum Drain {
    Tab(Tab),
    Pop(popup::PopWin),
}

type OnDemand<T> = LazyCell<T, Box<dyn FnOnce() -> T>>;

struct App {
    me: Weak<RefCell<Option<App>>>,
    window: Rc<Window>,
    comp: Rc<comp::CompHost>,
    ui: comp::CompWebView,
    /// Página vazia no perfil dos sites: dá acesso a extensões, cookies e permissões dele.
    web: comp::CompWebView,
    env: ICoreWebView2Environment,
    tabs: HashMap<String, Tab>,
    /// volume de cada aba (0 a 1); ausente = 100%
    vols: HashMap<String, f64>,
    /// zoom salvo por site; ausente = 100%
    zooms: HashMap<String, f64>,
    shown: Option<String>,
    /// tela dividida em volta da aba da frente
    split: Option<Split>,
    insets: [f64; 4],
    overlay: bool,
    fullscreen: bool,
    ui_crashes: Vec<Instant>,
    ui_ready: bool,
    proxy: EventLoopProxy<Ev>,
    dirs: Rc<Dirs>,
    shield_on: Rc<Cell<bool>>,
    ubo: Rc<RefCell<Option<ICoreWebView2BrowserExtension>>>,
    // ── extensões do Chrome ──
    ext_root: PathBuf,
    exts: Rc<RefCell<Vec<extensions::Ext>>>,
    ext_com: Rc<RefCell<HashMap<String, ICoreWebView2BrowserExtension>>>,
    /// baixadas, esperando confirmação
    ext_staged: HashMap<String, extensions::Ext>,
    ext_pop: Option<ExtPop>,
    ext_quiet: Option<Instant>,
    /// Alvos CDP das WebViews do Solas: nunca são páginas soltas de extensão.
    own_targets: Rc<RefCell<HashSet<String>>>,
    blocked_dirty: bool,
    last_flush: Instant,
    popup_seq: u32,
    pop_jobs: popup::Queue,
    /// pop-ups em janela própria
    pops: HashMap<String, popup::PopWin>,
    /// último pop-up ligado (ver `popup_settling`)
    popup_at: Option<Instant>,
    closing: bool,
    /// suspender abas escondidas há 30 s (nunca as que tocam som)
    suspend_bg: bool,
    /// economia automática quando o PC está ocupado (jogo, tela cheia, memória)
    auto_eco: bool,
    eco: Option<&'static str>,
    eco_clear: u8,
    // ── núcleo residente ──
    /// janela principal escondida na bandeja
    in_tray: bool,
    /// fechar a janela mantém o Solas na bandeja
    bg_run: bool,
    #[allow(dead_code)] // mantido vivo: soltar remove o ícone
    tray: Option<tray_icon::TrayIcon>,
    #[allow(dead_code)] // mantido vivo: soltar cancela os atalhos globais
    hotkeys: Option<global_hotkey::GlobalHotKeyManager>,
    dc_hotkeys: Vec<global_hotkey::hotkey::HotKey>,
    dc_hk_map: Arc<Mutex<HashMap<u32, String>>>,
    hk_prt: Option<bool>,
    hk_alt: bool,
    /// tema e sons repassados às janelas auxiliares
    sub_cfg: Value,
    // ── captura ──
    store: Arc<capture::Store>,
    cap: Option<Sub>,
    cap_busy: Option<Instant>,
    cap_seq: u64,
    cap_rect: (i32, i32, i32, i32),
    cap_save: bool,
    cap_prt: bool,
    cap_mode: &'static str,
    // ── seletor de cor ──
    picker: Option<Sub>,
    picker_placed: bool,
    /// o conta-gotas saiu do painel: o resultado volta para ele
    picker_return: bool,
    /// { history: ["#RRGGBB"…], fmt: "hex" } — em data/colors.json
    colors: Value,
    color_key: bool,
    // ── cards flutuantes (notificações e menu da bandeja) ──
    float: Option<Sub>,
    float_kind: &'static str,
    float_anchor: Option<(i32, i32)>,
    /// quando o menu abriu e se ele chegou a receber o foco (perda de foco logo ao abrir não fecha)
    menu_at: Instant,
    menu_focused: bool,
    // ── vídeos de links copiados ──
    media: Option<Sub>,
    /// altura física do painel de downloads (0 = escondido) e o ponto onde ele apareceu
    media_h: i32,
    media_wa: Option<(i32, i32)>,
    /// onde os cards foram postos (x, y, w, h físicos): reaplicado se o Windows mexer por DPI
    media_rect: (i32, i32, i32, i32),
    float_rect: (i32, i32, i32, i32),
    /// notificações seguradas enquanto outro programa está em tela cheia
    held_toasts: std::collections::VecDeque<Value>,
    /// cards prontos que não foram postos na tela pelo mesmo motivo
    float_parked: bool,
    media_parked: bool,
    /// tamanho lógico do painel de cores (para refazer ao trocar de monitor arrastando)
    picker_lsz: (f64, f64),
    /// lente do conta-gotas e o tamanho lógico dela
    lens: Option<Sub>,
    lens_lsz: (f64, f64),
    dl: HashMap<u64, DlJob>,
    dl_seq: u64,
    dl_on: bool,
    dl_fx: bool,
    dl_q: u64,
    dl_skip_setup: bool,
    dl_recent: Vec<(String, Instant)>,
    /// atualização já baixada e verificada, esperando a troca ao sair (ou "Reiniciar agora")
    pending_update: RefCell<Option<PathBuf>>,
    /// checar e baixar atualizações do Solas automaticamente (Configurações)
    auto_update: bool,
    // ── downloads do navegador (WebView2) ──
    bdl: Rc<RefCell<downloads::DownloadRegistry>>,
    /// downloads em várias conexões e torrents (ver `dlhub.rs`)
    fast: Arc<fastdl::Fast>,
    tor: Option<Arc<torrents::Torrents>>,
    dl_booted: bool,
    /// segurando a suspensão do Windows
    dl_holds: bool,
    /// abas fechadas pelo usuário ou por window.close() enquanto ainda há download ativo nelas
    draining_tabs: HashMap<String, Drain>,
    // ── cliente Discord nativo em Rust ──
    discord: discord::DiscordClient,
    // ── WhatsApp Web na gaveta lateral ──
    wa: wa_web::Wa,
    // ── Área de IA Agêntica em Rust ──
    ai: OnDemand<ai::AiClient>,
    // ── senhas ──
    vault: Arc<Mutex<passwords::Vault>>,
    addrs: Arc<Mutex<addresses::Book>>,
    cofre: Arc<Mutex<cofre::Cofre>>,
    /// login enviado numa aba, esperando sinal de que deu certo
    pw_sent: HashMap<String, PwSent>,
    /// login que deu certo, esperando o dono dizer se salva
    pw_pending: HashMap<String, PwSent>,
    /// aba → (origem, usuário) da última etapa de login
    pw_last: HashMap<String, (String, String)>,
    /// (host, usuário) recusados com "Agora não" nesta sessão
    pw_skip: HashSet<(String, String)>,
    pw_auto: bool,
    pw_accent: String,
    pw_offer: bool,
    pw_fill: bool,
    // ── fetch pelo navegador (uma WebView2 oculta por site de webfetch::SITES) ──
    wf: Vec<WfSite>,
    /// exportação em PDF em andamento: página oculta, HTML temporário e destino
    pdf: Option<(comp::CompWebView, PathBuf, PathBuf)>,
    // ── spoofer de localização por site ──
    geo: Rc<RefCell<geo::GeoStore>>,
}

/// Popup de uma extensão: janela própria, ancorada no botão dela.
struct ExtPop {
    win: Window,
    wv: WebView,
    id: String,
    /// canto superior direito, em pixels físicos
    at: (i32, i32),
}

#[derive(Default)]
struct WfSite {
    wv: Option<comp::CompWebView>,
    ready: bool,
    queue: Vec<webfetch::Req>,
}

/// Retângulo em px físicos: esquerda, topo, largura, altura.
type Rect4 = (i32, i32, i32, i32);

/// Duas abas lado a lado; `ratio` é a fatia da esquerda.
#[derive(Clone, Debug, PartialEq)]
struct Split {
    left: String,
    right: String,
    ratio: f64,
}

impl Split {
    fn parse(v: &Value) -> Option<Self> {
        let id = |k: &str| v[k].as_str().filter(|s| !s.is_empty()).map(str::to_string);
        Some(Self { left: id("l")?, right: id("r")?, ratio: v["k"].as_f64().unwrap_or(0.5).clamp(0.15, 0.85) })
    }
}

#[test]
fn split_needs_two_tabs_and_a_sane_ratio() {
    let p = |v: Value| Split::parse(&v);
    assert_eq!(p(json!(null)), None);
    assert_eq!(p(json!({"l":"t1","r":""})), None);
    assert_eq!(p(json!({"l":"t1","r":"t2"})).unwrap().ratio, 0.5);
    assert_eq!(p(json!({"l":"t1","r":"t2","k":3})).unwrap().ratio, 0.85);
}

/// Um link de vídeo detectado (do aviso até o arquivo salvo).
struct DlJob {
    link: media::Link,
    info: Value,
    cookies: Option<String>,
    cancel: Arc<AtomicBool>,
    pid: Arc<AtomicU32>,
    /// mostrar mesmo se a sondagem falhar (link certamente de vídeo, ou pedido explícito)
    sure: bool,
    shown: bool,
}

fn dl_temp(id: u64) -> PathBuf {
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    std::env::temp_dir().join("Solas").join(format!("dl-{id}-{n}"))
}

/// Janela auxiliar com a sua própria WebView (captura, cards).
struct Sub {
    win: Window,
    wv: WebView,
    ready: bool,
    pending: Vec<String>,
}

impl Sub {
    fn hwnd(&self) -> isize {
        use tao::platform::windows::WindowExtWindows;
        self.win.hwnd() as isize
    }
    fn send(&mut self, v: Value) {
        let js = format!("window.sub&&sub.recv({v})");
        if self.ready {
            let _ = self.wv.evaluate_script(&js);
        } else {
            self.pending.push(js);
        }
    }
    fn hello(&mut self) {
        self.ready = true;
        for js in self.pending.drain(..) {
            let _ = self.wv.evaluate_script(&js);
        }
    }
}

fn resume_tab(t: &Tab) {
    if t.sh.suspended.replace(false) {
        if let Ok(c3) = t.wv.webview().cast::<ICoreWebView2_3>() {
            unsafe {
                let _ = c3.Resume();
            }
        }
        if !t.sh.access.restricted() {
            let url = t.sh.main_url.borrow().clone();
            unsafe {
                geo::sync_webview(&t.wv.webview(), &t.sh.geo_applied, &t.sh.geo.borrow(), &url, true);
            }
        }
    }
}

fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map(|x| x.1).unwrap_or(url);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let hp = &rest[..end];
    let hp = hp.rsplit_once('@').map(|x| x.1).unwrap_or(hp);
    hp.split(':').next().unwrap_or(hp)
}

fn key_down(vk: u16) -> bool {
    unsafe { GetKeyState(vk as i32) < 0 }
}

/// Atalhos que o navegador captura mesmo com o foco na página.
fn accel_name(vk: u32) -> Option<String> {
    accel_combo(vk, key_down(VK_CONTROL.0), key_down(VK_SHIFT.0), key_down(VK_MENU.0))
}

fn accel_combo(vk: u32, ctrl: bool, shift: bool, alt: bool) -> Option<String> {
    let key = match vk {
        0x41..=0x5A => ((vk as u8) as char).to_ascii_lowercase().to_string(),
        0x31..=0x39 => ((vk as u8) as char).to_string(),
        0x30 => "0".into(),
        0x09 => "tab".into(),
        0x70..=0x7B => format!("f{}", vk - 0x6F),
        0xBC => ",".into(),
        0xBE => ".".into(),
        _ => return None,
    };
    let combo = format!(
        "{}{}{}{}",
        if ctrl { "ctrl+" } else { "" },
        if shift { "shift+" } else { "" },
        if alt { "alt+" } else { "" },
        key
    );
    const HANDLED: &[&str] = &[
        "ctrl+t", "ctrl+w", "ctrl+shift+t", "ctrl+shift+n", "ctrl+l", "ctrl+k", "ctrl+e", "ctrl+tab",
        "ctrl+shift+tab", "ctrl+d", "ctrl+f", "ctrl+h", "ctrl+j", "ctrl+b", "ctrl+,", "f6", "f11",
        "ctrl+1", "ctrl+2", "ctrl+3", "ctrl+4", "ctrl+5", "ctrl+6", "ctrl+7", "ctrl+8",
        "ctrl+9", "ctrl+shift+m", "ctrl+shift+s", "ctrl+shift+d", "ctrl+shift+a", "ctrl+shift+w",
        "ctrl+shift+o", "ctrl+shift+b", "alt+d", "alt+1", "alt+2", "alt+3",
        "alt+4", "alt+5", "alt+6", "alt+7", "alt+8", "alt+9",
    ];
    let on = match ACCELS.read().ok().as_ref().and_then(|a| a.as_ref()) {
        Some((keys, _)) => keys.contains(&combo),
        None => HANDLED.contains(&combo.as_str()),
    };
    on.then_some(combo)
}

/// Atalhos em uso (todos, e os que abrem algo na moldura), enviados pela interface: o usuário pode trocá-los.
static ACCELS: std::sync::RwLock<Option<(HashSet<String>, HashSet<String>)>> = std::sync::RwLock::new(None);

#[test]
fn private_window_shortcut_from_page() {
    for mask in 0..8 {
        let combo = accel_combo(b'N' as u32, mask & 1 != 0, mask & 2 != 0, mask & 4 != 0);
        assert_eq!(combo.as_deref(), (mask == 3).then_some("ctrl+shift+n"));
    }
}

/// Atalhos que abrem algo na moldura: o foco do teclado precisa ir para a UI.
fn accel_wants_ui(k: &str) -> bool {
    if let Some((_, ui)) = ACCELS.read().ok().as_ref().and_then(|a| a.as_ref()) {
        return ui.contains(k);
    }
    matches!(
        k,
        "ctrl+t" | "ctrl+l" | "ctrl+k" | "ctrl+e" | "ctrl+tab" | "ctrl+shift+tab" | "ctrl+f"
            | "ctrl+h" | "ctrl+j" | "ctrl+," | "f6" | "ctrl+shift+s" | "ctrl+shift+d"
            | "ctrl+shift+a" | "ctrl+shift+w" | "ctrl+shift+o" | "alt+d"
    )
}

fn pw(f: impl FnOnce(&mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut p = PWSTR::null();
    if f(&mut p).is_ok() {
        take_pwstr(p)
    } else {
        String::new()
    }
}

/// Configura o comportamento básico de uma WebView2 de composição (UI ou aba).
unsafe fn configure_wv(wv: &ICoreWebView2, is_ui: bool) -> windows::core::Result<()> {
    let s = wv.Settings()?;
    s.SetIsStatusBarEnabled(false)?;
    s.SetAreDefaultContextMenusEnabled(if is_ui { cfg!(debug_assertions) } else { true })?;
    s.SetIsZoomControlEnabled(!is_ui)?;
    s.SetAreDevToolsEnabled(if is_ui { cfg!(debug_assertions) } else { true })?;
    s.SetIsScriptEnabled(true)?;
    if let Ok(s3) = s.cast::<ICoreWebView2Settings3>() {
        let _ = s3.SetAreBrowserAcceleratorKeysEnabled(!is_ui);
    }
    if let Ok(s5) = s.cast::<ICoreWebView2Settings5>() {
        let _ = s5.SetIsPinchZoomEnabled(!is_ui);
    }
    if let Ok(s6) = s.cast::<ICoreWebView2Settings6>() {
        let _ = s6.SetIsSwipeNavigationEnabled(!is_ui);
    }
    downloads::suppress_default_dialog(wv);
    Ok(())
}

struct AiMediaResp {
    status: i32,
    reason: &'static str,
    mime: &'static str,
    body: Vec<u8>,
    content_len: u64,
    content_range: Option<String>,
    total_len: u64,
    mtime_secs: u64,
    inline_pdf: bool,
}

/// Serve mídia e documentos locais para a Área de IA (`/__ai-media/<base64url-utf8-path>`),
/// com suporte a HTTP `Range` (206 Partial Content) e `HEAD` para checagem de tamanho.
fn serve_ai_media(path: &str, range_hdr: Option<&str>, is_head: bool) -> Option<AiMediaResp> {
    use std::io::{Read, Seek, SeekFrom};
    let encoded = path.strip_prefix("/__ai-media/")?;
    if encoded.is_empty() || encoded.len() > 8192 {
        return None;
    }
    let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(encoded)
        .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(encoded))
        .ok()?;
    let raw_path = String::from_utf8(decoded).ok()?;
    let p = PathBuf::from(raw_path.trim());
    if !p.is_file() {
        return None;
    }
    let ext = p
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let fname_lower = p
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" | "jfif" => "image/jpeg",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "tif" | "tiff" => "image/tiff",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" | "opus" => "audio/ogg",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "weba" => "audio/webm",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "ogv" => "video/ogg",
        "glb" => "model/gltf-binary",
        "gltf" => "model/gltf+json",
        "obj" | "mtl" => "text/plain; charset=utf-8",
        "stl" => "model/stl",
        "ply" | "bin" | "hdr" => "application/octet-stream",
        "csv" => "text/csv; charset=utf-8",
        "tsv" => "text/tab-separated-values; charset=utf-8",
        "pdf" => "application/pdf",
        "md" | "markdown" | "mdx" | "mkd" => "text/markdown; charset=utf-8",
        "txt" | "log" | "json" | "jsonc" | "jsonl" | "yaml" | "yml" | "toml" | "xml" | "ini"
        | "cfg" | "conf" | "env" | "sql" | "html" | "htm" | "css" | "scss" | "sass" | "less"
        | "js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx" | "py" | "rs" | "go" | "java" | "c"
        | "cpp" | "cc" | "h" | "hpp" | "cs" | "php" | "rb" | "lua" | "luau" | "swift" | "kt"
        | "r" | "sh" | "bash" | "zsh" | "ps1" | "bat" | "cmd" | "diff" | "patch" | "tex"
        | "bib" | "gitignore" | "gitattributes" | "editorconfig" | "lock" | "properties" => {
            "text/plain; charset=utf-8"
        }
        "" => match fname_lower.as_str() {
            "readme" | "license" | "changelog" | "dockerfile" | "makefile" | ".env"
            | ".gitignore" | ".gitattributes" | ".editorconfig" | ".npmrc" | ".prettierrc" => {
                "text/plain; charset=utf-8"
            }
            _ => return None,
        },
        _ => return None,
    };
    let is_pdf = ext == "pdf";
    let meta = std::fs::metadata(&p).ok()?;
    let total = meta.len();
    let mtime_secs = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if total > 512 * 1024 * 1024 {
        return None;
    }
    if is_head || total == 0 {
        return Some(AiMediaResp {
            status: 200,
            reason: "OK",
            mime,
            body: Vec::new(),
            content_len: if is_head { total } else { 0 },
            content_range: None,
            total_len: total,
            mtime_secs,
            inline_pdf: is_pdf,
        });
    }
    if let Some(r) = range_hdr.and_then(|s| s.trim().strip_prefix("bytes=")) {
        let part = r.split(',').next()?.trim();
        let (s_str, e_str) = part.split_once('-')?;
        let max_chunk: u64 = 4 * 1024 * 1024;
        let (start, end) = if s_str.is_empty() {
            let suffix: u64 = e_str.parse().ok()?;
            let start = total.saturating_sub(suffix);
            (start, total.saturating_sub(1))
        } else {
            let start: u64 = s_str.parse().ok()?;
            if start >= total {
                return None;
            }
            let req_end = if e_str.is_empty() {
                (start + max_chunk - 1).min(total - 1)
            } else {
                e_str.parse::<u64>().ok()?.min(total - 1)
            };
            (start, req_end.min(start + max_chunk - 1))
        };
        if end < start {
            return None;
        }
        let len = (end - start + 1) as usize;
        let mut f = std::fs::File::open(&p).ok()?;
        f.seek(SeekFrom::Start(start)).ok()?;
        let mut buf = vec![0u8; len];
        let mut read = 0usize;
        while read < len {
            let n = f.read(&mut buf[read..]).ok()?;
            if n == 0 {
                break;
            }
            read += n;
        }
        buf.truncate(read);
        let actual_end = start + (read.saturating_sub(1) as u64);
        return Some(AiMediaResp {
            status: 206,
            reason: "Partial Content",
            mime,
            body: buf,
            content_len: read as u64,
            content_range: Some(format!("bytes {start}-{actual_end}/{total}")),
            total_len: total,
            mtime_secs,
            inline_pdf: is_pdf,
        });
    }
    if total > 96 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(&p).ok()?;
    let len = bytes.len() as u64;
    Some(AiMediaResp {
        status: 200,
        reason: "OK",
        mime,
        body: bytes,
        content_len: len,
        content_range: None,
        total_len: total,
        mtime_secs,
        inline_pdf: is_pdf,
    })
}

/// Abre a página vazia do perfil dos sites. A interface morava nesse perfil: com `carry`, devolve o que ela
/// guardava no `localStorage` (rascunhos da Área de IA) para o perfil novo; depois disso, limpa a sobra.
fn open_base(wv: &ICoreWebView2, web_dir: &std::path::Path, carry: bool) -> Value {
    let dir = web_dir.join("base");
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("base.html"), "<!doctype html><title>Solas</title>");
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    let open = || -> windows::core::Result<()> {
        unsafe {
            wv.cast::<ICoreWebView2_3>()?.SetVirtualHostNameToFolderMapping(
                windows::core::w!("solas.localhost"),
                &HSTRING::from(dir.as_path()),
                COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY,
            )?;
            let mut tok = 0i64;
            wv.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |wv, _| {
                    let Some(wv) = wv else { return Ok(()) };
                    let js = if carry { windows::core::w!("({...localStorage})") } else { windows::core::w!("localStorage.clear()") };
                    let tx = tx.clone();
                    wv.ExecuteScript(js, &ExecuteScriptCompletedHandler::create(Box::new(move |_, out| {
                        let _ = tx.send(out.to_string());
                        Ok(())
                    })))
                })),
                &mut tok,
            )?;
            wv.Navigate(windows::core::w!("http://solas.localhost/base.html"))
        }
    };
    if open().is_err() || !carry {
        return Value::Null;
    }
    webview2_com::wait_with_pump(rx).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)
}

/// Liga protocolo `http://solas.localhost/*`, script de inicialização e ponte `window.ipc` na UI.
unsafe fn setup_ui_webview(
    wv: &ICoreWebView2,
    env: &ICoreWebView2Environment,
    boot: &Value,
    proxy: EventLoopProxy<Ev>,
) -> windows::core::Result<()> {
    configure_wv(wv, true)?;

    // Ponte `window.ipc.postMessage(...)` (compatível com core.js) + dados de partida + canal Rust->UI sem ExecuteScript.
    // Aguarda o registro antes de navegar para evitar corrida com core.js/app.js.
    let init_js = format!(
        "Object.defineProperty(window,'ipc',{{value:Object.freeze({{postMessage:s=>window.chrome.webview.postMessage(s)}})}});window.__SOLAS_BOOT={boot};window.__SOLAS_Q=[];try{{for(const[k,v]of Object.entries(window.__SOLAS_BOOT.carry||{{}}))if(localStorage.getItem(k)===null)localStorage.setItem(k,v)}}catch{{}}window.chrome.webview.addEventListener('message',e=>{{if(window.solas)window.solas.recv(e.data);else window.__SOLAS_Q.push(e.data);}});"
    );
    let (itx, irx) = std::sync::mpsc::channel();
    wv.AddScriptToExecuteOnDocumentCreated(
        &HSTRING::from(init_js),
        &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |err, _| {
            let _ = itx.send(err);
            Ok(())
        })),
    )?;
    let _ = webview2_com::wait_with_pump(irx);

    let mut tok = 0i64;
    let proxy_msg = proxy.clone();
    wv.add_WebMessageReceived(
        &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let msg = pw(|p| args.TryGetWebMessageAsString(p));
            let _ = proxy_msg.send_event(Ev::Ipc(msg));
            Ok(())
        })),
        &mut tok,
    )?;

    // Recuperação automática se um iframe isolado (ex.: 3D), GPU ou renderer da interface falhar.
    let proxy_pf = proxy.clone();
    wv.add_ProcessFailed(
        &ProcessFailedEventHandler::create(Box::new(move |_, args| {
            if let Some(a) = args {
                log_process_failure(&a);
                let mut k = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                a.ProcessFailedKind(&mut k)?;
                let kind = match k {
                    COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED => "frame",
                    COREWEBVIEW2_PROCESS_FAILED_KIND_GPU_PROCESS_EXITED => "gpu",
                    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => "render",
                    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => "hung",
                    COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => "browser",
                    _ => return Ok(()),
                };
                let _ = proxy_pf.send_event(Ev::UiProcessFailed(kind));
            }
            Ok(())
        })),
        &mut tok,
    )?;

    // Protocolo interno da interface (mesma origem http://solas.localhost/ que o wry usava).
    // Com source kinds DOCUMENT o filtro também cobre iframes (ex.: ai-3d-frame.html carregando o Three.js);
    // o filtro legado só pega pedidos do frame principal.
    let filtered = wv
        .cast::<ICoreWebView2_22>()
        .and_then(|c| {
            c.AddWebResourceRequestedFilterWithRequestSourceKinds(
                windows::core::w!("http://solas.localhost/*"),
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT,
            )
        })
        .is_ok();
    if !filtered {
        wv.AddWebResourceRequestedFilter(
            windows::core::w!("http://solas.localhost/*"),
            COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
        )?;
    }
    let env = env.clone();
    wv.add_WebResourceRequested(
        &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let req = args.Request()?;
            let uri = pw(|p| req.Uri(p));
            let method = pw(|p| req.Method(p));
            let is_head = method.eq_ignore_ascii_case("HEAD");
            let path = uri
                .strip_prefix("http://solas.localhost")
                .unwrap_or("/")
                .split(['?', '#'])
                .next()
                .unwrap_or("/");
            let range_hdr = req
                .Headers()
                .ok()
                .map(|h| pw(|p| h.GetHeader(windows::core::w!("Range"), p)))
                .filter(|s| !s.is_empty());
            let resp = if let Some(m) = serve_ai_media(path, range_hdr.as_deref(), is_head) {
                let stream = if m.body.is_empty() {
                    None
                } else {
                    Some(SHCreateMemStream(Some(&m.body)).ok_or_else(windows::core::Error::from_thread)?)
                };
                let mut hdr = format!(
                    "Content-Type: {}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nCache-Control: no-cache\r\nAccess-Control-Allow-Origin: *\r\nX-File-Size: {}\r\nX-File-Mtime: {}",
                    m.mime,
                    m.content_len,
                    m.total_len,
                    m.mtime_secs
                );
                if m.inline_pdf {
                    hdr.push_str("\r\nContent-Disposition: inline");
                }
                if let Some(cr) = m.content_range {
                    hdr.push_str("\r\nContent-Range: ");
                    hdr.push_str(&cr);
                }
                let headers = HSTRING::from(hdr);
                let reason = HSTRING::from(m.reason);
                match stream {
                    Some(ref st) => env.CreateWebResourceResponse(st, m.status, &reason, &headers)?,
                    None => env.CreateWebResourceResponse(None::<&IStream>, m.status, &reason, &headers)?,
                }
            } else {
                match asset(path) {
                    Some((body, mime)) => {
                        let stream = SHCreateMemStream(Some(&body))
                            .ok_or_else(windows::core::Error::from_thread)?;
                        let headers = HSTRING::from(format!("Content-Type: {mime}\r\nCache-Control: no-store"));
                        env.CreateWebResourceResponse(&stream, 200, windows::core::w!("OK"), &headers)?
                    }
                    None => env.CreateWebResourceResponse(
                        None::<&IStream>,
                        404,
                        windows::core::w!("Not Found"),
                        windows::core::w!(""),
                    )?,
                }
            };
            args.SetResponse(&resp)?;
            Ok(())
        })),
        &mut tok,
    )?;

    wv.Navigate(windows::core::w!("http://solas.localhost/index.html"))?;
    Ok(())
}

impl App {
    fn shutdown_clients(&self) {
        self.dl_shutdown();
        self.discord.shutdown();
        if let Some(ai) = LazyCell::get(&self.ai) { ai.shutdown(); }
    }

    /// Mensagens do script de senhas de uma aba. A origem vem do endereço real da página.
    fn on_tab_pw(&mut self, tab: &str, m: &Value, src: &str) {
        let origin = passwords::origin_of(src);
        if origin.is_empty() {
            return;
        }
        let reply = |app: &App, v: Value| {
            if let Some(core) = app.page_core(tab) {
                unsafe {
                    let _ = core.PostWebMessageAsJson(&HSTRING::from(v.to_string()));
                }
            }
        };
        match m["t"].as_str().unwrap_or("") {
            // Página abriu com um login vazio: preenche sozinho se não houver dúvida de qual conta.
            "scan" if self.pw_fill && self.pw_auto => {
                if !passwords::allowed(&origin, "https://") {
                    return;
                }
                let logins = self.pw_logins(&origin, false);
                let last = self.pw_last_user(tab, &origin);
                let has_user = m["has"].as_bool() == Some(true);
                if let Some(l) = passwords::auto_choice(&logins, m["u"].as_str().unwrap_or(""), &last, has_user) {
                    // Etapa só de usuário não recebe a senha.
                    let pass = if m["pw"].as_bool() == Some(true) { l.pass.as_str() } else { "" };
                    reply(self, json!({"solasPw": "fill", "user": l.user(), "pass": pass, "auto": true, "accent": self.pw_accent}));
                }
            }
            "q" if self.pw_fill => {
                let locked = self.cofre.try_lock().map(|c| c.exists() && !c.unlocked()).unwrap_or(false);
                let mut items: Vec<Value> = if m["otp"].as_bool() == Some(true) {
                    self.cofre.try_lock().map(|c| c.otp_for_origin(&origin)).unwrap_or_default()
                } else {
                    self.pw_logins(&origin, false).iter().map(|l| json!({"id": l.id, "user": l.user(), "sub": l.label})).collect()
                };
                if items.is_empty() && locked {
                    items.push(json!({"id": "unlock", "k": "lock", "user": "Cofre trancado", "sub": "Clique para destrancar"}));
                }
                if !items.is_empty() {
                    reply(self, json!({"solasPw": "list", "items": items, "accent": self.pw_accent}));
                }
            }
            "pick" => {
                let id = m["id"].as_str().unwrap_or("");
                if id == "unlock" {
                    self.emit(json!({"t": "vaultOpen"}));
                    return;
                }
                let got = if id.starts_with("v:") || id.starts_with("t:") {
                    self.cofre.lock().ok().and_then(|mut c| {
                        let r = c.fill(&origin, id);
                        c.persist();
                        r
                    })
                } else {
                    self.vault.lock().ok().and_then(|mut v| {
                        let r = v.fill(&origin, id);
                        v.save();
                        r.map(|(user, pass)| json!({"solasPw": "fill", "user": user, "pass": pass}))
                    })
                };
                if let Some(mut v) = got {
                    if let Some(u) = v["user"].as_str() {
                        self.pw_last.insert(tab.to_string(), (origin.clone(), u.to_string()));
                        if m["pw"].as_bool() != Some(true) {
                            v["pass"] = json!("");
                        }
                    }
                    reply(self, v);
                }
            }
            "user" => {
                let u = m["user"].as_str().unwrap_or("").trim();
                if !u.is_empty() && u.len() <= 256 {
                    self.pw_last.insert(tab.to_string(), (origin, u.to_string()));
                }
            }
            "sub" if self.pw_offer => {
                self.pw_sent.remove(tab);
                let pass = m["pass"].as_str().unwrap_or("").to_string();
                let mut user = m["user"].as_str().unwrap_or("").trim().to_string();
                if pass.is_empty() || pass.len() > 512 || user.len() > 256 {
                    return;
                }
                if user.is_empty() {
                    user = self.pw_last_user(tab, &origin);
                }
                let logins = self.pw_logins(&origin, true);
                let update = match passwords::decide(&logins, &user, &pass, m["old"].as_str().unwrap_or("")) {
                    passwords::Decision::Known => {
                        // Já está salva: só anota o uso, para preencher esta conta da próxima vez.
                        if let Some(l) = logins.iter().find(|l| l.pass == pass) {
                            self.pw_touch(&l.id);
                        }
                        return;
                    }
                    passwords::Decision::Update(ids) => ids,
                    passwords::Decision::New => Vec::new(),
                };
                if let Some(l) = update.first().and_then(|id| logins.iter().find(|l| l.id == *id)) {
                    user = l.user().to_string();
                }
                let host = passwords::host_of_origin(&origin);
                let never = self.vault.lock().map(|v| v.is_never(&origin)).unwrap_or(false);
                if never || self.pw_skip.contains(&(host, user.to_lowercase())) {
                    return;
                }
                // Sem a query: links de login costumam levar tokens.
                let url = src.split(['?', '#']).next().unwrap_or("").to_string();
                let nw = m["nw"].as_bool() == Some(true);
                self.pw_sent.insert(tab.to_string(), PwSent { origin, url, user, pass, update, nw, at: Instant::now() });
            }
            "ok" => self.pw_ask(tab),
            "page" => {
                // Voltou para uma tela com senha = o login falhou (cadastro costuma mandar para o login).
                if m["pw"].as_bool() == Some(true) && !self.pw_sent.get(tab).is_some_and(|p| p.nw) {
                    self.pw_sent.remove(tab);
                } else {
                    self.pw_ask(tab);
                }
            }
            _ => {}
        }
    }

    /// Contas para a página, as do Cofre primeiro. `all` mantém cópias do mesmo usuário nos dois lugares.
    fn pw_logins(&self, origin: &str, all: bool) -> Vec<passwords::Login> {
        // try_lock: destrancar demora de propósito e não pode travar a janela.
        let mut out = self.cofre.try_lock().map(|c| c.logins(origin)).unwrap_or_default();
        for l in self.vault.lock().map(|v| v.logins(origin)).unwrap_or_default() {
            if all || !out.iter().any(|o| o.user().eq_ignore_ascii_case(l.user())) {
                out.push(l);
            }
        }
        out.sort_by_key(|l| (!l.exact, std::cmp::Reverse(l.used)));
        out
    }

    /// Usuário informado na etapa anterior do login deste site, nesta aba.
    fn pw_last_user(&self, tab: &str, origin: &str) -> String {
        let site = |o: &str| passwords::host_of_origin(o);
        self.pw_last.get(tab).filter(|(o, _)| passwords::same_site(&site(o), &site(origin))).map(|(_, u)| u.clone()).unwrap_or_default()
    }

    fn pw_touch(&self, id: &str) {
        if let Some(id) = id.strip_prefix("v:") {
            if let Ok(mut c) = self.cofre.lock() {
                c.touch(id);
                c.persist();
            }
        } else if let Ok(mut v) = self.vault.lock() {
            v.touch(id);
            v.save();
        }
    }

    /// O login enviado nesta aba deu certo: pergunta se salva ou atualiza.
    fn pw_ask(&mut self, tab: &str) {
        let Some(p) = self.pw_sent.remove(tab).filter(|p| p.at.elapsed() < Duration::from_secs(180)) else { return };
        self.emit(json!({"t": "pwOffer", "id": tab, "origin": p.origin, "host": passwords::host_of_origin(&p.origin),
            "user": p.user, "update": !p.update.is_empty()}));
        self.pw_pending.insert(tab.to_string(), p);
    }

    fn pw_offer_reply(&mut self, tab: &str, v: &Value) {
        let Some(p) = self.pw_pending.remove(tab) else { return };
        let s = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
        match s("a").as_str() {
            "save" => {}
            "never" => {
                if let Ok(mut vl) = self.vault.lock() {
                    vl.set_never(&p.origin, true);
                    vl.save();
                }
                return;
            }
            // "Agora não": não insiste com esta conta até reabrir o Solas.
            "dismiss" => {
                self.pw_skip.insert((passwords::host_of_origin(&p.origin), p.user.to_lowercase()));
                return;
            }
            _ => return,
        }
        let to_cofre = s("dest") == "cofre";
        let user = if v["user"].is_string() { s("user") } else { p.user.clone() };
        let mut ok = false;
        if let Ok(mut c) = self.cofre.lock() {
            for id in p.update.iter().filter_map(|i| i.strip_prefix("v:")) {
                ok |= c.set_pass(id, &p.pass);
            }
            if p.update.is_empty() && to_cofre {
                ok = c.add_login(&p.url, &user, &p.pass, "Solas");
            }
            c.persist();
        }
        if let Ok(mut vl) = self.vault.lock() {
            for id in p.update.iter().filter(|i| !i.starts_with("v:")) {
                ok |= vl.set_pass(id, &p.pass);
            }
            if p.update.is_empty() && !to_cofre {
                vl.upsert(&p.origin, &p.url, &user, &p.pass, "Solas");
                ok = true;
            }
            vl.save();
            self.emit(vl.view());
        }
        for out in cofre::handle(&self.cofre, &self.vault, &json!({"t": "vaultList"})) {
            self.emit(out);
        }
        self.emit(json!({"t": "pwSaved", "ok": ok, "update": !p.update.is_empty(), "cofre": to_cofre}));
    }

    fn emit(&self, v: Value) {
        unsafe {
            let _ = self.ui.webview().PostWebMessageAsJson(&HSTRING::from(v.to_string()));
        }
    }

    /// Retângulo físico `(left, top, width, height)` de `#stage` (em pixels da janela).
    fn stage_phys(&self) -> (i32, i32, i32, i32) {
        let size = self.window.inner_size();
        let (ww, wh) = (size.width as i32, size.height as i32);
        if self.fullscreen {
            return (0, 0, ww.max(1), wh.max(1));
        }
        let sf = self.window.scale_factor();
        let l = (self.insets[0] * sf).round() as i32;
        let t = (self.insets[1] * sf).round() as i32;
        let r = (self.insets[2] * sf).round() as i32;
        let b = (self.insets[3] * sf).round() as i32;
        (l, t, (ww - l - r).max(1), (wh - t - b).max(1))
    }

    fn relayout(&mut self) {
        let size = self.window.inner_size();
        let (ww, wh) = (size.width as i32, size.height as i32);
        let sf = self.window.scale_factor();
        let ((l, t, w, h), right) = self.panes();
        let radius = if self.fullscreen { 0.0 } else { (10.0 * sf) as f32 };
        let resizable = !self.window.is_maximized() && !self.fullscreen;
        self.comp.set_layout(ww, wh, l, t, w, h, radius, sf, resizable);
        self.ui.set_bounds(0, 0, ww, wh);
        self.place_tabs(right, radius);
        self.wa_place();
    }

    /// Lugar da página da esquerda (ou única) e, na tela dividida, da direita (px físicos).
    /// Em tela cheia só a página da frente aparece.
    fn panes(&self) -> (Rect4, Option<Rect4>) {
        let (l, t, w, h) = self.stage_phys();
        let Some(s) = self.split.as_ref().filter(|_| !self.fullscreen) else { return ((l, t, w, h), None) };
        let gap = (8.0 * self.window.scale_factor()).round() as i32;
        let left = (((w - gap) as f64 * s.ratio).round() as i32).max(1);
        ((l, t, left, h), Some((l + left + gap, t, (w - gap - left).max(1), h)))
    }

    /// Encaixa as páginas visíveis nos lugares calculados por `panes`.
    fn place_tabs(&self, right: Option<Rect4>, radius: f32) {
        let ((l, t, w, h), _) = self.panes();
        let get = |id: &str| self.tabs.get(id);
        if let (Some(s), Some(r)) = (&self.split, right) {
            if let (Some(a), Some(b)) = (get(&s.left), get(&s.right)) {
                a.wv.set_bounds(l, t, w, h);
                b.wv.set_bounds(r.0, r.1, r.2, r.3);
                self.comp.set_panes(Some(&a.wv), Some((&b.wv, r, radius)));
                return;
            }
        }
        let one = self.shown_tab();
        if let Some(tab) = one {
            tab.wv.set_bounds(l, t, w, h);
        }
        self.comp.set_active_tab(one.map(|t| &t.wv));
    }

    /// Está na tela: é a aba da frente ou a vizinha dela na tela dividida.
    fn on_stage(&self, id: &str) -> bool {
        self.shown.as_deref() == Some(id) || self.split.as_ref().is_some_and(|s| s.left == id || s.right == id)
    }

    fn stage_ids(&self) -> Vec<String> {
        match (&self.split, &self.shown) {
            (Some(s), _) => vec![s.left.clone(), s.right.clone()],
            (None, Some(i)) => vec![i.clone()],
            _ => Vec::new(),
        }
    }

    /// Clicou na outra metade: ela passa a ser a aba da frente.
    fn pane_focus(&mut self, right: bool) {
        let Some(id) = self.split.as_ref().map(|s| if right { s.right.clone() } else { s.left.clone() }) else { return };
        if self.shown.as_ref() != Some(&id) {
            self.shown = Some(id.clone());
            self.emit(json!({"t":"pane","id":id}));
        }
    }

    /// Junta os favoritos mudados nas janelas anônimas.
    fn bookmark_inbox(&self) {
        if incognito() || !self.ui_ready {
            return;
        }
        let path = self.dirs.data.join("bookmarks-inbox.jsonl");
        let taken = path.with_extension("lendo");
        if std::fs::rename(&path, &taken).is_err() {
            return;
        }
        let ops: Vec<Value> = std::fs::read_to_string(&taken)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| serde_json::from_str(l).ok())
            .collect();
        let _ = std::fs::remove_file(&taken);
        self.emit(json!({"t":"bookmarkOps","ops":ops}));
    }

    fn emit_win(&self) {
        self.emit(json!({"t":"win","max":self.window.is_maximized(),"fs":self.fullscreen}));
    }

    // ───── exportar conversa ─────

    /// Grava em Downloads sem sobrescrever nada. O PDF sai do próprio motor, numa página oculta.
    fn export_doc(&mut self, name: &str, kind: &str, data: &str) {
        let ext = match kind { "md" | "html" | "pdf" => kind, _ => return };
        if ext == "pdf" && self.pdf.is_some() { self.export_note(None, "Já há um PDF sendo gerado."); return; }
        let dir = system::downloads_dir();
        let _ = std::fs::create_dir_all(&dir);
        let base = system::file_name(name, "Conversa");
        let to = (1..500).map(|i| dir.join(if i == 1 { format!("{base}.{ext}") } else { format!("{base} ({i}).{ext}") })).find(|p| !p.exists());
        let Some(to) = to else { self.export_note(None, "Há arquivos demais com esse nome em Downloads."); return };
        if ext != "pdf" {
            match std::fs::write(&to, data) {
                Ok(()) => self.export_note(Some(&to), ""),
                Err(e) => self.export_note(None, &e.to_string()),
            }
            return;
        }
        let html = std::env::temp_dir().join(format!("solas-pdf-{}.html", std::process::id()));
        if let Err(e) = std::fs::write(&html, data) { self.export_note(None, &e.to_string()); return; }
        let Ok(wv) = self.comp.create_webview(&self.env, (255, 255, 255, 255), false, true) else {
            self.export_note(None, "Não consegui abrir a página do PDF.");
            return;
        };
        let p = self.proxy.clone();
        unsafe {
            let core = wv.webview();
            // Documento de terceiros: nada de scripts.
            if let Ok(s) = core.Settings() { let _ = s.SetIsScriptEnabled(false); }
            let mut tok = Default::default();
            let _ = core.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move |_, _| { let _ = p.send_event(Ev::PdfReady); Ok(()) })), &mut tok);
        }
        wv.set_bounds(0, 0, 900, 1200);
        if let Ok(u) = url::Url::from_file_path(&html) { wv.load_url(u.as_str()); }
        self.pdf = Some((wv, html, to));
    }

    fn pdf_print(&mut self) {
        let Some((wv, _, to)) = &self.pdf else { return };
        let p = self.proxy.clone();
        let sent = unsafe {
            // A4, sem o cabeçalho com data e endereço que o motor põe.
            let paper = wv.webview().cast::<ICoreWebView2_2>().and_then(|w| w.Environment()).and_then(|e| e.cast::<ICoreWebView2Environment6>()).and_then(|e| e.CreatePrintSettings()).and_then(|s| {
                s.SetPageWidth(8.27)?;
                s.SetPageHeight(11.69)?;
                s.SetShouldPrintBackgrounds(true)?;
                s.SetShouldPrintHeaderAndFooter(false)?;
                Ok(s)
            }).ok();
            wv.webview().cast::<ICoreWebView2_7>().and_then(|w| w.PrintToPdf(&HSTRING::from(to.as_os_str()), paper.as_ref(),
                &webview2_com::PrintToPdfCompletedHandler::create(Box::new(move |r, ok| { let _ = p.send_event(Ev::PdfDone(r.is_ok() && ok)); Ok(()) }))))
        };
        if sent.is_err() { self.pdf_done(false); }
    }

    fn pdf_done(&mut self, ok: bool) {
        let Some((wv, html, to)) = self.pdf.take() else { return };
        drop(wv);
        let _ = std::fs::remove_file(html);
        if ok { self.export_note(Some(&to), "") } else { self.export_note(None, "O motor não conseguiu gerar o PDF.") }
    }

    fn export_note(&self, path: Option<&std::path::Path>, err: &str) {
        let card = match path {
            Some(p) => json!({ "title": "Conversa exportada", "sub": p.file_name().unwrap_or_default().to_string_lossy(), "icon": "check", "clickCmd": "reveal", "clickArg": p.to_string_lossy(), "sound": "star", "ms": 6500 }),
            None => json!({ "title": "Não deu para exportar", "sub": err, "icon": "error", "sound": "error" }),
        };
        let _ = self.proxy.send_event(Ev::Toast(card.to_string()));
    }

    // ───── fetch pelo navegador (proxy local para conectores) ─────

    fn web_fetch(&mut self, req: webfetch::Req) {
        let i = req.site;
        let Some(site) = webfetch::SITES.get(i) else { return };
        if self.wf[i].wv.is_none() {
            // `live`: controlador visível (sem throttling) e tamanho de desktop, mas a visual nunca
            // entra na árvore da janela: o usuário não vê a página.
            let wv = match self.comp.create_webview(&self.env, (255, 255, 255, 255), false, site.live) {
                Ok(w) => w,
                Err(e) => {
                    let _ = req.reply.send((502, String::new(), json!({ "message": format!("Solas: {}", e) }).to_string()));
                    return;
                }
            };
            unsafe {
                let core = wv.webview();
                let _ = configure_wv(&core, false);
                let p = self.proxy.clone();
                let mut tok = Default::default();
                let _ = core.add_NavigationCompleted(
                    &NavigationCompletedEventHandler::create(Box::new(move |_, _| {
                        let _ = p.send_event(Ev::WebFetchReady(i));
                        Ok(())
                    })),
                    &mut tok,
                );
            }
            if site.live {
                wv.set_bounds(0, 0, 1280, 860);
            } else {
                wv.set_memory_low(true);
            }
            wv.load_url(site.home);
            self.wf[i].wv = Some(wv);
            self.wf[i].ready = false;
        }
        // Falhou várias vezes seguidas: a página travou ou caiu, abre de novo.
        if req.tries == 4 && self.wf[i].ready {
            if let Some(wv) = self.wf[i].wv.as_ref() {
                wv.load_url(site.home);
            }
            self.wf[i].ready = false;
        }
        if !self.wf[i].ready {
            self.wf[i].queue.push(webfetch::Req { tries: req.tries + u8::from(req.tries == 4), ..req });
            return;
        }
        let Some(wv) = self.wf[i].wv.as_ref() else { return };
        let is_cdp = req.cdp.is_some();
        let (method, params) = match &req.cdp {
            Some((m, p)) => (m.clone(), p.clone()),
            None => (
                "Runtime.evaluate".to_string(),
                json!({ "expression": webfetch::script(&req), "awaitPromise": true, "returnByValue": true }).to_string(),
            ),
        };
        let reply = req.reply.clone();
        let again = req.can_retry().then(|| (self.proxy.clone(), webfetch::Req { tries: req.tries + 1, ..req.clone() }));
        let res = unsafe {
            wv.webview().CallDevToolsProtocolMethod(
                &HSTRING::from(method),
                &HSTRING::from(params),
                &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |err, out| {
                    // O site recarrega sozinho logo após abrir (anti-robô) e derruba o script: refaz.
                    if err.is_err() {
                        if let Some((p, r)) = again {
                            std::thread::spawn(move || {
                                std::thread::sleep(Duration::from_millis(1500));
                                let _ = p.send_event(Ev::WebFetch(r));
                            });
                            return Ok(());
                        }
                    }
                    let _ = reply.send(if is_cdp {
                        webfetch::cdp_result(err.is_ok(), &out)
                    } else {
                        webfetch::parse_result(err.is_ok(), &out)
                    });
                    Ok(())
                })),
            )
        };
        if let Err(e) = res {
            let _ = req.reply.send((502, String::new(), json!({ "message": format!("Solas: {}", e) }).to_string()));
        }
    }

    // ───── criação de abas ─────

    fn build_tab(&mut self, id: &str, url: Option<&str>, visible: bool) -> windows::core::Result<()> {
        let wv = self.comp.create_webview(&self.env, self.tab_background(), false, visible)?;
        let (tab, _send) = self.prepare_webview(wv, id, url, visible, None)?;
        let core = tab.wv.webview();
        let ext_page = url.filter(|u| u.starts_with("chrome-extension://"));
        unsafe {
            {
                let (p, tid) = (self.proxy.clone(), id.to_string());
                let hooked = page::hook_menu(&core, &self.env, move |act, v| {
                    let _ = p.send_event(Ev::Tab(tid.clone(), TabEv::Menu(act, v)));
                });
                if let (true, Err(e)) = (cfg!(debug_assertions), hooked) { eprintln!("menu da página: {e}"); }
            }
            add_volume_js(&core);
            if let Some(v) = self.vols.get(id) {
                set_tab_volume(&core, &tab.sh, *v, true);
            }
            if !incognito() {
                let _ = core.AddScriptToExecuteOnDocumentCreated(
                    &HSTRING::from(extensions::WINDOW_JS),
                    &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(()))),
                );
                let _ = core.AddScriptToExecuteOnDocumentCreated(
                    &HSTRING::from(extensions::STORE_JS),
                    &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(()))),
                );
                let _ = core.AddScriptToExecuteOnDocumentCreated(
                    &HSTRING::from(addresses::TAB_JS),
                    &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(()))),
                );
            }
            // Página de extensão carrega do disco e passaria na frente dos scripts: só navega com eles prontos.
            let late = ext_page.map(|u| (core.clone(), HSTRING::from(u)));
            let _ = core.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(passwords::TAB_JS),
                &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_, _| {
                    if let Some((core, u)) = late {
                        let _ = core.Navigate(&u);
                    }
                    Ok(())
                })),
            );
        }
        if let Some(u) = url {
            unsafe {
                geo::sync_webview(&core, &tab.sh.geo_applied, &self.geo.borrow(), u, true);
            }
            self.apply_site_zoom(id, &tab, u);
            if ext_page.is_none() {
                tab.wv.load_url(u);
            }
        }
        if !visible {
            tab.wv.set_memory_low(true);
        }
        self.tabs.insert(id.to_string(), tab);
        Ok(())
    }

    /// Põe na aba o zoom salvo do site que ela abriu.
    fn apply_site_zoom(&self, id: &str, tab: &Tab, url: &str) {
        if tab.sh.access.restricted() || url == "about:blank" {
            return;
        }
        let z = zoom_host(url).and_then(|h| self.zooms.get(&h).copied()).unwrap_or(1.0);
        if (tab.sh.zoom.get() - z).abs() > 0.001 {
            tab.sh.zoom.set(z);
            unsafe {
                let _ = tab.wv.controller().SetZoomFactor(z);
            }
            self.emit(json!({"t":"zoom","id":id,"v":z}));
        }
    }

    /// O usuário mudou o zoom: guarda para o site e repete nas outras abas dele.
    fn save_site_zoom(&mut self, id: &str, z: f64, url: &str) {
        self.emit(json!({"t":"zoom","id":id,"v":z}));
        if self.tabs.get(id).is_none_or(|t| t.sh.access.restricted()) {
            return;
        }
        let Some(host) = zoom_host(url) else { return };
        if (z - 1.0).abs() < 0.001 {
            self.zooms.remove(&host);
        } else {
            self.zooms.insert(host.clone(), z);
        }
        for (tid, tab) in &self.tabs {
            let u = tab.sh.main_url.borrow().clone();
            if tid != id && zoom_host(&u).as_deref() == Some(host.as_str()) {
                self.apply_site_zoom(tid, tab, &u);
            }
        }
        self.emit(json!({"t":"siteZoom","host":host,"v":z}));
    }

    /// Fundo padrão das páginas: SEMPRE branco, como em qualquer navegador.
    /// É a cor que aparece onde o site não pinta o próprio fundo (muito comum: body
    /// transparente). Seguir o tema escuro do Solas aqui deixava esses sites com fundo
    /// cinza-escuro e texto ilegível. Sites com tema escuro de verdade pintam o próprio
    /// fundo (ou declaram `color-scheme: dark`) e continuam escuros.
    fn tab_background(&self) -> (u8, u8, u8, u8) {
        (255, 255, 255, 255)
    }

    fn tab_shared(&self, url: Option<&str>, visible: bool, own_window: bool) -> Rc<TabShared> {
        Rc::new(TabShared {
            target: RefCell::default(),
            own_window,
            access: browser::Access::default(),
            main_url: RefCell::new(url.unwrap_or("").to_string()),
            blocked: Cell::new(0),
            find_hooked: Cell::new(false),
            audio: Cell::new(false),
            hidden_at: Cell::new(if visible { None } else { Some(Instant::now()) }),
            suspended: Cell::new(false),
            geo_applied: RefCell::new(None),
            geo: self.geo.clone(),
            zoom: Cell::new(1.0),
            vol_script: RefCell::new(None),
        })
    }

    fn tab_sender(&self, id: &str) -> impl Fn(TabEv) + Clone + 'static {
        let (p, tid) = (self.proxy.clone(), id.to_string());
        move |e: TabEv| {
            let _ = p.send_event(Ev::Tab(tid.clone(), e));
        }
    }

    fn prepare_webview(
        &self,
        wv: comp::CompWebView,
        id: &str,
        url: Option<&str>,
        visible: bool,
        owner: Option<&str>,
    ) -> windows::core::Result<(Tab, impl Fn(TabEv) + Clone + 'static)> {
        let sh = self.tab_shared(url, visible, false);
        let send = self.tab_sender(id);

        let (l, t, w, h) = self.stage_phys();
        wv.set_bounds(l, t, w, h);

        // Registrado antes da primeira navegação (ver `ext_watch_pages`).
        self.track_target(id, &wv.webview(), &sh, None);

        unsafe {
            let configured = configure_wv(&wv.webview(), false);
            let hooked = self.hook_tab(&wv.webview(), &wv.controller(), id, &sh, &send);
            if let Some(owner) = owner {
                configured?;
                hooked?;
                sh.access.protect(&wv.webview(), &self.env, owner)?;
            }
        }
        Ok((Tab { wv, sh }, send))
    }

    unsafe fn hook_tab(
        &self,
        core: &ICoreWebView2,
        ctrl: &ICoreWebView2Controller,
        tid: &str,
        sh: &Rc<TabShared>,
        send: &(impl Fn(TabEv) + Clone + 'static),
    ) -> windows::core::Result<()> {
        let mut tok = 0i64;

        // Canal de volta do script de senhas (frame principal).
        {
            let send = send.clone();
            core.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let src = pw(|p| args.Source(p));
                    let raw = pw(|p| args.WebMessageAsJson(p));
                    if let Ok(m) = serde_json::from_str::<Value>(&raw) {
                        if m.get("solasPw").is_some() {
                            send(TabEv::Pw(m, src));
                        } else if m.get("solasAddr").is_some() {
                            send(TabEv::Addr(m, src));
                        } else if m["solasReader"].is_object() {
                            send(TabEv::Reader(m["solasReader"].clone()));
                        } else if m["solasExt"] == "add" && src.starts_with("https://chromewebstore.google.com/") {
                            send(TabEv::ExtAdd(m["id"].as_str().unwrap_or("").to_string()));
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Título da aba.
        {
            let send = send.clone();
            core.add_DocumentTitleChanged(
                &DocumentTitleChangedEventHandler::create(Box::new(move |s, _| {
                    if let Some(s) = s {
                        send(TabEv::Title(pw(|p| s.DocumentTitle(p))));
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Estado de carregamento (início e fim).
        {
            let send = send.clone();
            core.add_ContentLoading(
                &ContentLoadingEventHandler::create(Box::new(move |_, _| {
                    send(TabEv::Loading(true));
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Navegação principal: atualiza URL base, zera o contador do escudo e aplica spoofer de localização antes da página carregar.
        {
            let sh = sh.clone();
            let send = send.clone();
            let geo_store = self.geo.clone();
            core.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |s, args| {
                    if let Some(args) = args {
                        let url = pw(|p| args.Uri(p));
                        if !sh.access.start(&url, &args) {
                            args.SetCancel(true)?;
                            return Ok(());
                        }
                        *sh.main_url.borrow_mut() = url.clone();
                        // Retorno imediato: site lento só responde (ContentLoading) bem depois.
                        send(TabEv::Loading(true));
                        sh.blocked.set(0);
                        send(TabEv::Blocked);
                        if !sh.access.restricted() {
                            if let Some(wv) = s {
                                geo::sync_webview(&wv, &sh.geo_applied, &geo_store.borrow(), &url, false);
                            }
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Permissão automática de geolocalização apenas para sites com spoofer ativo (evita prompt/bloqueio no Tinder).
        {
            let sh = sh.clone();
            let geo_store = self.geo.clone();
            core.add_PermissionRequested(
                &PermissionRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    if sh.access.restricted() {
                        sh.access.permission(&args);
                        return Ok(());
                    }
                    let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                    if args.PermissionKind(&mut kind).is_err()
                        || kind != COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION
                    {
                        return Ok(());
                    }
                    let uri = pw(|p| args.Uri(p));
                    let main_url = sh.main_url.borrow().clone();
                    let store = geo_store.borrow();
                    if store.match_url(&uri).is_some() || store.match_url(&main_url).is_some() {
                        let _ = args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW);
                        if let Ok(a2) = args.cast::<ICoreWebView2PermissionRequestedEventArgs2>() {
                            let _ = a2.SetHandled(true);
                        }
                        if let Ok(a3) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                            let _ = a3.SetSavesInProfile(false);
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        self.hook_new_window(core, tid, sh)?;

        // Atalhos com foco na página.
        {
            let send = send.clone();
            let sh = sh.clone();
            ctrl.add_AcceleratorKeyPressed(
                &AcceleratorKeyPressedEventHandler::create(Box::new(move |c, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut kind = COREWEBVIEW2_KEY_EVENT_KIND::default();
                    args.KeyEventKind(&mut kind)?;
                    let mut vk = 0u32;
                    args.VirtualKey(&mut vk)?;
                    if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP && vk == VK_CONTROL.0 as u32 {
                        send(TabEv::Accel("ctrl-up".into()));
                        return Ok(());
                    }
                    if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN
                        && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN
                    {
                        return Ok(());
                    }
                    // Ctrl+0: o do motor volta ao zoom salvo do site, não a 100%.
                    if matches!(vk, 0x30 | 0x60) && key_down(VK_CONTROL.0) && !key_down(VK_SHIFT.0) && !key_down(VK_MENU.0) {
                        if let Some(c) = c {
                            args.SetHandled(true)?;
                            sh.zoom.set(1.0);
                            c.SetZoomFactor(1.0)?;
                            send(TabEv::Zoom(1.0, sh.main_url.borrow().clone()));
                        }
                        return Ok(());
                    }
                    if let Some(name) = accel_name(vk) {
                        // Janela própria não tem barra: o resto fica com o motor (localizar, imprimir…).
                        if sh.own_window && name != "ctrl+w" {
                            return Ok(());
                        }
                        args.SetHandled(true)?;
                        if name == "ctrl+shift+n" {
                            let mut status = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
                            args.PhysicalKeyStatus(&mut status)?;
                            if status.WasKeyDown.as_bool() { return Ok(()); }
                        }
                        send(TabEv::Accel(name));
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Destino do link sob o mouse (a barra nativa fica desligada; a moldura desenha a dela).
        if let Ok(c12) = core.cast::<ICoreWebView2_12>() {
            let send = send.clone();
            c12.add_StatusBarTextChanged(
                &StatusBarTextChangedEventHandler::create(Box::new(move |s, _| {
                    if let Some(s) = s.and_then(|s| s.cast::<ICoreWebView2_12>().ok()) {
                        send(TabEv::Status(pw(|p| s.StatusBarText(p))));
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Zoom.
        {
            let send = send.clone();
            let sh = sh.clone();
            ctrl.add_ZoomFactorChanged(
                &ZoomFactorChangedEventHandler::create(Box::new(move |c, _| {
                    if let Some(c) = c {
                        let mut z = 1.0;
                        c.ZoomFactor(&mut z)?;
                        // Voltar ao zoom padrão ao navegar também cai aqui; só interessa o que o usuário mudou.
                        if (z - sh.zoom.get()).abs() > 0.001 {
                            sh.zoom.set(z);
                            // Vira o padrão da aba: sem isso o WebView2 zera na próxima navegação.
                            c.SetZoomFactor(z)?;
                            send(TabEv::Zoom(z, sh.main_url.borrow().clone()));
                        }
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // URL confirmada (inclui pushState de SPAs).
        {
            let send = send.clone();
            let sh = sh.clone();
            let geo_store = self.geo.clone();
            core.add_SourceChanged(
                &SourceChangedEventHandler::create(Box::new(move |s, args| {
                    if let Some(s) = s {
                        let url = pw(|p| s.Source(p));
                        let mut fresh = windows::core::BOOL::from(true);
                        if let Some(a) = args {
                            a.IsNewDocument(&mut fresh)?;
                        }
                        *sh.main_url.borrow_mut() = url.clone();
                        if !sh.access.restricted() {
                            geo::sync_webview(&s, &sh.geo_applied, &geo_store.borrow(), &url, false);
                        }
                        send(TabEv::Url(url, fresh.as_bool()));
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }
        {
            let send = send.clone();
            core.add_HistoryChanged(
                &HistoryChangedEventHandler::create(Box::new(move |_, _| {
                    send(TabEv::History);
                    Ok(())
                })),
                &mut tok,
            )?;
        }
        {
            let send = send.clone();
            core.add_ContainsFullScreenElementChanged(
                &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |s, _| {
                    if let Some(s) = s {
                        let mut b = windows::core::BOOL::default();
                        s.ContainsFullScreenElement(&mut b)?;
                        send(TabEv::Fullscreen(b.as_bool()));
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }
        {
            let send = send.clone();
            core.add_ProcessFailed(
                &ProcessFailedEventHandler::create(Box::new(move |_, args| {
                    if let Some(a) = args {
                        let mut k = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                        a.ProcessFailedKind(&mut k)?;
                        let name = match k {
                            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => "exited",
                            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => "hung",
                            COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => "browser",
                            _ => return Ok(()),
                        };
                        send(TabEv::Crashed(name.into()));
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }
        {
            let send = send.clone();
            let sh = sh.clone();
            core.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |wv, args| {
                    send(TabEv::Loading(false));
                    if let Some(a) = args {
                        let mut ok = windows::core::BOOL::default();
                        a.IsSuccess(&mut ok)?;
                        let mut st = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                        a.WebErrorStatus(&mut st)?;
                        sh.access.finished(wv.as_ref(), &a, ok.as_bool(), st.0);
                        send(TabEv::NavDone(ok.as_bool(), st.0));
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }
        {
            let send = send.clone();
            core.add_WindowCloseRequested(
                &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                    send(TabEv::CloseReq);
                    Ok(())
                })),
                &mut tok,
            )?;
        }
        if let Ok(c15) = core.cast::<ICoreWebView2_15>() {
            let send = send.clone();
            c15.add_FaviconChanged(
                &FaviconChangedEventHandler::create(Box::new(move |s, _| {
                    if let Some(s) = s.and_then(|s| s.cast::<ICoreWebView2_15>().ok()) {
                        send(TabEv::Favicon(pw(|p| s.FaviconUri(p))));
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }
        if let Ok(c8) = core.cast::<ICoreWebView2_8>() {
            let send = send.clone();
            c8.add_IsDocumentPlayingAudioChanged(
                &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |s, _| {
                    if let Some(s) = s.and_then(|s| s.cast::<ICoreWebView2_8>().ok()) {
                        let mut b = windows::core::BOOL::default();
                        s.IsDocumentPlayingAudio(&mut b)?;
                        send(TabEv::Audio(b.as_bool()));
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Link magnet: é o Solas que abre, sem perguntar por outro programa.
        if let Ok(c18) = core.cast::<ICoreWebView2_18>() {
            let proxy = self.proxy.clone();
            let sh = sh.clone();
            c18.add_LaunchingExternalUriScheme(
                &LaunchingExternalUriSchemeEventHandler::create(Box::new(move |_, args| {
                    let Some(a) = args else { return Ok(()) };
                    let uri = pw(|p| a.Uri(p));
                    if !torrents::is_magnet(&uri) || incognito() {
                        return Ok(());
                    }
                    a.SetCancel(true)?;
                    let mut asked = windows::core::BOOL::default();
                    a.IsUserInitiated(&mut asked)?;
                    // Página que dispara sozinha não abre janela nenhuma.
                    if asked.as_bool() && !sh.access.restricted() {
                        let _ = proxy.send_event(Ev::OpenUrl(uri, None, false));
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Downloads nativos do WebView2: escondemos o popup padrão do Chromium e gerenciamos no Solas.
        if let Ok(c4) = core.cast::<ICoreWebView2_4>() {
            let proxy = self.proxy.clone();
            let sh = sh.clone();
            let bdl = self.bdl.clone();
            let tab_id = tid.to_string();
            c4.add_DownloadStarting(
                &DownloadStartingEventHandler::create(Box::new(move |sender, args| {
                    let Some(args) = args else { return Ok(()) };
                    let _ = args.SetHandled(true);
                    // Quem pediu: o servidor pode conferir a página de origem e o navegador.
                    let page = sender.as_ref().map(|w| pw(|p| w.Source(p))).filter(|s| s.starts_with("http")).unwrap_or_default();
                    let sender_agent = sender.as_ref().and_then(|w| Some(pw(|p| w.Settings().and_then(|s| s.cast::<ICoreWebView2Settings2>()).and_then(|s| s.UserAgent(p)))));
                    if let Some(wv) = sender {
                        if let Ok(w9) = wv.cast::<ICoreWebView2_9>() {
                            let _ = w9.CloseDefaultDownloadDialog();
                        }
                    }
                    // Numa aba da IA, só baixa o que veio de uma ação dela.
                    let ia = sh.access.restricted();
                    if ia && !sh.access.accept_download() { return args.SetCancel(true); }
                    let Ok(op) = args.DownloadOperation() else { return Ok(()) };
                    let mut path = pw(|p| args.ResultFilePath(p));
                    if path.is_empty() {
                        path = pw(|p| op.ResultFilePath(p));
                    }
                    let url = pw(|p| op.Uri(p));
                    let mime = pw(|p| op.MimeType(p));
                    let mut total: i64 = 0;
                    let mut recv: i64 = 0;
                    let _ = op.TotalBytesToReceive(&mut total);
                    let _ = op.BytesReceived(&mut recv);
                    let mut name = downloads::filename_from(&path, &url);
                    if let Some(to) = dlhub::reroute(&path, &name) {
                        if args.SetResultFilePath(&HSTRING::from(to.as_os_str())).is_ok() {
                            path = to.to_string_lossy().into_owned();
                            name = downloads::filename_from(&path, &url);
                        }
                    }
                    if ia { sh.access.track_download(&op); }
                    let (id, ts) = {
                        let mut reg = bdl.borrow_mut();
                        let (id, ts) = reg.next_id("dl");
                        reg.active.insert(
                            id.clone(),
                            downloads::ActiveDownload {
                                op: op.clone(),
                                tab_id: tab_id.clone(),
                                path: path.clone(),
                                name: name.clone(),
                                url: url.clone(),
                                mime: mime.clone(),
                                ts,
                                last_state: "in_progress".into(),
                                last_recv: recv.max(0),
                                last_total: total.max(0),
                                last_reason: String::new(),
                                last_can_resume: false,
                                taken: false,
                            },
                        );
                        let p_poll = proxy.clone();
                        downloads::ensure_poller(&mut reg, move || p_poll.send_event(Ev::BrowserDlPoll).is_ok());
                        (id, ts)
                    };
                    let _ = proxy.send_event(Ev::BrowserDl(json!({
                        "t": "bdl",
                        "ev": "start",
                        "tab": tab_id,
                        "blank": !ia && page.is_empty(),
                        "id": id,
                        "name": name,
                        "path": path,
                        "url": url,
                        "mime": mime,
                        "received": recv.max(0),
                        "total": total.max(0),
                        "state": "in_progress",
                        "ts": ts,
                        "source": "browser",
                    })));

                    // As abas da IA têm cookies próprios, que o acelerador não enxerga.
                    if !ia && url.starts_with("http") && total > 0 {
                        let ua = sender_agent.unwrap_or_default();
                        let origin = fastdl::Origin { url: url.clone(), referrer: page, ua, cookies: String::new() };
                        let _ = proxy.send_event(Ev::FastTry(id.clone(), origin, total as u64));
                    }

                    // Progresso (throttle ~150 ms → reconcilia no loop principal sem duplicação)
                    {
                        let proxy = proxy.clone();
                        let last = Rc::new(Cell::new(Instant::now() - Duration::from_secs(1)));
                        let mut ptok = 0i64;
                        let _ = op.add_BytesReceivedChanged(
                            &BytesReceivedChangedEventHandler::create(Box::new(move |_, _| {
                                if last.get().elapsed() < Duration::from_millis(150) {
                                    return Ok(());
                                }
                                last.set(Instant::now());
                                let _ = proxy.send_event(Ev::BrowserDlPoll);
                                Ok(())
                            })),
                            &mut ptok,
                        );
                    }

                    // Mudanças de estado (concluído, pausado, cancelado, interrompido)
                    {
                        let proxy = proxy.clone();
                        let id = id.clone();
                        let mut stok = 0i64;
                        let _ = op.add_StateChanged(
                            &StateChangedEventHandler::create(Box::new(move |_, _| {
                                let _ = proxy.send_event(Ev::BrowserDlState(id.clone()));
                                Ok(())
                            })),
                            &mut stok,
                        );
                    }

                    // Downloads instantâneos/cache podem concluir antes do StateChanged ser registrado.
                    let mut st_now = COREWEBVIEW2_DOWNLOAD_STATE::default();
                    if op.State(&mut st_now).is_ok() && st_now != COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
                        let _ = proxy.send_event(Ev::BrowserDlState(id));
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        Ok(())
    }

    // ───── uBlock Origin (extensão do WebView2) ─────

    fn ubo_id(&self) -> Option<String> {
        self.ubo.borrow().as_ref().map(|e| pw(|p| unsafe { e.Id(p) }))
    }

    fn ubo_enable(&self) {
        if let Some(e) = self.ubo.borrow().as_ref() {
            let _ = unsafe { e.Enable(self.shield_on.get(), &BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(())))) };
        }
    }

    /// Instala (ou reinstala, se a pasta foi atualizada) o uBO no perfil e aplica o liga/desliga.
    fn install_ubo(&self, dir: PathBuf, updated: bool) {
        let ready = {
            let slot = self.ubo.clone();
            let on = self.shield_on.clone();
            let proxy = self.proxy.clone();
            move |e: ICoreWebView2BrowserExtension| {
                unsafe {
                    let _ = e.Enable(on.get(), &BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(()))));
                }
                let id = pw(|p| unsafe { e.Id(p) });
                *slot.borrow_mut() = Some(e);
                let _ = proxy.send_event(Ev::UboReady(id));
            }
        };
        unsafe {
            let Ok(prof) = self.web.webview().cast::<ICoreWebView2_13>().and_then(|w| w.Profile()) else { return };
            let Ok(p7) = prof.cast::<ICoreWebView2Profile7>() else {
                eprintln!("uBlock: runtime do WebView2 sem suporte a extensões");
                return;
            };
            let path = HSTRING::from(dir.as_path());
            let lite_dir = dir.ends_with("ubol");
            let shield_dir = self.dirs.shield.clone();
            let proxy = self.proxy.clone();
            let add = {
                let p7 = p7.clone();
                let ready = ready.clone();
                move || {
                    let ready = ready.clone();
                    let (shield_dir, proxy) = (shield_dir.clone(), proxy.clone());
                    let _ = p7.AddBrowserExtension(
                        &path,
                        &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |hr, e| {
                            match (hr, e) {
                                (Ok(()), Some(e)) => ready(e),
                                (r, _) => {
                                    eprintln!("uBlock: falha ao instalar: {r:?}");
                                    // Runtime sem MV2: cai para o uBO Lite (MV3).
                                    if !lite_dir {
                                        shield::mark_mv2_failed(&shield_dir);
                                        let p = proxy.clone();
                                        shield::start(shield_dir.clone(), move |d, u| {
                                            let _ = p.send_event(Ev::ShieldReady(d, u));
                                        });
                                    }
                                }
                            }
                            Ok(())
                        })),
                    );
                }
            };
            let _ = p7.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |_, list| {
                let mut found = None;
                if let Some(list) = list {
                    let mut n = 0u32;
                    list.Count(&mut n)?;
                    for i in 0..n {
                        let e = list.GetValueAtIndex(i)?;
                        if pw(|p| e.Name(p)).to_lowercase().contains("ublock") {
                            found = Some(e);
                        }
                    }
                }
                match found {
                    Some(e) if !updated => ready(e),
                    Some(e) => {
                        let add = add.clone();
                        e.Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(move |_| {
                            add();
                            Ok(())
                        })))?;
                    }
                    None => add(),
                }
                Ok(())
            })));
        }
    }

    /// Endereços salvos numa página: só em HTTPS, e os dados só saem depois do clique do dono.
    fn on_tab_addr(&self, tab: &str, m: &Value, src: &str) {
        let origin = passwords::origin_of(src);
        if !self.pw_fill || !(origin.starts_with("https://") || origin.starts_with("http://localhost") || origin.starts_with("http://127.0.0.1")) {
            return;
        }
        let Ok(b) = self.addrs.lock() else { return };
        let out = if m["t"] == "pick" { b.fill(m["id"].as_str().unwrap_or("")) } else { b.choices() };
        if let (Some(v), Some(t)) = (out, self.page_core(tab)) {
            unsafe {
                let _ = t.PostWebMessageAsJson(&HSTRING::from(v.to_string()));
            }
        }
    }

    // ───── extensões do Chrome ─────

    fn chromium(&self) -> String {
        pw(|p| unsafe { self.env.BrowserVersionString(p) }).split(' ').next().unwrap_or("").to_string()
    }

    fn profile7(&self) -> Option<ICoreWebView2Profile7> {
        unsafe { self.web.webview().cast::<ICoreWebView2_13>().ok()?.Profile().ok()?.cast().ok() }
    }

    fn ext_emit(&self) {
        let list: Vec<Value> = self.exts.borrow().iter().map(extensions::view).collect();
        self.emit(json!({"t":"extList","list":list}));
    }

    /// Partida: liga as extensões do perfil às nossas e repõe as que faltarem; depois confere atualizações.
    fn ext_start(&self) {
        if incognito() {
            return;
        }
        extensions::sweep(&self.ext_root, &self.exts.borrow());
        let stale: Vec<String> = self.exts.borrow().iter().filter(|e| extensions::refresh(&e.dir)).map(|e| e.id.clone()).collect();
        self.ext_watch_pages();
        let Some(p7) = self.profile7() else { return };
        let (exts, com, proxy) = (self.exts.clone(), self.ext_com.clone(), self.proxy.clone());
        unsafe {
            let _ = p7.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |_, list| {
                if let Some(list) = list {
                    let mut n = 0u32;
                    list.Count(&mut n)?;
                    for i in 0..n {
                        let e = list.GetValueAtIndex(i)?;
                        com.borrow_mut().insert(pw(|p| e.Id(p)), e);
                    }
                }
                let missing: Vec<_> = exts.borrow().iter().filter(|e| stale.contains(&e.id) || !com.borrow().contains_key(&e.id)).cloned().collect();
                let _ = proxy.send_event(Ev::ExtInstall(missing));
                Ok(())
            })));
        }
        self.ext_update(Duration::from_secs(90), false);
    }

    fn cdp(&self, method: &str, params: Value) {
        unsafe {
            let _ = self.web.webview().CallDevToolsProtocolMethod(
                &HSTRING::from(method),
                &HSTRING::from(params.to_string()),
                &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
            );
        }
    }

    /// `chrome.tabs.create` e `chrome.windows.create` nascem numa janela solta do motor. As páginas do
    /// Solas sempre têm um hospedeiro ligado (`attached`); as soltas não: essas viram abas daqui.
    fn ext_watch_pages(&self) {
        let ui = self.web.webview();
        let seen: Rc<RefCell<HashSet<String>>> = Rc::default();
        for ev in ["Target.targetCreated", "Target.targetInfoChanged"] {
            let (proxy, seen, core) = (self.proxy.clone(), seen.clone(), ui.clone());
            let mut tok = 0i64;
            unsafe {
                let Ok(rx) = ui.GetDevToolsProtocolEventReceiver(&HSTRING::from(ev)) else { return };
                let _ = rx.add_DevToolsProtocolEventReceived(
                    &DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else { return Ok(()) };
                        let v: Value = serde_json::from_str(&pw(|p| args.ParameterObjectAsJson(p))).unwrap_or_default();
                        let t = &v["targetInfo"];
                        let loose = |t: &Value| {
                            let u = t["url"].as_str().unwrap_or("");
                            t["type"] == "page" && t["attached"] == false && !u.starts_with("http://solas.localhost") && ["http://", "https://", "chrome-extension://"].iter().any(|p| u.starts_with(p))
                        };
                        let id = t["targetId"].as_str().unwrap_or("").to_string();
                        if !loose(t) || !seen.borrow_mut().insert(id.clone()) {
                            return Ok(());
                        }
                        // Confirma: uma WebView nossa recém-criada pode aparecer solta por um instante.
                        let (proxy, seen) = (proxy.clone(), seen.clone());
                        core.CallDevToolsProtocolMethod(
                            windows::core::w!("Target.getTargets"),
                            windows::core::w!("{}"),
                            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_, out| {
                                let v: Value = serde_json::from_str(&out.to_string()).unwrap_or_default();
                                match v["targetInfos"].as_array().into_iter().flatten().find(|t| t["targetId"] == id.as_str()) {
                                    Some(t) if loose(t) => {
                                        let _ = proxy.send_event(Ev::ExtPage(id.clone(), t["url"].as_str().unwrap_or("").to_string(), 0));
                                    }
                                    _ => {
                                        seen.borrow_mut().remove(&id);
                                    }
                                }
                                Ok(())
                            })),
                        )
                    })),
                    &mut tok,
                );
            }
        }
        unsafe {
            let (proxy, mut tok) = (self.proxy.clone(), 0i64);
            if let Ok(rx) = ui.GetDevToolsProtocolEventReceiver(windows::core::w!("Target.targetDestroyed")) {
                let _ = rx.add_DevToolsProtocolEventReceived(
                    &DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
                        let Some(args) = args else { return Ok(()) };
                        let v: Value = serde_json::from_str(&pw(|p| args.ParameterObjectAsJson(p))).unwrap_or_default();
                        if let Some(id) = v["targetId"].as_str() {
                            let _ = proxy.send_event(Ev::TargetGone(id.to_string()));
                        }
                        Ok(())
                    })),
                    &mut tok,
                );
            }
        }
        self.cdp("Target.setDiscoverTargets", json!({"discover": true}));
    }

    fn ext_update(&self, wait: Duration, tell: bool) {
        let (p, root, ver, list) = (self.proxy.clone(), self.ext_root.clone(), self.chromium(), self.exts.borrow().clone());
        // A checagem automática roda no máximo uma vez por dia.
        let stamp = root.join("checked");
        let fresh = std::fs::metadata(&stamp).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a < Duration::from_secs(86_400));
        if list.is_empty() || (fresh && !tell) {
            return;
        }
        std::thread::spawn(move || {
            std::thread::sleep(wait);
            let up = extensions::updates(&root, &list, &ver);
            let _ = std::fs::write(&stamp, "");
            if tell {
                let _ = p.send_event(Ev::Pw(json!({"t":"extChecked","n":up.len()})));
            }
            let _ = p.send_event(Ev::ExtInstall(up));
        });
    }

    fn ext_fetch(&self, id: String) {
        if incognito() {
            return;
        }
        self.emit(json!({"t":"extFetching","id":id}));
        let (p, root, ver) = (self.proxy.clone(), self.ext_root.clone(), self.chromium());
        std::thread::spawn(move || {
            let r = extensions::fetch(&root, &id, &ver);
            let _ = p.send_event(Ev::ExtStaged(id, r));
        });
    }

    fn ext_staged(&mut self, id: String, r: std::result::Result<extensions::Ext, String>) {
        match r {
            Ok(e) => {
                let mut v = extensions::view(&e);
                v["perms"] = json!(extensions::permissions(&e.dir));
                v["caveat"] = extensions::caveat(&e.dir).into();
                v["update"] = self.exts.borrow().iter().any(|x| x.id == e.id).into();
                self.emit(json!({"t":"extPrompt","ext":v}));
                self.ext_staged.insert(e.id.clone(), e);
            }
            Err(e) => self.emit(json!({"t":"extDone","id":id,"name":"","error":e})),
        }
    }

    /// Instala no perfil (ou por cima da versão anterior, mantendo os dados da extensão).
    fn ext_install(&self, mut ext: extensions::Ext) {
        let Some(p7) = self.profile7() else {
            let _ = self.proxy.send_event(Ev::ExtDone(ext.name, Some("o motor deste Windows não aceita extensões".into())));
            return;
        };
        let (exts, com, proxy, root) = (self.exts.clone(), self.ext_com.clone(), self.proxy.clone(), self.ext_root.clone());
        let path = HSTRING::from(ext.dir.as_path());
        let name = ext.name.clone();
        let mut done = move |hr: windows::core::Result<()>, e: Option<ICoreWebView2BrowserExtension>| {
            let err = match (hr, e) {
                (Ok(()), Some(e)) => {
                    ext.id = pw(|p| unsafe { e.Id(p) });
                    let on = ext.enabled;
                    let _ = unsafe { e.Enable(on, &BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(())))) };
                    com.borrow_mut().insert(ext.id.clone(), e);
                    let mut l = exts.borrow_mut();
                    match l.iter_mut().find(|x| x.id == ext.id) {
                        Some(x) => {
                            ext.pinned = x.pinned;
                            *x = ext.clone();
                        }
                        None => l.push(ext.clone()),
                    }
                    extensions::save(&root, &l);
                    None
                }
                (r, _) => {
                    eprintln!("extensão {}: {r:?}", ext.id);
                    Some("o motor recusou esta extensão".to_string())
                }
            };
            let _ = proxy.send_event(Ev::ExtDone(ext.name.clone(), err));
        };
        let r = unsafe {
            p7.AddBrowserExtension(&path, &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |hr, e| {
                done(hr, e);
                Ok(())
            })))
        };
        if let Err(e) = r {
            let _ = self.proxy.send_event(Ev::ExtDone(name, Some(e.message())));
        }
    }

    fn ext_msg(&mut self, t: &str, v: &Value) {
        let id = v["ext"].as_str().unwrap_or("").to_string();
        let set = |app: &App, f: &dyn Fn(&mut extensions::Ext)| {
            let mut l = app.exts.borrow_mut();
            if let Some(e) = l.iter_mut().find(|e| e.id == id) {
                f(e);
            }
            extensions::save(&app.ext_root, &l);
        };
        match t {
            "extList" => self.ext_emit(),
            "extAdd" => match extensions::id_from(v["ref"].as_str().unwrap_or("")) {
                Some(id) => self.ext_fetch(id),
                None => self.emit(json!({"t":"extDone","name":"","error":"cole o link da extensão na Chrome Web Store"})),
            },
            "extConfirm" => {
                if let Some(e) = self.ext_staged.remove(&id) {
                    if v["ok"].as_bool() == Some(true) {
                        self.ext_install(e);
                    } else {
                        let _ = std::fs::remove_dir_all(&e.dir);
                    }
                }
            }
            "extFolder" => {
                let p = self.proxy.clone();
                std::thread::spawn(move || {
                    let Some(dir) = ai::pick_folder_native("").map(PathBuf::from) else { return };
                    let r = extensions::read(&dir, "").ok_or_else(|| "essa pasta não tem um manifest.json válido".to_string());
                    let _ = p.send_event(Ev::ExtStaged(String::new(), r));
                });
            }
            "extToggle" => {
                let on = v["on"].as_bool().unwrap_or(true);
                if let Some(e) = self.ext_com.borrow().get(&id) {
                    let _ = unsafe { e.Enable(on, &BrowserExtensionEnableCompletedHandler::create(Box::new(|_| Ok(())))) };
                }
                set(self, &|e| e.enabled = on);
                self.ext_emit();
            }
            "extPin" => {
                let on = v["on"].as_bool().unwrap_or(true);
                set(self, &|e| e.pinned = on);
                self.ext_emit();
            }
            "extRemove" => {
                self.ext_popup_close();
                let gone = self.exts.borrow().iter().find(|e| e.id == id).map(|e| e.dir.clone());
                self.exts.borrow_mut().retain(|e| e.id != id);
                extensions::save(&self.ext_root, &self.exts.borrow());
                // Só apaga o que o Solas baixou; pasta de desenvolvedor fica onde está.
                let base = gone.filter(|d| d.starts_with(&self.ext_root)).and_then(|d| d.parent().map(|p| p.to_path_buf())).filter(|d| *d != self.ext_root);
                if let Some(e) = self.ext_com.borrow_mut().remove(&id) {
                    let _ = unsafe {
                        e.Remove(&BrowserExtensionRemoveCompletedHandler::create(Box::new(move |_| {
                            if let Some(b) = &base {
                                let _ = std::fs::remove_dir_all(b);
                            }
                            Ok(())
                        })))
                    };
                }
                self.ext_emit();
            }
            "extUpdate" => self.ext_update(Duration::ZERO, true),
            "extImport" => {
                let (p, root, ver, key) = (self.proxy.clone(), self.ext_root.clone(), self.chromium(), v["key"].as_str().unwrap_or("").to_string());
                let have: Vec<String> = self.exts.borrow().iter().map(|e| e.id.clone()).collect();
                std::thread::spawn(move || {
                    let Some(prof) = importer::profile_dir(&key) else { return };
                    let list: Vec<_> = extensions::installed(&prof).into_iter().filter(|e| !have.contains(&e.id)).collect();
                    let n = list.len();
                    for e in list {
                        match extensions::fetch(&root, &e.id, &ver).or_else(|_| extensions::copy_from(&root, &e.id, &e.dir)) {
                            Ok(n) => {
                                let _ = p.send_event(Ev::ExtInstall(vec![n]));
                            }
                            Err(x) => {
                                let _ = p.send_event(Ev::ExtDone(e.name, Some(x)));
                            }
                        }
                    }
                    let _ = p.send_event(Ev::Pw(json!({"t":"extImported","key":key,"n":n})));
                });
            }
            "extPopup" => {
                use tao::platform::windows::WindowExtWindows;
                let k = self.window.scale_factor();
                if let Some((x, y)) = system::client_origin(self.window.hwnd() as isize) {
                    let g = |f: &str| (v[f].as_f64().unwrap_or(0.0) * k).round() as i32;
                    let _ = self.proxy.send_event(Ev::ExtPopup(id, x + g("x"), y + g("y")));
                }
            }
            _ => {}
        }
    }

    fn ext_popup(&mut self, target: &EventLoopWindowTarget<Ev>, id: String, x: i32, y: i32) {
        use tao::platform::windows::WindowExtWindows;
        use wry::WebViewExtWindows;
        let again = self.ext_pop.as_ref().is_some_and(|p| p.id == id);
        self.ext_popup_close();
        if again {
            return;
        }
        let Some(page) = self.exts.borrow().iter().find(|e| e.id == id && e.enabled && (e.click || !e.popup.is_empty())).map(|e| if e.popup.is_empty() { extensions::CLICK_PAGE.to_string() } else { e.popup.clone() }) else { return };
        let Ok(win) = WindowBuilder::new()
            .with_title("Extensão · Solas")
            .with_decorations(false)
            .with_undecorated_shadow(true)
            .with_owner_window(self.window.hwnd())
            .with_skip_taskbar(true)
            .with_resizable(false)
            .with_visible(false)
            .with_inner_size(LogicalSize::new(400.0, 520.0))
            .build(target)
        else {
            return;
        };
        let hwnd = win.hwnd() as isize;
        system::round_corners(hwnd, false);
        let (p, p2) = (self.proxy.clone(), self.proxy.clone());
        let size = win.inner_size();
        let wv = WebViewBuilder::new()
            .with_environment(self.env.clone())
            .with_initialization_script(extensions::SHIM)
            .with_initialization_script(EXT_POPUP_JS)
            .with_ipc_handler(move |req: Request<String>| {
                let _ = p.send_event(Ev::ExtIpc(req.into_body()));
            })
            .with_new_window_req_handler(move |url, _| {
                let _ = p2.send_event(Ev::OpenUrl(url, None, false));
                let _ = p2.send_event(Ev::MenuOutside);
                wry::NewWindowResponse::Deny
            })
            .with_url(format!("chrome-extension://{id}/{page}"))
            .with_bounds(Rect {
                position: tao::dpi::PhysicalPosition::new(0, 0).into(),
                size: tao::dpi::PhysicalSize::new(size.width, size.height).into(),
            })
            .with_devtools(true)
            .build_as_child(&win);
        let Ok(wv) = wv else { return };
        unsafe {
            let p = self.proxy.clone();
            let mut tok = 0i64;
            let _ = wv.webview().add_WindowCloseRequested(
                &WindowCloseRequestedEventHandler::create(Box::new(move |_, _| {
                    let _ = p.send_event(Ev::MenuOutside);
                    Ok(())
                })),
                &mut tok,
            );
        }
        self.ext_pop = Some(ExtPop { win, wv, id, at: (x, y) });
        let p = self.proxy.clone();
        system::watch_outside(hwnd, move || {
            let _ = p.send_event(Ev::MenuOutside);
        });
    }

    fn ext_popup_close(&mut self) {
        if self.ext_pop.take().is_some() {
            system::watch_outside_stop();
            self.emit(json!({"t":"extPopupClosed"}));
        }
    }

    fn ext_ipc(&mut self, msg: &str) {
        use tao::platform::windows::WindowExtWindows;
        let Ok(v) = serde_json::from_str::<Value>(msg) else { return };
        if v["t"] == "close" {
            return self.ext_popup_close();
        }
        let Some(p) = self.ext_pop.as_ref() else { return };
        if v["t"] == "size" {
            let k = p.win.scale_factor();
            // Mesmos limites do Chrome: até 800 × 600.
            let w = (v["w"].as_f64().unwrap_or(400.0).clamp(120.0, 800.0) * k).ceil() as i32;
            let h = (v["h"].as_f64().unwrap_or(300.0).clamp(40.0, 600.0) * k).ceil() as i32;
            let wa = system::work_area_at(p.at.0, p.at.1);
            let x = (p.at.0 - w).clamp(wa.left, (wa.right - w).max(wa.left));
            let y = p.at.1.clamp(wa.top, (wa.bottom - h).max(wa.top));
            let _ = p.wv.set_bounds(Rect {
                position: tao::dpi::PhysicalPosition::new(0, 0).into(),
                size: tao::dpi::PhysicalSize::new(w as u32, h as u32).into(),
            });
            let first = !system::is_visible(p.win.hwnd() as isize);
            system::place_normal(p.win.hwnd() as isize, x, y, w, h);
            if first {
                let _ = p.wv.focus();
            }
        }
    }

    // ───── visibilidade ─────

    /// Aplica ou limpa a simulação de localização em TODAS as abas abertas que pertencem ao `target_site`.
    fn sync_all_tabs_geo(&self, target_site: &str, disabled: bool) {
        if disabled {
            unsafe {
                geo::reset_site_permission(&self.web.webview(), target_site);
            }
        }
        let store = self.geo.borrow();
        for (_, core, sh) in self.pages() {
            if sh.access.restricted() {
                continue;
            }
            let live_url = pw(|p| unsafe { core.Source(p) });
            let url = if !live_url.is_empty() && live_url != "about:blank" {
                live_url
            } else {
                sh.main_url.borrow().clone()
            };
            if geo::site_key(&url) != target_site {
                continue;
            }
            unsafe {
                if disabled {
                    let origin = geo::origin_of(&url);
                    geo::clear_on_webview(&core, &sh.geo_applied, origin.as_deref());
                } else {
                    geo::sync_webview(&core, &sh.geo_applied, &store, &url, true);
                }
            }
        }
    }

    fn show(&mut self, id: Option<String>, split: Option<Split>) {
        let before = self.stage_ids();
        self.split = split.filter(|s| {
            s.left != s.right && id.as_ref().is_some_and(|i| *i == s.left || *i == s.right)
                && self.tabs.contains_key(&s.left) && self.tabs.contains_key(&s.right)
        });
        self.shown = id;
        let now = self.stage_ids();
        for gone in before.iter().filter(|i| !now.contains(i)) {
            if let Some(prev) = self.tabs.get(gone) {
                // Aba em que a IA está trabalhando segue renderizando fora da tela.
                if !prev.sh.access.busy() {
                    prev.wv.set_visible(false);
                    prev.wv.set_memory_low(true);
                }
                prev.sh.hidden_at.set(Some(Instant::now()));
            }
        }
        for t in now.iter().filter_map(|i| self.tabs.get(i)) {
            t.sh.hidden_at.set(None);
            resume_tab(t);
            if !t.sh.access.restricted() {
                let url = t.sh.main_url.borrow().clone();
                unsafe {
                    geo::sync_webview(&t.wv.webview(), &t.sh.geo_applied, &self.geo.borrow(), &url, false);
                }
            }
            t.wv.set_memory_low(false);
        }
        self.relayout();
        for t in now.iter().filter_map(|i| self.tabs.get(i)) {
            t.wv.set_visible(true);
        }
        match self.shown_tab() {
            Some(t) if !self.overlay => t.wv.focus(),
            Some(_) => {}
            None => self.ui.focus(),
        }
    }

    // ───── suspensão e economia ─────

    /// Poll de todos os downloads ativos: garante progresso/conclusão mesmo se o WebView2 perder eventos.
    fn poll_downloads(&mut self) {
        let (events, free_tabs, empty) = {
            let mut reg = self.bdl.borrow_mut();
            let (ev, tabs) = unsafe { reg.poll_all() };
            let empty = reg.active.is_empty();
            if empty {
                reg.poll_run.store(false, std::sync::atomic::Ordering::Relaxed);
            }
            (ev, tabs, empty)
        };
        for tid in free_tabs {
            self.draining_tabs.remove(&tid);
        }
        if empty && !self.draining_tabs.is_empty() {
            self.draining_tabs.clear();
        }
        for ev in events {
            self.emit(ev);
        }
    }

    fn on_download_state(&mut self, id: &str) {
        let (ev, freed_tab, empty) = {
            let mut reg = self.bdl.borrow_mut();
            let (ev, tab) = unsafe { reg.apply_state_event(id) };
            let empty = reg.active.is_empty();
            if empty {
                reg.poll_run.store(false, std::sync::atomic::Ordering::Relaxed);
            }
            (ev, tab, empty)
        };
        if let Some(tid) = freed_tab {
            self.draining_tabs.remove(&tid);
        }
        if empty && !self.draining_tabs.is_empty() {
            self.draining_tabs.clear();
        }
        if let Some(ev) = ev {
            self.emit(ev);
        }
    }

    /// Chamado a cada tique: decide o modo economia e suspende abas paradas.
    /// Nunca toca em abas com som (vídeo, podcast, música…) nem com downloads ativos.
    fn housekeep(&mut self) {
        use tao::platform::windows::WindowExtWindows;
        self.poll_downloads();
        self.dl_awake();
        self.wa_tick();
        self.release_held();
        for tab in self.tabs.values() { tab.sh.access.maintenance(tab); }
        let reason = if self.auto_eco { power::heavy_reason(self.window.hwnd() as isize) } else { None };
        if reason.is_some() {
            self.eco_clear = 0;
            if self.eco != reason {
                let was = self.eco.is_some();
                self.eco = reason;
                if !was {
                    self.emit(json!({"t":"eco","on":true,"why":reason}));
                }
            }
        } else if self.eco.is_some() {
            // histerese: só sai depois de 2 tiques livres (~8 s)
            self.eco_clear += 1;
            if self.eco_clear >= 2 {
                self.eco = None;
                self.emit(json!({"t":"eco","on":false}));
                if !self.window.is_minimized() {
                    self.wake_shown();
                }
            }
        }
        if !self.suspend_bg && self.eco.is_none() {
            return;
        }
        let wait = Duration::from_secs(if self.eco.is_some() { 15 } else { 45 });
        let minimized = self.window.is_minimized();
        let mut todo = Vec::new();
        let bdl_ref = self.bdl.borrow();
        for (id, t) in &self.tabs {
            if t.sh.audio.get() || t.sh.suspended.get() || t.sh.access.busy() || bdl_ref.has_tab_active(id) {
                continue;
            }
            let shown = !self.in_tray && self.on_stage(id);
            if shown {
                // a aba da frente só dorme em economia com a janela minimizada
                if !(self.eco.is_some() && minimized && !self.fullscreen) {
                    continue;
                }
                t.wv.set_visible(false);
            } else if !matches!(t.sh.hidden_at.get(), Some(at) if at.elapsed() >= wait) {
                continue;
            }
            todo.push(id.clone());
        }
        drop(bdl_ref);
        for id in todo {
            self.try_suspend(&id);
        }
    }

    fn try_suspend(&self, id: &str) {
        let Some(t) = self.tabs.get(id) else { return };
        let Ok(c3) = t.wv.webview().cast::<ICoreWebView2_3>() else { return };
        // Garante oculta antes do TrySuspend SEM alterar as dimensões (set_bounds 1 px
        // quebra scroll-snap / IntersectionObserver como YouTube Shorts, fazendo voltar
        // para vídeos anteriores e despausar sozinho).
        t.wv.set_visible(false);
        t.sh.suspended.set(true);
        let p = self.proxy.clone();
        let tid = id.to_string();
        let r = unsafe {
            c3.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(move |res, ok| {
                let _ = p.send_event(Ev::Suspended(tid, res.is_ok() && ok));
                Ok(())
            })))
        };
        if r.is_err() {
            t.sh.suspended.set(false);
            t.sh.hidden_at.set(Some(Instant::now()));
        }
    }

    /// A janela voltou: a aba da frente acorda e reaparece.
    fn wake_shown(&mut self) {
        self.relayout();
        for id in self.stage_ids() {
            let Some(t) = self.tabs.get(&id) else { continue };
            let was = t.sh.suspended.get();
            resume_tab(t);
            t.wv.set_visible(true);
            if was {
                self.emit(json!({"t":"suspended","id":id,"v":false}));
            }
        }
    }

    fn shown_tab(&self) -> Option<&Tab> {
        self.shown.as_ref().and_then(|i| self.tabs.get(i))
    }

    // ───── bandeja ─────

    /// Fecha a janela sem sair: as abas continuam (o que toca segue tocando) e a
    /// aba da frente passa a contar como escondida, podendo dormir.
    fn hide_to_tray(&mut self) {
        self.closing = false;
        if self.in_tray {
            return;
        }
        self.in_tray = true;
        if self.fullscreen {
            self.set_fullscreen(false);
        }
        for t in self.stage_ids().iter().filter_map(|i| self.tabs.get(i)) {
            t.wv.set_visible(false);
            t.wv.set_memory_low(true);
            t.sh.hidden_at.set(Some(Instant::now()));
        }
        self.wa_place();
        self.window.set_visible(false);
        self.ui.set_visible(false); // a moldura para de desenhar
        self.emit(json!({"t":"tray","v":true}));
    }

    fn open_external_links(&self) {
        if self.ui_ready && !incognito() {
            for url in default_browser::drain(&self.dirs.data) {
                self.emit(json!({"t":"openUrl","url":url}));
            }
        }
    }

    fn show_main(&mut self) {
        use tao::platform::windows::WindowExtWindows;
        if self.in_tray {
            self.in_tray = false;
            self.ui.set_visible(true);
            self.window.set_visible(true);
            for t in self.stage_ids().iter().filter_map(|i| self.tabs.get(i)) {
                t.sh.hidden_at.set(None);
                t.wv.set_memory_low(false);
            }
            self.wake_shown();
            self.wa_place();
            self.emit(json!({"t":"tray","v":false}));
        }
        if self.window.is_minimized() {
            self.window.set_minimized(false);
        }
        self.window.set_focus();
        system::foreground(self.window.hwnd() as isize);
    }

    /// Sair de verdade (menu da bandeja): a interface salva tudo e confirma.
    fn request_quit(&mut self) {
        self.emit(json!({"t":"requestClose","quit":true}));
        let p = self.proxy.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(2500));
            let _ = p.send_event(Ev::ForceQuit);
        });
    }

    /// Checa (e, se houver, baixa) atualização do Solas em segundo plano. `manual` dá retorno na
    /// tela mesmo quando já está em dia. Roda no boot e no botão das Configurações.
    fn update_start(&self, manual: bool) {
        updater::clean_old();
        if incognito() {
            return;
        }
        // Já preparada numa sessão anterior: só reavisa.
        if let Some(stage) = self.pending_update.borrow().clone() {
            let ver = updater::staged_version(&stage);
            let _ = self.proxy.send_event(Ev::UpdateReady(stage, ver));
            return;
        }
        if !manual && !self.auto_update {
            return;
        }
        if updater::downloading() {
            if manual {
                let _ = self.proxy.send_event(Ev::Toast(json!({"app":"solas","appLabel":"Atualização","title":"A atualização já está sendo baixada","sub":"O Solas avisa quando estiver pronta","icon":"download","sound":"pop"}).to_string()));
            }
            return;
        }
        let p = self.proxy.clone();
        std::thread::spawn(move || match updater::check() {
            Ok(Some(u)) => match updater::download_and_stage(&u) {
                Ok(stage) => {
                    let _ = p.send_event(Ev::UpdateReady(stage, u.version));
                }
                Err(e) if manual => {
                    let _ = p.send_event(Ev::Toast(json!({"title":"Falha ao baixar a atualização","sub":e,"icon":"error","sound":"error"}).to_string()));
                }
                Err(_) => {}
            },
            Ok(None) if manual => {
                let _ = p.send_event(Ev::Toast(json!({"app":"solas","appLabel":"Atualização","title":"Solas já está atualizado","sub":format!("Versão {}", env!("CARGO_PKG_VERSION")),"icon":"check","sound":"pop"}).to_string()));
            }
            Err(e) if manual => {
                let _ = p.send_event(Ev::Toast(json!({"title":"Não deu para checar atualizações","sub":e,"icon":"error","sound":"error"}).to_string()));
            }
            _ => {}
        });
    }

    /// Troca os arquivos pela atualização já baixada. Com `relaunch`, agenda a abertura da versão
    /// nova e pede para sair; sem, a troca acontece em silêncio e a próxima abertura já é a nova.
    fn apply_update(&mut self, relaunch: bool) {
        let Some(stage) = self.pending_update.borrow_mut().take() else { return };
        match updater::apply(&stage, relaunch) {
            Ok(()) if relaunch => self.request_quit(),
            Ok(()) => {}
            Err(e) => {
                *self.pending_update.borrow_mut() = Some(stage);
                let _ = self.proxy.send_event(Ev::Toast(
                    json!({"title":"Não deu para atualizar agora","sub":e,"icon":"error","sound":"error"}).to_string(),
                ));
            }
        }
    }

    /// PrtSc vem do gancho de teclado (ver system::prtsc_hook): aqui só liga/desliga.
    fn sync_hotkeys(&mut self) {
        system::prtsc_enable(self.cap_prt && self.hk_prt == Some(true));
        system::picker_enable(self.color_key && self.hk_prt == Some(true));
    }

    /// Registra atalhos globais do Discord no Windows (Mute, Deafen, Desconectar, Abrir) e
    /// configura as teclas globais de Push-to-Talk / Push-to-Mute (inclusive Mouse4/Mouse5).
    fn sync_discord_keybinds(&mut self, list: &Value) {
        if let Some(mgr) = self.hotkeys.as_ref() {
            if !self.dc_hotkeys.is_empty() {
                let _ = mgr.unregister_all(&self.dc_hotkeys);
                self.dc_hotkeys.clear();
            }
        }
        let mut new_map: HashMap<u32, String> = HashMap::new();
        let mut ptt_vk: u32 = 0;
        let mut ptm_vk: u32 = 0;

        if let Some(arr) = list.as_array() {
            for item in arr {
                if !item["enabled"].as_bool().unwrap_or(true) {
                    continue;
                }
                let action = item["action"].as_str().unwrap_or("");
                let combo = item["combo"].as_str().unwrap_or("").trim();
                if action.is_empty() || combo.is_empty() {
                    continue;
                }
                match action {
                    "push_to_talk" => {
                        if let Some(vk) = parse_win_vk(combo) {
                            ptt_vk = vk;
                        }
                    }
                    "push_to_mute" => {
                        if let Some(vk) = parse_win_vk(combo) {
                            ptm_vk = vk;
                        }
                    }
                    "toggle_mute" | "toggle_deaf" | "disconnect_voice" | "toggle_discord" => {
                        if let Some(hk) = parse_global_hotkey(combo) {
                            if let Some(mgr) = self.hotkeys.as_ref() {
                                if mgr.register(hk).is_ok() {
                                    new_map.insert(hk.id(), action.to_string());
                                    self.dc_hotkeys.push(hk);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        if let Ok(mut guard) = self.dc_hk_map.lock() {
            *guard = new_map;
        }
        self.discord.set_global_hold_keys(ptt_vk, ptm_vk);
    }

    fn sys_status(&self) {
        self.emit(json!({"t":"sysStatus",
            "prt": self.hk_prt, "alt": self.hk_alt, "snip": system::prtsc_snipping(),
            "autostart": system::autostart_get(),
            "dir": system::pictures_dir().join("Solas").to_string_lossy(),
            "dlDir": dlhub::base_dir().to_string_lossy()}));
    }

    // ───── janelas auxiliares ─────

    fn sub_webview(&self, win: &Window, page: &str, transparent: bool, ipc: fn(String) -> Ev) -> Option<WebView> {
        let p = self.proxy.clone();
        let st = self.store.clone();
        let size = win.inner_size();
        WebViewBuilder::new()
            .with_environment(self.env.clone())
            .with_profile_name(comp::UI_PROFILE)
            .with_custom_protocol("solas".into(), move |_, req: Request<Vec<u8>>| serve(&st, req.uri().path()))
            .with_url(format!("solas://localhost/{page}"))
            // o padrão do wry foca a página ao criar: um card roubaria o foco do jogo
            .with_focused(false)
            .with_transparent(transparent)
            .with_background_color(if transparent { (0, 0, 0, 0) } else { (0, 0, 0, 255) })
            .with_ipc_handler(move |req: Request<String>| {
                let _ = p.send_event(ipc(req.into_body()));
            })
            .with_bounds(Rect {
                position: tao::dpi::PhysicalPosition::new(0, 0).into(),
                size: tao::dpi::PhysicalSize::new(size.width, size.height).into(),
            })
            .with_devtools(cfg!(debug_assertions))
            .with_hotkeys_zoom(false)
            .with_browser_accelerator_keys(false)
            .with_default_context_menus(cfg!(debug_assertions))
            .build_as_child(win)
            .ok()
    }

    // ───── captura de tela ─────

    fn ensure_cap(&mut self, target: &EventLoopWindowTarget<Ev>) -> bool {
        if self.cap.is_some() {
            return true;
        }
        let Ok(win) = WindowBuilder::new()
            .with_title("Solas · captura")
            .with_decorations(false)
            // transparente: antes do quadro pintar aparece a própria tela (idêntica), nunca preto
            .with_transparent(true)
            .with_no_redirection_bitmap(true)
            .with_always_on_top(true)
            .with_skip_taskbar(true)
            .with_resizable(false)
            .with_visible(false)
            .with_window_icon({
                use tao::platform::windows::IconExtWindows;
                tao::window::Icon::from_resource(1, None).ok()
            })
            .build(target)
        else {
            return false;
        };
        let Some(wv) = self.sub_webview(&win, "capture.html", true, Ev::CapIpc) else { return false };
        self.cap = Some(Sub { win, wv, ready: false, pending: Vec::new() });
        true
    }

    /// Congela a tela agora (antes de qualquer janela nossa aparecer) e abre o editor.
    fn start_capture(&mut self, target: &EventLoopWindowTarget<Ev>, mode: &'static str) {
        // já na tela: ignora o repique da tecla. Preso escondido (página não respondeu): recomeça.
        if self.cap_busy.is_some() && self.cap.as_ref().is_some_and(|c| system::is_visible(c.hwnd())) {
            return;
        }
        if let Some(f) = self.float.as_ref() {
            system::hide(f.hwnd());
        }
        let Some(frame) = capture::grab() else {
            return;
        };
        if !self.ensure_cap(target) {
            return;
        }
        *self.store.frame.lock().unwrap() = Some(frame.rgba);
        self.cap_seq += 1;
        self.cap_busy = Some(Instant::now());
        self.cap_rect = (frame.x, frame.y, frame.w, frame.h);
        self.cap_mode = mode;
        let (seq, save, cfg) = (self.cap_seq, self.cap_save, self.sub_cfg.clone());
        let (cx, cy) = system::cursor_pos();
        let fmt = self.colors["fmt"].clone();
        let sub = self.cap.as_mut().unwrap();
        // tamanho certo antes de a página medir (a janela continua escondida)
        sub.win.set_outer_position(tao::dpi::PhysicalPosition::new(frame.x, frame.y));
        sub.win.set_inner_size(tao::dpi::PhysicalSize::new(frame.w as u32, frame.h as u32));
        let _ = sub.wv.set_bounds(Rect {
            position: tao::dpi::PhysicalPosition::new(0, 0).into(),
            size: tao::dpi::PhysicalSize::new(frame.w as u32, frame.h as u32).into(),
        });
        sub.send(json!({"t":"start","seq":seq,"w":frame.w,"h":frame.h,"save":save,"cfg":cfg,"mode":mode,"cx":cx - frame.x,"cy":cy - frame.y,"fmt":fmt}));
        // A janela é transparente: até o quadro pintar, aparece a própria tela (idêntica).
        // Mostrar já, sem depender de a página avisar, deixa a tecla firme na primeira vez.
        system::place_topmost(sub.hwnd(), frame.x, frame.y, frame.w, frame.h, true, true);
        sub.win.set_focus();
        let _ = sub.wv.focus();
    }

    fn end_capture(&mut self) {
        self.cap_busy = None;
        if let Some(s) = self.cap.as_ref() {
            system::hide(s.hwnd());
            let _ = s.wv.evaluate_script("window.sub&&sub.reset()");
        }
        *self.store.frame.lock().unwrap() = None;
    }

    fn cap_ipc(&mut self, msg: &str) {
        let Ok(v) = serde_json::from_str::<Value>(msg) else { return };
        match v["t"].as_str().unwrap_or("") {
            "hello" => {
                if let Some(s) = self.cap.as_mut() {
                    s.hello();
                }
            }
            "shown" => {
                // quadro pintado: garante o foco do teclado na captura
                if v["seq"].as_u64() != Some(self.cap_seq) || self.cap_busy.is_none() {
                    return;
                }
                if let Some(s) = self.cap.as_ref() {
                    s.win.set_focus();
                    let _ = s.wv.focus();
                }
            }
            "cancel" => {
                self.end_capture();
                if std::mem::take(&mut self.picker_return) {
                    let _ = self.proxy.send_event(Ev::Picker(None));
                }
            }
            "colorPick" => {
                self.end_capture();
                self.color_picked(&v);
            }
            "done" => {
                self.end_capture();
                let b64 = v["png"].as_str().unwrap_or("").to_string();
                let (copy, save) = (v["copy"].as_bool().unwrap_or(true), v["save"].as_bool().unwrap_or(false));
                let p = self.proxy.clone();
                let store = self.store.clone();
                std::thread::spawn(move || {
                    let Ok(png) = base64::engine::general_purpose::STANDARD.decode(b64) else {
                        let _ = p.send_event(Ev::CapDone(false, None));
                        return;
                    };
                    let (copied, path) = capture::finish(png.clone(), copy, save);
                    *store.last.lock().unwrap() = Some(png);
                    let _ = p.send_event(Ev::CapDone(copied, path));
                });
            }
            _ => {}
        }
    }

    fn cap_done(&mut self, target: &EventLoopWindowTarget<Ev>, copied: bool, path: Option<String>) {
        let ok = copied || path.is_some();
        let (title, sub) = match (copied, &path) {
            (true, Some(_)) => ("Captura copiada", "Também salva em Imagens › Solas"),
            (true, None) => ("Captura copiada", "Cole onde quiser com Ctrl+V"),
            (false, Some(_)) => ("Captura salva", "Em Imagens › Solas"),
            (false, None) => ("Não deu para concluir a captura", "Tente de novo"),
        };
        let mut actions = Vec::new();
        if let Some(p) = &path {
            actions.push(json!({"label":"Abrir","cmd":"open","arg":p,"primary":true}));
            actions.push(json!({"label":"Mostrar na pasta","cmd":"reveal","arg":p}));
        }
        if ok { actions.push(json!({"label":"Guardar nos Documentos","cmd":"docCapture"})); }
        let img = ok.then(|| format!("__cap/last.png?{}", self.cap_seq));
        self.float_show(
            target,
            "toast",
            json!({"app": if ok {"capture"} else {"error"}, "title":title,"sub":sub,"img":img,"open":path,"actions":actions,"sound":if ok {"pop"} else {"error"}}),
            None,
        );
    }

    // ───── cards flutuantes ─────

    /// Fecha o menu da bandeja (se for ele que está na tela).
    fn menu_close(&mut self) {
        if self.float_kind != "menu" {
            return;
        }
        system::watch_outside_stop();
        if let Some(f) = self.float.as_ref() {
            system::hide(f.hwnd());
            let _ = f.wv.evaluate_script("window.sub&&sub.reset()");
        }
    }

    fn ensure_float(&mut self, target: &EventLoopWindowTarget<Ev>) -> bool {
        if self.float.is_some() {
            return true;
        }
        let Ok(win) = WindowBuilder::new()
            .with_title("Solas")
            .with_decorations(false)
            .with_transparent(true)
            .with_no_redirection_bitmap(true)
            .with_always_on_top(true)
            .with_skip_taskbar(true)
            .with_resizable(false)
            .with_visible(false)
            .with_inner_size(LogicalSize::new(384.0, 120.0))
            .build(target)
        else {
            return false;
        };
        let hwnd = {
            use tao::platform::windows::WindowExtWindows;
            win.hwnd() as isize
        };
        system::make_noactivate(hwnd);
        system::round_corners(hwnd, false);
        let Some(wv) = self.sub_webview(&win, "float.html", true, Ev::FloatIpc) else { return false };
        self.float = Some(Sub { win, wv, ready: false, pending: Vec::new() });
        true
    }

    /// Saiu da tela cheia: mostra o que ficou segurado.
    fn release_held(&mut self) {
        if (self.held_toasts.is_empty() && !self.float_parked && !self.media_parked) || power::fullscreen_app() {
            return;
        }
        if std::mem::take(&mut self.float_parked) {
            if let Some(f) = self.float.as_ref() {
                let (x, y, w, h) = self.float_rect;
                system::place_topmost(f.hwnd(), x, y, w, h, true, false);
            }
        }
        if std::mem::take(&mut self.media_parked) {
            if let Some(m) = self.media.as_ref() {
                let (x, y, w, h) = self.media_rect;
                system::place_topmost(m.hwnd(), x, y, w, h, true, false);
            }
        }
        for v in self.held_toasts.drain(..) {
            let _ = self.proxy.send_event(Ev::Toast(v.to_string()));
        }
    }

    fn float_show(&mut self, target: &EventLoopWindowTarget<Ev>, kind: &'static str, mut payload: Value, anchor: Option<(i32, i32)>) {
        if kind == "toast" && power::fullscreen_app() {
            // o card empilha até 4: guarda só as mais recentes
            if self.held_toasts.len() >= 4 {
                self.held_toasts.pop_front();
            }
            self.held_toasts.push_back(payload);
            return;
        }
        if !self.ensure_float(target) {
            return;
        }
        self.float_kind = kind;
        self.float_anchor = anchor;
        if kind == "menu" {
            self.menu_at = Instant::now();
            self.menu_focused = false;
        } else {
            system::watch_outside_stop();
        }
        let dark = self.sub_cfg["dark"].as_bool().unwrap_or(true);
        payload["t"] = "show".into();
        payload["kind"] = kind.into();
        payload["cfg"] = self.sub_cfg.clone();
        let s = self.float.as_mut().unwrap();
        accent_acrylic(s.hwnd(), if dark { 0xB0181818 } else { 0xC0F3F3F3 });
        system::set_noactivate(s.hwnd(), kind != "menu");
        s.send(payload);
    }

    fn float_ipc(&mut self, msg: &str) {
        let Ok(v) = serde_json::from_str::<Value>(msg) else { return };
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        match v["t"].as_str().unwrap_or("") {
            "hello" => {
                if let Some(f) = self.float.as_mut() {
                    f.hello();
                }
            }
            "size" => {
                // a página mediu o card: posiciona e mostra (0 = esconder)
                let Some(f) = self.float.as_ref() else { return };
                let rw = v["w"].as_f64().unwrap_or(0.0);
                let rh = v["h"].as_f64().unwrap_or(0.0);
                if rw <= 0.0 || rh <= 0.0 {
                    self.float_parked = false;
                    system::hide(f.hwnd());
                    return;
                }
                // escala do monitor onde o card vai aparecer (não a do monitor onde a janela estava)
                let (px, py) = self.float_anchor.unwrap_or_else(system::cursor_pos);
                let sf = system::scale_at(px, py);
                let w = (rw * sf).ceil() as i32;
                let h = (rh * sf).ceil() as i32;
                let m = (12.0 * sf) as i32;
                let menu = self.float_kind == "menu";
                let (x, y) = match self.float_anchor {
                    Some((ax, ay)) => {
                        let wa = system::work_area_at(ax, ay);
                        (
                            (ax - w).clamp(wa.left + m, (wa.right - w - m).max(wa.left + m)),
                            (ay - h - m / 2).clamp(wa.top + m, (wa.bottom - h - m).max(wa.top + m)),
                        )
                    }
                    None => {
                        let wa = system::work_area_at(px, py);
                        let lift = if self.media_h > 0 { self.media_h + m / 2 } else { 0 };
                        (wa.right - w - m, wa.bottom - h - m - lift)
                    }
                };
                let _ = f.wv.set_bounds(Rect {
                    position: tao::dpi::PhysicalPosition::new(0, 0).into(),
                    size: tao::dpi::PhysicalSize::new(w as u32, h as u32).into(),
                });
                self.float_rect = (x, y, w, h);
                self.float_parked = !menu && power::fullscreen_app();
                if !self.float_parked {
                    system::place_topmost(f.hwnd(), x, y, w, h, true, menu);
                }
                if menu {
                    system::force_foreground(f.hwnd());
                    f.win.set_focus();
                    let _ = f.wv.focus();
                    let p = Mutex::new(self.proxy.clone());
                    system::watch_outside(f.hwnd(), move || {
                        if let Ok(p) = p.lock() {
                            let _ = p.send_event(Ev::MenuOutside);
                        }
                    });
                }
            }
            "hide" => {
                self.float_parked = false;
                if let Some(f) = self.float.as_ref() {
                    system::hide(f.hwnd());
                }
                if self.float_kind == "menu" {
                    system::watch_outside_stop();
                }
            }
            "cmd" => {
                if self.float_kind == "menu" {
                    self.menu_close();
                }
                match s("cmd").as_str() {
                    "show" => self.show_main(),
                    "settings" => {
                        self.show_main();
                        self.emit(json!({"t":"openSettings"}));
                    }
                    c @ ("capture" | "quick" | "color") => {
                        // espera o menu sumir da tela antes de congelar
                        let p = self.proxy.clone();
                        let mode = match c {
                            "capture" => "edit",
                            "quick" => "quick",
                            _ => "color",
                        };
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(160));
                            let _ = p.send_event(Ev::Capture(mode));
                        });
                    }
                    "picker" => {
                        let a = s("arg");
                        let _ = self.proxy.send_event(Ev::Picker((!a.is_empty()).then_some(a)));
                    }
                    "quit" => self.request_quit(),
                    "updateRestart" => self.apply_update(true),
                    "dlclip" => self.dl_clip(),
                    "docCapture" => {
                        let png = self.store.last.lock().ok().and_then(|p| p.clone());
                        if let Some(png) = png { ai::save_capture(&self.ai, png); }
                    }
                    "open" => system::open_path(&s("arg")),
                    "reveal" => system::reveal(&s("arg")),
                    "openQuestion" => {
                        self.show_main();
                        self.emit(json!({"t":"ai", "ev":"openQuestion", "d":{"convId":s("arg")}}));
                    }
                    "openConv" => {
                        self.show_main();
                        self.emit(json!({"t":"ai", "ev":"openConv", "d":{"convId":s("arg")}}));
                    }
                    "openAgent" => {
                        self.show_main();
                        self.emit(json!({"t":"ai", "ev":"openAgent", "d":{"agentId":s("arg")}}));
                    }
                    "openWhatsapp" => {
                        self.show_main();
                        self.emit(json!({"t": "openWhatsapp", "jid": s("arg")}));
                    }
                    "openDiscord" => {
                        self.show_main();
                        self.emit(json!({"t": "openDiscord", "channelId": s("arg")}));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    // ───── vídeos de links copiados ─────

    /// Cookies da sessão do Solas para o site do link (formato Netscape), se houver.
    fn dl_cookies(&self, link: &media::Link) -> Option<String> {
        let mut seen = HashSet::new();
        let mut out = String::from("# Netscape HTTP Cookie File\n");
        let mut n = 0;
        for o in &link.origins {
            for c in self.web.cookies_for_url(o) {
                let dom = c.domain.trim_start_matches('.').to_string();
                if dom.is_empty() {
                    continue;
                }
                let path = if c.path.is_empty() { "/".to_string() } else { c.path };
                if !seen.insert((dom.clone(), path.clone(), c.name.clone())) {
                    continue;
                }
                out.push_str(&media::cookie_line(
                    &format!(".{dom}"),
                    &path,
                    c.secure,
                    c.http_only,
                    c.expires,
                    &c.name,
                    &c.value,
                ));
                n += 1;
            }
        }
        (n > 0).then_some(out)
    }

    /// "Baixar vídeo copiado": lê a área de transferência e força o card.
    fn dl_clip(&mut self) {
        let ev = match system::clip_text() {
            Some(t) => Ev::ClipForce(t),
            None => Ev::Toast(json!({"title":"Nada copiado","sub":"Copie o link de um vídeo e tente de novo","icon":"download","sound":"error"}).to_string()),
        };
        let _ = self.proxy.send_event(ev);
    }

    fn dl_link(&mut self, target: &EventLoopWindowTarget<Ev>, text: &str, force: bool) {
        if !self.dl_on && !force {
            return;
        }
        let Some(link) = media::detect(text) else {
            if force {
                self.float_show(target, "toast", json!({"title":"Esse link não é de um vídeo","sub":"YouTube, X, Instagram, TikTok, Facebook, Pinterest, Reddit, Vimeo, Twitch…","icon":"download","sound":"error"}), None);
            }
            return;
        };
        self.dl_recent.retain(|(_, t)| t.elapsed() < Duration::from_secs(8));
        if let Some((&id, _)) = self.dl.iter().find(|(_, j)| j.link.url == link.url) {
            // já está na tela: só chama atenção para ele
            if force {
                self.media_send(target, json!({"t":"poke","id":id}));
            }
            return;
        }
        if !force && self.dl_recent.iter().any(|(u, _)| *u == link.url) {
            return;
        }
        self.dl_recent.push((link.url.clone(), Instant::now()));
        self.dl_seq += 1;
        let id = self.dl_seq;
        let cookies = self.dl_cookies(&link);
        let sure = link.sure || force;
        self.dl.insert(id, DlJob { link, info: Value::Null, cookies, cancel: Arc::new(AtomicBool::new(false)), pid: Arc::new(AtomicU32::new(0)), sure, shown: false });
        if sure {
            self.dl_card(target, id, json!({"state":"loading"}));
        }
        self.dl_probe(id);
    }

    fn dl_probe(&mut self, id: u64) {
        let Some(j) = self.dl.get(&id) else { return };
        j.cancel.store(false, Ordering::Relaxed);
        let (link, cookies, cancel, pid, fx) = (j.link.clone(), j.cookies.clone(), j.cancel.clone(), j.pid.clone(), self.dl_fx);
        let p = self.proxy.clone();
        std::thread::spawn(move || {
            let send = |v: Value| {
                let _ = p.send_event(Ev::Dl(id, v));
            };
            let tools = media::locate();
            let need = tools.missing(&link);
            if !need.is_empty() {
                send(json!({"t":"setup","need":need}));
                return;
            }
            let ctx = media::Ctx { tools, cookies, fx, temp: dl_temp(id), out: system::downloads_dir(), cancel, pid };
            match media::probe(&link, &ctx) {
                Ok(info) => send(json!({"t":"info","info":info})),
                Err(f) => send(json!({"t":"fail","code":f.code,"msg":f.msg,"stage":"probe"})),
            }
        });
    }

    fn dl_get(&mut self, target: &EventLoopWindowTarget<Ev>, id: u64, mode: String, q: u64) {
        let Some(j) = self.dl.get(&id) else { return };
        j.cancel.store(false, Ordering::Relaxed);
        let (link, info, cookies, cancel, pid, fx) = (j.link.clone(), j.info.clone(), j.cookies.clone(), j.cancel.clone(), j.pid.clone(), self.dl_fx);
        self.dl_card(target, id, json!({"state":"progress","p":0,"stage":"Começando…","mode":mode,"done":0,"total":0,"speed":0,"eta":-1}));
        let p = self.proxy.clone();
        std::thread::spawn(move || {
            let emit = |v: Value| {
                let _ = p.send_event(Ev::Dl(id, v));
            };
            let tools = media::locate();
            if tools.ytdlp.is_none() {
                emit(json!({"t":"fail","code":"setup","msg":"o yt-dlp sumiu da pasta de ferramentas","stage":"download"}));
                return;
            }
            let ctx = media::Ctx { tools, cookies, fx, temp: dl_temp(id), out: system::downloads_dir(), cancel, pid };
            match media::download(&link, &info, &mode, q, &ctx, &emit) {
                Ok(files) => emit(json!({"t":"done","files":files,"mode":mode,"dir":ctx.out.to_string_lossy()})),
                Err(f) => emit(json!({"t":"fail","code":f.code,"msg":f.msg,"stage":"download"})),
            }
        });
    }

    fn dl_setup(&mut self, target: &EventLoopWindowTarget<Ev>, id: u64) {
        let Some(j) = self.dl.get(&id) else { return };
        let link = j.link.clone();
        self.dl_card(target, id, json!({"state":"installing","p":0,"text":"Consultando o GitHub…"}));
        let p = self.proxy.clone();
        std::thread::spawn(move || {
            let send = |v: Value| {
                let _ = p.send_event(Ev::Dl(id, v));
            };
            let need = media::locate().missing(&link);
            match media::install(&need, &|f, t| send(json!({"t":"installing","p":f,"text":t}))) {
                Ok(()) => send(json!({"t":"installed"})),
                Err(e) => send(json!({"t":"fail","code":"setup","msg":e,"stage":"setup"})),
            }
        });
    }

    fn dl_event(&mut self, target: &EventLoopWindowTarget<Ev>, id: u64, v: Value) {
        let Some(j) = self.dl.get_mut(&id) else { return };
        match v["t"].as_str().unwrap_or("") {
            "setup" => {
                if !j.sure && self.dl_skip_setup {
                    self.dl_drop(id);
                    return;
                }
                let need = v["need"].clone();
                self.dl_card(target, id, json!({"state":"setup","need":need}));
            }
            "info" => {
                j.info = v["info"].clone();
                let (info, q) = (j.info.clone(), self.dl_q);
                self.dl_card(target, id, json!({"state":"offer","info":info,"q":q}));
            }
            "fail" => {
                let code = v["code"].as_str().unwrap_or("other");
                if code == "cancel" {
                    return;
                }
                // link "talvez": sem vídeo nenhum, nem incomoda
                if v["stage"] == "probe" && !j.sure && matches!(code, "novideo" | "unsupported" | "gone") {
                    self.dl_drop(id);
                    return;
                }
                let mut m = v.clone();
                m["state"] = "error".into();
                self.dl_card(target, id, m);
            }
            "progress" | "installing" => {
                let mut m = v.clone();
                m["state"] = v["t"].clone();
                self.dl_card(target, id, m);
            }
            "installed" => {
                self.dl_card(target, id, json!({"state":"loading"}));
                self.dl_probe(id);
            }
            "done" => {
                let mut m = v.clone();
                m["state"] = "done".into();
                // Também registra o vídeo baixado na lista de downloads do navegador
                if let Some(path) = v["path"].as_str().filter(|s| !s.is_empty()) {
                    let name = std::path::Path::new(path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("video")
                        .to_string();
                    let size = std::fs::metadata(path).map(|md| md.len()).unwrap_or(0);
                    let url = self.dl.get(&id).map(|j| j.link.url.clone()).unwrap_or_default();
                    let (dl_id, ts) = self.bdl.borrow_mut().next_id("vdl");
                    self.emit(json!({
                        "t": "bdl",
                        "ev": "done",
                        "id": dl_id,
                        "name": name,
                        "path": path,
                        "url": url,
                        "mime": "",
                        "received": size,
                        "total": size,
                        "state": "completed",
                        "ts": ts,
                        "source": "media",
                    }));
                }
                self.dl_card(target, id, m);
            }
            _ => {}
        }
    }

    fn dl_stop(&mut self, id: u64) {
        if let Some(j) = self.dl.get(&id) {
            j.cancel.store(true, Ordering::Relaxed);
            let pid = j.pid.swap(0, Ordering::Relaxed);
            if pid != 0 {
                std::thread::spawn(move || system::kill_tree(pid));
            }
        }
    }

    fn dl_drop(&mut self, id: u64) {
        self.dl_stop(id);
        if let Some(j) = self.dl.remove(&id) {
            if j.shown {
                if let Some(m) = self.media.as_mut() {
                    m.send(json!({"t":"drop","id":id}));
                }
            }
        }
    }

    fn dl_card(&mut self, target: &EventLoopWindowTarget<Ev>, id: u64, mut v: Value) {
        let Some(j) = self.dl.get_mut(&id) else { return };
        j.shown = true;
        v["t"] = "job".into();
        v["id"] = id.into();
        v["site"] = j.link.site.into();
        v["name"] = j.link.name.into();
        v["url"] = j.link.url.clone().into();
        self.media_send(target, v);
    }

    fn ensure_media(&mut self, target: &EventLoopWindowTarget<Ev>) -> bool {
        if self.media.is_some() {
            return true;
        }
        let Ok(win) = WindowBuilder::new()
            .with_title("Solas · vídeos")
            .with_decorations(false)
            .with_transparent(true)
            .with_no_redirection_bitmap(true)
            .with_always_on_top(true)
            .with_skip_taskbar(true)
            .with_resizable(false)
            .with_visible(false)
            .with_inner_size(LogicalSize::new(380.0, 140.0))
            .build(target)
        else {
            return false;
        };
        let hwnd = {
            use tao::platform::windows::WindowExtWindows;
            win.hwnd() as isize
        };
        system::make_noactivate(hwnd);
        system::round_corners(hwnd, false);
        let Some(wv) = self.sub_webview(&win, "media.html", true, Ev::MediaIpc) else { return false };
        self.media = Some(Sub { win, wv, ready: false, pending: Vec::new() });
        true
    }

    fn media_send(&mut self, target: &EventLoopWindowTarget<Ev>, mut v: Value) {
        if !self.ensure_media(target) {
            return;
        }
        v["cfg"] = self.sub_cfg.clone();
        let dark = self.sub_cfg["dark"].as_bool().unwrap_or(true);
        let m = self.media.as_mut().unwrap();
        accent_acrylic(m.hwnd(), if dark { 0xB0181818 } else { 0xC0F3F3F3 });
        m.send(v);
    }

    fn media_ipc(&mut self, target: &EventLoopWindowTarget<Ev>, msg: &str) {
        let Ok(v) = serde_json::from_str::<Value>(msg) else { return };
        let id = v["id"].as_u64().unwrap_or(0);
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        match v["t"].as_str().unwrap_or("") {
            "hello" => {
                if let Some(m) = self.media.as_mut() {
                    m.hello();
                }
            }
            "size" => {
                let Some(m) = self.media.as_ref() else { return };
                // fica no monitor onde apareceu (não pula atrás do mouse)
                let (ax, ay) = *self.media_wa.get_or_insert_with(system::cursor_pos);
                let sf = system::scale_at(ax, ay);
                let w = (v["w"].as_f64().unwrap_or(0.0) * sf).ceil() as i32;
                let h = (v["h"].as_f64().unwrap_or(0.0) * sf).ceil() as i32;
                if w <= 0 || h <= 0 {
                    system::hide(m.hwnd());
                    self.media_h = 0;
                    self.media_parked = false;
                    self.media_wa = None;
                    return;
                }
                let wa = system::work_area_at(ax, ay);
                let mg = (12.0 * sf) as i32;
                let _ = m.wv.set_bounds(Rect {
                    position: tao::dpi::PhysicalPosition::new(0, 0).into(),
                    size: tao::dpi::PhysicalSize::new(w as u32, h as u32).into(),
                });
                let r = (wa.right - w - mg, wa.bottom - h - mg, w, h);
                self.media_parked = power::fullscreen_app();
                if !self.media_parked {
                    system::place_topmost(m.hwnd(), r.0, r.1, r.2, r.3, true, false);
                }
                self.media_rect = r;
                self.media_h = h;
            }
            "get" => {
                let q = v["q"].as_u64().unwrap_or(self.dl_q);
                let mode = if s("mode") == "audio" { "audio" } else { "video" };
                if mode == "video" {
                    self.dl_q = q;
                }
                self.dl_get(target, id, mode.to_string(), q);
            }
            "cancel" => {
                self.dl_stop(id);
                let info = self.dl.get(&id).map(|j| j.info.clone()).unwrap_or(Value::Null);
                if info.is_null() {
                    // cancelar a busca fecha
                    self.dl_drop(id);
                } else {
                    // cancelar o download volta para a escolha
                    let q = self.dl_q;
                    self.dl_card(target, id, json!({"state":"offer","info":info,"q":q}));
                }
            }
            "close" => self.dl_drop(id),
            "setup" => self.dl_setup(target, id),
            "skip" => {
                self.dl_skip_setup = true;
                self.dl_drop(id);
            }
            "retry" => {
                let Some(j) = self.dl.get(&id) else { return };
                if !j.info.is_null() && s("stage") == "download" {
                    let (info, q) = (j.info.clone(), self.dl_q);
                    self.dl_card(target, id, json!({"state":"offer","info":info,"q":q}));
                } else {
                    // pode ter entrado no site nesse meio-tempo: cookies novos
                    let link = j.link.clone();
                    let ck = self.dl_cookies(&link);
                    if let Some(j) = self.dl.get_mut(&id) {
                        j.cookies = ck;
                        j.info = Value::Null;
                    }
                    self.dl_card(target, id, json!({"state":"loading"}));
                    self.dl_probe(id);
                }
            }
            "login" => {
                // abre o post no Solas: o usuário entra na conta e tenta de novo
                if let Some(url) = self.dl.get(&id).map(|j| j.link.url.clone()) {
                    self.show_main();
                    self.emit(json!({"t":"openUrl","url":url}));
                }
            }
            "open" => system::open_path(&s("path")),
            "reveal" => system::reveal(&s("path")),
            _ => {}
        }
    }

    // ───── conta-gotas ao vivo (Win+C) ─────

    /// Cor escolhida: esquerdo copia, direito (ou vindo do painel) abre o painel.
    fn color_picked(&mut self, v: &Value) {
        let hex = v["hex"].as_str().unwrap_or("#000000").to_uppercase();
        self.push_color(&hex);
        if v["open"].as_bool().unwrap_or(false) || std::mem::take(&mut self.picker_return) {
            let _ = self.proxy.send_event(Ev::Picker(Some(hex)));
        } else {
            let text = v["text"].as_str().unwrap_or(&hex).to_string();
            let t2 = text.clone();
            std::thread::spawn(move || {
                system::copy_text(&t2);
            });
            let _ = self.proxy.send_event(Ev::Toast(
                json!({"title":"Cor copiada","sub":text,"swatch":hex,"ms":2600,"sound":"pop",
                    "actions":[{"label":"Abrir painel","cmd":"picker","arg":hex}]}).to_string(),
            ));
        }
    }

    fn ensure_lens(&mut self, target: &EventLoopWindowTarget<Ev>) -> bool {
        if self.lens.is_some() {
            return true;
        }
        let Ok(win) = WindowBuilder::new()
            .with_title("Solas · conta-gotas")
            .with_decorations(false)
            .with_transparent(true)
            .with_no_redirection_bitmap(true)
            .with_always_on_top(true)
            .with_skip_taskbar(true)
            .with_resizable(false)
            .with_visible(false)
            .with_inner_size(LogicalSize::new(168.0, 230.0))
            .build(target)
        else {
            return false;
        };
        let hwnd = {
            use tao::platform::windows::WindowExtWindows;
            win.hwnd() as isize
        };
        system::make_noactivate(hwnd);
        let Some(wv) = self.sub_webview(&win, "lens.html", true, Ev::LensIpc) else { return false };
        self.lens = Some(Sub { win, wv, ready: false, pending: Vec::new() });
        true
    }

    /// Win+C: liga (ou, se já estiver ligado, desliga) o conta-gotas sobre a tela viva.
    fn toggle_pick(&mut self, target: &EventLoopWindowTarget<Ev>) {
        if eyedrop::active() {
            self.end_pick();
            if std::mem::take(&mut self.picker_return) {
                let _ = self.proxy.send_event(Ev::Picker(None));
            }
            return;
        }
        if self.cap_busy.is_some() {
            if self.cap.as_ref().is_some_and(|c| system::is_visible(c.hwnd())) {
                return; // captura na tela: ela tem prioridade
            }
            self.cap_busy = None; // presa escondida: libera
        }
        if let Some(f) = self.float.as_ref() {
            system::hide(f.hwnd());
        }
        // painel aberto: a cor pega volta para ele
        if let Some(pk) = self.picker.as_ref() {
            if system::is_visible(pk.hwnd()) {
                self.picker_return = true;
                system::hide(pk.hwnd());
            }
        }
        if !self.ensure_lens(target) {
            return;
        }
        let (fmt, cfg) = (self.colors["fmt"].clone(), self.sub_cfg.clone());
        let l = self.lens.as_mut().unwrap();
        l.send(json!({"t":"start","fmt":fmt,"cfg":cfg}));
        let hwnd = l.hwnd();
        let (pi, pf) = (Mutex::new(self.proxy.clone()), self.proxy.clone());
        eyedrop::start(
            hwnd,
            move |i| {
                if let Ok(p) = pi.lock() {
                    let _ = p.send_event(Ev::PickIn(i));
                }
            },
            move |_, _, px| {
                let _ = pf.send_event(Ev::PickFrame(px));
            },
        );
    }

    fn end_pick(&mut self) {
        eyedrop::stop();
        if let Some(l) = self.lens.as_ref() {
            system::hide(l.hwnd());
            let _ = l.wv.evaluate_script("window.sub&&sub.reset()");
        }
    }

    fn pick_input(&mut self, i: eyedrop::Input) {
        if !eyedrop::active() {
            return;
        }
        match i {
            eyedrop::Input::Cancel => {
                self.end_pick();
                if std::mem::take(&mut self.picker_return) {
                    let _ = self.proxy.send_event(Ev::Picker(None));
                }
            }
            eyedrop::Input::Pick(open) => {
                if let Some(l) = self.lens.as_mut() {
                    l.send(json!({"t":"pick","open":open}));
                }
            }
            eyedrop::Input::Zoom(d) => {
                if let Some(l) = self.lens.as_mut() {
                    l.send(json!({"t":"zoom","d":d}));
                }
            }
        }
    }

    fn pick_frame(&mut self, px: Vec<u8>) {
        if !eyedrop::active() {
            return;
        }
        if let Some(l) = self.lens.as_mut() {
            let b = base64::engine::general_purpose::STANDARD.encode(px);
            l.send(json!({"t":"frame","n":eyedrop::N,"px":b}));
        }
    }

    fn lens_ipc(&mut self, msg: &str) {
        let Ok(v) = serde_json::from_str::<Value>(msg) else { return };
        match v["t"].as_str().unwrap_or("") {
            "hello" => {
                if let Some(l) = self.lens.as_mut() {
                    l.hello();
                }
            }
            "size" => {
                // primeiro quadro pintado: mede e deixa o amostrador mostrar e mover a lente
                if !eyedrop::active() {
                    return;
                }
                let Some(l) = self.lens.as_ref() else { return };
                let (lw, lh) = (v["w"].as_f64().unwrap_or(168.0), v["h"].as_f64().unwrap_or(230.0));
                self.lens_lsz = (lw, lh);
                let (cx, cy) = system::cursor_pos();
                let sf = system::scale_at(cx, cy);
                let (w, h) = ((lw * sf).ceil() as i32, (lh * sf).ceil() as i32);
                let _ = l.wv.set_bounds(Rect {
                    position: tao::dpi::PhysicalPosition::new(0, 0).into(),
                    size: tao::dpi::PhysicalSize::new(w as u32, h as u32).into(),
                });
                let g = (22.0 * sf) as i32;
                system::place_topmost(l.hwnd(), cx + g, cy + g, w, h, false, false);
                eyedrop::lens_ready(w, h);
            }
            "colorPick" => {
                self.end_pick();
                self.color_picked(&v);
            }
            _ => {}
        }
    }

    // ───── seletor de cor ─────

    /// Guarda a cor no histórico (sem repetir, mais recente primeiro, até 12).
    fn push_color(&mut self, hex: &str) {
        let hex = hex.to_uppercase();
        let mut h: Vec<Value> = self.colors["history"].as_array().cloned().unwrap_or_default();
        h.retain(|x| x.as_str() != Some(hex.as_str()));
        h.insert(0, json!(hex));
        h.truncate(12);
        self.colors["history"] = Value::Array(h);
        self.save_colors();
        let hist = self.colors["history"].clone();
        if let Some(pk) = self.picker.as_mut() {
            pk.send(json!({"t":"history","history":hist}));
        }
    }

    fn save_colors(&self) {
        let path = self.dirs.data.join("colors.json");
        let data = self.colors.to_string();
        std::thread::spawn(move || {
            let tmp = path.with_extension("tmp");
            if std::fs::write(&tmp, data).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        });
    }

    fn ensure_picker(&mut self, target: &EventLoopWindowTarget<Ev>) -> bool {
        if self.picker.is_some() {
            return true;
        }
        let Ok(win) = WindowBuilder::new()
            .with_title("Seletor de cor · Solas")
            .with_decorations(false)
            .with_transparent(true)
            .with_no_redirection_bitmap(true)
            .with_undecorated_shadow(true)
            .with_resizable(false)
            .with_visible(false)
            .with_inner_size(LogicalSize::new(400.0, 640.0))
            .with_window_icon({
                use tao::platform::windows::IconExtWindows;
                tao::window::Icon::from_resource(1, None).ok()
            })
            .build(target)
        else {
            return false;
        };
        let hwnd = {
            use tao::platform::windows::WindowExtWindows;
            win.hwnd() as isize
        };
        system::round_corners(hwnd, false);
        let Some(wv) = self.sub_webview(&win, "picker.html", true, Ev::PickerIpc) else { return false };
        self.picker = Some(Sub { win, wv, ready: false, pending: Vec::new() });
        true
    }

    fn picker_show(&mut self, target: &EventLoopWindowTarget<Ev>, hex: Option<String>) {
        if !self.ensure_picker(target) {
            return;
        }
        let dark = self.sub_cfg["dark"].as_bool().unwrap_or(true);
        let msg = json!({"t":"show","hex":hex,"history":self.colors["history"],"fmt":self.colors["fmt"],"cfg":self.sub_cfg});
        let pk = self.picker.as_mut().unwrap();
        accent_acrylic(pk.hwnd(), if dark { 0xC0161616 } else { 0xD0F3F3F3 });
        pk.send(msg);
    }

    fn picker_ipc(&mut self, msg: &str) {
        let Ok(v) = serde_json::from_str::<Value>(msg) else { return };
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        match v["t"].as_str().unwrap_or("") {
            "hello" => {
                if let Some(pk) = self.picker.as_mut() {
                    pk.hello();
                }
            }
            "size" => {
                let placed = self.picker_placed;
                let Some(pk) = self.picker.as_ref() else { return };
                let (lw, lh) = (v["w"].as_f64().unwrap_or(400.0), v["h"].as_f64().unwrap_or(600.0));
                self.picker_lsz = (lw, lh);
                let at = system::client_origin(pk.hwnd()).filter(|_| placed);
                // escala do monitor onde o painel vai ficar
                let sf = match at {
                    Some((x, y)) => system::scale_at(x + 8, y + 8),
                    None => {
                        let (cx, cy) = system::cursor_pos();
                        system::scale_at(cx, cy)
                    }
                };
                let w = (lw * sf).ceil() as i32;
                let h = (lh * sf).ceil() as i32;
                let (x, y) = match at {
                    Some(p) => p,
                    None => {
                        // primeira vez: centralizado no monitor do cursor
                        let wa = system::work_area_at_cursor();
                        (wa.left + (wa.right - wa.left - w) / 2, wa.top + ((wa.bottom - wa.top - h) / 2).max(0))
                    }
                };
                let _ = pk.wv.set_bounds(Rect {
                    position: tao::dpi::PhysicalPosition::new(0, 0).into(),
                    size: tao::dpi::PhysicalSize::new(w as u32, h as u32).into(),
                });
                if v["show"].as_bool().unwrap_or(true) || system::is_visible(pk.hwnd()) {
                    system::place_normal(pk.hwnd(), x, y, w, h);
                    pk.win.set_focus();
                    let _ = pk.wv.focus();
                    self.picker_placed = true;
                }
            }
            "drag" => {
                if let Some(pk) = self.picker.as_ref() {
                    let _ = pk.win.drag_window();
                }
            }
            "close" => {
                if let Some(pk) = self.picker.as_ref() {
                    system::hide(pk.hwnd());
                }
            }
            "copy" => {
                let text = s("text");
                std::thread::spawn(move || {
                    system::copy_text(&text);
                });
                let hex = s("hex");
                if !hex.is_empty() {
                    self.push_color(&hex);
                }
            }
            "pick" => {
                // conta-gotas a partir do painel: o painel some e o resultado volta para ele
                self.picker_return = true;
                if let Some(pk) = self.picker.as_ref() {
                    system::hide(pk.hwnd());
                }
                let p = self.proxy.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(140));
                    let _ = p.send_event(Ev::Capture("color"));
                });
            }
            "fmt" => {
                self.colors["fmt"] = json!(s("v"));
                self.save_colors();
            }
            "clearHistory" => {
                self.colors["history"] = json!([]);
                self.save_colors();
            }
            _ => {}
        }
    }

    fn tray_menu(&mut self, target: &EventLoopWindowTarget<Ev>, x: i32, y: i32) {
        let prt = self.cap_prt && self.hk_prt == Some(true);
        let items = json!([
            {"label":"Abrir Solas","icon":"open","cmd":"show"},
            {"label":"Print rápido","icon":"capture","cmd":"quick","key": if prt { "PrtSc" } else { "" }},
            {"label":"Capturar e editar","icon":"edit","cmd":"capture","key": if prt { "Shift+PrtSc" } else { "Alt+Shift+S" }},
            {"label":"Seletor de cor","icon":"picker","cmd":"color","key": if self.color_key && self.hk_prt == Some(true) { "Win+C" } else { "" }},
            {"label":"Baixar vídeo copiado","icon":"download","cmd":"dlclip"},
            {"label":"Configurações","icon":"cog","cmd":"settings"},
            "-",
            {"label":"Sair do Solas","icon":"exit","cmd":"quit"}
        ]);
        self.float_show(target, "menu", json!({"items":items}), Some((x, y)));
    }

    /// Pop-up aberto (barra de endereço, configurações, menus…).
    /// Em composição visual a moldura já fica permanentemente acima da aba ao vivo:
    /// basta desviar a entrada de mouse/foco para a UI (sem mover janelas, sem snapshots, sem piscadas).
    fn set_overlay(&mut self, on: bool, focus_page: bool) {
        self.overlay = on;
        self.comp.set_overlay(on);
        if on {
            self.ui.focus();
        } else {
            self.comp.set_blur_rects(&[]);
            if focus_page {
                if let Some(t) = self.shown_tab() {
                    t.wv.focus();
                }
            }
        }
    }

    fn set_fullscreen(&mut self, on: bool) {
        if self.fullscreen == on {
            return;
        }
        self.fullscreen = on;
        self.window.set_fullscreen(if on { Some(Fullscreen::Borderless(None)) } else { None });
        self.relayout();
        self.emit_win();
    }

    // ───── busca na página ─────

    fn find(&self, id: &str, q: &str, dir: &str) {
        let Some(t) = self.tabs.get(id) else { return };
        unsafe {
            let _ = (|| -> windows::core::Result<()> {
                let c28 = t.wv.webview().cast::<ICoreWebView2_28>()?;
                let f = c28.Find()?;
                if !t.sh.find_hooked.get() {
                    t.sh.find_hooked.set(true);
                    let mut tok = 0i64;
                    let p = self.proxy.clone();
                    let tid = id.to_string();
                    let report = move |f: &ICoreWebView2Find| {
                        let (mut n, mut i) = (0, 0);
                        let _ = f.MatchCount(&mut n);
                        let _ = f.ActiveMatchIndex(&mut i);
                        let _ = p.send_event(Ev::Tab(tid.clone(), TabEv::Find(n, i)));
                    };
                    let r2 = report.clone();
                    f.add_MatchCountChanged(
                        &FindMatchCountChangedEventHandler::create(Box::new(move |s, _| {
                            if let Some(s) = s {
                                report(&s)
                            }
                            Ok(())
                        })),
                        &mut tok,
                    )?;
                    f.add_ActiveMatchIndexChanged(
                        &FindActiveMatchIndexChangedEventHandler::create(Box::new(move |s, _| {
                            if let Some(s) = s {
                                r2(&s)
                            }
                            Ok(())
                        })),
                        &mut tok,
                    )?;
                }
                match dir {
                    "next" => f.FindNext()?,
                    "prev" => f.FindPrevious()?,
                    "stop" => f.Stop()?,
                    _ => {
                        let env15 = self.env.cast::<ICoreWebView2Environment15>()?;
                        let o = env15.CreateFindOptions()?;
                        o.SetFindTerm(&HSTRING::from(q))?;
                        o.SetSuppressDefaultFindDialog(true)?;
                        o.SetShouldHighlightAllMatches(true)?;
                        f.Start(&o, &FindStartCompletedHandler::create(Box::new(|_| Ok(()))))?;
                    }
                }
                Ok(())
            })();
        }
    }

    // ───── mensagens da UI ─────

    // Only invoked by the batch-login opt-in. Never accept origins from the renderer.
    fn prepare_eleven_login(&self, step: u64) {
        let core = self.web.webview();
        let proxy = self.proxy.clone();
        let done = move |ok: bool| {
            let _ = proxy.send_event(Ev::Ai(json!({"t":"ai","ev":"elevenLoginReady","d":{"step":step,"ok":ok}})));
        };
        let origins = ["https://elevenlabs.io", "https://www.elevenlabs.io",
            "https://auth.elevenlabs.io", "https://api.elevenlabs.io"];
        let remaining = Rc::new(Cell::new(origins.len()));
        let failed = Rc::new(Cell::new(false));
        for origin in origins {
            let args = json!({"origin":origin,"storageTypes":"cookies,local_storage,indexeddb"});
            let left = remaining.clone();
            let error = failed.clone();
            let notify = done.clone();
            let result = unsafe {
                core.CallDevToolsProtocolMethod(
                    windows::core::w!("Storage.clearDataForOrigin"),
                    &HSTRING::from(args.to_string()),
                    &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, _| {
                        if status.is_err() { error.set(true); }
                        left.set(left.get() - 1);
                        if left.get() == 0 { notify(!error.get()); }
                        Ok(())
                    })),
                )
            };
            if result.is_err() {
                failed.set(true);
                remaining.set(remaining.get() - 1);
                if remaining.get() == 0 { done(false); }
            }
        }
    }

    fn ipc(&mut self, msg: &str, cf: &mut ControlFlow) {
        let Ok(v) = serde_json::from_str::<Value>(msg) else { return };
        let t = v["t"].as_str().unwrap_or("");
        let id = v["id"].as_str().unwrap_or("").to_string();
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        if !matches!(t, "close" | "mute" | "save") {
            if let Some(tab) = self.tabs.get(&id) {
                resume_tab(tab);
                if !self.on_stage(&id) {
                    tab.sh.hidden_at.set(Some(Instant::now()));
                }
            }
        }
        if matches!(t, "show" | "nav") {
            if let Some(vol) = v["vol"].as_f64() {
                self.vols.insert(id.clone(), vol.clamp(0.0, 1.0));
            }
        }
        match t {
            "prepareElevenLogin" if v["confirmed"] == true => {
                if let Some(step) = v["step"].as_u64() { self.prepare_eleven_login(step); }
            }
            "devPanel" => self.dev_panel(&id, &v, false),
            "browserRevoke" => self.browser_revoke(&id),
            "power" => {
                self.suspend_bg = v["suspend"].as_bool().unwrap_or(true);
                self.auto_eco = v["eco"].as_bool().unwrap_or(true);
                if !self.auto_eco && self.eco.is_some() {
                    self.eco = None;
                    self.emit(json!({"t":"eco","on":false}));
                }
            }
            "insets" => {
                let g = |k| v[k].as_f64().unwrap_or(0.0);
                let top = v["top"].as_f64().unwrap_or_else(|| g("t"));
                self.insets = [g("l"), top, g("r"), g("b")];
                self.relayout();
            }
            "show" => {
                if id.is_empty() {
                    self.show(None, None);
                    return;
                }
                if !self.tabs.contains_key(&id) {
                    let url = s("url");
                    if url.is_empty() {
                        self.show(None, None);
                        return;
                    }
                    if self.build_tab(&id, Some(&url), false).is_err() {
                        return;
                    }
                }
                let split = Split::parse(&v["split"]);
                if let Some(sp) = &split {
                    let other = if sp.left == id { &sp.right } else { &sp.left };
                    let url = v["split"]["url"].as_str().unwrap_or("");
                    if !self.tabs.contains_key(other) && !url.is_empty() {
                        let _ = self.build_tab(other, Some(url), false);
                    }
                }
                self.show(Some(id), split);
            }
            "splitRatio" => {
                if let (Some(s), Some(k)) = (&mut self.split, v["k"].as_f64()) {
                    s.ratio = k.clamp(0.15, 0.85);
                    self.relayout();
                }
            }
            "nav" => {
                let url = s("url");
                if let Some(t) = self.tabs.get(&id) {
                    t.wv.load_url(&url);
                    if self.shown.as_deref() == Some(&id) && !self.overlay {
                        t.wv.focus();
                    }
                } else if self.build_tab(&id, Some(&url), false).is_ok() && v["show"].as_bool().unwrap_or(true) {
                    let split = self.split.clone().filter(|s| s.left == id || s.right == id);
                    self.show(Some(id), split);
                }
            }
            "close" => {
                // Janela de login que fecha sozinha logo após enviar: deu certo.
                if self.pw_sent.get(&id).is_some_and(|p| p.at.elapsed() < Duration::from_secs(10)) {
                    self.pw_ask(&id);
                }
                self.pw_sent.remove(&id);
                self.pw_last.remove(&id);
                self.vols.remove(&id);
                if self.on_stage(&id) {
                    // Fechou uma metade: a outra ocupa o palco até a interface escolher a próxima aba.
                    let rest = self.split.take().map(|s| if s.left == id { s.right } else { s.left });
                    self.shown = rest;
                    self.relayout();
                }
                if let Some(tab) = self.tabs.remove(&id) {
                    if self.bdl.borrow().has_tab_active(&id) {
                        // Mantém o WebView oculto drenando até os downloads ativos dele concluírem.
                        tab.wv.set_visible(false);
                        tab.wv.set_memory_low(true);
                        self.draining_tabs.insert(id, Drain::Tab(tab));
                    }
                }
            }
            "docPage" => {
                if let Some(tab) = self.tabs.get(&id) {
                    let ai = (*self.ai).clone();
                    let js = windows::core::HSTRING::from(include_str!("doc_page.js"));
                    unsafe {
                        let _ = tab.wv.webview().ExecuteScript(&js, &ExecuteScriptCompletedHandler::create(Box::new(move |_, out| {
                            let mut page: Value = serde_json::from_str(&out).unwrap_or_default();
                            if !page.is_object() { page = json!({}); }
                            page["op"] = json!("docWeb");
                            ai.handle(&page);
                            Ok(())
                        })));
                    }
                }
            }
            // Miniatura, texto e modo leitura da página: a resposta volta direto para a interface.
            "thumb" | "askPage" | "reader" => {
                let Some(tab) = self.tabs.get(&id).filter(|t| !t.sh.access.restricted()) else { return };
                let (ui, core, what) = (self.ui.webview(), tab.wv.webview(), t.to_string());
                let post = move |m: Value| unsafe {
                    let _ = ui.PostWebMessageAsJson(&HSTRING::from(m.to_string()));
                };
                unsafe {
                    match what.as_str() {
                        "thumb" if self.on_stage(&id) => {
                            let _ = page::thumb(&core, move |b64| post(json!({"t":"thumb","id":id,"v":b64})));
                        }
                        "askPage" => page::read(&core, move |p| post(ai::page_for_chat(&id, &p))),
                        "reader" => {
                            let mode = s("mode");
                            page::reader(&core, &mode.clone(), &v["cfg"], move |r| post(json!({"t":"reader","id":id,"mode":mode,"v":r})));
                        }
                        _ => {}
                    }
                }
            }
            "backupSave" if !incognito() => {
                let parts: Vec<String> = v["parts"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
                let (data, ui, p) = (self.dirs.data.clone(), v["data"].clone(), self.proxy.clone());
                std::thread::spawn(move || {
                    let dir = system::downloads_dir();
                    let _ = std::fs::create_dir_all(&dir);
                    let day = ui["day"].as_str().unwrap_or("hoje").chars().filter(|c| c.is_ascii_digit() || *c == '-').collect::<String>();
                    let to = (1..500).map(|i| dir.join(if i == 1 { format!("Backup do Solas {day}.solas") } else { format!("Backup do Solas {day} ({i}).solas") })).find(|p| !p.exists());
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                    let r = to.ok_or("Há backups demais em Downloads.".to_string()).and_then(|to| backup::save(&data, &to, &ui, &parts, env!("CARGO_PKG_VERSION"), now).map(|n| (to, n)));
                    if let Ok((to, _)) = &r {
                        let card = json!({ "title": "Backup salvo", "sub": to.file_name().unwrap_or_default().to_string_lossy(), "icon": "check", "clickCmd": "reveal", "clickArg": to.to_string_lossy(), "sound": "star", "ms": 6500 });
                        let _ = p.send_event(Ev::Toast(card.to_string()));
                    }
                    let _ = p.send_event(Ev::Ui(match r {
                        Ok((to, n)) => json!({"t":"backup","ev":"saved","path":to,"skipped":n}),
                        Err(e) => json!({"t":"backup","ev":"error","msg":e}),
                    }));
                });
            }
            "backupPick" if !incognito() => {
                let p = self.proxy.clone();
                std::thread::spawn(move || {
                    let Some(f) = ai::pick_files(&system::downloads_dir().to_string_lossy()).into_iter().next() else { return };
                    let _ = p.send_event(Ev::Ui(match backup::open(std::path::Path::new(&f)) {
                        Ok(b) => json!({"t":"backup","ev":"picked","path":f,"info":backup::summary(&b)}),
                        Err(e) => json!({"t":"backup","ev":"error","msg":e}),
                    }));
                });
            }
            "backupRestore" if !incognito() => {
                let parts: Vec<String> = v["parts"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
                match backup::stage(&self.dirs.data, std::path::Path::new(&s("path")), &parts) {
                    Ok(()) if install::relaunch(&self.dirs.data, false) => self.request_quit(),
                    Ok(()) => self.emit(json!({"t":"backup","ev":"staged"})),
                    Err(e) => self.emit(json!({"t":"backup","ev":"error","msg":e})),
                }
            }
            "accels" => {
                let set = |k: &str| v[k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect::<HashSet<_>>();
                if let Ok(mut a) = ACCELS.write() { *a = Some((set("keys"), set("ui"))); }
            }
            "back" | "fwd" | "reload" | "stop" | "devtools" | "print" => {
                if let Some(tab) = self.tabs.get(&id) {
                    match t {
                        "back" => tab.wv.go_back(),
                        "fwd" => tab.wv.go_forward(),
                        "reload" => tab.wv.reload(),
                        "devtools" => tab.wv.open_devtools(),
                        "print" => tab.wv.print(),
                        _ => tab.wv.stop(),
                    }
                }
            }
            "mute" => {
                if let Some(tab) = self.tabs.get(&id) {
                    if tab.sh.access.managed() { return; }
                    unsafe {
                        if let Ok(c8) = tab.wv.webview().cast::<ICoreWebView2_8>() {
                            let _ = c8.SetIsMuted(v["v"].as_bool().unwrap_or(false));
                        }
                    }
                }
            }
            "volume" => {
                let vol = v["v"].as_f64().unwrap_or(1.0).clamp(0.0, 1.0);
                self.vols.insert(id.clone(), vol);
                if let Some(tab) = self.tabs.get(&id) {
                    unsafe { set_tab_volume(&tab.wv.webview(), &tab.sh, vol, v["keep"].as_bool().unwrap_or(false)) };
                }
            }
            "zoom" => {
                let z = v["v"].as_f64().unwrap_or(1.0).clamp(0.25, 5.0);
                let Some(tab) = self.tabs.get(&id) else { return };
                tab.sh.zoom.set(z);
                unsafe {
                    let _ = tab.wv.controller().SetZoomFactor(z);
                }
                let url = tab.sh.main_url.borrow().clone();
                self.save_site_zoom(&id, z, &url);
            }
            "find" => self.find(&id, &s("q"), &s("dir")),
            "overlay" => self.set_overlay(
                v["on"].as_bool().unwrap_or(false),
                v["focusPage"].as_bool().unwrap_or(true),
            ),
            "blurRects" => {
                let sf = self.window.scale_factor() as f32;
                let rects: Vec<comp::BlurRect> = v["rects"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|r| {
                                Some(comp::BlurRect {
                                    x: r["x"].as_f64()? as f32 * sf,
                                    y: r["y"].as_f64()? as f32 * sf,
                                    w: r["w"].as_f64()? as f32 * sf,
                                    h: r["h"].as_f64()? as f32 * sf,
                                    r: r["r"].as_f64().unwrap_or(12.0) as f32 * sf,
                                    a: r["a"].as_f64().unwrap_or(1.0) as f32,
                                    b: r["b"].as_f64().unwrap_or(26.0) as f32 * sf,
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                self.comp.set_blur_rects(&rects);
            }
            "aiDropRect" => {
                if v["on"].as_bool().unwrap_or(false) {
                    let sf = self.window.scale_factor();
                    let x = (v["x"].as_f64().unwrap_or(0.0) * sf).round() as i32;
                    let y = (v["y"].as_f64().unwrap_or(0.0) * sf).round() as i32;
                    let w = (v["w"].as_f64().unwrap_or(0.0) * sf).round() as i32;
                    let h = (v["h"].as_f64().unwrap_or(0.0) * sf).round() as i32;
                    self.comp.set_ai_drop_rect(if w > 0 && h > 0 { Some((x, y, w, h)) } else { None });
                } else {
                    self.comp.set_ai_drop_rect(None);
                }
            }
            "uiOverlayRect" => {
                if v["on"].as_bool().unwrap_or(false) {
                    let sf = self.window.scale_factor();
                    let x = (v["x"].as_f64().unwrap_or(0.0) * sf).round() as i32;
                    let y = (v["y"].as_f64().unwrap_or(0.0) * sf).round() as i32;
                    let w = (v["w"].as_f64().unwrap_or(0.0) * sf).round() as i32;
                    let h = (v["h"].as_f64().unwrap_or(0.0) * sf).round() as i32;
                    self.comp.set_ui_overlay_rect(if w > 0 && h > 0 { Some((x, y, w, h)) } else { None });
                } else {
                    self.comp.set_ui_overlay_rect(None);
                }
            }
            "uiCardRect" => {
                let sf = self.window.scale_factor();
                let px = |k: &str| (v[k].as_f64().unwrap_or(0.0) * sf).round() as i32;
                self.comp.set_ui_card_rect((px("w") > 0 && px("h") > 0).then(|| (px("x"), px("y"), px("w"), px("h"))));
            }
            "focusPage" => {
                if let Some(t) = self.shown_tab() {
                    t.wv.focus();
                }
            }
            "fullscreen" => {
                let on = v["on"].as_bool().unwrap_or(!self.fullscreen);
                self.set_fullscreen(on);
            }
            "shieldStatus" => {
                if let Some(id) = self.ubo_id() {
                    self.emit(json!({"t":"shieldReady","id":id}));
                }
            }
            "fixSite" => {
                // Página travada (ex.: Gmail no "carregando"): apaga service worker e cache do site,
                // mantendo cookies (o login continua), e recarrega.
                if let Some(tab) = self.tabs.get(&id) {
                    let url = pw(|p| unsafe { tab.wv.wv.Source(p) });
                    let origin = url.split('/').take(3).collect::<Vec<_>>().join("/");
                    if origin.starts_with("http") {
                        let core = tab.wv.wv.clone();
                        let params = json!({ "origin": origin, "storageTypes": "service_workers,cache_storage" }).to_string();
                        unsafe {
                            let _ = tab.wv.wv.CallDevToolsProtocolMethod(
                                windows::core::w!("Storage.clearDataForOrigin"),
                                &HSTRING::from(params),
                                &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_, _| {
                                    let _ = core.Reload();
                                    Ok(())
                                })),
                            );
                        }
                    }
                }
            }
            t if t.starts_with("ext") => self.ext_msg(t, &v),
            "shieldGlobal" => {
                self.shield_on.set(v["on"].as_bool().unwrap_or(true));
                self.ubo_enable();
            }
            "geoSet" => {
                let host = s("host");
                let enabled = v["enabled"].as_bool().unwrap_or(true);
                let lat = v["lat"].as_f64().unwrap_or(0.0);
                let lng = v["lng"].as_f64().unwrap_or(0.0);
                let accuracy = v["accuracy"].as_f64().unwrap_or(25.0);
                let label = s("label");
                let updated = self.geo.borrow_mut().set_site(&host, enabled, lat, lng, accuracy, label);
                if let Some((site, rule)) = updated {
                    self.sync_all_tabs_geo(&site, !rule.enabled);
                    let snap = self.geo.borrow().snapshot();
                    self.emit(json!({"t": "geoState", "data": snap}));
                }
            }
            "geoRemove" => {
                let host = s("host");
                let removed = self.geo.borrow_mut().remove_site(&host);
                if let Some(site) = removed {
                    self.sync_all_tabs_geo(&site, true);
                    let snap = self.geo.borrow().snapshot();
                    self.emit(json!({"t": "geoState", "data": snap}));
                }
            }
            "geoSavePlace" => {
                let name = s("name");
                let lat = v["lat"].as_f64().unwrap_or(f64::NAN);
                let lng = v["lng"].as_f64().unwrap_or(f64::NAN);
                if self.geo.borrow_mut().save_place(name, lat, lng) {
                    let snap = self.geo.borrow().snapshot();
                    self.emit(json!({"t": "geoState", "data": snap}));
                }
            }
            "geoDeletePlace" => {
                let pid = s("pid");
                if self.geo.borrow_mut().delete_place(&pid) {
                    let snap = self.geo.borrow().snapshot();
                    self.emit(json!({"t": "geoState", "data": snap}));
                }
            }
            "geoSearch" => {
                let q = s("q");
                let seq = v["seq"].as_u64().unwrap_or(0);
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    let items = geo::search_places(&q);
                    let _ = proxy.send_event(Ev::Geo(json!({"t": "geoSearch", "seq": seq, "items": items})));
                });
            }
            "geoReverse" => {
                let lat = v["lat"].as_f64().unwrap_or(f64::NAN);
                let lng = v["lng"].as_f64().unwrap_or(f64::NAN);
                let seq = v["seq"].as_u64().unwrap_or(0);
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    let label = geo::reverse_place(lat, lng);
                    let _ = proxy.send_event(Ev::Geo(json!({"t": "geoReverse", "seq": seq, "lat": lat, "lng": lng, "label": label})));
                });
            }
            "save" => {
                let key = s("key");
                if SAVE_KEYS.contains(&key.as_str()) && !incognito() {
                    let path = self.dirs.data.join(format!("{key}.json"));
                    store::later(path, v["data"].to_string());
                }
            }
            // Favoritos mudados na janela anônima (outro processo): ficam numa caixa de entrada
            // e a janela normal junta com a lista dela. Regravar a lista inteira apagaria os novos.
            "bookmarkOps" if incognito() => {
                use std::io::Write;
                let path = self.dirs.data.join("bookmarks-inbox.jsonl");
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
                    for op in v["ops"].as_array().into_iter().flatten() {
                        let _ = f.write_all(format!("{op}\n").as_bytes());
                    }
                }
            }
            "siteInfo" => {
                if let Some(tab) = self.tabs.get(&id) {
                    let (ui, tid) = (self.ui.webview(), id.clone());
                    let url = tab.sh.main_url.borrow().clone();
                    let post = move |mut m: Value| {
                        m["t"] = "siteInfo".into();
                        m["id"] = tid.as_str().into();
                        unsafe {
                            let _ = ui.PostWebMessageAsJson(&HSTRING::from(m.to_string()));
                        }
                    };
                    unsafe {
                        let _ = site::info(&tab.wv.webview(), &url, post);
                    }
                }
            }
            "sitePerm" => {
                if let Some(tab) = self.tabs.get(&id) {
                    let url = tab.sh.main_url.borrow().clone();
                    let n = |k: &str| v[k].as_i64().unwrap_or(0) as i32;
                    unsafe {
                        let _ = site::set_permission(&tab.wv.webview(), &url, n("kind"), n("state"));
                    }
                }
            }
            "siteClear" => {
                if let Some(tab) = self.tabs.get(&id) {
                    let url = tab.sh.main_url.borrow().clone();
                    unsafe {
                        let _ = site::clear_site(&tab.wv.webview(), &url);
                    }
                }
            }
            "clearData" => {
                let ui = self.ui.webview();
                let done = move |ok: bool| unsafe {
                    let _ = ui.PostWebMessageAsJson(&HSTRING::from(json!({"t":"cleared","ok":ok}).to_string()));
                };
                let on = |k: &str| v[k].as_bool().unwrap_or(false);
                let r = unsafe { site::clear(&self.web.webview(), on("cookies"), on("cache"), v["since"].as_f64().unwrap_or(0.0), done) };
                if r.is_err() {
                    self.emit(json!({"t":"cleared","ok":false}));
                }
            }
            "suggest" if !incognito() => {
                let (q, engine, p) = (s("q"), s("engine"), self.proxy.clone());
                std::thread::spawn(move || {
                    let list = site::suggest(&engine, &q);
                    let _ = p.send_event(Ev::Pw(json!({"t":"suggest","q":q,"list":list})));
                });
            }
            "pip" => {
                if let Some(tab) = self.tabs.get(&id) {
                    let js = "(async()=>{if(document.pictureInPictureElement)return document.exitPictureInPicture();\
                        const v=[...document.querySelectorAll('video')].filter(v=>v.readyState>0)\
                        .sort((a,b)=>(!b.paused-!a.paused)||b.clientWidth*b.clientHeight-a.clientWidth*a.clientHeight)[0];\
                        if(!v)throw 0;v.disablePictureInPicture=false;await v.requestPictureInPicture()})()";
                    let ui = self.ui.webview();
                    unsafe {
                        let _ = tab.wv.webview().CallDevToolsProtocolMethod(
                            windows::core::w!("Runtime.evaluate"),
                            &HSTRING::from(json!({"expression":js,"userGesture":true,"awaitPromise":true}).to_string()),
                            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |err, out| {
                                if err.is_err() || out.contains("exceptionDetails") {
                                    let _ = ui.PostWebMessageAsJson(windows::core::w!("{\"t\":\"pipNone\"}"));
                                }
                                Ok(())
                            })),
                        );
                    }
                }
            }
            "mem" => self.report_memory(),
            "pwSettings" => {
                self.pw_offer = v["offer"].as_bool().unwrap_or(true);
                self.pw_fill = v["fill"].as_bool().unwrap_or(true);
                self.pw_auto = v["auto"].as_bool().unwrap_or(true);
                self.pw_accent = s("accent");
            }
            "pwList" => {
                let view = self.vault.lock().map(|v| v.view()).unwrap_or(Value::Null);
                self.emit(view);
            }
            "pwReveal" => {
                let pass = self.vault.lock().ok().and_then(|v| v.reveal(&s("pid")));
                self.emit(json!({"t":"pwReveal","pid":s("pid"),"pass":pass,"copy":v["copy"]}));
            }
            "pwDelete" => {
                if let Ok(mut vl) = self.vault.lock() {
                    vl.remove(&s("pid"));
                    vl.save();
                    let view = vl.view();
                    drop(vl);
                    self.emit(view);
                }
            }
            "pwNever" => {
                if let Ok(mut vl) = self.vault.lock() {
                    vl.set_never(&format!("https://{}", s("host")), v["on"].as_bool().unwrap_or(false));
                    vl.save();
                    let view = vl.view();
                    drop(vl);
                    self.emit(view);
                }
            }
            "pwOfferReply" => {
                // a = "save" | "never" | "dismiss" | "expire"
                self.pw_offer_reply(&s("tab"), &v);
            }
            t if t.starts_with("vault") => {
                let (p, c, b, v) = (self.proxy.clone(), self.cofre.clone(), self.vault.clone(), v.clone());
                std::thread::spawn(move || {
                    for out in cofre::handle(&c, &b, &v) {
                        let _ = p.send_event(Ev::Pw(out));
                    }
                });
            }
            "browsersScan" => {
                let p = self.proxy.clone();
                std::thread::spawn(move || {
                    let _ = p.send_event(Ev::Pw(importer::scan()));
                });
            }
            "browserImport" => {
                let (p, vault, book, key, v) = (self.proxy.clone(), self.vault.clone(), self.addrs.clone(), s("key"), v.clone());
                std::thread::spawn(move || {
                    let (res, cookies) = importer::run(&vault, &book, &key, &v);
                    if !cookies.is_empty() {
                        let _ = p.send_event(Ev::ImportCookies(cookies));
                    }
                    let _ = p.send_event(Ev::Pw(res));
                });
            }
            "importExts" => {
                let (p, key) = (self.proxy.clone(), s("key"));
                std::thread::spawn(move || {
                    let _ = p.send_event(Ev::Pw(importer::extensions(&key)));
                });
            }
            "updateCheck" => self.update_start(true),
            "addrList" | "addrDelete" => {
                if let Ok(mut b) = self.addrs.lock() {
                    if t == "addrDelete" {
                        b.remove(&s("addr"));
                        b.save();
                    }
                    self.emit(b.view());
                }
            }
            "pwImportCsv" => {
                let (p, vault, text) = (self.proxy.clone(), self.vault.clone(), s("text"));
                std::thread::spawn(move || {
                    let _ = p.send_event(Ev::Pw(passwords::import_csv(&vault, &text)));
                });
            }
            "material" => {
                let dark = v["dark"].as_bool().unwrap_or(true);
                let ok = apply_material(&self.window, &s("v"), dark);
                self.emit(json!({"t":"material","ok":ok}));
            }
            "__mem" => {
                let mut v = v.clone();
                v["t"] = "mem".into();
                self.emit(v);
            }
            "win" => match s("a").as_str() {
                "min" => self.window.set_minimized(true),
                "max" => {
                    self.window.set_maximized(!self.window.is_maximized());
                }
                "drag" => {
                    let _ = self.window.drag_window();
                }
                "close" if self.bg_run && !incognito() && !v["quit"].as_bool().unwrap_or(false) => {
                    self.hide_to_tray();
                    if v["hint"].as_bool().unwrap_or(false) {
                        let _ = self.proxy.send_event(Ev::Toast(
                            json!({"title":"O Solas continua na bandeja","sub":"Abas tocando seguem tocando. Para sair, use o ícone da bandeja → Sair.","icon":"tray","ms":6500}).to_string(),
                        ));
                    }
                }
                "close" | "quit" => {
                    self.shutdown_clients();
                    self.comp.set_active_tab(None);
                    self.tabs.clear();
                    // Atualização já baixada: troca em silêncio agora; a próxima abertura é a nova.
                    if self.pending_update.borrow().is_some() {
                        self.apply_update(false);
                    }
                    *cf = ControlFlow::Exit;
                }
                r if r.starts_with("resize:") => {
                    let d = match &r[7..] {
                        "n" => ResizeDirection::North,
                        "s" => ResizeDirection::South,
                        "e" => ResizeDirection::East,
                        "w" => ResizeDirection::West,
                        "ne" => ResizeDirection::NorthEast,
                        "nw" => ResizeDirection::NorthWest,
                        "se" => ResizeDirection::SouthEast,
                        _ => ResizeDirection::SouthWest,
                    };
                    let _ = self.window.drag_resize_window(d);
                }
                _ => {}
            },
            "uiDevtools" => self.ui.open_devtools(),
            "newIncognito" => {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = std::process::Command::new(exe).arg("--incognito").spawn();
                }
            }
            "capture" => {
                // deixa o menu / a paleta sumirem antes de congelar a tela
                let p = self.proxy.clone();
                let mode = match v["mode"].as_str() {
                    Some("color") => "color",
                    Some("quick") => "quick",
                    _ if v["quick"].as_bool().unwrap_or(false) => "quick",
                    _ => "edit",
                };
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(180));
                    let _ = p.send_event(Ev::Capture(mode));
                });
            }
            "picker" => {
                let _ = self.proxy.send_event(Ev::Picker(None));
            }
            "sys" => {
                self.bg_run = v["bgRun"].as_bool().unwrap_or(true);
                self.cap_save = v["capSave"].as_bool().unwrap_or(true);
                let prt = v["capPrtSc"].as_bool().unwrap_or(true);
                let ck = v["colorKey"].as_bool().unwrap_or(true);
                self.dl_on = v["dlWatch"].as_bool().unwrap_or(true);
                self.dl_fx = v["dlFx"].as_bool().unwrap_or(true);
                self.dl_settings(&v["dl"]);
                self.auto_update = v["autoUpdate"].as_bool() != Some(false);
                if let Some(q) = v["dlQ"].as_u64() {
                    self.dl_q = q;
                }
                system::clip_enable(self.dl_on);
                if prt != self.cap_prt || ck != self.color_key {
                    self.cap_prt = prt;
                    self.color_key = ck;
                    self.sync_hotkeys();
                    self.sys_status();
                }
                self.sub_cfg = json!({
                    "dark": v["dark"].as_bool().unwrap_or(true),
                    "sounds": v["sounds"].as_bool().unwrap_or(true),
                    "volume": v["volume"].as_f64().unwrap_or(0.55),
                });
                self.pop_bars();
            }
            "ready" => {
                self.ui_ready = true;
                self.bookmark_inbox();
                self.browser_sync();
                self.open_external_links();
                self.dl_boot();
            }
            "defaultBrowser" => {
                if v["open"] == true {
                    if default_browser::register().is_err() {
                        self.emit(json!({"t":"defaultBrowser","error":true}));
                        return;
                    }
                    system::open_path("ms-settings:defaultapps?registeredAppUser=Solas");
                }
                self.emit(json!({"t":"defaultBrowser","active":default_browser::is_default()}));
            }
            "sysStatus" => self.sys_status(),
            "dlClip" => self.dl_clip(),
            "dlUpdate" => {
                let p = self.proxy.clone();
                std::thread::spawn(move || {
                    let t = media::locate();
                    let (title, sub) = if t.ytdlp.is_none() {
                        ("yt-dlp ainda não instalado", "Ele é baixado no primeiro vídeo".to_string())
                    } else if !t.own {
                        ("yt-dlp do sistema", "Atualize pelo gerenciador onde ele foi instalado".to_string())
                    } else if media::self_update(&t) {
                        ("yt-dlp atualizado", format!("Versão {}", media::locate().version))
                    } else {
                        ("yt-dlp já está em dia", format!("Versão {}", t.version))
                    };
                    let _ = p.send_event(Ev::Toast(json!({"title":title,"sub":sub,"icon":"download","sound":"pop"}).to_string()));
                });
            }
            t if (t.starts_with("dl") || t.starts_with("tor") || t.starts_with("bdl")) && self.dl_op(t, &v) => {}
            "bdlPause" => {
                let ev = unsafe { self.bdl.borrow_mut().pause(&s("id")) };
                if let Some(ev) = ev {
                    self.emit(ev);
                } else {
                    self.poll_downloads();
                }
            }
            "bdlResume" => {
                let ev = unsafe { self.bdl.borrow_mut().resume(&s("id")) };
                if let Some(ev) = ev {
                    self.emit(ev);
                } else {
                    self.poll_downloads();
                }
            }
            "bdlCancel" => {
                let (ev, freed) = unsafe { self.bdl.borrow_mut().cancel(&s("id")) };
                if let Some(tid) = freed {
                    self.draining_tabs.remove(&tid);
                }
                if let Some(ev) = ev {
                    self.emit(ev);
                }
            }
            "bdlCheckFiles" | "bdlSync" => {
                self.poll_downloads();
                if t == "bdlSync" {
                    let mut live = unsafe { self.bdl.borrow_mut().live_snapshots() };
                    live.extend(self.fast.live());
                    if !live.is_empty() {
                        self.emit(json!({ "t": "bdl", "ev": "live", "items": live }));
                    }
                }
                let items: Vec<downloads::ReconcileInput> = v["items"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| {
                                Some(downloads::ReconcileInput {
                                    id: x["id"].as_str()?.to_string(),
                                    path: x["path"].as_str().unwrap_or("").to_string(),
                                    state: x["state"].as_str().unwrap_or("completed").to_string(),
                                    received: x["received"].as_i64().unwrap_or(0),
                                    total: x["total"].as_i64().unwrap_or(0),
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let mut active_ids = self.bdl.borrow().active_ids();
                active_ids.extend(items.iter().filter(|i| self.fast.has(&i.id)).map(|i| i.id.clone()));
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    let res = downloads::reconcile_disk(items, active_ids);
                    let _ = proxy.send_event(Ev::BrowserDl(res));
                });
            }
            "openPath" => {
                let p = s("path");
                if !p.is_empty() {
                    system::open_path(&p);
                }
            }
            "revealPath" => {
                let p = s("path");
                if !p.is_empty() {
                    system::reveal(&p);
                }
            }
            "discord" => self.discord.handle(&v),
            "discordKeybinds" => self.sync_discord_keybinds(&v["keybinds"]),
            "discordNotify" => {
                let title = s("title");
                let sub = s("sub");
                let meta = s("meta");
                let avatar = s("avatar");
                let channel_id = s("channelId");
                if !title.is_empty() {
                    let _ = self.proxy.send_event(Ev::Toast(
                        json!({
                            "app": "discord",
                            "title": title,
                            "meta": meta,
                            "sub": sub,
                            "avatar": avatar,
                            "clickCmd": if channel_id.is_empty() { "" } else { "openDiscord" },
                            "clickArg": channel_id,
                            "sound": "",
                            "ms": 5400
                        }).to_string(),
                    ));
                }
            }
            "whatsapp" => self.wa_handle(&v),
            "ai" if v["op"] == "ifoodFromBrowser" => {
                let mut cookies = serde_json::Map::new();
                for u in ["https://www.ifood.com.br/", "https://ifood.com.br/"] {
                    for c in self.web.cookies_for_url(u) {
                        cookies.insert(c.name, Value::String(c.value));
                    }
                }
                let mut v = v.clone();
                v["cookies"] = Value::Object(cookies);
                self.ai.handle(&v);
            }
            "ai" if v["op"] == "browserLogin" => {
                // "Já entrei" genérico: cookies completos das páginas do conector, lidos do perfil do Solas
                let mut cookies = Vec::new();
                for u in ai::mcp::browser_login_urls(v["kind"].as_str().unwrap_or("")) {
                    for c in self.web.cookies_for_url(u) {
                        cookies.push(json!({
                            "name": c.name, "value": c.value, "domain": c.domain, "path": c.path,
                            "secure": c.secure, "httpOnly": c.http_only, "expires": c.expires,
                        }));
                    }
                }
                let mut v = v.clone();
                v["cookies"] = Value::Array(cookies);
                self.ai.handle(&v);
            }
            "ai" => self.ai.handle(&v),
            "aiDone" => {
                let _ = self.proxy.send_event(Ev::Toast(json!({
                    "app": "ai", "appLabel": "Resposta pronta", "title": s("title"), "sub": s("sub"),
                    "clickCmd": "openConv", "clickArg": s("convId"), "sound": "recv", "ms": 8000
                }).to_string()));
            }
            "exportDoc" => self.export_doc(&s("name"), &s("kind"), &s("data")),
            "agentNotify" => {
                let (title, id) = (s("title"), s("agentId"));
                if !title.is_empty() && !id.is_empty() {
                    let _ = self.proxy.send_event(Ev::Toast(json!({
                        "app": "ai", "appLabel": "Agente", "color": s("color"), "title": title, "sub": s("sub"), "avatar": s("avatar"),
                        "clickCmd": "openAgent", "clickArg": id, "sound": "recv", "ms": 7000
                    }).to_string()));
                }
            }
            "whatsappNotify" => {
                let title = s("title");
                let sub = s("sub");
                let meta = s("meta");
                let avatar = s("avatar");
                let jid = s("jid");
                if !title.is_empty() {
                    let _ = self.proxy.send_event(Ev::Toast(
                        json!({
                            "app": "whatsapp",
                            "title": title,
                            "meta": meta,
                            "sub": sub,
                            "avatar": avatar,
                            "clickCmd": if jid.is_empty() { "" } else { "openWhatsapp" },
                            "clickArg": jid,
                            "sound": "",
                            "ms": 5400
                        }).to_string(),
                    ));
                }
            }
            "openKeyboardSettings" => system::open_path("ms-settings:easeofaccess-keyboard"),
            "autostart" => {
                system::autostart_set(v["v"].as_bool().unwrap_or(false));
                self.sys_status();
            }
            _ => {}
        }
    }

    /// Mede a RAM privada de todos os processos do motor (para o painel de desempenho).
    fn report_memory(&self) {
        let send_rows = |pids: Vec<(u32, i32, Vec<String>, bool)>, proxy: EventLoopProxy<Ev>| {
            std::thread::spawn(move || {
                let mut total = 0u64;
                let mut rows = Vec::new();
                let me = std::process::id();
                for (pid, kind, hosts, is_ui) in pids.into_iter().chain(std::iter::once((me, -1, Vec::new(), true))) {
                    let b = private_bytes(pid);
                    total += b;
                    rows.push(json!({"pid":pid,"kind":kind,"bytes":b,"hosts":hosts,"ui":is_ui}));
                }
                let _ = proxy.send_event(Ev::Ipc(
                    json!({"t":"__mem","total":total,"rows":rows}).to_string(),
                ));
            });
        };
        unsafe {
            let env = self.env.clone();
            let proxy = self.proxy.clone();
            if let Ok(e13) = env.cast::<ICoreWebView2Environment13>() {
                let proxy_cb = proxy.clone();
                let env_fb = env.clone();
                let handler = GetProcessExtendedInfosCompletedHandler::create(Box::new(move |err, list| {
                    let mut pids = Vec::new();
                    if err.is_ok() {
                        if let Some(list) = list {
                            let mut n = 0u32;
                            let _ = list.Count(&mut n);
                            for i in 0..n {
                                if let Ok(ext) = list.GetValueAtIndex(i) {
                                    if let Ok(info) = ext.ProcessInfo() {
                                        let mut pid = 0i32;
                                        let mut kind = COREWEBVIEW2_PROCESS_KIND::default();
                                        let _ = info.ProcessId(&mut pid);
                                        let _ = info.Kind(&mut kind);
                                        let mut hosts = Vec::new();
                                        let mut seen = HashSet::new();
                                        let mut is_ui = false;
                                        if let Ok(frames) = ext.AssociatedFrameInfos() {
                                            if let Ok(it) = frames.GetIterator() {
                                                let mut has = windows::core::BOOL::default();
                                                while it.HasCurrent(&mut has).is_ok() && has.as_bool() {
                                                    if let Ok(f) = it.GetCurrent() {
                                                        let src = pw(|p| f.Source(p));
                                                        if src.starts_with("http://solas.localhost") {
                                                            is_ui = true;
                                                        }
                                                        let h = host_of(&src).trim_start_matches("www.").to_string();
                                                        if !h.is_empty() && seen.insert(h.clone()) {
                                                            hosts.push(h);
                                                        }
                                                    }
                                                    if it.MoveNext(&mut has).is_err() || !has.as_bool() {
                                                        break;
                                                    }
                                                }
                                            }
                                        }
                                        pids.push((pid as u32, kind.0, hosts, is_ui));
                                    }
                                }
                            }
                        }
                    }
                    if pids.is_empty() {
                        if let Ok(e8) = env_fb.cast::<ICoreWebView2Environment8>() {
                            if let Ok(list) = e8.GetProcessInfos() {
                                let mut n = 0u32;
                                let _ = list.Count(&mut n);
                                for i in 0..n {
                                    if let Ok(info) = list.GetValueAtIndex(i) {
                                        let mut pid = 0i32;
                                        let mut kind = COREWEBVIEW2_PROCESS_KIND::default();
                                        let _ = info.ProcessId(&mut pid);
                                        let _ = info.Kind(&mut kind);
                                        pids.push((pid as u32, kind.0, Vec::new(), false));
                                    }
                                }
                            }
                        }
                    }
                    send_rows(pids, proxy_cb.clone());
                    Ok(())
                }));
                if e13.GetProcessExtendedInfos(&handler).is_ok() {
                    return;
                }
            }
            if let Ok(e8) = env.cast::<ICoreWebView2Environment8>() {
                if let Ok(list) = e8.GetProcessInfos() {
                    let mut n = 0u32;
                    let _ = list.Count(&mut n);
                    let mut pids = Vec::new();
                    for i in 0..n {
                        if let Ok(info) = list.GetValueAtIndex(i) {
                            let mut pid = 0i32;
                            let mut kind = COREWEBVIEW2_PROCESS_KIND::default();
                            let _ = info.ProcessId(&mut pid);
                            let _ = info.Kind(&mut kind);
                            pids.push((pid as u32, kind.0, Vec::new(), false));
                        }
                    }
                    send_rows(pids, proxy);
                }
            }
        }
    }
}

/// Material da janela: Acrylic (desfoca o que está atrás), Mica (tinge com o
/// papel de parede) ou sólido. Retorna se há transparência ativa.
fn apply_material(window: &Window, material: &str, dark: bool) -> bool {
    use tao::platform::windows::WindowExtWindows;
    let hwnd = window.hwnd() as isize;
    clear_accent(hwnd);
    let _ = window_vibrancy::clear_acrylic(window);
    let _ = window_vibrancy::clear_mica(window);
    // Diz ao DWM se a janela é escura: o Acrylic/Mica seguem esse tom.
    {
        use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
        let on: i32 = dark as i32;
        unsafe {
            let _ = DwmSetWindowAttribute(
                windows::Win32::Foundation::HWND(hwnd as _),
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &on as *const i32 as *const _,
                4,
            );
        }
    }
    match material {
        "solid" => false,
        "mica" => window_vibrancy::apply_mica(window, Some(dark)).is_ok(),
        _ => {
            // Tinta ABGR: grafite esverdeado (escuro) ou névoa clara.
            let tint: u32 = if dark { 0x84141414 } else { 0x8CF3F3F3 };
            accent_acrylic(hwnd, tint)
                || window_vibrancy::apply_mica(window, Some(dark)).is_ok()
        }
    }
}

fn set_accent(hwnd: isize, state: u32, flags: u32, abgr: u32) -> bool {
    #[repr(C)]
    struct AccentPolicy {
        state: u32,
        flags: u32,
        color: u32,
        anim: u32,
    }
    #[repr(C)]
    struct WinCompAttrData {
        attrib: u32,
        data: *mut std::ffi::c_void,
        size: usize,
    }
    type SetWca = unsafe extern "system" fn(isize, *mut WinCompAttrData) -> i32;
    use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};
    unsafe {
        let Ok(user32) = LoadLibraryA(windows::core::s!("user32.dll")) else { return false };
        let Some(f) = GetProcAddress(user32, windows::core::s!("SetWindowCompositionAttribute")) else {
            return false;
        };
        let f: SetWca = std::mem::transmute(f);
        let mut p = AccentPolicy { state, flags, color: abgr, anim: 0 };
        let mut d = WinCompAttrData {
            attrib: 19, // WCA_ACCENT_POLICY
            data: &mut p as *mut _ as *mut _,
            size: std::mem::size_of::<AccentPolicy>(),
        };
        f(hwnd, &mut d) != 0
    }
}

/// Acrylic "blur-behind" do compositor: desfoca as janelas atrás de verdade,
/// continua ativo sem foco e aceita a nossa tinta.
fn accent_acrylic(hwnd: isize, abgr: u32) -> bool {
    // 4 = ACCENT_ENABLE_ACRYLICBLURBEHIND; flag 2 = usar nossa cor.
    set_accent(hwnd, 4, 2, abgr)
}

fn clear_accent(hwnd: isize) {
    // 0 = ACCENT_DISABLED
    let _ = set_accent(hwnd, 0, 0, 0);
}

fn private_bytes(pid: u32) -> u64 {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return 0 };
        let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
        let ok = GetProcessMemoryInfo(h, &mut c as *mut _ as *mut _, std::mem::size_of_val(&c) as u32).is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(h);
        if ok {
            c.PrivateUsage as u64
        } else {
            0
        }
    }
}

// ───────────────────────────── arquivos da UI ─────────────────────────────

fn asset(path: &str) -> Option<(Cow<'static, [u8]>, &'static str)> {
    let path = path.trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let mime = match path.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("webm") => "audio/webm",
        Some("mp3") => "audio/mpeg",
        _ => "application/octet-stream",
    };
    // Em desenvolvimento, lê do disco (edite a UI e recarregue sem recompilar).
    #[cfg(debug_assertions)]
    {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("ui").join(path);
        if let Ok(b) = std::fs::read(p) {
            return Some((Cow::Owned(b), mime));
        }
    }
    let b: &'static [u8] = match path {
        "index.html" => include_bytes!("../ui/index.html"),
        "app.css" => include_bytes!("../ui/app.css"),
        "passwords.js" => include_bytes!("../ui/passwords.js"),
        "downloads.js" => include_bytes!("../ui/downloads.js"),
        "downloads-page.js" => include_bytes!("../ui/downloads-page.js"),
        "downloads.css" => include_bytes!("../ui/downloads.css"),
        "settings.css" => include_bytes!("../ui/settings.css"),
        "settings.js" => include_bytes!("../ui/settings.js"),
        "browse.css" => include_bytes!("../ui/browse.css"),
        "browse.js" => include_bytes!("../ui/browse.js"),
        "tabs.css" => include_bytes!("../ui/tabs.css"),
        "tabs.js" => include_bytes!("../ui/tabs.js"),
        "pages.css" => include_bytes!("../ui/pages.css"),
        "pages.js" => include_bytes!("../ui/pages.js"),
        "personal.js" => include_bytes!("../ui/personal.js"),
        "devtools.js" => include_bytes!("../ui/devtools.js"),
        "geo.css" => include_bytes!("../ui/geo.css"),
        "geo.js" => include_bytes!("../ui/geo.js"),
        "app.js" => include_bytes!("../ui/app.js"),
        "kit.css" => include_bytes!("../ui/kit.css"),
        "glow.css" => include_bytes!("../ui/glow.css"),
        "kit.js" => include_bytes!("../ui/kit.js"),
        "discord.css" => include_bytes!("../ui/discord.css"),
        "discord-extra.js" => include_bytes!("../ui/discord-extra.js"),
        "discord.js" => include_bytes!("../ui/discord.js"),
        "wa-web.css" => include_bytes!("../ui/wa-web.css"),
        "wa-web.js" => include_bytes!("../ui/wa-web.js"),
        "ai.css" => include_bytes!("../ui/ai.css"),
        "vault.css" => include_bytes!("../ui/vault.css"),
        "vault.js" => include_bytes!("../ui/vault.js"),
        "ai-rich.css" => include_bytes!("../ui/ai-rich.css"),
        "ai-rich.js" => include_bytes!("../ui/ai-rich.js"),
        "ai-date.css" => include_bytes!("../ui/ai-date.css"),
        "ai-date.js" => include_bytes!("../ui/ai-date.js"),
        "ai-dm.css" => include_bytes!("../ui/ai-dm.css"),
        "ai-dm.js" => include_bytes!("../ui/ai-dm.js"),
        "ai-radar.css" => include_bytes!("../ui/ai-radar.css"),
        "ai-radar.js" => include_bytes!("../ui/ai-radar.js"),
        "ai-guard.css" => include_bytes!("../ui/ai-guard.css"),
        "ai-guard.js" => include_bytes!("../ui/ai-guard.js"),
        "ai-brain.css" => include_bytes!("../ui/ai-brain.css"),
        "ai-brain.js" => include_bytes!("../ui/ai-brain.js"),
        "ai-work.css" => include_bytes!("../ui/ai-work.css"),
        "ai-work.js" => include_bytes!("../ui/ai-work.js"),
        "ai-chat.css" => include_bytes!("../ui/ai-chat.css"),
        "ai-chat.js" => include_bytes!("../ui/ai-chat.js"),
        "ai-docs.css" => include_bytes!("../ui/ai-docs.css"),
        "ai-docs.js" => include_bytes!("../ui/ai-docs.js"),
        "ai-reader.css" => include_bytes!("../ui/ai-reader.css"),
        "ai-reader.js" => include_bytes!("../ui/ai-reader.js"),
        "ai-3d-frame.html" => include_bytes!("../ui/ai-3d-frame.html"),
        "vendor/three-studio.min.js" => include_bytes!("../ui/vendor/three-studio.min.js"),
        "brand-logos.js" => include_bytes!("../ui/brand-logos.js"),
        "vault-brands.js" => include_bytes!("../ui/vault-brands.js"),
        "ai.js" => include_bytes!("../ui/ai.js"),
        "ascii.js" => include_bytes!("../ui/ascii.js"),
        "icons.js" => include_bytes!("../ui/icons.js"),
        "core.js" => include_bytes!("../ui/core.js"),
        "capture.html" => include_bytes!("../ui/capture.html"),
        "capture.css" => include_bytes!("../ui/capture.css"),
        "capture.js" => include_bytes!("../ui/capture.js"),
        "float.html" => include_bytes!("../ui/float.html"),
        "float.css" => include_bytes!("../ui/float.css"),
        "float.js" => include_bytes!("../ui/float.js"),
        "color.js" => include_bytes!("../ui/color.js"),
        "picker.html" => include_bytes!("../ui/picker.html"),
        "picker.css" => include_bytes!("../ui/picker.css"),
        "picker.js" => include_bytes!("../ui/picker.js"),
        "media.html" => include_bytes!("../ui/media.html"),
        "pop.html" => include_bytes!("../ui/pop.html"),
        "pop.css" => include_bytes!("../ui/pop.css"),
        "pop.js" => include_bytes!("../ui/pop.js"),
        "lens.html" => include_bytes!("../ui/lens.html"),
        "lens.css" => include_bytes!("../ui/lens.css"),
        "lens.js" => include_bytes!("../ui/lens.js"),
        "media.css" => include_bytes!("../ui/media.css"),
        "media.js" => include_bytes!("../ui/media.js"),
        "sounds/send.webm" => include_bytes!("../ui/sounds/send.webm"),
        "sounds/recv.webm" => include_bytes!("../ui/sounds/recv.webm"),
        "sounds/think.webm" => include_bytes!("../ui/sounds/think.webm"),
        "sounds/pop.webm" => include_bytes!("../ui/sounds/pop.webm"),
        "sounds/close.webm" => include_bytes!("../ui/sounds/close.webm"),
        "sounds/tick.webm" => include_bytes!("../ui/sounds/tick.webm"),
        "sounds/click.webm" => include_bytes!("../ui/sounds/click.webm"),
        "sounds/open.webm" => include_bytes!("../ui/sounds/open.webm"),
        "sounds/shut.webm" => include_bytes!("../ui/sounds/shut.webm"),
        "sounds/switch.webm" => include_bytes!("../ui/sounds/switch.webm"),
        "sounds/star.webm" => include_bytes!("../ui/sounds/star.webm"),
        "sounds/unstar.webm" => include_bytes!("../ui/sounds/unstar.webm"),
        "sounds/toggle.webm" => include_bytes!("../ui/sounds/toggle.webm"),
        "sounds/error.webm" => include_bytes!("../ui/sounds/error.webm"),
        "import.js" => include_bytes!("../ui/import.js"),
        "extensions.js" => include_bytes!("../ui/extensions.js"),
        "onboarding.js" => include_bytes!("../ui/onboarding.js"),
        "onboarding.css" => include_bytes!("../ui/onboarding.css"),
        "sounds/whoosh.webm" => include_bytes!("../ui/sounds/whoosh.webm"),
        "sounds/discord/mute.mp3" => include_bytes!("../ui/sounds/discord/mute.mp3"),
        "sounds/discord/unmute.mp3" => include_bytes!("../ui/sounds/discord/unmute.mp3"),
        "sounds/discord/deafen.mp3" => include_bytes!("../ui/sounds/discord/deafen.mp3"),
        "sounds/discord/undeafen.mp3" => include_bytes!("../ui/sounds/discord/undeafen.mp3"),
        "sounds/discord/join.mp3" => include_bytes!("../ui/sounds/discord/join.mp3"),
        "sounds/discord/leave.mp3" => include_bytes!("../ui/sounds/discord/leave.mp3"),
        "sounds/discord/moved.mp3" => include_bytes!("../ui/sounds/discord/moved.mp3"),
        "sounds/discord/disconnect.mp3" => include_bytes!("../ui/sounds/discord/disconnect.mp3"),
        "sounds/discord/message.mp3" => include_bytes!("../ui/sounds/discord/message.mp3"),
        "sounds/discord/ring.mp3" => include_bytes!("../ui/sounds/discord/ring.mp3"),
        "sounds/discord/ptt_start.mp3" => include_bytes!("../ui/sounds/discord/ptt_start.mp3"),
        "sounds/discord/ptt_stop.mp3" => include_bytes!("../ui/sounds/discord/ptt_stop.mp3"),
        _ => return None,
    };
    Some((Cow::Borrowed(b), mime))
}

/// Protocolo `solas://` das janelas auxiliares: arquivos da UI + quadros da captura.
fn serve(store: &capture::Store, path: &str) -> Response<Cow<'static, [u8]>> {
    let bytes = match path {
        "/__cap/frame" => store.frame.lock().unwrap().take(),
        "/__cap/last.png" => store.last.lock().unwrap().clone(),
        _ => None,
    };
    if let Some(b) = bytes {
        let mime = if path.ends_with(".png") { "image/png" } else { "application/octet-stream" };
        return Response::builder()
            .header("Content-Type", mime)
            .header("Cache-Control", "no-store")
            .body(Cow::Owned(b))
            .unwrap();
    }
    match asset(path) {
        Some((body, mime)) => Response::builder()
            .header("Content-Type", mime)
            .header("Cache-Control", "no-store")
            .body(body)
            .unwrap(),
        None => Response::builder().status(404).body(Cow::Borrowed(&b""[..])).unwrap(),
    }
}

/// Motivo e código de saída de um processo do motor, para o `crash.log`.
fn log_process_failure(a: &ICoreWebView2ProcessFailedEventArgs) {
    if incognito() { return; }
    let (mut kind, mut why, mut code) = (COREWEBVIEW2_PROCESS_FAILED_KIND::default(), COREWEBVIEW2_PROCESS_FAILED_REASON::default(), 0i32);
    unsafe {
        let _ = a.ProcessFailedKind(&mut kind);
        if let Ok(a2) = a.cast::<ICoreWebView2ProcessFailedEventArgs2>() {
            let _ = a2.Reason(&mut why);
            let _ = a2.ExitCode(&mut code);
        }
    }
    install::log(&Dirs::new().data, &format!("processo do motor falhou: tipo {} motivo {} código {code:#x}", kind.0, why.0));
}

// ───────────────────────────── main ─────────────────────────────

fn main() {
    // Modo servidor MCP sob demanda (usado por Claude Code / Codex sem abrir janela nem mutex de instância única).
    {
        let mut args = std::env::args().skip(1);
        let first = args.next();
        if first.as_deref() == Some("--register-browser") {
            std::process::exit(if default_browser::register().is_ok() { 0 } else { 1 });
        }
        if first.as_deref() == Some("--open") {
            if let (Some(raw), None) = (args.next(), args.next()) {
                let _ = default_browser::enqueue(&Dirs::new().data, &raw);
            }
        }
        if first.as_deref() == Some("--import-avora") {
            let dump = args.next().map(PathBuf::from).unwrap_or_default();
            let dir = args.next().map(PathBuf::from).unwrap_or_else(|| Dirs::new().data.join("ai"));
            ai::mcp::run_import_avora_cli(&dump, &dir);
            return;
        }
        if first.as_deref() == Some("--mcp-hub") {
            let dir = args
                .next()
                .map(PathBuf::from)
                .unwrap_or_else(|| Dirs::new().data.join("ai"));
            let mut agent_id: Option<String> = None;
            let mut provider: Option<String> = None;
            let mut conv_id: Option<String> = None;
            let mut questions_only = false;
            while let Some(a) = args.next() {
                if a == "--agent" {
                    agent_id = args.next();
                } else if a == "--provider" {
                    provider = args.next();
                } else if a == "--questions-only" {
                    questions_only = true;
                } else if a == "--conv" {
                    conv_id = args.next();
                }
            }
            ai::mcp::run_mcp_hub_stdio(
                &dir,
                agent_id.as_deref(),
                provider.as_deref(),
                conv_id.as_deref(),
                questions_only,
            );
            return;
        }
    }

    let inc = std::env::args().nth(1).as_deref() == Some("--incognito");
    INCOGNITO.store(inc, std::sync::atomic::Ordering::Relaxed);
    // Uma só cópia: a segunda só pede para a primeira aparecer e sai (a anônima é sempre um processo à parte).
    // SOLAS_TEST (só em desenvolvimento): cópia de teste com outro LOCALAPPDATA, ao lado da normal.
    // Aberto de Downloads ou de dentro do .zip: passa a morar numa pasta fixa.
    if std::env::args().len() == 1 && (!cfg!(debug_assertions) || std::env::var_os("SOLAS_SHORTCUT_DIR").is_some()) {
        let d = Dirs::new();
        if d.data.parent().is_some_and(|b| install::settle(b, &d.data)) { return; }
    }
    let show_ev = if inc || (cfg!(debug_assertions) && std::env::var_os("SOLAS_TEST").is_some()) {
        None
    } else {
        install::wait_previous();
        let ev = system::single_instance().or_else(|| {
            // A outra cópia confirma que apareceu; calada, travou e seguraria a trava para sempre.
            (!system::shown_ack() && install::offer_kill(&Dirs::new().data)).then(system::single_instance).flatten()
        });
        let Some(ev) = ev else { return };
        Some(ev)
    };
    let start_in_tray = !inc && std::env::args().nth(1).as_deref() == Some("--tray");
    let dirs = Rc::new(Dirs::new());
    // Antes de ler qualquer dado: a restauração pedida na sessão anterior.
    let restored = if inc { None } else { backup::apply_pending(&dirs.data) };
    if !inc {
        install::watch_crashes(&dirs.data);
        install::save_pid(&dirs.data);
        install::shortcuts(&dirs.data);
    }
    let settings = dirs.read("settings");
    // Perfil descartável da janela anônima (apagado ao sair).
    let inc_dir = inc.then(|| {
        let d = std::env::temp_dir().join(format!("Solas-anon-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        d
    });

    let event_loop = EventLoopBuilder::<Ev>::with_user_event().build();
    // Remove o Raw Input de teclado/mouse que o tao registra por padrão (RIDEV_REMOVE).
    // Sem isto, o Windows 11 silencia o gancho WH_KEYBOARD_LL enquanto o Solas está em foco.
    event_loop.set_device_event_filter(DeviceEventFilter::Always);
    let proxy = event_loop.create_proxy();
    let proxy_tick = proxy.clone();

    let window = Rc::new(
        WindowBuilder::new()
            .with_title(if inc { "Solas — Anônima" } else { "Solas" })
            .with_decorations(false)
            .with_transparent(true)
            .with_undecorated_shadow(true)
            .with_no_redirection_bitmap(true)
            .with_window_icon({
                use tao::platform::windows::IconExtWindows;
                tao::window::Icon::from_resource(1, None).ok()
            })
            .with_inner_size(LogicalSize::new(1320.0, 840.0))
            .with_min_inner_size(LogicalSize::new(480.0, 360.0))
            .with_visible(false)
            .build(&event_loop)
            .expect("janela"),
    );
    let dark = inc || match settings["theme"].as_str().unwrap_or("auto") {
        "light" => false,
        "dark" => true,
        _ => !matches!(window.theme(), tao::window::Theme::Light),
    };
    let material = settings["material"].as_str().unwrap_or("acrylic").to_string();
    let glass = apply_material(&window, &material, dark);

    // Argumentos do motor: isola iframes sandboxed (ex.: 3D) para nunca derrubarem a UI; sem BFCache/Graphite/D3D12/WebGPU.
    // NÃO desligar isolamento de sites (--disable-site-isolation-trials, --process-per-site,
    // OriginAgentCluster) nem mexer no V8 (--js-flags): o Cloudflare Turnstile e outros
    // anti-bot detectam iframes cross-origin no mesmo processo e recusam a verificação
    // ("There was a problem with verification").
    let smart = settings["smartScreen"].as_bool().unwrap_or(true);
    let mut args = String::from(
        "--disable-features=msWebOOUI,msPdfOOUI,msEdgeShoppingAssistant,\
         BackForwardCache,SpareRendererForSitePerProcess,SkiaGraphite,Prerender2,\
         PreconnectToSearch,OptimizationHints,MediaEngagement,PreloadMediaEngagementData,\
         Translate,AutofillServerCommunication,\
         D3D12VideoDecoder,WebGPU,WebGPUService,Vulkan,DefaultANGLEVulkan,VulkanFromANGLE \
         --enable-features=IsolateSandboxedIframes \
         --use-gl=angle --use-angle=d3d11 \
         --gpu-rasterization-msaa-sample-count=0 --disable-background-networking \
         --disable-component-update --disable-domain-reliability --no-pings \
         --gpu-program-cache-size-kb=16384",
    );
    if install::safe_graphics(&dirs.data) {
        args = args.replacen("--use-angle=d3d11", "--use-angle=warp", 1);
    }
    if !smart {
        args = args.replacen("msWebOOUI,", "msWebOOUI,msSmartScreenProtection,", 1);
    }
    if settings["ultraLight"].as_bool().unwrap_or(false) {
        args.push_str(" --renderer-process-limit=3 --enable-low-end-device-mode");
    } else {
        args.push_str(" --renderer-process-limit=8");
    }

    let discord = {
        let p = Mutex::new(proxy.clone());
        discord::DiscordClient::new(&dirs.data, system::downloads_dir(), move |ev| {
            if let Ok(p) = p.lock() {
                let _ = p.send_event(Ev::Discord(ev));
            }
        })
    };

    let wa = wa_web::Wa::new(proxy.clone(), &dirs.data, !inc, settings["waAutoConnect"].as_bool() != Some(false));

    // A janela anônima tem seu próprio perfil e não deve substituir a ponte da janela principal.
    if !inc {
        let p = Arc::new(Mutex::new(proxy.clone()));
        webfetch::start(dirs.data.join("ai"), move |r| {
            if let Ok(p) = p.lock() {
                let _ = p.send_event(Ev::WebFetch(r));
            }
        });
    }

    let comp = {
        use tao::platform::windows::WindowExtWindows;
        Rc::new(comp::CompHost::new(window.hwnd() as isize, window.scale_factor()).expect("composição visual"))
    };
    // A janela principal mantém os serviços residentes. Abrir uma anônima
    // não deve reler todas as conversas nem iniciar outro agendador de IA.
    let ai: OnDemand<ai::AiClient> = {
        let proxy = proxy.clone();
        let dirs = dirs.clone();
        let comp = comp.clone();
        LazyCell::new(Box::new(move || {
            let p = Mutex::new(proxy.clone());
            let ai = ai::AiClient::new(&dirs.data, move |ev| {
                if let Ok(p) = p.lock() {
                    let _ = p.send_event(Ev::Ai(ev));
                }
            });
            if !inc { ai.enable_browser(proxy); }
            comp.set_ai_drag_handler(ai.native_drag_handler());
            ai
        }))
    };

    {
        let proxy = proxy.clone();
        comp.set_activate_handler(move |on| {
            let _ = proxy.send_event(Ev::WinActive(on));
        });
    }
    {
        let proxy = proxy.clone();
        comp.set_pane_handler(move |right| {
            let _ = proxy.send_event(Ev::Pane(right));
        });
    }

    let geo = Rc::new(RefCell::new(geo::GeoStore::load(dirs.data.join("geo.json"), !inc)));

    let mut boot = json!({
        "incognito": inc,
        "session": if inc { Value::Null } else { dirs.read("session") },
        "history": if inc { json!([]) } else { dirs.read("history") },
        "bookmarks": dirs.read("bookmarks"),
        "restored": match &restored { Some(Ok(m)) => json!({"ok": true, "msg": m}), Some(Err(m)) => json!({"ok": false, "msg": m}), None => Value::Null },
        "readlater": if inc { json!([]) } else { dirs.read("readlater") },
        "downloads": if inc { json!([]) } else { dirs.read("downloads") },
        "geo": geo.borrow().snapshot(),
        "settings": settings,
        "dark": dark,
        "glass": glass,
        "material": material,
        "version": env!("CARGO_PKG_VERSION"),
        "autostart": system::autostart_get(),
        "dcSaved": !inc && discord.has_saved_session(),
        "waSaved": !inc && wa_web::has_session(&dirs.data),
        "aiHasAccounts": !inc && ai.has_accounts(),
    });

    let web_dir = inc_dir.as_deref().unwrap_or(&dirs.web).to_path_buf();
    let carry = !inc && web_dir.join("EBWebView/Default").exists() && !web_dir.join("base/carried").exists();
    let (env, web) = match comp::start_engine(&comp, &web_dir, &args) {
        Ok(x) => x,
        Err(e) => return system::fatal(&format!("O motor de páginas (Microsoft Edge WebView2) não abriu.\n\nReinicie o PC e tente de novo. Se continuar, reinstale o WebView2.\n\n{e}")),
    };
    boot["carry"] = open_base(&web.webview(), &web_dir, carry);
    let _ = std::fs::write(web_dir.join("base/carried"), "1");
    let ui = comp
        .create_webview(&env, (0, 0, 0, 0), true, !start_in_tray)
        .expect("webview da interface");
    {
        let sz = window.inner_size();
        ui.set_bounds(0, 0, sz.width as i32, sz.height as i32);
        unsafe {
            setup_ui_webview(&ui.webview(), &env, &boot, proxy.clone()).expect("setup da interface");
        }
    }

    {
        let p = proxy.clone();
        shield::start(dirs.shield.clone(), move |dir, updated| {
            let _ = p.send_event(Ev::ShieldReady(dir, updated));
        });
    }

    // Núcleo residente: bandeja, atalhos globais e pedidos de outra instância.
    if let Some(show_ev) = show_ev {
        let p = proxy.clone();
        system::listen_show(show_ev, move || {
            let _ = p.send_event(Ev::ShowMain);
        });
    }
    let tray = {
        use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
        let p = Mutex::new(proxy.clone());
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            let ev = match e {
                TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => Ev::ShowMain,
                TrayIconEvent::Click { button: MouseButton::Right, button_state: MouseButtonState::Up, position, .. } => {
                    Ev::TrayMenu(position.x as i32, position.y as i32)
                }
                _ => return,
            };
            if let Ok(p) = p.lock() {
                let _ = p.send_event(ev);
            }
        }));
        tray_icon::Icon::from_resource(1, None)
            .ok()
            .filter(|_| !inc)
            .and_then(|icon| TrayIconBuilder::new().with_tooltip("Solas").with_icon(icon).build().ok())
    };
    let hotkeys = if inc { None } else { global_hotkey::GlobalHotKeyManager::new().ok() };
    let dc_hk_map: Arc<Mutex<HashMap<u32, String>>> = Arc::new(Mutex::new(HashMap::new()));
    let hk_alt = {
        use global_hotkey::hotkey::{Code, HotKey, Modifiers};
        use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
        let cap_hk = HotKey::new(Some(Modifiers::ALT | Modifiers::SHIFT), Code::KeyS);
        let cap_id = cap_hk.id();
        let p = Mutex::new(proxy.clone());
        let dc_map = dc_hk_map.clone();
        GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
            if e.state == HotKeyState::Pressed {
                let ev = if e.id == cap_id {
                    Some(Ev::Capture("edit"))
                } else {
                    dc_map.lock().ok().and_then(|m| m.get(&e.id).cloned()).map(Ev::DiscordHotkey)
                };
                if let Some(ev) = ev {
                    if let Ok(p) = p.lock() {
                        let _ = p.send_event(ev);
                    }
                }
            }
        }));
        hotkeys.as_ref().is_some_and(|m| m.register(cap_hk).is_ok())
    };

    // PrtSc = print rápido · Shift+PrtSc = editor · Win+C = seletor de cor
    let hk_prt = !inc && {
        let p = Mutex::new(proxy.clone());
        system::key_hook(move |k| {
            let mode = match k {
                system::HookKey::Quick => "quick",
                system::HookKey::Edit => "edit",
                system::HookKey::Color => "color",
            };
            if let Ok(p) = p.lock() {
                let _ = p.send_event(Ev::Capture(mode));
            }
        })
    };

    // Links de vídeo copiados em qualquer lugar do Windows (só a janela principal vigia)
    if !inc {
        let p = Mutex::new(proxy.clone());
        system::clip_enable(settings["dlWatch"].as_bool().unwrap_or(true));
        system::watch_clipboard(move |t| {
            if let Ok(p) = p.lock() {
                let _ = p.send_event(Ev::Clip(t));
            }
        });
        // o yt-dlp acompanha os sites: confere atualização uma vez por dia
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(45));
            media::daily_update();
        });
    }

    let colors = {
        let c = dirs.read("colors");
        if c.is_object() { c } else { json!({"history": [], "fmt": "hex"}) }
    };
    let ext_root = dirs.data.with_file_name("extensions");
    let app_rc: Rc<RefCell<Option<App>>> = Rc::new(RefCell::new(None));
    let dl_proxy = proxy.clone();
    *app_rc.borrow_mut() = Some(App {
        me: Rc::downgrade(&app_rc),
        window: window.clone(),
        comp,
        ui,
        web,
        env,
        tabs: HashMap::new(),
        vols: HashMap::new(),
        zooms: settings["siteZoom"]
            .as_object()
            .map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_f64()?.clamp(0.25, 5.0)))).collect())
            .unwrap_or_default(),
        shown: None,
        split: None,
        insets: [52.0, 88.0, 8.0, 8.0],
        overlay: false,
        fullscreen: false,
        ui_crashes: Vec::new(),
        ui_ready: false,
        proxy,
        dirs,
        shield_on: Rc::new(Cell::new(settings["shield"].as_bool().unwrap_or(true))),
        ubo: Rc::new(RefCell::new(None)),
        exts: Rc::new(RefCell::new(if inc { Vec::new() } else { extensions::load(&ext_root) })),
        ext_root,
        ext_com: Rc::default(),
        ext_staged: HashMap::new(),
        ext_pop: None,
        ext_quiet: None,
        own_targets: Rc::default(),
        blocked_dirty: false,
        last_flush: Instant::now(),
        popup_seq: 0,
        pop_jobs: Rc::default(),
        pops: HashMap::new(),
        popup_at: None,
        closing: false,
        suspend_bg: settings["suspendBg"].as_bool().unwrap_or(true),
        auto_eco: settings["autoEco"].as_bool().unwrap_or(true),
        eco: None,
        eco_clear: 0,
        in_tray: false,
        bg_run: settings["bgRun"].as_bool().unwrap_or(true),
        tray,
        hotkeys,
        dc_hotkeys: Vec::new(),
        dc_hk_map,
        hk_prt: Some(hk_prt),
        hk_alt,
        sub_cfg: json!({"dark": dark, "sounds": settings["sounds"].as_bool().unwrap_or(true), "volume": settings["volume"].as_f64().unwrap_or(0.55)}),
        store: Arc::new(capture::Store::default()),
        cap: None,
        cap_busy: None,
        cap_seq: 0,
        cap_rect: (0, 0, 0, 0),
        cap_save: settings["capSave"].as_bool().unwrap_or(true),
        cap_prt: settings["capPrtSc"].as_bool().unwrap_or(true),
        cap_mode: "edit",
        picker: None,
        picker_placed: false,
        picker_return: false,
        colors,
        color_key: settings["colorKey"].as_bool().unwrap_or(true),
        float: None,
        float_kind: "toast",
        float_anchor: None,
        menu_at: Instant::now(),
        menu_focused: false,
        media: None,
        media_h: 0,
        media_wa: None,
        media_rect: (0, 0, 0, 0),
        held_toasts: Default::default(),
        float_parked: false,
        media_parked: false,
        float_rect: (0, 0, 0, 0),
        picker_lsz: (0.0, 0.0),
        lens: None,
        lens_lsz: (0.0, 0.0),
        dl: HashMap::new(),
        dl_seq: 0,
        dl_on: settings["dlWatch"].as_bool().unwrap_or(true),
        pending_update: RefCell::new(if inc { None } else { updater::staged() }),
        auto_update: settings["autoUpdate"].as_bool() != Some(false),
        dl_fx: settings["dlFx"].as_bool().unwrap_or(true),
        dl_q: settings["dlQ"].as_u64().unwrap_or(1080),
        dl_skip_setup: false,
        dl_recent: Vec::new(),
        bdl: Rc::new(RefCell::new(downloads::DownloadRegistry::default())),
        fast: fastdl::Fast::new(Dirs::new().data.join("acelerador"), fastdl::Cfg::from(&settings["dl"]), {
            let p = dl_proxy.clone();
            Arc::new(move |o| {
                let _ = p.send_event(Ev::FastOut(o));
            })
        }),
        tor: (!inc).then(|| {
            let p = dl_proxy.clone();
            torrents::Torrents::new(Dirs::new().data.join("torrents"), dlhub::base_dir(), Arc::new(move |v| {
                let _ = p.send_event(Ev::BrowserDl(v));
            }))
        }).flatten(),
        dl_booted: false,
        dl_holds: false,
        draining_tabs: HashMap::new(),
        discord,
        wa,
        ai,
        vault: Arc::new(Mutex::new(passwords::Vault::load(&Dirs::new().data))),
        addrs: Arc::new(Mutex::new(addresses::Book::load(&Dirs::new().data))),
        cofre: Arc::new(Mutex::new(cofre::Cofre::load(&Dirs::new().data))),
        pw_sent: HashMap::new(),
        pw_pending: HashMap::new(),
        pw_last: HashMap::new(),
        pw_skip: HashSet::new(),
        pw_auto: settings["pwAuto"].as_bool().unwrap_or(true),
        pw_accent: String::new(),
        pw_offer: !inc && settings["pwOffer"].as_bool().unwrap_or(true),
        pw_fill: settings["pwFill"].as_bool().unwrap_or(true),
        wf: webfetch::SITES.iter().map(|_| WfSite::default()).collect(),
        pdf: None,
        geo,
    });
    if let Some(app) = app_rc.borrow_mut().as_mut() {
        app.sync_hotkeys();
        if inc {
        } else if settings["dcKeybinds"].is_array() {
            app.sync_discord_keybinds(&settings["dcKeybinds"]);
        } else {
            let defaults = json!([
                { "action": "toggle_mute", "combo": "Ctrl+Shift+M", "enabled": true },
                { "action": "toggle_deaf", "combo": "Ctrl+Shift+K", "enabled": true },
            ]);
            app.sync_discord_keybinds(&defaults);
        }
        if start_in_tray {
            app.in_tray = true;
            app.ui.set_visible(false);
        }
    }
    // relógio da manutenção (suspensão / economia): um tique a cada 4 s
    {
        let p = proxy_tick.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_secs(4));
            if p.send_event(Ev::Tick).is_err() {
                break;
            }
        });
    }
    if !start_in_tray {
        window.set_visible(true);
    }

    event_loop.run(move |event, target, cf| {
        *cf = ControlFlow::Wait;
        let mut g = app_rc.borrow_mut();
        let Some(app) = g.as_mut() else { return };
        match event {
            Event::NewEvents(StartCause::Init) => {
                app.relayout();
                app.ext_start();
                app.update_start(false);
            }
            Event::WindowEvent { window_id, event, .. } if window_id != app.window.id() => {
                if let Some(id) = app.pops.iter().find(|(_, p)| p.win.id() == window_id).map(|(id, _)| id.clone()) {
                    app.pop_window_event(&id, &event);
                    return;
                }
                // janelas auxiliares
                let is_float = app.float.as_ref().is_some_and(|f| f.win.id() == window_id);
                let is_cap = app.cap.as_ref().is_some_and(|c| c.win.id() == window_id);
                let is_picker = app.picker.as_ref().is_some_and(|c| c.win.id() == window_id);
                let is_media = app.media.as_ref().is_some_and(|c| c.win.id() == window_id);
                let is_lens = app.lens.as_ref().is_some_and(|c| c.win.id() == window_id);
                match event {
                    WindowEvent::Focused(true) if is_float && app.float_kind == "menu" => app.menu_focused = true,
                    // Alt+Tab etc.: fecha — mas não a perda de foco que o próprio clique na bandeja provoca
                    WindowEvent::Focused(false) if is_float && app.float_kind == "menu" => {
                        if app.menu_focused && app.menu_at.elapsed() > Duration::from_millis(350) {
                            app.menu_close();
                        }
                    }
                    WindowEvent::CloseRequested if is_cap => app.end_capture(),
                    WindowEvent::CloseRequested if is_picker => {
                        if let Some(pk) = app.picker.as_ref() {
                            system::hide(pk.hwnd());
                        }
                    }
                    WindowEvent::ScaleFactorChanged { new_inner_size, .. } if is_media || is_float => {
                        let (_, _, w, h) = if is_media { app.media_rect } else { app.float_rect };
                        if w > 0 && h > 0 {
                            *new_inner_size = tao::dpi::PhysicalSize::new(w as u32, h as u32);
                            let _ = app.proxy.send_event(Ev::Replace(is_media));
                        }
                    }
                    WindowEvent::ScaleFactorChanged { scale_factor, new_inner_size } if is_picker => {
                        // arrastou para um monitor com outra escala: mesmo tamanho lógico
                        let (lw, lh) = app.picker_lsz;
                        if lw > 0.0 {
                            let (w, h) = ((lw * scale_factor).ceil() as u32, (lh * scale_factor).ceil() as u32);
                            *new_inner_size = tao::dpi::PhysicalSize::new(w, h);
                            if let Some(pk) = app.picker.as_ref() {
                                let _ = pk.wv.set_bounds(Rect {
                                    position: tao::dpi::PhysicalPosition::new(0, 0).into(),
                                    size: tao::dpi::PhysicalSize::new(w, h).into(),
                                });
                            }
                        }
                    }
                    WindowEvent::CloseRequested if is_lens => app.end_pick(),
                    WindowEvent::ScaleFactorChanged { scale_factor, new_inner_size } if is_lens => {
                        // a lente passou para um monitor com outra escala
                        let (lw, lh) = app.lens_lsz;
                        if lw > 0.0 {
                            let (w, h) = ((lw * scale_factor).ceil() as u32, (lh * scale_factor).ceil() as u32);
                            *new_inner_size = tao::dpi::PhysicalSize::new(w, h);
                            if let Some(l) = app.lens.as_ref() {
                                let _ = l.wv.set_bounds(Rect {
                                    position: tao::dpi::PhysicalPosition::new(0, 0).into(),
                                    size: tao::dpi::PhysicalSize::new(w, h).into(),
                                });
                            }
                            eyedrop::lens_ready(w as i32, h as i32);
                        }
                    }
                    WindowEvent::CloseRequested if is_media => {
                        if let Some(m) = app.media.as_ref() {
                            system::hide(m.hwnd());
                        }
                    }
                    WindowEvent::CloseRequested if is_float => {
                        if let Some(f) = app.float.as_ref() {
                            system::hide(f.hwnd());
                        }
                    }
                    _ => {}
                }
            }
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    app.relayout();
                    app.emit_win();
                }
                WindowEvent::CloseRequested => {
                    if app.closing {
                        app.shutdown_clients();
                        app.comp.set_active_tab(None);
                        app.wa_drop();
                        app.tabs.clear();
                        app.pops.clear();
                        app.draining_tabs.clear();
                        *cf = ControlFlow::Exit;
                    } else {
                        app.closing = true;
                        app.emit(json!({"t":"requestClose"}));
                    }
                }
                WindowEvent::Focused(f) => {
                    if f {
                        app.wake_shown();
                        app.bookmark_inbox();
                    }
                }
                _ => {}
            },
            Event::UserEvent(ev) => match ev {
                Ev::Ipc(m) => {
                    if m.starts_with("{\"t\":\"__mem\"") {
                        let mut v: Value = serde_json::from_str(&m).unwrap_or_default();
                        v["t"] = "mem".into();
                        app.emit(v);
                    } else {
                        app.ipc(&m, cf);
                    }
                }
                Ev::Tick => app.housekeep(),
                Ev::ShowMain => {
                    app.show_main();
                    system::ack_shown();
                    app.open_external_links();
                }
                Ev::WebFetch(r) => app.web_fetch(r),
                Ev::PdfReady => app.pdf_print(),
                Ev::PdfDone(ok) => app.pdf_done(ok),
                Ev::WebFetchReady(i) => {
                    if let Some(site) = app.wf.get_mut(i) {
                        site.ready = true;
                        for r in std::mem::take(&mut site.queue) {
                            app.web_fetch(r);
                        }
                    }
                }
                Ev::Capture("color") => app.toggle_pick(target),
                Ev::Capture(mode) => {
                    if eyedrop::active() {
                        app.end_pick();
                    }
                    app.start_capture(target, mode)
                }
                Ev::MenuOutside => {
                    app.menu_close();
                    app.ext_popup_close();
                }
                Ev::PickIn(i) => app.pick_input(i),
                Ev::PickFrame(px) => app.pick_frame(px),
                Ev::LensIpc(m) => app.lens_ipc(&m),
                Ev::Picker(hex) => app.picker_show(target, hex),
                Ev::PickerIpc(m) => app.picker_ipc(&m),
                Ev::TrayMenu(x, y) => app.tray_menu(target, x, y),
                Ev::CapIpc(m) => app.cap_ipc(&m),
                Ev::FloatIpc(m) => app.float_ipc(&m),
                Ev::CapDone(copied, path) => app.cap_done(target, copied, path),
                Ev::Toast(j) => {
                    let v: Value = serde_json::from_str(&j).unwrap_or_default();
                    app.float_show(target, "toast", v, None);
                }
                Ev::Clip(t) => app.dl_link(target, &t, false),
                Ev::ClipForce(t) => app.dl_link(target, &t, true),
                Ev::Dl(id, v) => app.dl_event(target, id, v),
                Ev::MediaIpc(m) => app.media_ipc(target, &m),
                Ev::Replace(media) => {
                    let (sub, (x, y, w, h)) = if media { (app.media.as_ref(), app.media_rect) } else { (app.float.as_ref(), app.float_rect) };
                    if let Some(s) = sub {
                        if system::is_visible(s.hwnd()) && !power::fullscreen_app() {
                            let _ = s.wv.set_bounds(Rect {
                                position: tao::dpi::PhysicalPosition::new(0, 0).into(),
                                size: tao::dpi::PhysicalSize::new(w as u32, h as u32).into(),
                            });
                            system::place_topmost(s.hwnd(), x, y, w, h, false, false);
                        }
                    }
                }
                Ev::ForceQuit => {
                    app.shutdown_clients();
                    eyedrop::stop();
                    for j in app.dl.values() {
                        let pid = j.pid.load(Ordering::Relaxed);
                        if pid != 0 {
                            system::kill_tree(pid);
                        }
                    }
                    app.comp.set_active_tab(None);
                    app.tabs.clear();
                        app.pops.clear();
                    app.draining_tabs.clear();
                    *cf = ControlFlow::Exit;
                }
                Ev::Discord(v) => app.emit(v),
                Ev::DiscordHotkey(action) => {
                    if action == "toggle_discord" {
                        app.show_main();
                        app.emit(json!({ "t": "dc", "ev": "hotkey", "d": { "action": "toggle_discord" } }));
                    } else {
                        app.discord.trigger_voice_hotkey(&action);
                    }
                }
                Ev::Wa(m) => app.wa_msg(m),
                Ev::Ai(v) if v["ev"] == "questionToast" => {
                    app.float_show(target, "toast", v["d"].clone(), None);
                }
                Ev::Ai(v) => app.emit(v),
                Ev::Pane(right) => app.pane_focus(right),
                Ev::Ui(m) => app.emit(m),
                Ev::WinActive(v) => app.emit(json!({"t":"focus","v":v})),
                Ev::Pw(v) => app.emit(v),
                Ev::ImportCookies(list) => {
                    app.web.add_cookies(&list);
                }
                Ev::UpdateReady(stage, ver) => {
                    *app.pending_update.borrow_mut() = Some(stage);
                    let _ = app.proxy.send_event(Ev::Toast(
                        json!({
                            "app": "solas", "appLabel": "Atualização",
                            "title": format!("Solas {ver} pronto"),
                            "sub": "Será aplicado quando você fechar o Solas. Quer já?",
                            "icon": "download",
                            "sound": "star",
                            "ms": 12000,
                            "actions": [{ "label": "Reiniciar agora", "cmd": "updateRestart", "primary": true }],
                        })
                        .to_string(),
                    ));
                }
                Ev::BrowserDl(v) => app.emit(v),
                Ev::FastTry(id, o, total) => app.fast_try(id, o, total),
                Ev::FastGo(id, o, p) => app.fast_go(id, o, p),
                Ev::FastOut(o) => app.fast_out(o),
                Ev::BrowserDlPoll => app.poll_downloads(),
                Ev::BrowserDlState(id) => app.on_download_state(&id),
                Ev::UiProcessFailed(kind) => match kind {
                    // O motor inteiro caiu: sem ele a janela é transparente e nada mais responde. Reabre.
                    "browser" => {
                        let data = app.dirs.data.clone();
                        app.window.set_visible(false);
                        app.tray = None;
                        if incognito() {
                            system::fatal("O motor de páginas (Microsoft Edge WebView2) parou e a janela anônima foi fechada.");
                        } else {
                            install::engine_failed(&data);
                            if !install::relaunch(&data, app.in_tray) {
                                system::fatal("O motor de páginas (Microsoft Edge WebView2) está caindo repetidamente.\n\nReinicie o PC e atualize ou repare o Microsoft Edge WebView2 Runtime. Se um antivírus estiver bloqueando o Solas, libere-o.\n\nDetalhes em %LOCALAPPDATA%\\Solas\\data\\crash.log");
                            }
                        }
                        std::process::exit(1);
                    }
                    "frame" => app.emit(json!({"t": "uiFrameCrashed"})),
                    "gpu" => {
                        if !incognito() { install::gpu_failed(&app.dirs.data); }
                        app.emit(json!({"t": "gpuRestarted"}));
                    }
                    "render" => {
                        let now = Instant::now();
                        app.ui_crashes.retain(|t| now.duration_since(*t) < Duration::from_secs(20));
                        if app.ui_crashes.len() < 3 {
                            app.ui_ready = false;
                            app.ui_crashes.push(now);
                            unsafe {
                                let _ = app.ui.webview().Reload();
                            }
                        }
                    }
                    _ => {}
                },
                Ev::Suspended(id, ok) => {
                    let should_resume = if let Some(t) = app.tabs.get(&id) {
                        let shown_live = app.on_stage(&id)
                            && !app.in_tray
                            && !app.window.is_minimized();
                        ok && (shown_live
                            || !t.sh.suspended.get()
                            || t.sh.audio.get()
                            || t.sh.access.busy()
                            || app.bdl.borrow().has_tab_active(&id))
                    } else {
                        false
                    };
                    if should_resume {
                        if let Some(t) = app.tabs.get(&id) {
                            t.sh.suspended.set(true);
                            resume_tab(t);
                            if app.on_stage(&id) && !app.in_tray {
                                t.wv.set_visible(true);
                                app.relayout();
                            }
                        }
                        app.emit(json!({"t":"suspended","id":id,"v":false}));
                        return;
                    }
                    if let Some(t) = app.tabs.get(&id) {
                        if ok {
                            app.emit(json!({"t":"suspended","id":id,"v":true}));
                        } else {
                            // não deu (ex.: mídia/WebRTC ativo): reseta contagem sem deixar presa
                            t.sh.suspended.set(false);
                            if !app.on_stage(&id) {
                                t.sh.hidden_at.set(Some(Instant::now()));
                            } else if !app.in_tray && !app.window.is_minimized() {
                                t.wv.set_visible(true);
                            }
                        }
                    }
                }
                Ev::ShieldReady(dir, updated) => app.install_ubo(dir, updated),
                Ev::UboReady(id) => app.emit(json!({"t":"shieldReady","id":id})),
                Ev::Geo(v) => app.emit(v),
                Ev::ExtStaged(id, r) => app.ext_staged(id, r),
                Ev::ExtInstall(list) => {
                    if !list.is_empty() {
                        app.ext_quiet = Some(Instant::now() + Duration::from_secs(12));
                    }
                    for e in list {
                        app.ext_install(e);
                    }
                }
                Ev::ExtDone(name, err) => {
                    app.ext_emit();
                    app.emit(json!({"t":"extDone","name":name,"error":err}));
                }
                Ev::ExtPopup(id, x, y) => app.ext_popup(target, id, x, y),
                Ev::ExtIpc(m) => app.ext_ipc(&m),
                Ev::TargetGone(target) => app.target_gone(target),
                Ev::ExtPage(target, url, tries) => {
                    // Aba nossa vista solta por um instante (acontece nas da IA ao navegar): fechar e
                    // reabrir aqui jogaria a aba da IA no espaço do usuário.
                    if app.own_targets.borrow().contains(&target) || app.browser_has_url(&url) {
                        return;
                    }
                    if tries < 6 && app.popup_settling() {
                        let p = app.proxy.clone();
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_millis(300));
                            let _ = p.send_event(Ev::ExtPage(target, url, tries + 1));
                        });
                        return;
                    }
                    app.ext_popup_close();
                    app.cdp("Target.closeTarget", json!({"targetId": target}));
                    // Várias entrando juntas: as páginas de boas-vindas de cada uma não viram abas.
                    if app.ext_quiet.is_none_or(|t| t < Instant::now()) {
                        app.emit(json!({"t":"openUrl","url":url,"opener":app.shown}));
                    }
                }
                Ev::OpenUrl(url, opener, bg) => app.emit(json!({"t":"openUrl","url":url,"opener":opener,"bg":bg})),
                Ev::Browser(req) => app.browser_request(req),
                Ev::Popup => app.popup_run(target),
                Ev::PopBar => app.pop_bars(),
                Ev::Tab(id, e) if app.pops.contains_key(&id) => app.pop_event(&id, e),
                Ev::Tab(id, e) if id == "wa" => app.wa_tab_event(e),
                Ev::Tab(id, e) => {
                    if !app.tabs.contains_key(&id) {
                        return;
                    }
                    let access = &app.tabs[&id].sh.access;
                    if let TabEv::Url(ref url, _) = e {
                        if access.changed(url) { app.browser_revoke(&id); }
                    }
                    if access.restricted() && matches!(e, TabEv::Fullscreen(_) | TabEv::CloseReq | TabEv::Pw(..) | TabEv::Addr(..) | TabEv::ExtAdd(_) | TabEv::Menu(..) | TabEv::Reader(_)) {
                        return;
                    }
                    if matches!(e, TabEv::Crashed(_)) {
                        access.crashed();
                        *app.tabs[&id].sh.geo_applied.borrow_mut() = None;
                    }
                    if let (TabEv::Url(u, _), Some(tab)) = (&e, app.tabs.get(&id)) {
                        app.apply_site_zoom(&id, tab, u);
                    }
                    if matches!(e, TabEv::NavDone(true, _)) {
                        app.dev_reload(&id);
                        // Voltar/avançar pode restaurar uma página congelada com o volume antigo.
                        if let (Some(v), Some(tab)) = (app.vols.get(&id), app.tabs.get(&id)) {
                            unsafe { set_tab_volume(&tab.wv.webview(), &tab.sh, *v, false) };
                        }
                        if let Some(tab) = app.tabs.get(&id) {
                            if !tab.sh.access.restricted() {
                                let url = tab.sh.main_url.borrow().clone();
                                unsafe {
                                    geo::sync_webview(&tab.wv.webview(), &tab.sh.geo_applied, &app.geo.borrow(), &url, false);
                                }
                            }
                        }
                    }
                    let msg = match e {
                        TabEv::Title(v) => json!({"t":"title","id":id,"v":v}),
                        TabEv::Url(v, doc) => json!({"t":"url","id":id,"v":v,"doc":doc}),
                        TabEv::Status(v) => json!({"t":"status","id":id,"v":v}),
                        TabEv::Loading(v) => json!({"t":"loading","id":id,"v":v}),
                        TabEv::Favicon(v) => json!({"t":"favicon","id":id,"v":v}),
                        TabEv::History => {
                            let wv = &app.tabs[&id].wv;
                            json!({"t":"hist","id":id,
                                "back":wv.can_go_back(),
                                "fwd":wv.can_go_forward()})
                        }
                        TabEv::Audio(v) => {
                            let t = &app.tabs[&id];
                            t.sh.audio.set(v);
                            // o som parou numa aba escondida: a contagem recomeça agora
                            if !v && !app.on_stage(&id) {
                                t.sh.hidden_at.set(Some(Instant::now()));
                            }
                            json!({"t":"audio","id":id,"v":v})
                        }
                        TabEv::Fullscreen(v) => {
                            app.set_fullscreen(v);
                            return;
                        }
                        TabEv::Crashed(k) => {
                            if app.on_stage(&id) {
                                app.tabs[&id].wv.set_visible(false);
                                app.split = None;
                                app.comp.set_active_tab(None);
                            }
                            json!({"t":"crashed","id":id,"kind":k})
                        }
                        TabEv::Blocked => {
                            app.blocked_dirty = true;
                            return;
                        }
                        TabEv::Accel(k) => {
                            if accel_wants_ui(&k) {
                                app.ui.focus();
                            }
                            json!({"t":"accel","k":k})
                        }
                        TabEv::CloseReq => json!({"t":"closeReq","id":id}),
                        TabEv::NavDone(ok, st) => json!({"t":"navdone","id":id,"ok":ok,"status":st}),
                        TabEv::Find(n, i) => json!({"t":"find","id":id,"n":n,"i":i}),
                        TabEv::Zoom(z, url) => {
                            app.save_site_zoom(&id, z, &url);
                            return;
                        }
                        TabEv::Addr(m, src) => {
                            app.on_tab_addr(&id, &m, &src);
                            return;
                        }
                        TabEv::ExtAdd(xid) => {
                            app.ext_fetch(xid);
                            return;
                        }
                        TabEv::Menu(act, v) => json!({"t":"pageMenu","id":id,"act":act,"v":v}),
                        TabEv::Reader(v) => json!({"t":"readerCfg","id":id,"v":v}),
                        TabEv::Pw(m, src) => {
                            app.on_tab_pw(&id, &m, &src);
                            return;
                        }
                    };
                    app.emit(msg);
                }
            },
            Event::MainEventsCleared => {
                // Contadores do escudo coalescidos: no máximo 4 atualizações por segundo.
                if app.blocked_dirty {
                    let due = app.last_flush + Duration::from_millis(250);
                    if Instant::now() >= due {
                        app.blocked_dirty = false;
                        app.last_flush = Instant::now();
                        let counts: serde_json::Map<String, Value> = app
                            .tabs
                            .iter()
                            .map(|(k, t)| (k.clone(), json!(t.sh.blocked.get())))
                            .collect();
                        app.emit(json!({"t":"blocked","v":counts}));
                    } else {
                        *cf = ControlFlow::WaitUntil(due);
                    }
                }
            }
            _ => {}
        }
        if *cf == ControlFlow::Exit {
            store::flush();
            drop(g);
            app_rc.borrow_mut().take();
            if let Some(d) = &inc_dir {
                // o motor solta os arquivos alguns instantes depois de encerrar
                for _ in 0..20 {
                    if std::fs::remove_dir_all(d).is_ok() || !d.exists() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(150));
                }
            }
        }
    });
}

fn parse_global_hotkey(combo: &str) -> Option<global_hotkey::hotkey::HotKey> {
    use global_hotkey::hotkey::{Code, HotKey, Modifiers};
    let mut mods = Modifiers::empty();
    let mut key_tok = "";
    for raw in combo.split('+') {
        let t = raw.trim();
        match t.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "alt" => mods |= Modifiers::ALT,
            "shift" => mods |= Modifiers::SHIFT,
            "win" | "meta" | "super" => mods |= Modifiers::META,
            "" => {}
            _ => key_tok = t,
        }
    }
    let code = match key_tok.to_ascii_uppercase().as_str() {
        "A" => Code::KeyA, "B" => Code::KeyB, "C" => Code::KeyC, "D" => Code::KeyD,
        "E" => Code::KeyE, "F" => Code::KeyF, "G" => Code::KeyG, "H" => Code::KeyH,
        "I" => Code::KeyI, "J" => Code::KeyJ, "K" => Code::KeyK, "L" => Code::KeyL,
        "M" => Code::KeyM, "N" => Code::KeyN, "O" => Code::KeyO, "P" => Code::KeyP,
        "Q" => Code::KeyQ, "R" => Code::KeyR, "S" => Code::KeyS, "T" => Code::KeyT,
        "U" => Code::KeyU, "V" => Code::KeyV, "W" => Code::KeyW, "X" => Code::KeyX,
        "Y" => Code::KeyY, "Z" => Code::KeyZ,
        "0" => Code::Digit0, "1" => Code::Digit1, "2" => Code::Digit2, "3" => Code::Digit3,
        "4" => Code::Digit4, "5" => Code::Digit5, "6" => Code::Digit6, "7" => Code::Digit7,
        "8" => Code::Digit8, "9" => Code::Digit9,
        "F1" => Code::F1, "F2" => Code::F2, "F3" => Code::F3, "F4" => Code::F4,
        "F5" => Code::F5, "F6" => Code::F6, "F7" => Code::F7, "F8" => Code::F8,
        "F9" => Code::F9, "F10" => Code::F10, "F11" => Code::F11, "F12" => Code::F12,
        "F13" => Code::F13, "F14" => Code::F14, "F15" => Code::F15, "F16" => Code::F16,
        "F17" => Code::F17, "F18" => Code::F18, "F19" => Code::F19, "F20" => Code::F20,
        "F21" => Code::F21, "F22" => Code::F22, "F23" => Code::F23, "F24" => Code::F24,
        "SPACE" => Code::Space, "TAB" => Code::Tab, "ENTER" => Code::Enter,
        "BACKSPACE" => Code::Backspace, "INSERT" => Code::Insert, "DELETE" => Code::Delete,
        "HOME" => Code::Home, "END" => Code::End, "PAGEUP" => Code::PageUp, "PAGEDOWN" => Code::PageDown,
        "UP" | "ARROWUP" => Code::ArrowUp, "DOWN" | "ARROWDOWN" => Code::ArrowDown,
        "LEFT" | "ARROWLEFT" => Code::ArrowLeft, "RIGHT" | "ARROWRIGHT" => Code::ArrowRight,
        "CAPSLOCK" => Code::CapsLock, "PAUSE" => Code::Pause, "SCROLLLOCK" => Code::ScrollLock,
        "NUMPAD0" => Code::Numpad0, "NUMPAD1" => Code::Numpad1, "NUMPAD2" => Code::Numpad2,
        "NUMPAD3" => Code::Numpad3, "NUMPAD4" => Code::Numpad4, "NUMPAD5" => Code::Numpad5,
        "NUMPAD6" => Code::Numpad6, "NUMPAD7" => Code::Numpad7, "NUMPAD8" => Code::Numpad8,
        "NUMPAD9" => Code::Numpad9, "NUMPADADD" => Code::NumpadAdd, "NUMPADSUBTRACT" => Code::NumpadSubtract,
        "NUMPADMULTIPLY" => Code::NumpadMultiply, "NUMPADDIVIDE" => Code::NumpadDivide,
        "BACKQUOTE" | "`" => Code::Backquote, "MINUS" | "-" => Code::Minus, "EQUAL" | "=" => Code::Equal,
        "BRACKETLEFT" | "[" => Code::BracketLeft, "BRACKETRIGHT" | "]" => Code::BracketRight,
        "BACKSLASH" | "\\" => Code::Backslash, "SEMICOLON" | ";" => Code::Semicolon,
        "QUOTE" | "'" => Code::Quote, "COMMA" | "," => Code::Comma, "PERIOD" | "." => Code::Period,
        "SLASH" | "/" => Code::Slash,
        _ => return None,
    };
    Some(HotKey::new(if mods.is_empty() { None } else { Some(mods) }, code))
}

/// Converte nome de tecla (ou `Mouse4` / `Mouse5`) em Virtual-Key do Windows para PTT/PTM global.
fn parse_win_vk(combo: &str) -> Option<u32> {
    let tok = combo.split('+').last().unwrap_or(combo).trim().to_ascii_uppercase();
    if tok.len() == 1 {
        let b = tok.as_bytes()[0];
        if b.is_ascii_uppercase() || b.is_ascii_digit() {
            return Some(b as u32);
        }
    }
    let vk: u32 = match tok.as_str() {
        "MOUSE4" | "XBUTTON1" => 0x05,
        "MOUSE5" | "XBUTTON2" => 0x06,
        "MOUSE3" | "MBUTTON" => 0x04,
        "BACKSPACE" => 0x08, "TAB" => 0x09, "ENTER" => 0x0D,
        "SHIFT" => 0x10, "CTRL" | "CONTROL" => 0x11, "ALT" => 0x12,
        "PAUSE" => 0x13, "CAPSLOCK" => 0x14, "SPACE" => 0x20,
        "PAGEUP" => 0x21, "PAGEDOWN" => 0x22, "END" => 0x23, "HOME" => 0x24,
        "LEFT" | "ARROWLEFT" => 0x25, "UP" | "ARROWUP" => 0x26,
        "RIGHT" | "ARROWRIGHT" => 0x27, "DOWN" | "ARROWDOWN" => 0x28,
        "INSERT" => 0x2D, "DELETE" => 0x2E,
        "NUMPAD0" => 0x60, "NUMPAD1" => 0x61, "NUMPAD2" => 0x62, "NUMPAD3" => 0x63,
        "NUMPAD4" => 0x64, "NUMPAD5" => 0x65, "NUMPAD6" => 0x66, "NUMPAD7" => 0x67,
        "NUMPAD8" => 0x68, "NUMPAD9" => 0x69,
        "NUMPADMULTIPLY" => 0x6A, "NUMPADADD" => 0x6B, "NUMPADSUBTRACT" => 0x6D, "NUMPADDIVIDE" => 0x6F,
        "F1" => 0x70, "F2" => 0x71, "F3" => 0x72, "F4" => 0x73, "F5" => 0x74, "F6" => 0x75,
        "F7" => 0x76, "F8" => 0x77, "F9" => 0x78, "F10" => 0x79, "F11" => 0x7A, "F12" => 0x7B,
        "F13" => 0x7C, "F14" => 0x7D, "F15" => 0x7E, "F16" => 0x7F, "F17" => 0x80, "F18" => 0x81,
        "F19" => 0x82, "F20" => 0x83, "F21" => 0x84, "F22" => 0x85, "F23" => 0x86, "F24" => 0x87,
        "SCROLLLOCK" => 0x91,
        "BACKQUOTE" | "`" => 0xC0, "MINUS" | "-" => 0xBD, "EQUAL" | "=" => 0xBB,
        "BRACKETLEFT" | "[" => 0xDB, "BRACKETRIGHT" | "]" => 0xDD, "BACKSLASH" | "\\" => 0xDC,
        "SEMICOLON" | ";" => 0xBA, "QUOTE" | "'" => 0xDE, "COMMA" | "," => 0xBC,
        "PERIOD" | "." => 0xBE, "SLASH" | "/" => 0xBF,
        _ => return None,
    };
    Some(vk)
}

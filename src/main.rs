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
mod comp;
mod ai;
mod discord;
mod eyedrop;
mod media;
mod passwords;
mod power;
mod shield;
mod system;
mod webfetch;
mod whatsapp;

use base64::Engine as _;
use serde_json::{json, Value};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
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
    /// pedido do proxy local de fetch pelo navegador (conectores atrás de anti-robô)
    WebFetch(webfetch::Req),
    WebFetchReady(usize),
    Ipc(String),
    Tab(String, TabEv),
    ShieldReady(bool),
    OpenUrl(String, Option<String>),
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
    /// eventos do cliente WhatsApp nativo em Rust
    Whatsapp(Value),
    /// eventos da Área de IA Agêntica em Rust
    Ai(Value),
    /// resultados das senhas/importação (rodam fora da thread da interface)
    Pw(Value),
    /// eventos de downloads do navegador (WebView2 DownloadOperation)
    BrowserDl(Value),
}

#[derive(Debug)]
enum TabEv {
    Title(String),
    Url(String),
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
    Zoom(f64),
    /// mensagem do script de senhas da página + endereço real dela
    Pw(Value, String),
}

// ───────────────────────────── diretórios ─────────────────────────────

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
        std::fs::read_to_string(self.data.join(format!("{key}.json")))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(Value::Null)
    }
}

const SAVE_KEYS: &[&str] = &["session", "history", "bookmarks", "settings", "downloads"];

// ───────────────────────────── estado ─────────────────────────────

struct TabShared {
    main_url: RefCell<String>,
    shield: Cell<bool>,
    blocked: Cell<u32>,
    find_hooked: Cell<bool>,
    audio: Cell<bool>,
    /// desde quando a aba está escondida (None = visível)
    hidden_at: Cell<Option<Instant>>,
    suspended: Cell<bool>,
}

struct Tab {
    wv: comp::CompWebView,
    sh: Rc<TabShared>,
}

struct App {
    me: Weak<RefCell<Option<App>>>,
    window: Rc<Window>,
    comp: Rc<comp::CompHost>,
    ui: comp::CompWebView,
    env: ICoreWebView2Environment,
    tabs: HashMap<String, Tab>,
    shown: Option<String>,
    insets: [f64; 4],
    overlay: bool,
    fullscreen: bool,
    proxy: EventLoopProxy<Ev>,
    dirs: Rc<Dirs>,
    engine: shield::SharedEngine,
    shield_on: Rc<Cell<bool>>,
    exceptions: Rc<RefCell<HashSet<String>>>,
    blocked_dirty: bool,
    last_flush: Instant,
    popup_seq: u32,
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
    // ── downloads do navegador (WebView2) ──
    bdl: Rc<RefCell<HashMap<String, ICoreWebView2DownloadOperation>>>,
    bdl_seq: Rc<Cell<u64>>,
    // ── cliente Discord nativo em Rust ──
    discord: discord::DiscordClient,
    // ── cliente WhatsApp nativo em Rust ──
    whatsapp: whatsapp::WhatsappClient,
    // ── Área de IA Agêntica em Rust ──
    ai: ai::AiClient,
    // ── senhas ──
    vault: Arc<Mutex<passwords::Vault>>,
    /// login enviado numa aba, esperando o dono dizer se salva: (origem, url, usuário, senha)
    pw_pending: HashMap<String, (String, String, String, String)>,
    pw_offer: bool,
    pw_fill: bool,
    // ── fetch pelo navegador (uma WebView2 oculta por site de webfetch::SITES) ──
    wf: Vec<WfSite>,
}

#[derive(Default)]
struct WfSite {
    wv: Option<comp::CompWebView>,
    ready: bool,
    queue: Vec<webfetch::Req>,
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
    }
}

fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map(|x| x.1).unwrap_or(url);
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let hp = &rest[..end];
    let hp = hp.rsplit_once('@').map(|x| x.1).unwrap_or(hp);
    hp.split(':').next().unwrap_or(hp)
}

fn res_kind(ctx: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
    match ctx {
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "subdocument",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST => "xmlhttprequest",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MANIFEST => "web_manifest",
        _ => "other",
    }
}

fn key_down(vk: u16) -> bool {
    unsafe { GetKeyState(vk as i32) < 0 }
}

/// Atalhos que o navegador captura mesmo com o foco na página.
fn accel_name(vk: u32) -> Option<String> {
    let ctrl = key_down(VK_CONTROL.0);
    let shift = key_down(VK_SHIFT.0);
    let alt = key_down(VK_MENU.0);
    let key = match vk {
        0x41..=0x5A => ((vk as u8) as char).to_ascii_lowercase().to_string(),
        0x31..=0x39 => ((vk as u8) as char).to_string(),
        0x09 => "tab".into(),
        0x75 => "f6".into(),
        0x7A => "f11".into(),
        0xBC => ",".into(),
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
        "ctrl+t", "ctrl+w", "ctrl+shift+t", "ctrl+l", "ctrl+k", "ctrl+e", "ctrl+tab",
        "ctrl+shift+tab", "ctrl+d", "ctrl+f", "ctrl+h", "ctrl+b", "ctrl+,", "f6", "f11",
        "ctrl+1", "ctrl+2", "ctrl+3", "ctrl+4", "ctrl+5", "ctrl+6", "ctrl+7", "ctrl+8",
        "ctrl+9", "ctrl+shift+m", "ctrl+shift+s", "ctrl+shift+d", "alt+1", "alt+2", "alt+3",
        "alt+4", "alt+5", "alt+6", "alt+7", "alt+8", "alt+9",
    ];
    HANDLED.contains(&combo.as_str()).then_some(combo)
}

/// Atalhos que abrem algo na moldura: o foco do teclado precisa ir para a UI.
fn accel_wants_ui(k: &str) -> bool {
    matches!(
        k,
        "ctrl+t" | "ctrl+l" | "ctrl+k" | "ctrl+e" | "ctrl+tab" | "ctrl+shift+tab" | "ctrl+f"
            | "ctrl+h" | "ctrl+," | "f6" | "ctrl+shift+s" | "ctrl+shift+d"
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
    Ok(())
}

/// Serve imagens locais para a Área de IA (`/__ai-media/<base64url-utf8-path>`).
fn serve_ai_media(path: &str) -> Option<(Vec<u8>, &'static str)> {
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
    let ext = p.extension()?.to_str()?.to_ascii_lowercase();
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
        _ => return None,
    };
    let meta = std::fs::metadata(&p).ok()?;
    if meta.len() > 64 * 1024 * 1024 {
        return None;
    }
    let bytes = std::fs::read(&p).ok()?;
    Some((bytes, mime))
}

/// Liga protocolo `http://solas.localhost/*`, script de inicialização e ponte `window.ipc` na UI.
unsafe fn setup_ui_webview(
    wv: &ICoreWebView2,
    env: &ICoreWebView2Environment,
    boot: &Value,
    proxy: EventLoopProxy<Ev>,
) -> windows::core::Result<()> {
    configure_wv(wv, true)?;

    // Ponte `window.ipc.postMessage(...)` (compatível com core.js) + dados de partida.
    // Aguarda o registro antes de navegar para evitar corrida com core.js/app.js.
    let init_js = format!(
        "Object.defineProperty(window,'ipc',{{value:Object.freeze({{postMessage:s=>window.chrome.webview.postMessage(s)}})}});window.__SOLAS_BOOT={boot};"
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
    wv.add_WebMessageReceived(
        &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let msg = pw(|p| args.TryGetWebMessageAsString(p));
            let _ = proxy.send_event(Ev::Ipc(msg));
            Ok(())
        })),
        &mut tok,
    )?;

    // Protocolo interno da interface (mesma origem http://solas.localhost/ que o wry usava).
    wv.AddWebResourceRequestedFilter(
        windows::core::w!("http://solas.localhost/*"),
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    )?;
    let env = env.clone();
    wv.add_WebResourceRequested(
        &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
            let Some(args) = args else { return Ok(()) };
            let req = args.Request()?;
            let uri = pw(|p| req.Uri(p));
            let path = uri
                .strip_prefix("http://solas.localhost")
                .unwrap_or("/")
                .split(['?', '#'])
                .next()
                .unwrap_or("/");
            let resp = if let Some((body, mime)) = serve_ai_media(path) {
                let stream = SHCreateMemStream(Some(&body))
                    .ok_or_else(windows::core::Error::from_thread)?;
                let headers = HSTRING::from(format!(
                    "Content-Type: {mime}\r\nCache-Control: private, max-age=3600\r\nAccess-Control-Allow-Origin: *"
                ));
                env.CreateWebResourceResponse(&stream, 200, windows::core::w!("OK"), &headers)?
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
    /// Mensagens do script de senhas de uma aba. A origem vem do endereço real da página.
    fn on_tab_pw(&mut self, tab: &str, m: &Value, src: &str) {
        let origin = passwords::origin_of(src);
        if origin.is_empty() {
            return;
        }
        let reply = |app: &App, v: Value| {
            if let Some(t) = app.tabs.get(tab) {
                unsafe {
                    let _ = t.wv.webview().PostWebMessageAsJson(&HSTRING::from(v.to_string()));
                }
            }
        };
        match m["t"].as_str().unwrap_or("") {
            "q" if self.pw_fill => {
                let items: Vec<Value> = self
                    .vault
                    .lock()
                    .map(|v| v.for_origin(&origin).iter().map(|c| json!({"id": c.id, "user": c.user})).collect())
                    .unwrap_or_default();
                if !items.is_empty() {
                    reply(self, json!({"solasPw": "list", "items": items}));
                }
            }
            "pick" => {
                let got = self.vault.lock().ok().and_then(|mut v| {
                    let r = v.fill(&origin, m["id"].as_str().unwrap_or(""));
                    v.save();
                    r
                });
                if let Some((user, pass)) = got {
                    reply(self, json!({"solasPw": "fill", "user": user, "pass": pass}));
                }
            }
            "sub" if self.pw_offer => {
                let user = m["user"].as_str().unwrap_or("").trim().to_string();
                let pass = m["pass"].as_str().unwrap_or("").to_string();
                if pass.is_empty() || pass.len() > 512 {
                    return;
                }
                let change = self.vault.lock().ok().and_then(|v| {
                    if v.is_never(&origin) { None } else { v.would_change(&origin, &user, &pass) }
                });
                if let Some(update) = change {
                    self.pw_pending.insert(tab.to_string(), (origin.clone(), src.to_string(), user.clone(), pass));
                    self.emit(json!({"t":"pwOffer","id":tab,"host":passwords::host_of_origin(&origin),"user":user,"update":update}));
                }
            }
            _ => {}
        }
    }

    fn emit(&self, v: Value) {
        self.ui.evaluate_script(&format!("window.solas&&solas.recv({v})"));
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

    fn relayout(&self) {
        let size = self.window.inner_size();
        let (ww, wh) = (size.width as i32, size.height as i32);
        let sf = self.window.scale_factor();
        let (l, t, w, h) = self.stage_phys();
        let radius = if self.fullscreen { 0.0 } else { (10.0 * sf) as f32 };
        let resizable = !self.window.is_maximized() && !self.fullscreen;
        self.comp.set_layout(ww, wh, l, t, w, h, radius, sf, resizable);
        self.ui.set_bounds(0, 0, ww, wh);
        if let Some(tab) = self.shown_tab() {
            tab.wv.set_bounds(l, t, w, h);
        }
    }

    fn emit_win(&self) {
        self.emit(json!({"t":"win","max":self.window.is_maximized(),"fs":self.fullscreen}));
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
        if !self.wf[i].ready {
            self.wf[i].queue.push(req);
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
        let res = unsafe {
            wv.webview().CallDevToolsProtocolMethod(
                &HSTRING::from(method),
                &HSTRING::from(params),
                &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |err, out| {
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
        let p = self.proxy.clone();
        let tid = id.to_string();
        let sh = Rc::new(TabShared {
            main_url: RefCell::new(url.unwrap_or("").to_string()),
            shield: Cell::new(true),
            blocked: Cell::new(0),
            find_hooked: Cell::new(false),
            audio: Cell::new(false),
            hidden_at: Cell::new(if visible { None } else { Some(Instant::now()) }),
            suspended: Cell::new(false),
        });
        let send = {
            let p = p.clone();
            let tid = tid.clone();
            move |e: TabEv| {
                let _ = p.send_event(Ev::Tab(tid.clone(), e));
            }
        };

        let bg = if self.sub_cfg["dark"].as_bool().unwrap_or(true) {
            (28, 28, 28, 255)
        } else {
            (253, 253, 253, 255)
        };
        let wv = self.comp.create_webview(&self.env, bg, false, visible)?;
        let (l, t, w, h) = self.stage_phys();
        wv.set_bounds(l, t, w, h);

        unsafe {
            let _ = configure_wv(&wv.webview(), false);
            let _ = self.hook_tab(&wv, &tid, &sh, &send);
        }
        if let Some(u) = url {
            wv.load_url(u);
        }
        if !visible {
            wv.set_memory_low(true);
        }
        self.tabs.insert(tid, Tab { wv, sh });
        Ok(())
    }

    unsafe fn hook_tab(
        &self,
        wv: &comp::CompWebView,
        tid: &str,
        sh: &Rc<TabShared>,
        send: &(impl Fn(TabEv) + Clone + 'static),
    ) -> windows::core::Result<()> {
        let core = wv.webview();
        let ctrl = wv.controller();
        let mut tok = 0i64;

        // Senhas: script de preenchimento/salvamento e o canal de volta (frame principal).
        {
            core.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(passwords::TAB_JS),
                &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(()))),
            )?;
            let send = send.clone();
            core.add_WebMessageReceived(
                &WebMessageReceivedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let src = pw(|p| args.Source(p));
                    let raw = pw(|p| args.WebMessageAsJson(p));
                    if let Ok(m) = serde_json::from_str::<Value>(&raw) {
                        if m.get("solasPw").is_some() {
                            send(TabEv::Pw(m, src));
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

        // Navegação principal: atualiza URL base e zera o contador do escudo.
        {
            let sh = sh.clone();
            let send = send.clone();
            core.add_NavigationStarting(
                &NavigationStartingEventHandler::create(Box::new(move |_, args| {
                    if let Some(args) = args {
                        let url = pw(|p| args.Uri(p));
                        *sh.main_url.borrow_mut() = url;
                        sh.blocked.set(0);
                        send(TabEv::Blocked);
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Pop-ups e links target=_blank: preserva window.opener (OAuth, logins…) sem reentrância COM.
        {
            let me = self.me.clone();
            let comp = self.comp.clone();
            let p = self.proxy.clone();
            let opener = tid.to_string();
            core.add_NewWindowRequested(
                &NewWindowRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let uri = pw(|p| args.Uri(p));
                    let deferral = args.GetDeferral()?;
                    let me = me.clone();
                    let p = p.clone();
                    let opener = opener.clone();
                    comp.dispatch(move || {
                        if let Some(rc) = me.upgrade() {
                            if let Ok(mut g) = rc.try_borrow_mut() {
                                if let Some(app) = g.as_mut() {
                                    app.popup_seq += 1;
                                    let nid = format!("p{}", app.popup_seq);
                                    if app.build_tab(&nid, None, false).is_ok() {
                                        let new_wv = app.tabs[&nid].wv.webview();
                                        app.emit(json!({"t":"popup","id":nid,"url":uri,"opener":opener}));
                                        let _ = args.SetHandled(true);
                                        let _ = args.SetNewWindow(&new_wv);
                                        let _ = deferral.Complete();
                                        return;
                                    }
                                }
                            }
                        }
                        let _ = p.send_event(Ev::OpenUrl(uri, Some(opener)));
                        let _ = args.SetHandled(true);
                        let _ = deferral.Complete();
                    });
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Atalhos com foco na página.
        {
            let send = send.clone();
            ctrl.add_AcceleratorKeyPressed(
                &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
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
                    if let Some(name) = accel_name(vk) {
                        args.SetHandled(true)?;
                        send(TabEv::Accel(name));
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Zoom.
        {
            let send = send.clone();
            ctrl.add_ZoomFactorChanged(
                &ZoomFactorChangedEventHandler::create(Box::new(move |c, _| {
                    if let Some(c) = c {
                        let mut z = 1.0;
                        c.ZoomFactor(&mut z)?;
                        send(TabEv::Zoom(z));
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
            core.add_SourceChanged(
                &SourceChangedEventHandler::create(Box::new(move |s, _| {
                    if let Some(s) = s {
                        let url = pw(|p| s.Source(p));
                        *sh.main_url.borrow_mut() = url.clone();
                        send(TabEv::Url(url));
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
            core.add_NavigationCompleted(
                &NavigationCompletedEventHandler::create(Box::new(move |_, args| {
                    send(TabEv::Loading(false));
                    if let Some(a) = args {
                        let mut ok = windows::core::BOOL::default();
                        a.IsSuccess(&mut ok)?;
                        let mut st = COREWEBVIEW2_WEB_ERROR_STATUS::default();
                        a.WebErrorStatus(&mut st)?;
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

        // Downloads nativos do WebView2: escondemos o popup padrão do Chromium e gerenciamos no Solas.
        if let Ok(c4) = core.cast::<ICoreWebView2_4>() {
            let proxy = self.proxy.clone();
            let bdl = self.bdl.clone();
            let bdl_seq = self.bdl_seq.clone();
            c4.add_DownloadStarting(
                &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let _ = args.SetHandled(true);
                    let Ok(op) = args.DownloadOperation() else { return Ok(()) };
                    let mut path = pw(|p| args.ResultFilePath(p));
                    if path.is_empty() {
                        path = pw(|p| op.ResultFilePath(p));
                    }
                    let url = pw(|p| op.Uri(p));
                    let mime = pw(|p| op.MimeType(p));
                    let mut total: i64 = 0;
                    let _ = op.TotalBytesToReceive(&mut total);
                    let name = std::path::Path::new(&path)
                        .file_name()
                        .and_then(|n| n.to_str())
                        .filter(|s| !s.is_empty())
                        .map(String::from)
                        .unwrap_or_else(|| {
                            url.split('?').next().unwrap_or(&url)
                                .rsplit('/').next()
                                .filter(|s| !s.is_empty())
                                .unwrap_or("arquivo")
                                .to_string()
                        });
                    let ts = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0);
                    let seq = bdl_seq.get() + 1;
                    bdl_seq.set(seq);
                    let id = format!("dl_{ts}_{seq}");
                    bdl.borrow_mut().insert(id.clone(), op.clone());
                    let _ = proxy.send_event(Ev::BrowserDl(json!({
                        "t": "bdl",
                        "ev": "start",
                        "id": id,
                        "name": name,
                        "path": path,
                        "url": url,
                        "mime": mime,
                        "received": 0,
                        "total": total.max(0),
                        "state": "in_progress",
                        "ts": ts,
                        "source": "browser",
                    })));

                    // Progresso (com throttle de ~120ms para não sobrecarregar o IPC)
                    {
                        let proxy = proxy.clone();
                        let id = id.clone();
                        let last = Rc::new(Cell::new(Instant::now() - Duration::from_secs(1)));
                        let mut ptok = 0i64;
                        let _ = op.add_BytesReceivedChanged(
                            &BytesReceivedChangedEventHandler::create(Box::new(move |s, _| {
                                let Some(op) = s else { return Ok(()) };
                                if last.get().elapsed() < Duration::from_millis(120) {
                                    return Ok(());
                                }
                                last.set(Instant::now());
                                let mut recv: i64 = 0;
                                let mut tot: i64 = 0;
                                let _ = op.BytesReceived(&mut recv);
                                let _ = op.TotalBytesToReceive(&mut tot);
                                let _ = proxy.send_event(Ev::BrowserDl(json!({
                                    "t": "bdl",
                                    "ev": "progress",
                                    "id": id,
                                    "received": recv.max(0),
                                    "total": tot.max(0),
                                })));
                                Ok(())
                            })),
                            &mut ptok,
                        );
                    }

                    // Mudanças de estado (concluído, pausado, cancelado, interrompido)
                    {
                        let proxy = proxy.clone();
                        let bdl = bdl.clone();
                        let id = id.clone();
                        let mut stok = 0i64;
                        let _ = op.add_StateChanged(
                            &StateChangedEventHandler::create(Box::new(move |s, _| {
                                let Some(op) = s else { return Ok(()) };
                                let mut state = COREWEBVIEW2_DOWNLOAD_STATE::default();
                                let _ = op.State(&mut state);
                                let mut recv: i64 = 0;
                                let mut tot: i64 = 0;
                                let _ = op.BytesReceived(&mut recv);
                                let _ = op.TotalBytesToReceive(&mut tot);
                                let mut can_resume = windows::core::BOOL::default();
                                let _ = op.CanResume(&mut can_resume);
                                let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON::default();
                                let _ = op.InterruptReason(&mut reason);
                                let (st, reason_str) = if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
                                    ("completed", "")
                                } else if state == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
                                    ("in_progress", "")
                                } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED {
                                    ("paused", "Pausado")
                                } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED {
                                    ("cancelled", "Cancelado")
                                } else {
                                    ("interrupted", "Interrompido")
                                };
                                if st == "completed" || st == "cancelled" || (st == "interrupted" && !can_resume.as_bool()) {
                                    bdl.borrow_mut().remove(&id);
                                }
                                let _ = proxy.send_event(Ev::BrowserDl(json!({
                                    "t": "bdl",
                                    "ev": "state",
                                    "id": id,
                                    "state": st,
                                    "received": recv.max(0),
                                    "total": tot.max(0),
                                    "reason": reason_str,
                                    "canResume": can_resume.as_bool(),
                                })));
                                Ok(())
                            })),
                            &mut stok,
                        );
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Filtros cosméticos por site, aplicados no DOMContentLoaded.
        if let Ok(c2) = core.cast::<ICoreWebView2_2>() {
            let engine = self.engine.clone();
            let sh = sh.clone();
            let on = self.shield_on.clone();
            let exc = self.exceptions.clone();
            c2.add_DOMContentLoaded(
                &DOMContentLoadedEventHandler::create(Box::new(move |s, _| {
                    let Some(s) = s else { return Ok(()) };
                    if !on.get() || !sh.shield.get() {
                        return Ok(());
                    }
                    let url = pw(|p| s.Source(p));
                    if exc.borrow().contains(host_of(&url)) {
                        return Ok(());
                    }
                    if let Some(css) = shield::cosmetic_css(&engine, &url) {
                        let js = format!(
                            "(()=>{{const s=document.createElement('style');s.textContent={};(document.head||document.documentElement).appendChild(s)}})()",
                            serde_json::to_string(&css).unwrap_or_default()
                        );
                        s.ExecuteScript(
                            &HSTRING::from(js),
                            &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))),
                        )?;
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }

        // Bloqueio de rede antes do envio.
        let filtered = core
            .cast::<ICoreWebView2_22>()
            .and_then(|c| {
                c.AddWebResourceRequestedFilterWithRequestSourceKinds(
                    windows::core::w!("*"),
                    COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
                    // Só pedidos da própria página: pedidos de service/shared worker chegam a TODAS as abas
                    // com filtro, e cada uma julgaria pelo próprio site (bloqueava o gstatic do Gmail
                    // a partir de outra aba, mesmo com o Gmail liberado).
                    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_DOCUMENT,
                )
            })
            .is_ok();
        if !filtered {
            core.AddWebResourceRequestedFilter(windows::core::w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        }
        {
            let env = self.env.clone();
            let engine = self.engine.clone();
            let sh = sh.clone();
            let on = self.shield_on.clone();
            let exc = self.exceptions.clone();
            let send = send.clone();
            core.add_WebResourceRequested(
                &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    if !on.get() || !sh.shield.get() {
                        return Ok(());
                    }
                    let req = args.Request()?;
                    let url = pw(|p| req.Uri(p));
                    if !url.starts_with("http") && !url.starts_with("ws") {
                        return Ok(());
                    }
                    let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
                    args.ResourceContext(&mut ctx)?;
                    let src = sh.main_url.borrow().clone();
                    if ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT && url == src {
                        return Ok(()); // navegação principal nunca é bloqueada aqui
                    }
                    if exc.borrow().contains(host_of(&src)) {
                        return Ok(());
                    }
                    if shield::should_block(&engine, &url, &src, res_kind(ctx)) {
                        let resp = env.CreateWebResourceResponse(
                            None::<&IStream>,
                            403,
                            windows::core::w!("Blocked by Solas"),
                            windows::core::w!(""),
                        )?;
                        args.SetResponse(&resp)?;
                        sh.blocked.set(sh.blocked.get() + 1);
                        send(TabEv::Blocked);
                    }
                    Ok(())
                })),
                &mut tok,
            )?;
        }
        Ok(())
    }

    // ───── visibilidade ─────

    fn show(&mut self, id: Option<String>) {
        if self.shown != id {
            if let Some(prev) = self.shown.as_ref().and_then(|p| self.tabs.get(p)) {
                prev.wv.set_visible(false);
                prev.wv.set_memory_low(true);
                prev.sh.hidden_at.set(Some(Instant::now()));
            }
        }
        self.shown = id.clone();
        let (l, top, w, h) = self.stage_phys();
        if let Some(t) = id.as_ref().and_then(|i| self.tabs.get(i)) {
            t.sh.hidden_at.set(None);
            resume_tab(t);
            t.wv.set_memory_low(false);
            t.wv.set_bounds(l, top, w, h);
            t.wv.set_visible(true);
            self.comp.set_active_tab(Some(&t.wv));
            if !self.overlay {
                t.wv.focus();
            }
        } else {
            self.comp.set_active_tab(None);
            self.ui.focus();
        }
    }

    // ───── suspensão e economia ─────

    /// Chamado a cada tique: decide o modo economia e suspende abas paradas.
    /// Nunca toca em abas com som (vídeo, podcast, música…).
    fn housekeep(&mut self) {
        use tao::platform::windows::WindowExtWindows;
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
        let wait = Duration::from_secs(if self.eco.is_some() { 3 } else { 30 });
        let minimized = self.window.is_minimized();
        let mut todo = Vec::new();
        for (id, t) in &self.tabs {
            if t.sh.audio.get() || t.sh.suspended.get() {
                continue;
            }
            let shown = !self.in_tray && self.shown.as_deref() == Some(id.as_str());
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
        for id in todo {
            self.try_suspend(&id);
        }
    }

    fn try_suspend(&self, id: &str) {
        let Some(t) = self.tabs.get(id) else { return };
        let Ok(c3) = t.wv.webview().cast::<ICoreWebView2_3>() else { return };
        t.sh.suspended.set(true);
        // Ao dormir, a superfície encolhe para 1 px de altura (mesma largura: o layout
        // e a rolagem da página não mudam) e a GPU libera o quadro.
        let (l, top, w, _) = self.stage_phys();
        t.wv.set_bounds(l, top, w, 1);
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
        let (l, top, w, h) = self.stage_phys();
        if let Some(t) = self.shown_tab() {
            let was = t.sh.suspended.get();
            resume_tab(t);
            t.wv.set_bounds(l, top, w, h);
            t.wv.set_visible(true);
            self.comp.set_active_tab(Some(&t.wv));
            if was {
                let id = self.shown.clone();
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
        if let Some(t) = self.shown_tab() {
            t.wv.set_visible(false);
            t.wv.set_memory_low(true);
            t.sh.hidden_at.set(Some(Instant::now()));
        }
        self.window.set_visible(false);
        self.ui.set_visible(false); // a moldura para de desenhar
        self.emit(json!({"t":"tray","v":true}));
    }

    fn show_main(&mut self) {
        use tao::platform::windows::WindowExtWindows;
        if self.in_tray {
            self.in_tray = false;
            self.ui.set_visible(true);
            self.window.set_visible(true);
            if let Some(t) = self.shown_tab() {
                t.sh.hidden_at.set(None);
                t.wv.set_memory_low(false);
            }
            self.wake_shown();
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
            "dlDir": system::downloads_dir().to_string_lossy()}));
    }

    // ───── janelas auxiliares ─────

    fn sub_webview(&self, win: &Window, page: &str, transparent: bool, ipc: fn(String) -> Ev) -> Option<WebView> {
        let p = self.proxy.clone();
        let st = self.store.clone();
        let size = win.inner_size();
        WebViewBuilder::new()
            .with_environment(self.env.clone())
            .with_custom_protocol("solas".into(), move |_, req: Request<Vec<u8>>| serve(&st, req.uri().path()))
            .with_url(format!("solas://localhost/{page}"))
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
        let img = ok.then(|| format!("__cap/last.png?{}", self.cap_seq));
        self.float_show(
            target,
            "toast",
            json!({"title":title,"sub":sub,"img":img,"open":path,"actions":actions,"sound":if ok {"pop"} else {"error"}}),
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
            .with_inner_size(LogicalSize::new(360.0, 120.0))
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

    fn float_show(&mut self, target: &EventLoopWindowTarget<Ev>, kind: &'static str, mut payload: Value, anchor: Option<(i32, i32)>) {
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
                // a página mediu o card: posiciona e mostra
                let Some(f) = self.float.as_ref() else { return };
                // escala do monitor onde o card vai aparecer (não a do monitor onde a janela estava)
                let (px, py) = self.float_anchor.unwrap_or_else(system::cursor_pos);
                let sf = system::scale_at(px, py);
                let w = (v["w"].as_f64().unwrap_or(340.0) * sf).ceil() as i32;
                let h = (v["h"].as_f64().unwrap_or(100.0) * sf).ceil() as i32;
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
                system::place_topmost(f.hwnd(), x, y, w, h, true, menu);
                self.float_rect = (x, y, w, h);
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
                    "dlclip" => self.dl_clip(),
                    "open" => system::open_path(&s("arg")),
                    "reveal" => system::reveal(&s("arg")),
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
            for c in self.ui.cookies_for_url(o) {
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
                    let ts = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0);
                    let seq = self.bdl_seq.get() + 1;
                    self.bdl_seq.set(seq);
                    self.emit(json!({
                        "t": "bdl",
                        "ev": "done",
                        "id": format!("vdl_{ts}_{seq}"),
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
                system::place_topmost(m.hwnd(), r.0, r.1, r.2, r.3, true, false);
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

    fn ipc(&mut self, msg: &str, cf: &mut ControlFlow) {
        let Ok(v) = serde_json::from_str::<Value>(msg) else { return };
        let t = v["t"].as_str().unwrap_or("");
        let id = v["id"].as_str().unwrap_or("").to_string();
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        if !matches!(t, "close" | "mute" | "save") {
            if let Some(tab) = self.tabs.get(&id) {
                resume_tab(tab);
                if self.shown.as_deref() != Some(id.as_str()) {
                    tab.sh.hidden_at.set(Some(Instant::now()));
                }
            }
        }
        match t {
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
                    self.show(None);
                    return;
                }
                if !self.tabs.contains_key(&id) {
                    let url = s("url");
                    if url.is_empty() {
                        self.show(None);
                        return;
                    }
                    if self.build_tab(&id, Some(&url), false).is_err() {
                        return;
                    }
                }
                self.show(Some(id));
            }
            "nav" => {
                let url = s("url");
                if let Some(t) = self.tabs.get(&id) {
                    t.wv.load_url(&url);
                    if self.shown.as_deref() == Some(&id) && !self.overlay {
                        t.wv.focus();
                    }
                } else if self.build_tab(&id, Some(&url), false).is_ok() && v["show"].as_bool().unwrap_or(true) {
                    self.show(Some(id));
                }
            }
            "close" => {
                if self.shown.as_deref() == Some(&id) {
                    self.shown = None;
                    self.comp.set_active_tab(None);
                }
                self.tabs.remove(&id); // drop fecha o controlador e libera o processo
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
                    unsafe {
                        if let Ok(c8) = tab.wv.webview().cast::<ICoreWebView2_8>() {
                            let _ = c8.SetIsMuted(v["v"].as_bool().unwrap_or(false));
                        }
                    }
                }
            }
            "zoom" => {
                if let Some(tab) = self.tabs.get(&id) {
                    unsafe {
                        let _ = tab.wv.controller().SetZoomFactor(v["v"].as_f64().unwrap_or(1.0));
                    }
                }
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
                if self.engine.read().map(|e| e.is_some()).unwrap_or(false) {
                    self.emit(json!({"t":"shieldReady","updated":false}));
                }
            }
            "shield" => {
                if let Some(tab) = self.tabs.get(&id) {
                    tab.sh.shield.set(v["on"].as_bool().unwrap_or(true));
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
            "shieldGlobal" => self.shield_on.set(v["on"].as_bool().unwrap_or(true)),
            "exceptions" => {
                let set = v["v"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    .unwrap_or_default();
                *self.exceptions.borrow_mut() = set;
            }
            "save" => {
                let key = s("key");
                if SAVE_KEYS.contains(&key.as_str()) {
                    let path = self.dirs.data.join(format!("{key}.json"));
                    let data = v["data"].to_string();
                    // Escrita atômica, fora da thread da interface.
                    std::thread::spawn(move || {
                        let tmp = path.with_extension("tmp");
                        if std::fs::write(&tmp, data).is_ok() {
                            let _ = std::fs::rename(&tmp, &path);
                        }
                    });
                }
            }
            "mem" => self.report_memory(),
            "pwSettings" => {
                self.pw_offer = v["offer"].as_bool().unwrap_or(true);
                self.pw_fill = v["fill"].as_bool().unwrap_or(true);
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
                // a = "save" | "never" | "dismiss"
                if let Some((origin, url, user, pass)) = self.pw_pending.remove(&s("tab")) {
                    if let Ok(mut vl) = self.vault.lock() {
                        match s("a").as_str() {
                            "save" => {
                                vl.upsert(&origin, &url, &user, &pass, "Solas");
                                vl.save();
                            }
                            "never" => {
                                vl.set_never(&origin, true);
                                vl.save();
                            }
                            _ => {}
                        }
                    }
                }
            }
            "browsersScan" => {
                let p = self.proxy.clone();
                std::thread::spawn(move || {
                    let _ = p.send_event(Ev::Pw(passwords::scan()));
                });
            }
            "browserImport" => {
                let (p, vault, key) = (self.proxy.clone(), self.vault.clone(), s("key"));
                let (b, hi, pa) = (v["bookmarks"].as_bool().unwrap_or(false), v["history"].as_bool().unwrap_or(false), v["passwords"].as_bool().unwrap_or(false));
                std::thread::spawn(move || {
                    let _ = p.send_event(Ev::Pw(passwords::import(&vault, &key, b, hi, pa)));
                });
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
                "close" if self.bg_run && !v["quit"].as_bool().unwrap_or(false) => {
                    self.hide_to_tray();
                    if v["hint"].as_bool().unwrap_or(false) {
                        let _ = self.proxy.send_event(Ev::Toast(
                            json!({"title":"O Solas continua na bandeja","sub":"Abas tocando seguem tocando. Para sair, use o ícone da bandeja → Sair.","icon":"tray","ms":6500}).to_string(),
                        ));
                    }
                }
                "close" | "quit" => {
                    self.discord.shutdown();
                    self.whatsapp.shutdown();
                    self.ai.shutdown();
                    self.comp.set_active_tab(None);
                    self.tabs.clear();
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
            "dlFolder" => system::open_path(&system::downloads_dir().to_string_lossy()),
            "bdlPause" => {
                if let Some(op) = self.bdl.borrow().get(&s("id")) {
                    unsafe { let _ = op.Pause(); }
                }
            }
            "bdlResume" => {
                if let Some(op) = self.bdl.borrow().get(&s("id")) {
                    unsafe { let _ = op.Resume(); }
                }
            }
            "bdlCancel" => {
                if let Some(op) = self.bdl.borrow().get(&s("id")) {
                    unsafe { let _ = op.Cancel(); }
                }
            }
            "bdlCheckFiles" => {
                let items: Vec<(String, String)> = v["items"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| Some((x["id"].as_str()?.to_string(), x["path"].as_str()?.to_string())))
                            .collect()
                    })
                    .unwrap_or_default();
                let proxy = self.proxy.clone();
                std::thread::spawn(move || {
                    let mut map = serde_json::Map::new();
                    for (id, path) in items {
                        let exists = !path.is_empty() && std::path::Path::new(&path).exists();
                        map.insert(id, Value::Bool(exists));
                    }
                    let _ = proxy.send_event(Ev::BrowserDl(json!({ "t": "bdl", "ev": "exists", "map": map })));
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
                if !title.is_empty() {
                    let _ = self.proxy.send_event(Ev::Toast(
                        json!({"title": title, "sub": sub, "icon": "tray", "sound": "", "ms": 4800}).to_string(),
                    ));
                }
            }
            "whatsapp" => self.whatsapp.handle(&v),
            "ai" if v["op"] == "ifoodFromBrowser" => {
                let mut cookies = serde_json::Map::new();
                for u in ["https://www.ifood.com.br/", "https://ifood.com.br/"] {
                    for c in self.ui.cookies_for_url(u) {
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
                    for c in self.ui.cookies_for_url(u) {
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
            "whatsappNotify" => {
                let title = s("title");
                let sub = s("sub");
                if !title.is_empty() {
                    let _ = self.proxy.send_event(Ev::Toast(
                        json!({"title": title, "sub": sub, "icon": "tray", "sound": "pop", "ms": 4800}).to_string(),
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
        let p = self.proxy.clone();
        let _ = p; // medição feita no JS via contagem de processos não é confiável
        unsafe {
            let env = self.env.clone();
            let proxy = self.proxy.clone();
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
                            pids.push((pid as u32, kind.0));
                        }
                    }
                    std::thread::spawn(move || {
                        let mut total = 0u64;
                        let mut rows = Vec::new();
                        let me = std::process::id();
                        for (pid, kind) in pids.iter().copied().chain(std::iter::once((me, -1))) {
                            let b = private_bytes(pid);
                            total += b;
                            rows.push(json!({"pid":pid,"kind":kind,"bytes":b}));
                        }
                        let _ = proxy.send_event(Ev::Ipc(
                            json!({"t":"__mem","total":total,"rows":rows}).to_string(),
                        ));
                    });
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
        "app.js" => include_bytes!("../ui/app.js"),
        "kit.css" => include_bytes!("../ui/kit.css"),
        "glow.css" => include_bytes!("../ui/glow.css"),
        "kit.js" => include_bytes!("../ui/kit.js"),
        "discord.css" => include_bytes!("../ui/discord.css"),
        "discord-extra.js" => include_bytes!("../ui/discord-extra.js"),
        "discord.js" => include_bytes!("../ui/discord.js"),
        "whatsapp.css" => include_bytes!("../ui/whatsapp.css"),
        "whatsapp.js" => include_bytes!("../ui/whatsapp.js"),
        "ai.css" => include_bytes!("../ui/ai.css"),
        "brand-logos.js" => include_bytes!("../ui/brand-logos.js"),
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
        "lens.html" => include_bytes!("../ui/lens.html"),
        "lens.css" => include_bytes!("../ui/lens.css"),
        "lens.js" => include_bytes!("../ui/lens.js"),
        "media.css" => include_bytes!("../ui/media.css"),
        "media.js" => include_bytes!("../ui/media.js"),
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

// ───────────────────────────── main ─────────────────────────────

fn main() {
    // Modo servidor MCP sob demanda (usado por Claude Code / Codex sem abrir janela nem mutex de instância única).
    {
        let mut args = std::env::args().skip(1);
        let first = args.next();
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
            while let Some(a) = args.next() {
                if a == "--agent" {
                    agent_id = args.next();
                }
            }
            ai::mcp::run_mcp_hub_stdio(&dir, agent_id.as_deref());
            return;
        }
    }

    // Uma só cópia: a segunda só pede para a primeira aparecer e sai.
    let Some(show_ev) = system::single_instance() else { return };
    let start_in_tray = std::env::args().any(|a| a == "--tray");
    let dirs = Rc::new(Dirs::new());
    let settings = dirs.read("settings");

    let event_loop = EventLoopBuilder::<Ev>::with_user_event().build();
    // Remove o Raw Input de teclado/mouse que o tao registra por padrão (RIDEV_REMOVE).
    // Sem isto, o Windows 11 silencia o gancho WH_KEYBOARD_LL enquanto o Solas está em foco.
    event_loop.set_device_event_filter(DeviceEventFilter::Always);
    let proxy = event_loop.create_proxy();
    let proxy_tick = proxy.clone();

    let window = Rc::new(
        WindowBuilder::new()
            .with_title("Solas")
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
    let dark = match settings["theme"].as_str().unwrap_or("auto") {
        "light" => false,
        "dark" => true,
        _ => !matches!(window.theme(), tao::window::Theme::Light),
    };
    let material = settings["material"].as_str().unwrap_or("acrylic").to_string();
    let glass = apply_material(&window, &material, dark);

    // Argumentos do motor: menos serviços em segundo plano e processos por site.
    let mut args = String::from(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,msEdgeShoppingAssistant \
         --disable-background-networking --disable-component-update --disable-domain-reliability \
         --no-pings --process-per-site",
    );
    if settings["ultraLight"].as_bool().unwrap_or(false) {
        args.push_str(" --renderer-process-limit=3 --enable-low-end-device-mode");
    }

    let discord = {
        let p = Mutex::new(proxy.clone());
        discord::DiscordClient::new(&dirs.data, system::downloads_dir(), move |ev| {
            if let Ok(p) = p.lock() {
                let _ = p.send_event(Ev::Discord(ev));
            }
        })
    };

    let whatsapp = {
        let p = Mutex::new(proxy.clone());
        whatsapp::WhatsappClient::new(&dirs.data, system::downloads_dir(), move |ev| {
            if let Ok(p) = p.lock() {
                let _ = p.send_event(Ev::Whatsapp(ev));
            }
        })
    };

    {
        let p = Arc::new(Mutex::new(proxy.clone()));
        webfetch::start(dirs.data.join("ai"), move |r| {
            if let Ok(p) = p.lock() {
                let _ = p.send_event(Ev::WebFetch(r));
            }
        });
    }

    let ai = {
        let p = Mutex::new(proxy.clone());
        ai::AiClient::new(&dirs.data, move |ev| {
            if let Ok(p) = p.lock() {
                let _ = p.send_event(Ev::Ai(ev));
            }
        })
    };

    let boot = json!({
        "session": dirs.read("session"),
        "history": dirs.read("history"),
        "bookmarks": dirs.read("bookmarks"),
        "downloads": dirs.read("downloads"),
        "settings": settings,
        "dark": dark,
        "glass": glass,
        "material": material,
        "version": env!("CARGO_PKG_VERSION"),
        "autostart": system::autostart_get(),
        "dcSaved": discord.has_saved_session(),
        "waSaved": whatsapp.has_saved_session(),
        "aiHasAccounts": ai.has_accounts(),
    });

    let comp = {
        use tao::platform::windows::WindowExtWindows;
        Rc::new(comp::CompHost::new(window.hwnd() as isize, window.scale_factor()).expect("composição visual"))
    };
    comp.set_ai_file_drop_handler(ai.native_file_drop_handler());
    let env = comp::create_environment(&dirs.web, &args).expect("ambiente WebView2");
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

    let engine = shield::new_shared();
    {
        let p = proxy.clone();
        shield::start(dirs.shield.clone(), engine.clone(), move |updated| {
            let _ = p.send_event(Ev::ShieldReady(updated));
        });
    }

    // Núcleo residente: bandeja, atalhos globais e pedidos de outra instância.
    {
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
            .and_then(|icon| TrayIconBuilder::new().with_tooltip("Solas").with_icon(icon).build().ok())
    };
    let hotkeys = global_hotkey::GlobalHotKeyManager::new().ok();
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
    let hk_prt = {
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

    // Links de vídeo copiados em qualquer lugar do Windows
    {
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
    let app_rc: Rc<RefCell<Option<App>>> = Rc::new(RefCell::new(None));
    *app_rc.borrow_mut() = Some(App {
        me: Rc::downgrade(&app_rc),
        window: window.clone(),
        comp,
        ui,
        env,
        tabs: HashMap::new(),
        shown: None,
        insets: [52.0, 88.0, 8.0, 8.0],
        overlay: false,
        fullscreen: false,
        proxy,
        dirs,
        engine,
        shield_on: Rc::new(Cell::new(settings["shield"].as_bool().unwrap_or(true))),
        exceptions: Rc::new(RefCell::new(HashSet::new())),
        blocked_dirty: false,
        last_flush: Instant::now(),
        popup_seq: 0,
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
        float_rect: (0, 0, 0, 0),
        picker_lsz: (0.0, 0.0),
        lens: None,
        lens_lsz: (0.0, 0.0),
        dl: HashMap::new(),
        dl_seq: 0,
        dl_on: settings["dlWatch"].as_bool().unwrap_or(true),
        dl_fx: settings["dlFx"].as_bool().unwrap_or(true),
        dl_q: settings["dlQ"].as_u64().unwrap_or(1080),
        dl_skip_setup: false,
        dl_recent: Vec::new(),
        bdl: Rc::new(RefCell::new(HashMap::new())),
        bdl_seq: Rc::new(Cell::new(0)),
        discord,
        whatsapp,
        ai,
        vault: Arc::new(Mutex::new(passwords::Vault::load(&Dirs::new().data))),
        pw_pending: HashMap::new(),
        pw_offer: settings["pwOffer"].as_bool().unwrap_or(true),
        pw_fill: settings["pwFill"].as_bool().unwrap_or(true),
        wf: webfetch::SITES.iter().map(|_| WfSite::default()).collect(),
    });
    if let Some(app) = app_rc.borrow_mut().as_mut() {
        app.sync_hotkeys();
        if settings["dcKeybinds"].is_array() {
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
            }
            Event::WindowEvent { window_id, event, .. } if window_id != app.window.id() => {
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
                        app.discord.shutdown();
                        app.whatsapp.shutdown();
                        app.ai.shutdown();
                        app.comp.set_active_tab(None);
                        app.tabs.clear();
                        *cf = ControlFlow::Exit;
                    } else {
                        app.closing = true;
                        app.emit(json!({"t":"requestClose"}));
                    }
                }
                WindowEvent::Focused(f) => {
                    if f {
                        app.wake_shown();
                    }
                    app.emit(json!({"t":"focus","v":f}));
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
                Ev::ShowMain => app.show_main(),
                Ev::WebFetch(r) => app.web_fetch(r),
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
                Ev::MenuOutside => app.menu_close(),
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
                        if system::is_visible(s.hwnd()) {
                            let _ = s.wv.set_bounds(Rect {
                                position: tao::dpi::PhysicalPosition::new(0, 0).into(),
                                size: tao::dpi::PhysicalSize::new(w as u32, h as u32).into(),
                            });
                            system::place_topmost(s.hwnd(), x, y, w, h, false, false);
                        }
                    }
                }
                Ev::ForceQuit => {
                    app.discord.shutdown();
                    app.whatsapp.shutdown();
                    app.ai.shutdown();
                    eyedrop::stop();
                    for j in app.dl.values() {
                        let pid = j.pid.load(Ordering::Relaxed);
                        if pid != 0 {
                            system::kill_tree(pid);
                        }
                    }
                    app.comp.set_active_tab(None);
                    app.tabs.clear();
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
                Ev::Whatsapp(v) => app.emit(v),
                Ev::Ai(v) => app.emit(v),
                Ev::Pw(v) => app.emit(v),
                Ev::BrowserDl(v) => app.emit(v),
                Ev::Suspended(id, ok) => {
                    if let Some(t) = app.tabs.get(&id) {
                        if ok {
                            app.emit(json!({"t":"suspended","id":id,"v":true}));
                        } else {
                            // não deu (ex.: algo ativo na página): tenta de novo mais tarde
                            t.sh.suspended.set(false);
                            if app.shown.as_deref() != Some(id.as_str()) {
                                t.sh.hidden_at.set(Some(Instant::now()));
                            }
                        }
                    }
                }
                Ev::ShieldReady(updated) => app.emit(json!({"t":"shieldReady","updated":updated})),
                Ev::OpenUrl(url, opener) => app.emit(json!({"t":"openUrl","url":url,"opener":opener})),
                Ev::Tab(id, e) => {
                    if !app.tabs.contains_key(&id) {
                        return;
                    }
                    let msg = match e {
                        TabEv::Title(v) => json!({"t":"title","id":id,"v":v}),
                        TabEv::Url(v) => json!({"t":"url","id":id,"v":v}),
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
                            if !v && app.shown.as_deref() != Some(id.as_str()) {
                                t.sh.hidden_at.set(Some(Instant::now()));
                            }
                            json!({"t":"audio","id":id,"v":v})
                        }
                        TabEv::Fullscreen(v) => {
                            app.set_fullscreen(v);
                            return;
                        }
                        TabEv::Crashed(k) => {
                            if app.shown.as_deref() == Some(&id) {
                                app.tabs[&id].wv.set_visible(false);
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
                        TabEv::Zoom(z) => json!({"t":"zoom","id":id,"v":z}),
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
            drop(g);
            app_rc.borrow_mut().take();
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

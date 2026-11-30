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

mod power;
mod shield;

use base64::Engine as _;
use serde_json::{json, Value};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};
use tao::dpi::{LogicalPosition, LogicalSize};
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::windows::WindowBuilderExtWindows;
use tao::window::{Fullscreen, ResizeDirection, Window, WindowBuilder};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{Interface, HSTRING, PWSTR};
use windows::Win32::System::Com::{IStream, STATFLAG_NONAME, STATSTG, STREAM_SEEK_SET};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::Shell::SHCreateMemStream;
use wry::http::{Request, Response};
use wry::{
    MemoryUsageLevel, NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder,
    WebViewBuilderExtWindows, WebViewExtWindows,
};

// ───────────────────────────── eventos ─────────────────────────────

#[derive(Debug)]
enum Ev {
    Ipc(String),
    Tab(String, TabEv),
    Snapshot(u64, Option<String>),
    ShieldReady(bool),
    OpenUrl(String, Option<String>),
    Tick,
    Suspended(String, bool),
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

const SAVE_KEYS: &[&str] = &["session", "history", "bookmarks", "settings"];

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
    wv: WebView,
    sh: Rc<TabShared>,
}

struct App {
    me: Weak<RefCell<Option<App>>>,
    window: Rc<Window>,
    ui: WebView,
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
    snap_seq: u64,
    popup_seq: u32,
    closing: bool,
    /// suspender abas escondidas há 30 s (nunca as que tocam som)
    suspend_bg: bool,
    /// economia automática quando o PC está ocupado (jogo, tela cheia, memória)
    auto_eco: bool,
    eco: Option<&'static str>,
    eco_clear: u8,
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
        "ctrl+9", "ctrl+shift+m", "ctrl+shift+s", "alt+1", "alt+2", "alt+3", "alt+4",
        "alt+5", "alt+6", "alt+7", "alt+8", "alt+9",
    ];
    HANDLED.contains(&combo.as_str()).then_some(combo)
}

/// Atalhos que abrem algo na moldura: o foco do teclado precisa ir para a UI.
fn accel_wants_ui(k: &str) -> bool {
    matches!(
        k,
        "ctrl+t" | "ctrl+l" | "ctrl+k" | "ctrl+e" | "ctrl+tab" | "ctrl+shift+tab" | "ctrl+f"
            | "ctrl+h" | "ctrl+," | "f6" | "ctrl+shift+s"
    )
}

unsafe fn read_stream(s: &IStream) -> Option<Vec<u8>> {
    let mut stat = STATSTG::default();
    s.Stat(&mut stat, STATFLAG_NONAME).ok()?;
    let n = stat.cbSize as usize;
    s.Seek(0, STREAM_SEEK_SET, None).ok()?;
    let mut buf = vec![0u8; n];
    let mut read = 0u32;
    s.Read(buf.as_mut_ptr() as *mut _, n as u32, Some(&mut read)).ok().ok()?;
    buf.truncate(read as usize);
    Some(buf)
}

fn pw(f: impl FnOnce(&mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut p = PWSTR::null();
    if f(&mut p).is_ok() {
        take_pwstr(p)
    } else {
        String::new()
    }
}

impl App {
    fn emit(&self, v: Value) {
        let _ = self.ui.evaluate_script(&format!("window.solas&&solas.recv({v})"));
    }

    fn content_rect(&self) -> Rect {
        let sf = self.window.scale_factor();
        let size = self.window.inner_size().to_logical::<f64>(sf);
        let (x, y, w, h) = if self.fullscreen {
            (0.0, 0.0, size.width, size.height)
        } else {
            let [l, t, r, b] = self.insets;
            (l, t, (size.width - l - r).max(1.0), (size.height - t - b).max(1.0))
        };
        Rect { position: LogicalPosition::new(x, y).into(), size: LogicalSize::new(w, h).into() }
    }

    /// Retângulo de uma aba dormindo: mesma posição e largura, 1 px de altura.
    fn sleep_rect(&self) -> Rect {
        let sf = self.window.scale_factor();
        let size = self.window.inner_size().to_logical::<f64>(sf);
        let [l, t, r, _] = self.insets;
        Rect { position: LogicalPosition::new(l, t).into(), size: LogicalSize::new((size.width - l - r).max(1.0), 1.0).into() }
    }

    fn full_rect(&self) -> Rect {
        let size = self.window.inner_size();
        Rect {
            position: tao::dpi::PhysicalPosition::new(0, 0).into(),
            size: tao::dpi::PhysicalSize::new(size.width, size.height).into(),
        }
    }

    fn relayout(&self) {
        let _ = self.ui.set_bounds(self.full_rect());
        if let Some(t) = self.shown.as_ref().and_then(|id| self.tabs.get(id)) {
            let _ = t.wv.set_bounds(self.content_rect());
        }
    }

    fn emit_win(&self) {
        self.emit(json!({"t":"win","max":self.window.is_maximized(),"fs":self.fullscreen}));
    }

    // ───── criação de abas ─────

    fn build_tab(&mut self, id: &str, url: Option<&str>, visible: bool) -> wry::Result<()> {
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

        let mut b = WebViewBuilder::new()
            .with_environment(self.env.clone())
            .with_bounds(self.content_rect())
            .with_visible(visible)
            .with_devtools(true)
            .with_hotkeys_zoom(true)
            .with_browser_accelerator_keys(true)
            .with_document_title_changed_handler({
                let send = send.clone();
                move |t| send(TabEv::Title(t))
            })
            .with_on_page_load_handler({
                let send = send.clone();
                move |e, _| send(TabEv::Loading(matches!(e, PageLoadEvent::Started)))
            })
            .with_navigation_handler({
                let sh = sh.clone();
                let send = send.clone();
                move |url| {
                    *sh.main_url.borrow_mut() = url;
                    sh.blocked.set(0);
                    send(TabEv::Blocked);
                    true
                }
            })
            .with_new_window_req_handler({
                let me = self.me.clone();
                let p = p.clone();
                let opener = tid.clone();
                move |uri, _features| {
                    // Cria a nova aba de forma síncrona para preservar window.opener
                    // (logins via popup, OAuth etc.).
                    if let Some(rc) = me.upgrade() {
                        if let Ok(mut g) = rc.try_borrow_mut() {
                            if let Some(app) = g.as_mut() {
                                app.popup_seq += 1;
                                let nid = format!("p{}", app.popup_seq);
                                if app.build_tab(&nid, None, false).is_ok() {
                                    let wv = app.tabs[&nid].wv.webview();
                                    app.emit(json!({"t":"popup","id":nid,"url":uri,"opener":opener}));
                                    return NewWindowResponse::Create { webview: wv };
                                }
                            }
                        }
                    }
                    let _ = p.send_event(Ev::OpenUrl(uri, Some(opener.clone())));
                    NewWindowResponse::Deny
                }
            });
        if let Some(u) = url {
            b = b.with_url(u);
        }
        let wv = b.build_as_child(&*self.window)?;

        unsafe {
            let _ = self.hook_tab(&wv, &sh, &send);
        }
        if !visible {
            let _ = wv.set_memory_usage_level(MemoryUsageLevel::Low);
        }
        self.tabs.insert(tid, Tab { wv, sh });
        Ok(())
    }

    unsafe fn hook_tab(
        &self,
        wv: &WebView,
        sh: &Rc<TabShared>,
        send: &(impl Fn(TabEv) + Clone + 'static),
    ) -> windows::core::Result<()> {
        let core = wv.webview();
        let ctrl = wv.controller();
        let mut tok = 0i64;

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
                    COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL,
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
                let _ = prev.wv.set_visible(false);
                let _ = prev.wv.set_memory_usage_level(MemoryUsageLevel::Low);
                prev.sh.hidden_at.set(Some(Instant::now()));
            }
        }
        self.shown = id.clone();
        if let Some(t) = id.as_ref().and_then(|i| self.tabs.get(i)) {
            t.sh.hidden_at.set(None);
            resume_tab(t);
            let _ = t.wv.set_memory_usage_level(MemoryUsageLevel::Normal);
            let _ = t.wv.set_bounds(self.content_rect());
            if !self.overlay {
                let _ = t.wv.set_visible(true);
                let _ = t.wv.focus();
            }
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
            let shown = self.shown.as_deref() == Some(id.as_str());
            if shown {
                // a aba da frente só dorme em economia com a janela minimizada
                if !(self.eco.is_some() && minimized && !self.fullscreen) {
                    continue;
                }
                let _ = t.wv.set_visible(false);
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
        // Abas escondidas guardam o último quadro em tamanho cheio na GPU (troca
        // instantânea). Ao dormir, a superfície encolhe para 1 px de altura (mesma
        // largura: o layout e a rolagem da página não mudam) e a GPU libera o quadro.
        // show() devolve o tamanho certo antes de exibir.
        let _ = t.wv.set_bounds(self.sleep_rect());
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
        if let Some(t) = self.shown_tab() {
            let was = t.sh.suspended.get();
            resume_tab(t);
            let _ = t.wv.set_bounds(self.content_rect());
            if !self.overlay {
                let _ = t.wv.set_visible(true);
            }
            if was {
                let id = self.shown.clone();
                self.emit(json!({"t":"suspended","id":id,"v":false}));
            }
        }
    }

    fn shown_tab(&self) -> Option<&Tab> {
        self.shown.as_ref().and_then(|i| self.tabs.get(i))
    }

    fn set_overlay(&mut self, on: bool) {
        self.overlay = on;
        self.snap_seq += 1;
        if on {
            let _ = self.ui.focus();
            let seq = self.snap_seq;
            let Some(t) = self.shown_tab() else {
                self.emit(json!({"t":"snapshot","seq":seq,"data":null}));
                return;
            };
            let p = self.proxy.clone();
            let core = t.wv.webview();
            let ok = unsafe {
                (|| -> windows::core::Result<()> {
                    let stream = SHCreateMemStream(None).ok_or(windows::core::Error::from_thread())?;
                    let s2 = stream.clone();
                    core.CapturePreview(
                        COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG,
                        &stream,
                        &CapturePreviewCompletedHandler::create(Box::new(move |res| {
                            let data = res.ok().and_then(|_| read_stream(&s2)).map(|b| {
                                format!(
                                    "data:image/jpeg;base64,{}",
                                    base64::engine::general_purpose::STANDARD.encode(b)
                                )
                            });
                            let _ = p.send_event(Ev::Snapshot(seq, data));
                            Ok(())
                        })),
                    )
                })()
            };
            if ok.is_err() {
                self.emit(json!({"t":"snapshot","seq":seq,"data":null}));
            }
        } else if let Some(t) = self.shown_tab() {
            let _ = t.wv.set_visible(true);
            let _ = t.wv.focus();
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
                self.insets = [g("l"), g("t"), g("r"), g("b")];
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
                    let _ = t.wv.load_url(&url);
                    if self.shown.as_deref() == Some(&id) && !self.overlay {
                        let _ = t.wv.focus();
                    }
                } else if self.build_tab(&id, Some(&url), false).is_ok() && v["show"].as_bool().unwrap_or(true) {
                    self.show(Some(id));
                }
            }
            "close" => {
                if self.shown.as_deref() == Some(&id) {
                    self.shown = None;
                }
                self.tabs.remove(&id); // drop fecha o controlador e libera o processo
            }
            "back" | "fwd" | "reload" | "stop" | "devtools" | "print" => {
                if let Some(tab) = self.tabs.get(&id) {
                    let _ = match t {
                        "back" => tab.wv.go_back(),
                        "fwd" => tab.wv.go_forward(),
                        "reload" => tab.wv.reload(),
                        "devtools" => {
                            tab.wv.open_devtools();
                            Ok(())
                        }
                        "print" => tab.wv.print(),
                        _ => unsafe { tab.wv.webview().Stop().map_err(Into::into) },
                    };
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
            "overlay" => self.set_overlay(v["on"].as_bool().unwrap_or(false)),
            "snapReady" => {
                // A UI já pintou o quadro congelado: agora dá para esconder a página.
                if self.overlay && v["seq"].as_u64().map_or(true, |q| q == self.snap_seq) {
                    if let Some(t) = self.shown_tab() {
                        let _ = t.wv.set_visible(false);
                    }
                }
            }
            "focusPage" => {
                if let Some(t) = self.shown_tab() {
                    let _ = t.wv.focus();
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
                "close" => {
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
    let _ = window_vibrancy::clear_acrylic(window);
    let _ = window_vibrancy::clear_mica(window);
    // Diz ao DWM se a janela é escura: o Acrylic/Mica seguem esse tom.
    {
        use tao::platform::windows::WindowExtWindows;
        use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
        let on: i32 = dark as i32;
        unsafe {
            let _ = DwmSetWindowAttribute(
                windows::Win32::Foundation::HWND(window.hwnd() as _),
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
            use tao::platform::windows::WindowExtWindows;
            // Tinta ABGR: grafite esverdeado (escuro) ou névoa clara.
            let tint: u32 = if dark { 0x84141414 } else { 0x8CF3F3F3 };
            accent_acrylic(window.hwnd() as isize, tint)
                || window_vibrancy::apply_mica(window, Some(dark)).is_ok()
        }
    }
}

/// Acrylic "blur-behind" do compositor: desfoca as janelas atrás de verdade,
/// continua ativo sem foco e aceita a nossa tinta.
fn accent_acrylic(hwnd: isize, abgr: u32) -> bool {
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
        // 4 = ACCENT_ENABLE_ACRYLICBLURBEHIND; flag 2 = usar nossa cor.
        let mut p = AccentPolicy { state: 4, flags: 2, color: abgr, anim: 0 };
        let mut d = WinCompAttrData {
            attrib: 19, // WCA_ACCENT_POLICY
            data: &mut p as *mut _ as *mut _,
            size: std::mem::size_of::<AccentPolicy>(),
        };
        f(hwnd, &mut d) != 0
    }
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
        "app.js" => include_bytes!("../ui/app.js"),
        "kit.css" => include_bytes!("../ui/kit.css"),
        "glow.css" => include_bytes!("../ui/glow.css"),
        "kit.js" => include_bytes!("../ui/kit.js"),
        "ascii.js" => include_bytes!("../ui/ascii.js"),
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
        _ => return None,
    };
    Some((Cow::Borrowed(b), mime))
}

// ───────────────────────────── main ─────────────────────────────

fn main() {
    let dirs = Rc::new(Dirs::new());
    let settings = dirs.read("settings");

    let event_loop = EventLoopBuilder::<Ev>::with_user_event().build();
    let proxy = event_loop.create_proxy();
    let proxy_tick = proxy.clone();

    let window = Rc::new(
        WindowBuilder::new()
            .with_title("Solas")
            .with_decorations(false)
            .with_transparent(true)
            .with_undecorated_shadow(true)
            .with_no_redirection_bitmap(true)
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

    let boot = json!({
        "session": dirs.read("session"),
        "history": dirs.read("history"),
        "bookmarks": dirs.read("bookmarks"),
        "settings": settings,
        "dark": dark,
        "glass": glass,
        "material": material,
        "version": env!("CARGO_PKG_VERSION"),
    });

    let mut ctx = WebContext::new(Some(dirs.web.clone()));
    let ui = {
        let p = proxy.clone();
        WebViewBuilder::new_with_web_context(&mut ctx)
            .with_custom_protocol("solas".into(), |_, req: Request<Vec<u8>>| {
                match asset(req.uri().path()) {
                    Some((body, mime)) => Response::builder()
                        .header("Content-Type", mime)
                        .header("Cache-Control", "no-store")
                        .body(body)
                        .unwrap(),
                    None => Response::builder().status(404).body(Cow::Borrowed(&b""[..])).unwrap(),
                }
            })
            .with_url("solas://localhost/index.html")
            .with_transparent(true)
            .with_initialization_script(format!("window.__SOLAS_BOOT={boot};"))
            .with_ipc_handler(move |req: Request<String>| {
                let _ = p.send_event(Ev::Ipc(req.into_body()));
            })
            .with_bounds(Rect {
                position: LogicalPosition::new(0.0, 0.0).into(),
                size: window.inner_size().into(),
            })
            .with_devtools(cfg!(debug_assertions))
            .with_hotkeys_zoom(false)
            .with_browser_accelerator_keys(false)
            .with_default_context_menus(cfg!(debug_assertions))
            .with_additional_browser_args(args)
            .build_as_child(&*window)
            .expect("webview da interface")
    };
    let env = ui.environment();

    let engine = shield::new_shared();
    {
        let p = proxy.clone();
        shield::start(dirs.shield.clone(), engine.clone(), move |updated| {
            let _ = p.send_event(Ev::ShieldReady(updated));
        });
    }

    let app_rc: Rc<RefCell<Option<App>>> = Rc::new(RefCell::new(None));
    *app_rc.borrow_mut() = Some(App {
        me: Rc::downgrade(&app_rc),
        window: window.clone(),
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
        snap_seq: 0,
        popup_seq: 0,
        closing: false,
        suspend_bg: settings["suspendBg"].as_bool().unwrap_or(true),
        auto_eco: settings["autoEco"].as_bool().unwrap_or(true),
        eco: None,
        eco_clear: 0,
    });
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
    window.set_visible(true);

    event_loop.run(move |event, _, cf| {
        *cf = ControlFlow::Wait;
        let mut g = app_rc.borrow_mut();
        let Some(app) = g.as_mut() else { return };
        match event {
            Event::NewEvents(StartCause::Init) => app.relayout(),
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                    app.relayout();
                    app.emit_win();
                }
                WindowEvent::CloseRequested => {
                    if app.closing {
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
                Ev::Snapshot(seq, data) => {
                    if seq == app.snap_seq && app.overlay {
                        app.emit(json!({"t":"snapshot","seq":seq,"data":data}));
                    }
                }
                Ev::Tick => app.housekeep(),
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
                                "back":wv.can_go_back().unwrap_or(false),
                                "fwd":wv.can_go_forward().unwrap_or(false)})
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
                                let _ = app.tabs[&id].wv.set_visible(false);
                            }
                            json!({"t":"crashed","id":id,"kind":k})
                        }
                        TabEv::Blocked => {
                            app.blocked_dirty = true;
                            return;
                        }
                        TabEv::Accel(k) => {
                            if accel_wants_ui(&k) {
                                let _ = app.ui.focus();
                            }
                            json!({"t":"accel","k":k})
                        }
                        TabEv::CloseReq => json!({"t":"closeReq","id":id}),
                        TabEv::NavDone(ok, st) => json!({"t":"navdone","id":id,"ok":ok,"status":st}),
                        TabEv::Find(n, i) => json!({"t":"find","id":id,"n":n,"i":i}),
                        TabEv::Zoom(z) => json!({"t":"zoom","id":id,"v":z}),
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

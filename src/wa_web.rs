//! WhatsApp na gaveta lateral: a página oficial (web.whatsapp.com) numa WebView2 do próprio Solas.
//!
//! - Painel: uma única webview no perfil normal, criada só quando precisa. Escondida, roda com memória
//!   baixa; com "receber em segundo plano" desligado, é fechada depois de 2 min.
//! - Agentes: o MCP Hub (`solas.exe --mcp-hub`) chama uma ponte HTTP em 127.0.0.1 com segredo no caminho
//!   (`<data>/ai/whatsapp.json`). A ponte lê a página (`wa_page.js`, mundo isolado) e age com mouse e
//!   teclado reais. A lista de conversas vem do banco local da página, sem abrir nem marcar nada como lido.
//! - Envio NUNCA é direto: sempre passa pelo cartão de confirmação daqui ou pelo de aprovações (`ai/guard.rs`).
use super::*;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::mpsc;

const URL: &str = "https://web.whatsapp.com/";
const ID: &str = "wa";
const FILE: &str = "whatsapp.json";
const CONFIRM_SECS: u64 = 120;
/// Em desenvolvimento vem do disco: a página do WhatsApp muda e dá para ajustar sem reiniciar o Solas.
fn page_js() -> std::borrow::Cow<'static, str> {
    #[cfg(debug_assertions)]
    if let Ok(s) = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/wa_page.js")) {
        return s.into();
    }
    include_str!("wa_page.js").into()
}
type Reply = std::result::Result<Value, String>;
type Pending = Arc<Mutex<HashMap<String, mpsc::Sender<bool>>>>;

#[derive(Debug)]
pub enum Step {
    /// garante a webview criada (fica escondida se a gaveta está fechada)
    Open,
    Cdp(&'static str, Value),
    /// agente trabalhando: a página precisa desenhar mesmo com a gaveta fechada
    Busy(bool),
    /// { shown, idle } — há quanto tempo o dono não mexe na gaveta (ms)
    Shown,
}

#[derive(Debug)]
pub enum Msg {
    Call(Step, mpsc::Sender<Reply>),
    Emit(&'static str, Value),
    /// a página está logada (número) ou voltou ao QR
    Logged(Option<String>),
}

struct Notif { title: String, body: String }

/// Parte compartilhada com as threads da ponte.
pub struct Shared {
    proxy: Mutex<EventLoopProxy<Ev>>,
    dir: PathBuf,
    pending: Pending,
    notifs: Mutex<VecDeque<Notif>>,
    world: Mutex<Option<i64>>,
    /// uma operação por vez: todas dividem a mesma página
    turn: Mutex<()>,
    watching: AtomicBool,
}

pub struct Wa {
    sh: Arc<Shared>,
    tab: Option<Tab>,
    creating: bool,
    waiters: Vec<mpsc::Sender<Reply>>,
    want: bool,
    /// retângulo em px CSS (x, y, largura, altura), raio e se está sob um painel da moldura
    rect: [f64; 4],
    radius: f64,
    below: bool,
    busy: bool,
    keep: bool,
    hidden_at: Option<Instant>,
    trimmed: bool,
    /// último estado contado à interface (repetido se ela recarregar)
    unread: u32,
    loaded: bool,
    crashes: Vec<Instant>,
    notes: Rc<RefCell<VecDeque<(String, ICoreWebView2Notification)>>>,
}

fn token() -> String {
    let mut b = [0u8; 18];
    unsafe {
        use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
        let _ = BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    }
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

/// Argumento com a senha de uso único de uma mensagem que o usuário já aprovou no cartão do agente.
pub const APPROVED: &str = "_approved";
static APPROVALS: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Só o processo do Solas gera e confere; um agente não tem como inventar uma.
pub fn approve_once() -> String {
    let t = token();
    if let Ok(mut l) = APPROVALS.lock() { l.push(t.clone()); }
    t
}
fn approved(t: &str) -> bool {
    APPROVALS.lock().is_ok_and(|mut l| l.iter().position(|x| x == t).map(|i| l.remove(i)).is_some())
}

/// Página do painel. Em desenvolvimento dá para apontar para uma cópia de teste.
fn page_url() -> String {
    #[cfg(debug_assertions)]
    if let Ok(u) = std::env::var("SOLAS_WA_URL") {
        return u;
    }
    URL.into()
}

fn account(dir: &Path) -> Option<String> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("web.json")).ok()?).ok()?;
    v["me"].as_str().map(str::to_string)
}

pub fn has_session(data: &Path) -> bool {
    account(&data.join("whatsapp")).is_some()
}

// ───────────────────────────── "Só leitura" (<data>/whatsapp/ai.json) ─────────────────────────────

fn read_only(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("ai.json")).ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v["readOnly"].as_bool())
        .unwrap_or(false)
}

/// Lido pelo Hub: `<data>/ai` → `<data>/whatsapp/ai.json`.
pub fn read_only_for_ai_dir(ai_dir: &Path) -> bool {
    ai_dir.parent().map(|d| read_only(&d.join("whatsapp"))).unwrap_or(false)
}

// ───────────────────────────── painel (thread da interface) ─────────────────────────────

impl Wa {
    pub fn new(proxy: EventLoopProxy<Ev>, data: &Path, bridge: bool, keep: bool) -> Self {
        let dir = data.join("whatsapp");
        let _ = std::fs::create_dir_all(&dir);
        let sh = Arc::new(Shared {
            proxy: Mutex::new(proxy),
            dir,
            pending: Default::default(),
            notifs: Default::default(),
            world: Mutex::new(None),
            turn: Mutex::new(()),
            watching: AtomicBool::new(false),
        });
        if bridge {
            serve_bridge(data.join("ai"), sh.clone());
        }
        Self {
            sh, tab: None, creating: false, waiters: vec![], want: false, rect: [0.0; 4], radius: 0.0, below: false,
            busy: false, keep, hidden_at: None, trimmed: false, unread: 0, loaded: false, crashes: vec![], notes: Default::default(),
        }
    }
}

impl App {
    fn wa_emit(&self, ev: &str, d: Value) {
        self.emit(json!({ "t": "wa", "ev": ev, "d": d }));
    }

    /// Ops da interface: `{t:"whatsapp", op, …}`.
    pub fn wa_handle(&mut self, v: &Value) {
        let s = |k: &str| v[k].as_str().unwrap_or("");
        match s("op") {
            "side" => {
                self.wa.want = v["on"].as_bool() == Some(true);
                self.wa.below = v["below"].as_bool() == Some(true);
                for (i, k) in ["x", "y", "w", "h"].iter().enumerate() {
                    self.wa.rect[i] = v[*k].as_f64().unwrap_or(0.0);
                }
                self.wa.radius = v["r"].as_f64().unwrap_or(0.0);
                if self.wa.want { self.wa_ensure(); }
                if v["focus"].as_bool() == Some(true) && self.wa.loaded {
                    self.wa_emit("loaded", json!({ "ok": true }));
                    self.wa_emit("unread", json!({ "n": self.wa.unread }));
                }
                self.wa_place();
                if self.wa.want && v["focus"].as_bool() == Some(true) {
                    if let Some(t) = &self.wa.tab { t.wv.focus(); }
                }
            }
            "warm" => self.wa_ensure(),
            "keep" => self.wa.keep = v["on"].as_bool() == Some(true),
            "reload" => match &self.wa.tab {
                Some(t) => t.wv.reload(),
                None => self.wa_ensure(),
            },
            "note" => {
                // Clique na notificação: a própria página abre a conversa certa.
                let n = self.wa.notes.borrow().iter().find(|(id, _)| id == s("id")).map(|(_, n)| n.clone());
                if let Some(n) = n { unsafe { let _ = n.ReportClicked(); } }
            }
            "aiConfirmReply" => {
                if let Some(tx) = self.wa.sh.pending.lock().ok().and_then(|mut m| m.remove(s("id"))) {
                    let _ = tx.send(v["ok"].as_bool() == Some(true));
                }
            }
            op @ ("aiReadOnly" | "aiReadOnlyGet") => {
                if op == "aiReadOnly" {
                    let _ = std::fs::write(self.wa.sh.dir.join("ai.json"), json!({ "readOnly": v["on"].as_bool() == Some(true) }).to_string());
                }
                self.wa_emit("aiReadOnly", json!({ "on": read_only(&self.wa.sh.dir) }));
            }
            _ => {}
        }
    }

    fn wa_visible(&self) -> bool {
        self.wa.want && !self.in_tray && !self.fullscreen
    }

    /// Cria a webview sem travar a interface; quem espera é avisado em `waiters`.
    fn wa_ensure(&mut self) {
        if self.wa.tab.is_some() || self.wa.creating || incognito() { return; }
        self.wa.creating = true;
        let me = self.me.clone();
        let made = self.comp.create_background_webview(&self.env, self.tab_background(), None, move |wv| {
            let Some(rc) = me.upgrade() else { return };
            let Ok(mut slot) = rc.try_borrow_mut() else { return };
            let Some(app) = slot.as_mut() else { return };
            app.wa.creating = false;
            let done = wv.map_err(|e| e.to_string()).and_then(|wv| app.wa_attach(wv).map_err(|e| e.to_string()));
            for tx in app.wa.waiters.drain(..) {
                let _ = tx.send(done.clone().map(|_| json!({})));
            }
            if let Err(e) = done { app.wa_emit("failed", json!({ "msg": e })); }
        });
        if made.is_err() { self.wa.creating = false; }
    }

    fn wa_attach(&mut self, wv: comp::CompWebView) -> windows::core::Result<()> {
        let url = page_url();
        let (tab, _) = self.prepare_webview(wv, ID, Some(&url), false, None)?;
        let core = tab.wv.webview();
        let mut tok = 0i64;
        unsafe {
            // Aviso de mensagem é o motivo de a página existir em segundo plano: já entra permitido.
            // Microfone, câmera e o resto seguem o prompt normal.
            if let Ok(p4) = core.cast::<ICoreWebView2_13>().and_then(|c| c.Profile()).and_then(|p| p.cast::<ICoreWebView2Profile4>()) {
                let _ = p4.SetPermissionState(COREWEBVIEW2_PERMISSION_KIND_NOTIFICATIONS, &HSTRING::from(url.trim_end_matches("index.html")),
                    COREWEBVIEW2_PERMISSION_STATE_ALLOW, &SetPermissionStateCompletedHandler::create(Box::new(|_| Ok(()))));
            }
            if let Ok(c24) = core.cast::<ICoreWebView2_24>() {
                let (sh, notes) = (self.wa.sh.clone(), self.wa.notes.clone());
                c24.add_NotificationReceived(&NotificationReceivedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let n = args.Notification()?;
                    args.SetHandled(true)?;
                    let _ = n.ReportShown();
                    let (title, body) = (pw(|p| n.Title(p)), pw(|p| n.Body(p)));
                    let id = token();
                    {
                        let mut q = notes.borrow_mut();
                        q.push_back((id.clone(), n));
                        if q.len() > 30 { q.pop_front(); }
                    }
                    if let Ok(mut q) = sh.notifs.lock() {
                        q.push_back(Notif { title: title.clone(), body: body.clone() });
                        if q.len() > 200 { q.pop_front(); }
                    }
                    sh.emit("notif", json!({ "id": id, "title": title, "body": body }));
                    Ok(())
                })), &mut tok)?;
            }
        }
        self.wa.hidden_at = Some(Instant::now());
        self.wa.trimmed = false;
        tab.wv.load_url(&url);
        self.wa.tab = Some(tab);
        self.wa_place();
        Ok(())
    }

    /// Posição, visibilidade e modo de memória. Chamado também a cada `relayout`.
    pub fn wa_place(&mut self) {
        let show = self.wa_visible();
        let Some(t) = &self.wa.tab else { return };
        let was = self.wa.hidden_at.is_none();
        let sf = self.window.scale_factor();
        let px = |v: f64| (v * sf).round() as i32;
        let [x, y, w, h] = self.wa.rect;
        // Fechada, mantém um tamanho útil: a lista da página só monta as linhas que cabem.
        let r = if w > 80.0 && h > 80.0 { (px(x), px(y), px(w), px(h)) } else { (0, 0, px(900.0), px(800.0)) };
        t.wv.set_bounds(r.0, r.1, r.2, r.3);
        // Abaixo de ~740 px a página corta a conversa: encolhe o conteúdo em vez de cortar.
        let zoom = if show { (r.2 as f64 / sf / 740.0).clamp(0.62, 1.0) } else { 1.0 };
        unsafe { let _ = t.wv.controller().SetZoomFactor(zoom); }
        if show {
            t.wv.set_memory_low(false);
            t.wv.set_visible(true);
            self.comp.set_side(Some((&t.wv, r, (self.wa.radius * sf) as f32, self.wa.below)));
            self.wa.hidden_at = None;
            self.wa.trimmed = false;
        } else {
            self.comp.set_side(None);
            if !self.wa.busy {
                t.wv.set_visible(false);
                t.wv.set_memory_low(true);
            }
            if was { self.wa.hidden_at = Some(Instant::now()); }
        }
    }

    /// Tique de manutenção: enxuga a página escondida ou a fecha, conforme a escolha do dono.
    pub fn wa_tick(&mut self) {
        let Some(t) = &self.wa.tab else { return };
        let Some(at) = self.wa.hidden_at else { return };
        if self.wa.busy || t.sh.audio.get() || self.bdl.borrow().has_tab_active(ID) { return; }
        if !self.wa.keep && at.elapsed() > Duration::from_secs(120) {
            self.wa_drop();
        } else if !self.wa.trimmed && at.elapsed() > Duration::from_secs(20) {
            self.wa.trimmed = true;
            let core = t.wv.webview();
            unsafe {
                let _ = core.CallDevToolsProtocolMethod(&HSTRING::from("HeapProfiler.collectGarbage"), &HSTRING::from("{}"),
                    &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))));
            }
        }
    }

    pub fn wa_drop(&mut self) {
        self.comp.set_side(None);
        self.wa.tab = None;
        self.wa.busy = false;
        self.wa.loaded = false;
        self.wa.notes.borrow_mut().clear();
        if let Ok(mut w) = self.wa.sh.world.lock() { *w = None; }
        self.wa_emit("off", json!({}));
    }

    /// Eventos da webview do painel (`Ev::Tab("wa", …)`): não é uma aba, então não passa pela barra.
    pub fn wa_tab_event(&mut self, e: TabEv) {
        match e {
            TabEv::Title(v) => {
                let n: u32 = v.trim_start().strip_prefix('(').and_then(|r| r.split(')').next()).map(|d| d.chars().filter(char::is_ascii_digit).collect::<String>()).and_then(|d| d.parse().ok()).unwrap_or(0);
                self.wa.unread = n;
                self.wa_emit("unread", json!({ "n": n }));
            }
            TabEv::Loading(v) => self.wa_emit("loading", json!({ "on": v })),
            TabEv::NavDone(ok, _) => {
                if let Ok(mut w) = self.wa.sh.world.lock() { *w = None; }
                self.wa.loaded = true;
                self.wa_emit("loaded", json!({ "ok": ok }));
                if ok { watch_login(self.wa.sh.clone()); }
            }
            TabEv::Audio(v) => if let Some(t) = &self.wa.tab { t.sh.audio.set(v); },
            TabEv::Accel(k) => {
                if accel_wants_ui(&k) { self.ui.focus(); }
                self.emit(json!({ "t": "accel", "k": k }));
            }
            // O motor inteiro caiu: quem reabre o Solas é a interface (`UiProcessFailed`).
            TabEv::Crashed(k) if k == "browser" => {}
            TabEv::Crashed(_) => {
                self.wa_drop();
                self.wa.crashes.retain(|t| t.elapsed() < Duration::from_secs(120));
                self.wa.crashes.push(Instant::now());
                if self.wa.crashes.len() <= 3 && (self.wa.want || self.wa.keep) { self.wa_ensure(); }
                else { self.wa_emit("failed", json!({ "msg": "A página do WhatsApp parou de responder." })); }
            }
            _ => {}
        }
    }

    pub fn wa_msg(&mut self, m: Msg) {
        match m {
            Msg::Emit("notif", d) => {
                // Com a gaveta aberta e o Solas em foco, você já está vendo a mensagem.
                if self.wa_visible() && self.window.is_focused() { return; }
                let _ = self.proxy.send_event(Ev::Toast(json!({
                    "app": "whatsapp", "title": d["title"], "sub": d["body"], "meta": "", "avatar": "",
                    "clickCmd": "openWhatsapp", "clickArg": d["id"], "sound": "", "ms": 5400
                }).to_string()));
            }
            Msg::Emit(ev, d) => {
                // Cartão de envio com o Solas fora da vista: chama o dono, senão o pedido expira calado.
                if ev == "aiConfirm" && (self.in_tray || !self.window.is_focused()) {
                    let _ = self.proxy.send_event(Ev::Toast(json!({
                        "app": "whatsapp", "title": format!("Enviar para {}?", d["to"].as_str().unwrap_or("")), "sub": d["text"], "meta": "Agente", "avatar": "",
                        "clickCmd": "show", "clickArg": "", "sound": "recv", "ms": 20000
                    }).to_string()));
                }
                self.wa_emit(ev, d)
            }
            Msg::Logged(me) => {
                let f = self.wa.sh.dir.join("web.json");
                match &me {
                    Some(n) => { let _ = std::fs::write(f, json!({ "me": n }).to_string()); }
                    None => { let _ = std::fs::remove_file(f); }
                }
                self.wa_emit("logged", json!({ "on": me.is_some() }));
            }
            Msg::Call(step, tx) => match step {
                Step::Open => {
                    if self.wa.tab.is_some() { let _ = tx.send(Ok(json!({}))); return; }
                    self.wa.waiters.push(tx);
                    self.wa_ensure();
                    if !self.wa.creating { self.wa.waiters.clear(); }
                }
                Step::Busy(on) => {
                    self.wa.busy = on;
                    if let (true, Some(t)) = (on, &self.wa.tab) { t.wv.set_visible(true); }
                    if !on {
                        if self.wa.hidden_at.is_some() { self.wa.hidden_at = Some(Instant::now()); self.wa.trimmed = false; }
                        self.wa_place();
                    }
                    self.wa_emit("busy", json!({ "on": on }));
                    let _ = tx.send(Ok(json!({})));
                }
                Step::Shown => {
                    let idle = self.comp.side_idle().map(|d| d.as_millis() as u64).unwrap_or(u64::MAX);
                    let _ = tx.send(Ok(json!({ "shown": self.wa_visible(), "idle": idle })));
                }
                Step::Cdp(method, params) => {
                    let Some(t) = &self.wa.tab else { let _ = tx.send(Err("O WhatsApp foi fechado.".into())); return };
                    let core = t.wv.webview();
                    unsafe {
                        let _ = core.CallDevToolsProtocolMethod(&HSTRING::from(method), &HSTRING::from(params.to_string()),
                            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |err, out| {
                                let _ = tx.send(err.map_err(|e| e.message().to_string()).and_then(|()| serde_json::from_str(&out).map_err(|e| e.to_string())));
                                Ok(())
                            })));
                    }
                }
            },
        }
    }
}

// ───────────────────────────── operar a página (threads da ponte) ─────────────────────────────

#[derive(Clone, Default, Debug)]
struct Chat { jid: String, name: String, phone: String, group: bool, chat: bool, unread: u64, t: u64, muted: bool, archived: bool, pinned: bool, preview: String }

impl Shared {
    fn post(&self, m: Msg) -> bool {
        self.proxy.lock().is_ok_and(|p| p.send_event(Ev::Wa(m)).is_ok())
    }

    fn emit(&self, ev: &'static str, d: Value) {
        self.post(Msg::Emit(ev, d));
    }

    fn call(&self, step: Step) -> Reply {
        let (tx, rx) = mpsc::channel();
        if !self.post(Msg::Call(step, tx)) { return Err("O Solas está fechando.".into()); }
        rx.recv_timeout(Duration::from_secs(25)).map_err(|_| "O WhatsApp demorou a responder.".to_string())?
    }

    fn cdp(&self, method: &'static str, params: Value) -> Reply {
        self.call(Step::Cdp(method, params))
    }

    /// Roda uma leitura de `wa_page.js` no mundo isolado (recriado quando a página recarrega).
    fn page(&self, op: Value) -> Reply {
        for fresh in [false, true] {
            let cached = if fresh { None } else { self.world.lock().ok().and_then(|w| *w) };
            let ctx = match cached {
                Some(c) => c,
                None => {
                    let f = self.cdp("Page.getFrameTree", json!({}))?;
                    let w = self.cdp("Page.createIsolatedWorld", json!({ "frameId": f["frameTree"]["frame"]["id"], "worldName": "Solas" }))?;
                    let c = w["executionContextId"].as_i64().ok_or("A página do WhatsApp ainda está abrindo.")?;
                    if let Ok(mut w) = self.world.lock() { *w = Some(c); }
                    c
                }
            };
            match self.cdp("Runtime.evaluate", json!({ "expression": format!("({})({op})", page_js()), "contextId": ctx, "awaitPromise": true, "returnByValue": true, "silent": true })) {
                Ok(v) if v["result"]["value"].is_object() => return Ok(v["result"]["value"].clone()),
                Ok(v) if fresh => return Err(format!("O WhatsApp mudou a página e a leitura falhou: {}", v["exceptionDetails"]["exception"]["description"].as_str().unwrap_or("sem resposta").lines().next().unwrap_or(""))),
                Err(e) if fresh => return Err(e),
                _ => {}
            }
        }
        unreachable!()
    }

    fn click(&self, at: &Value) -> Reply {
        let p = |kind: &str, n: u8| json!({ "type": kind, "x": at["x"], "y": at["y"], "button": if n > 0 { "left" } else { "none" }, "clickCount": n });
        self.cdp("Input.dispatchMouseEvent", p("mouseMoved", 0))?;
        self.cdp("Input.dispatchMouseEvent", p("mousePressed", 1))?;
        self.cdp("Input.dispatchMouseEvent", p("mouseReleased", 1))
    }

    fn key(&self, key: &str, code: u32, modifiers: u8, text: &str, commands: &[&str]) -> Reply {
        let mut d = json!({ "type": if text.is_empty() { "rawKeyDown" } else { "keyDown" }, "key": key, "code": if key.len() == 1 { format!("Key{}", key.to_uppercase()) } else { key.to_string() }, "windowsVirtualKeyCode": code, "modifiers": modifiers });
        if !text.is_empty() { d["text"] = json!(text); }
        if !commands.is_empty() { d["commands"] = json!(commands); }
        self.cdp("Input.dispatchKeyEvent", d.clone())?;
        d["type"] = json!("keyUp");
        self.cdp("Input.dispatchKeyEvent", json!({ "type": "keyUp", "key": d["key"], "code": d["code"], "windowsVirtualKeyCode": code, "modifiers": modifiers }))
    }

    fn insert(&self, text: &str) -> Reply {
        self.cdp("Input.insertText", json!({ "text": text }))
    }

    /// Repete a leitura até `ok` aceitar ou o tempo acabar.
    fn until(&self, op: Value, ms: u64, ok: impl Fn(&Value) -> bool) -> std::result::Result<Option<Value>, String> {
        let end = Instant::now() + Duration::from_millis(ms);
        loop {
            let v = self.page(op.clone())?;
            if ok(&v) { return Ok(Some(v)); }
            if Instant::now() >= end { return Ok(None); }
            std::thread::sleep(Duration::from_millis(180));
        }
    }

    /// Webview criada, carregada e logada.
    fn ready(&self) -> std::result::Result<(), String> {
        if account(&self.dir).is_none() && !self.watching.load(Ordering::SeqCst) {
            return Err(NOT_LOGGED.into());
        }
        self.call(Step::Open)?;
        // Sem login guardado, a lista só aparece se o dono acabou de ler o QR: não vale esperar muito.
        let end = Instant::now() + Duration::from_secs(if account(&self.dir).is_some() { 40 } else { 6 });
        while Instant::now() < end {
            if self.page(json!({ "op": "state" })).is_ok_and(|v| v["logged"] == true) { return Ok(()); }
            std::thread::sleep(Duration::from_millis(400));
        }
        Err(NOT_LOGGED.into())
    }

    fn chats(&self) -> std::result::Result<Vec<Chat>, String> {
        let v = self.page(json!({ "op": "chats" }))?;
        let notes: HashMap<String, String> = self.notifs.lock().map(|q| q.iter().map(|n| (n.title.clone(), n.body.clone())).collect()).unwrap_or_default();
        Ok(v["list"].as_array().into_iter().flatten().map(|c| {
            let s = |k: &str| c[k].as_str().unwrap_or("").to_string();
            let b = |k: &str| c[k].as_bool() == Some(true);
            let mut x = Chat { jid: s("jid"), name: s("name"), phone: s("phone"), group: b("group"), chat: b("chat"), unread: c["unread"].as_u64().unwrap_or(0), t: c["t"].as_u64().unwrap_or(0), muted: b("muted"), archived: b("archived"), pinned: b("pinned"), preview: s("preview") };
            if x.unread > 0 { if let Some(n) = notes.get(&x.name) { x.preview = n.clone(); } }
            x
        }).collect())
    }

    /// Abre a conversa e confirma pelo título. `list` serve para saber se o nome é único.
    fn open_chat(&self, c: &Chat, list: &[Chat]) -> std::result::Result<(), String> {
        let same = |v: &Value| fold(v["title"].as_str().unwrap_or("")) == fold(&c.name);
        let twin = list.iter().filter(|x| fold(&x.name) == fold(&c.name)).count() > 1;
        if !twin && same(&self.page(json!({ "op": "title" }))?) { return Ok(()); }
        let row = self.page(json!({ "op": "row", "name": c.name }))?;
        let mut searched = false;
        let hit = if !twin && row["at"].is_object() { row } else {
            if twin && c.phone.is_empty() {
                return Err(format!("Há mais de uma conversa chamada \"{}\" e não dá para saber qual abrir. Peça para o usuário abrir a certa.", c.name));
            }
            searched = true;
            let q = if twin || !c.chat { if c.phone.is_empty() { &c.name } else { &c.phone } } else { &c.name };
            self.search(q)?;
            let by_phone = q == &c.phone;
            match self.until(json!({ "op": "row", "name": c.name, "first": by_phone }), 7000, |v| v["at"].is_object())? {
                // Busca por nome repetido devolve as duas; por número, só a certa.
                Some(v) if v["dup"] != true => { std::thread::sleep(Duration::from_millis(350)); self.page(json!({ "op": "row", "name": c.name, "first": by_phone })).unwrap_or(v) }
                _ => { let _ = self.clear_search(); return Err(format!("Não achei a conversa \"{}\" no WhatsApp.", c.name)); }
            }
        };
        self.click(&hit["at"])?;
        let title = hit["name"].as_str().unwrap_or(&c.name).to_string();
        let ok = self.until(json!({ "op": "title" }), 7000, |v| fold(v["title"].as_str().unwrap_or("")) == fold(&title))?;
        if searched { let _ = self.clear_search(); }
        ok.map(|_| ()).ok_or_else(|| format!("A conversa \"{}\" não abriu.", c.name))
    }

    fn search(&self, q: &str) -> std::result::Result<(), String> {
        let b = self.page(json!({ "op": "search" }))?;
        if !b["at"].is_object() { return Err("Não achei a busca do WhatsApp; a página pode ter mudado.".into()); }
        self.click(&b["at"])?;
        std::thread::sleep(Duration::from_millis(150));
        self.key("a", 65, 2, "", &["selectAll"])?;
        self.insert(q)?;
        std::thread::sleep(Duration::from_millis(500));
        Ok(())
    }

    fn clear_search(&self) -> std::result::Result<(), String> {
        if self.page(json!({ "op": "search" }))?["text"].as_str().unwrap_or("").is_empty() { return Ok(()); }
        let b = self.page(json!({ "op": "clear" }))?;
        if b["at"].is_object() { self.click(&b["at"])?; }
        let s = self.page(json!({ "op": "search" }))?;
        if !s["text"].as_str().unwrap_or("").is_empty() && s["at"].is_object() {
            self.click(&s["at"])?;
            self.key("Escape", 27, 0, "", &[])?;
        }
        Ok(())
    }

    /// Roda `f` com a página desenhando, sem atropelar o dono, e devolve a gaveta como estava.
    fn work<T>(&self, list: &[Chat], f: impl FnOnce() -> std::result::Result<T, String>) -> std::result::Result<T, String> {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let s = self.call(Step::Shown)?;
            let keys = self.page(json!({ "op": "state" }))?["idle"].as_f64().unwrap_or(1e9);
            if s["shown"] != true || (s["idle"].as_u64().unwrap_or(0) > 6000 && keys > 6000.0) { break; }
            if Instant::now() > end { return Err("O usuário está usando o WhatsApp agora. Tente de novo daqui a pouco.".into()); }
            std::thread::sleep(Duration::from_millis(700));
        }
        struct Off<'a>(&'a Shared);
        impl Drop for Off<'_> {
            fn drop(&mut self) {
                let _ = self.0.page(json!({ "op": "state", "busy": false }));
                let _ = self.0.call(Step::Busy(false));
            }
        }
        let off = Off(self);
        self.call(Step::Busy(true))?;
        let before = self.page(json!({ "op": "state", "busy": true }))?["title"].as_str().unwrap_or("").to_string();
        std::thread::sleep(Duration::from_millis(200));
        let r = f();
        // Volta para a conversa de antes; sem nenhuma, fecha a que o agente abriu.
        let after = self.page(json!({ "op": "title" })).ok().and_then(|v| v["title"].as_str().map(str::to_string)).unwrap_or_default();
        if after != before {
            match list.iter().find(|c| c.name == before).filter(|_| self.call(Step::Shown).is_ok_and(|s| s["shown"] == true)) {
                Some(c) => { let _ = self.open_chat(c, list); }
                None => { let _ = self.key("Escape", 27, 0, "", &[]); }
            }
        }
        drop(off);
        r
    }
}

const NOT_LOGGED: &str = "O WhatsApp não está conectado no Solas. Peça ao usuário para abrir a gaveta do WhatsApp (Ctrl+Shift+W) e ler o QR code com o celular.";

/// Depois de carregar, espera a lista aparecer para saber que o login valeu (ou caiu).
fn watch_login(sh: Arc<Shared>) {
    if sh.watching.swap(true, Ordering::SeqCst) { return; }
    std::thread::spawn(move || {
        let mut last: Option<bool> = None;
        for i in 0..150 {
            std::thread::sleep(Duration::from_secs(if i < 20 { 1 } else { 4 }));
            let Ok(v) = sh.page(json!({ "op": "state" })) else { continue };
            if v["logged"] == true {
                sh.post(Msg::Logged(Some(v["me"].as_str().unwrap_or("").to_string())));
                break;
            }
            // Sem número guardado pela página depois de 20 s: é o QR mesmo.
            if i >= 20 && v["me"] == "" && last != Some(false) { last = Some(false); sh.post(Msg::Logged(None)); }
        }
        sh.watching.store(false, Ordering::SeqCst);
    });
}

// ───────────────────────────── ferramentas ─────────────────────────────

fn run(sh: &Shared, tool: &str, a: &Value) -> std::result::Result<String, String> {
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
    let n = |k: &str, d: u64, max: u64| a[k].as_u64().unwrap_or(d).clamp(1, max) as usize;
    if tool == "status" {
        return Ok(json!({ "paired": account(&sh.dir).is_some(), "readOnly": read_only(&sh.dir), "me": account(&sh.dir).filter(|m| !m.is_empty()).map(|m| format!("+{m}")) }).to_string());
    }
    let turn = sh.turn.lock().unwrap_or_else(|e| e.into_inner());
    sh.ready()?;
    let list = sh.chats()?;
    match tool {
        "whatsapp_chats" => Ok(list_chats(list, &s("query"), a["unread"].as_bool() == Some(true), a["groups"].as_bool(), a["muted"].as_bool(), n("limit", 25, 100))),
        "whatsapp_contacts" => {
            if s("query").is_empty() { return Err("Informe `query`.".into()); }
            let found = find(&list, &s("query"));
            if found.is_empty() { return Ok(format!("Nenhum contato com \"{}\".", s("query"))); }
            Ok(found.iter().take(n("limit", 15, 50)).map(|c| format!("{} | {}{}", c.name, c.jid, if c.phone.is_empty() { String::new() } else { format!(" | +{}", c.phone) })).collect::<Vec<_>>().join("\n"))
        }
        "whatsapp_read" => {
            let c = resolve(&list, &s("chat"))?;
            let limit = n("limit", 30, 200);
            let msgs = sh.work(&list, || {
                sh.open_chat(&c, &list)?;
                let op = json!({ "op": "messages", "jid": c.jid });
                sh.until(op.clone(), 4000, |v| v["list"].as_array().is_some_and(|l| !l.is_empty()))?;
                let mut all: Vec<Value> = vec![];
                for i in 0..60 {
                    let new = merge(&mut all, sh.page(op.clone())?["list"].as_array().cloned().unwrap_or_default());
                    let done = all.len() >= limit && all[all.len() - limit..].iter().all(|m| m["blank"] != true);
                    if done || (sh.page(json!({ "op": "up" }))?["more"] != true && !new && i > 0) { break; }
                }
                let _ = sh.page(json!({ "op": "end" }));
                all.retain(|m| m["blank"] != true);
                Ok(all)
            })?;
            Ok(show_messages(&c, &msgs, limit))
        }
        "whatsapp_search" => {
            let q = s("query");
            if q.is_empty() { return Err("Informe `query`.".into()); }
            let only = if s("chat").is_empty() { None } else { Some(resolve(&list, &s("chat"))?.name) };
            let hits = sh.work(&list, || {
                sh.search(&q)?;
                sh.until(json!({ "op": "results" }), 6000, |v| v["list"].as_array().is_some_and(|l| !l.is_empty()))?;
                std::thread::sleep(Duration::from_millis(600));
                let v = sh.page(json!({ "op": "results" }));
                let _ = sh.clear_search();
                v
            })?;
            let out: Vec<String> = hits["list"].as_array().into_iter().flatten()
                .filter(|r| only.as_ref().is_none_or(|o| fold(o) == fold(r["name"].as_str().unwrap_or(""))))
                .take(n("limit", 20, 100))
                .map(|r| format!("{} | {} | {}", r["name"].as_str().unwrap_or(""), r["when"].as_str().unwrap_or(""), clip(r["body"].as_str().unwrap_or(""), 200)))
                .collect();
            Ok(if out.is_empty() { format!("Nenhuma mensagem com \"{q}\".") } else { out.join("\n") })
        }
        // A espera pela confirmação não pode segurar as leituras.
        "whatsapp_send" => { drop(turn); send(sh, &list, &s("chat"), a["text"].as_str().unwrap_or("").trim_end(), approved(&s(APPROVED))) }
        _ => Err(format!("Ferramenta desconhecida: {tool}")),
    }
}

fn send(sh: &Shared, list: &[Chat], chat: &str, text: &str, approved: bool) -> std::result::Result<String, String> {
    if read_only(&sh.dir) {
        return Err("O WhatsApp está em \"Só leitura\" nas Conexões do Solas: envio desligado pelo usuário.".into());
    }
    if text.trim().is_empty() { return Err("Informe `text`.".into()); }
    let c = resolve(list, chat)?;
    if !approved {
        let id = token();
        let (tx, rx) = mpsc::channel();
        if let Ok(mut m) = sh.pending.lock() { m.insert(id.clone(), tx); }
        sh.emit("aiConfirm", json!({ "id": id, "to": c.name, "phone": if c.phone.is_empty() { String::new() } else { format!("+{}", c.phone) }, "text": text, "secs": CONFIRM_SECS }));
        let ok = rx.recv_timeout(Duration::from_secs(CONFIRM_SECS)).unwrap_or(false);
        if let Ok(mut m) = sh.pending.lock() { m.remove(&id); }
        sh.emit("aiConfirmClose", json!({ "id": id }));
        if !ok {
            return Ok(format!("NÃO enviado: o usuário recusou (ou não respondeu em {CONFIRM_SECS} s). Não tente de novo sem ele pedir."));
        }
    }
    let _turn = sh.turn.lock().unwrap_or_else(|e| e.into_inner());
    sh.work(list, || {
        sh.open_chat(&c, list)?;
        let b = sh.until(json!({ "op": "composer" }), 4000, |v| v["at"].is_object())?.ok_or("Esta conversa não aceita mensagens (ou a página mudou).")?;
        if !b["text"].as_str().unwrap_or("").is_empty() {
            return Err(format!("Não enviei: há um rascunho do usuário na conversa \"{}\".", c.name));
        }
        let ids: HashSet<String> = sh.page(json!({ "op": "messages" }))?["list"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str().map(str::to_string)).collect();
        sh.click(&b["at"])?;
        for (i, l) in text.lines().enumerate() {
            if i > 0 { sh.key("Enter", 13, 8, "\r", &[])?; }
            if !l.is_empty() { sh.insert(l)?; }
        }
        // Só aperta Enter se o que está na caixa é exatamente o que foi aprovado, na conversa aprovada.
        let flat = |s: &str| s.split_whitespace().collect::<String>();
        let typed = sh.until(json!({ "op": "composer" }), 2500, |v| flat(v["text"].as_str().unwrap_or("")) == flat(text))?.is_some();
        let here = fold(sh.page(json!({ "op": "title" }))?["title"].as_str().unwrap_or(""));
        if !typed || here != fold(&c.name) {
            sh.key("a", 65, 2, "", &["selectAll"])?;
            sh.key("Backspace", 8, 0, "", &["deleteBackward"])?;
            return Err("Não enviei: o texto na caixa não bateu com o aprovado. Limpei a caixa.".into());
        }
        sh.key("Enter", 13, 0, "\r", &[])?;
        let sent = sh.until(json!({ "op": "messages" }), 8000, |v| v["list"].as_array().into_iter().flatten().any(|m| !ids.contains(m["id"].as_str().unwrap_or("")) && (m["out"] == true || flat(m["text"].as_str().unwrap_or("")).contains(&flat(text)))))?;
        Ok(match sent {
            Some(_) => format!("enviado para {}", c.name),
            None => format!("Apertei Enviar para {}, mas não consegui confirmar que a mensagem apareceu. NÃO reenvie; peça para o usuário conferir.", c.name),
        })
    })
}

/// Minúsculas e sem acentos, para comparar nomes.
fn fold(s: &str) -> String {
    s.trim().chars().flat_map(|c| c.to_lowercase()).map(|c| match c {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        c => c,
    }).collect()
}

fn clip(s: &str, n: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().count() <= n { s } else { format!("{}…", s.chars().take(n).collect::<String>()) }
}

/// Contatos e grupos por nome ou número: exatos primeiro, depois conversas recentes.
fn find<'a>(list: &'a [Chat], q: &str) -> Vec<&'a Chat> {
    let fq = fold(q);
    let dq: String = q.chars().filter(char::is_ascii_digit).collect();
    let numeric = dq.len() >= 6 && dq.len() * 2 >= q.trim().len();
    let mut out: Vec<&Chat> = list.iter().filter(|c| if numeric { c.phone.ends_with(&dq) || dq.ends_with(&c.phone) && c.phone.len() >= 10 } else { fold(&c.name).contains(&fq) }).collect();
    out.sort_by_key(|c| (fold(&c.name) != fq, !c.chat, std::cmp::Reverse(c.t)));
    out
}

fn resolve(list: &[Chat], q: &str) -> std::result::Result<Chat, String> {
    let q = q.trim();
    if q.is_empty() { return Err("Informe `chat` (nome, número ou jid).".into()); }
    if let Some(c) = list.iter().find(|c| c.jid == q) { return Ok(c.clone()); }
    if q.contains('@') { return Err(format!("Não achei a conversa {q}. Use whatsapp_chats ou whatsapp_contacts.")); }
    let found = find(list, q);
    let exact: Vec<_> = found.iter().filter(|c| fold(&c.name) == fold(q)).collect();
    match (exact.len(), found.len()) {
        (1, _) => Ok((**exact[0]).clone()),
        (0, 1) => Ok(found[0].clone()),
        (_, 0) => Err(format!("Nenhuma conversa ou contato com \"{q}\". Use whatsapp_contacts ou whatsapp_chats.")),
        _ => Err(format!("\"{q}\" é ambíguo; use o jid de um destes:\n{}", found.iter().take(8).map(|c| format!("{} | {}", c.name, c.jid)).collect::<Vec<_>>().join("\n"))),
    }
}

fn list_chats(list: Vec<Chat>, q: &str, unread: bool, groups: Option<bool>, muted: Option<bool>, limit: usize) -> String {
    let fq = fold(q);
    let mut l: Vec<Chat> = list.into_iter()
        .filter(|c| c.chat && (!c.archived || unread || !fq.is_empty()) && (!unread || c.unread > 0))
        .filter(|c| groups.is_none_or(|g| c.group == g) && muted.is_none_or(|m| c.muted == m))
        .filter(|c| fq.is_empty() || fold(&c.name).contains(&fq))
        .collect();
    if l.is_empty() { return "Nenhuma conversa.".into(); }
    l.sort_by_key(|c| (!c.pinned, std::cmp::Reverse(c.t)));
    let total = l.len();
    let mut out: Vec<String> = l.into_iter().take(limit).map(|c| {
        let mut s = format!("{} | {}", c.name, c.jid);
        if c.group { s.push_str(" | grupo"); }
        if c.unread > 0 { s.push_str(&format!(" | {} não lidas", c.unread)); }
        if let Some(t) = chrono_local(c.t) { s.push_str(&format!(" | {t}")); }
        if !c.preview.is_empty() { s.push_str(&format!(" | {}", clip(&c.preview, 120))); }
        s
    }).collect();
    if total > limit { out.push(format!("(+{} conversas; use query/limit)", total - limit)); }
    out.join("\n")
}

/// `dd/mm HH:MM` no fuso do Windows.
fn chrono_local(ts: u64) -> Option<String> {
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    if ts == 0 { return None; }
    let ft = (ts + 11_644_473_600) * 10_000_000;
    let ft = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
    let (mut utc, mut lt) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    unsafe {
        FileTimeToSystemTime(&ft, &mut utc).ok()?;
        SystemTimeToTzSpecificLocalTime(None, &utc, &mut lt).ok()?;
    }
    Some(format!("{:02}/{:02} {:02}:{:02}", lt.wDay, lt.wMonth, lt.wHour, lt.wMinute))
}

/// Junta uma leitura da tela às anteriores, na ordem da conversa. A página mostra só o trecho visível
/// e deixa os outros vazios: o que já foi lido fica, o vazio é preenchido. `true` = trouxe algo novo.
fn merge(all: &mut Vec<Value>, seen: Vec<Value>) -> bool {
    let mut new = false;
    let mut at = 0;
    for m in seen {
        if let Some(i) = all.iter().position(|o| o["id"] == m["id"]) {
            if all[i]["blank"] == true && m["blank"] != true { all[i] = m; new = true; }
            at = i + 1;
        } else {
            all.insert(at, m);
            at += 1;
            new = true;
        }
    }
    new
}

fn show_messages(c: &Chat, msgs: &[Value], limit: usize) -> String {
    if msgs.is_empty() { return format!("Sem mensagens carregadas em \"{}\".", c.name); }
    let lines: Vec<String> = msgs[msgs.len().saturating_sub(limit)..].iter().map(|m| {
        let s = |k: &str| m[k].as_str().unwrap_or("");
        let who = if m["out"] == true { "Eu" } else if s("who").is_empty() { if c.group { "?" } else { &c.name } } else { s("who") };
        let media = if s("media").is_empty() { String::new() } else { format!("[{}] ", s("media")) };
        let quote = if s("quote").is_empty() { String::new() } else { format!("(respondendo a \"{}\") ", s("quote")) };
        format!("{} {}: {}{}{}", s("when"), who, quote, media, s("text")).trim_end().to_string()
    }).collect();
    format!("Conversa com {} ({} mensagens):\n{}", c.name, lines.len(), lines.join("\n"))
}

// ───────────────────────────── ponte HTTP local ─────────────────────────────

fn serve_bridge(ai_dir: PathBuf, sh: Arc<Shared>) {
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else { return };
    let Ok(port) = listener.local_addr().map(|a| a.port()) else { return };
    let key = token();
    let _ = std::fs::create_dir_all(&ai_dir);
    let _ = std::fs::write(ai_dir.join(FILE), json!({ "port": port, "secret": key }).to_string());
    let _ = std::thread::Builder::new().name("solas-wa-bridge".into()).spawn(move || {
        for stream in listener.incoming().flatten() {
            let (sh, key) = (sh.clone(), key.clone());
            std::thread::spawn(move || { let _ = serve(stream, &key, &sh); });
        }
    });
}

fn serve(mut stream: TcpStream, key: &str, sh: &Shared) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(15)))?;
    let mut rd = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    rd.read_line(&mut line)?;
    let target = line.split_whitespace().nth(1).unwrap_or("/").to_string();
    let mut len = 0usize;
    loop {
        let mut h = String::new();
        if rd.read_line(&mut h)? == 0 || h.trim().is_empty() { break; }
        if let Some((k, v)) = h.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") { len = v.trim().parse().unwrap_or(0); }
        }
    }
    let mut body = vec![0u8; len.min(1 << 20)];
    rd.read_exact(&mut body)?;
    let (status, out) = match target.trim_start_matches('/').strip_prefix(key).and_then(|r| r.strip_prefix('/')) {
        None => (403, "forbidden".to_string()),
        Some(tool) => match run(sh, tool, &serde_json::from_slice(&body).unwrap_or_else(|_| json!({}))) {
            Ok(o) => (200, o),
            Err(e) => (400, e),
        },
    };
    write!(stream, "HTTP/1.1 {status} X\r\ncontent-type: text/plain; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{out}", out.len())?;
    stream.flush()
}

/// Chamada do Hub para a ponte. `Err` = Solas fechado ou erro da ferramenta.
pub fn call(ai_dir: &Path, tool: &str, args: &Value) -> std::result::Result<String, String> {
    const CLOSED: &str = "O Solas não está aberto (o WhatsApp só responde com o navegador aberto).";
    let v: Value = std::fs::read_to_string(ai_dir.join(FILE)).ok().and_then(|s| serde_json::from_str(&s).ok()).ok_or(CLOSED)?;
    let (port, key) = (v["port"].as_u64().ok_or(CLOSED)?, v["secret"].as_str().ok_or(CLOSED)?);
    let wait = if tool == "whatsapp_send" { CONFIRM_SECS + 120 } else { 120 };
    let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_millis(800)).timeout_read(Duration::from_secs(wait)).build();
    match agent.post(&format!("http://127.0.0.1:{port}/{key}/{tool}")).send_string(&args.to_string()) {
        Ok(r) => r.into_string().map_err(|e| e.to_string()),
        Err(ureq::Error::Status(_, r)) => Err(r.into_string().unwrap_or_else(|_| "Falha no WhatsApp do Solas.".into())),
        Err(_) => Err(CLOSED.into()),
    }
}

/// Estado para Conexões: Ok(conta) se logado e com o Solas aberto.
pub fn check(ai_dir: &Path) -> std::result::Result<String, String> {
    let v: Value = serde_json::from_str(&call(ai_dir, "status", &json!({}))?).map_err(|e| e.to_string())?;
    if v["paired"].as_bool() != Some(true) {
        return Err("Entre no WhatsApp pela gaveta do Solas primeiro (Ctrl+Shift+W, leia o QR code) e tente de novo.".into());
    }
    Ok(v["me"].as_str().unwrap_or("WhatsApp").to_string())
}

/// Ferramentas no formato de `parse_bridge_tools` (mcp.rs).
pub fn tools(read_only: bool) -> Value {
    let chat = json!({ "type": "string", "description": "Chat name, phone number or jid" });
    let mut t = vec![
        json!({ "name": "whatsapp_chats", "title": "Conversas", "readOnly": true,
            "description": "Recent WhatsApp chats (pinned first): name, jid, unread count, last activity and, when available, a preview. Does not open chats or mark anything as read.",
            "inputSchema": { "type": "object", "properties": {
                "query": { "type": "string", "description": "Filter by chat name (accent/case-insensitive)" },
                "unread": { "type": "boolean", "description": "Only chats with unread messages" },
                "groups": { "type": "boolean", "description": "true = only groups, false = only 1:1 chats" },
                "muted": { "type": "boolean", "description": "false = skip muted chats" },
                "limit": { "type": "integer", "description": "Max chats (default 25, max 100)" } } } }),
        json!({ "name": "whatsapp_read", "title": "Ler conversa", "readOnly": true, "opens": true,
            "description": "Messages of one chat, oldest→newest: date, sender, text; media shown as [imagem]/[áudio]… Opens the chat in the user's WhatsApp, which MARKS IT AS READ (blue ticks): use only when the user asked about that chat.",
            "inputSchema": { "type": "object", "required": ["chat"], "properties": {
                "chat": chat, "limit": { "type": "integer", "description": "Last N messages (default 30, max 200; more = slower)" } } } }),
        json!({ "name": "whatsapp_search", "title": "Buscar mensagens", "readOnly": true, "opens": true,
            "description": "Search message text across all chats using WhatsApp's own search. Does not open chats or mark them as read.",
            "inputSchema": { "type": "object", "required": ["query"], "properties": {
                "query": { "type": "string" }, "chat": { "type": "string", "description": "Optional: keep only results from this chat" },
                "limit": { "type": "integer", "description": "Max results (default 20, max 100)" } } } }),
        json!({ "name": "whatsapp_contacts", "title": "Contatos", "readOnly": true,
            "description": "Find contacts/groups by name or number: name, jid, phone.",
            "inputSchema": { "type": "object", "required": ["query"], "properties": {
                "query": { "type": "string" }, "limit": { "type": "integer", "description": "Max results (default 15)" } } } }),
    ];
    if !read_only {
        t.push(json!({ "name": "whatsapp_send", "title": "Enviar mensagem", "readOnly": false, "destructive": true,
            "description": "Send a text message as the user. Solas shows the user a confirmation card (recipient + text) and only sends if they click Enviar; returns 'enviado' or that the user declined. Always show the exact text to the user in chat first. Never resend if the result says it could not confirm.",
            "inputSchema": { "type": "object", "required": ["chat", "text"], "properties": { "chat": chat, "text": { "type": "string" } } } }));
    }
    Value::Array(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(jid: &str, name: &str, phone: &str, t: u64) -> Chat {
        Chat { jid: jid.into(), name: name.into(), phone: phone.into(), chat: t > 0, t, ..Default::default() }
    }

    #[test]
    fn resolves_by_name_number_and_reports_ambiguity() {
        let l = [c("1@c.us", "João Silva", "5535999990001", 5), c("2@c.us", "João Souza", "5535999990002", 9), c("3@g.us", "Família", "", 7), c("4@c.us", "João", "5535999990004", 0)];
        assert_eq!(resolve(&l, "joao").unwrap().jid, "4@c.us");
        assert_eq!(resolve(&l, "familia").unwrap().jid, "3@g.us");
        assert_eq!(resolve(&l, "(35) 99999-0002").unwrap().jid, "2@c.us");
        assert_eq!(resolve(&l, "3@g.us").unwrap().name, "Família");
        assert!(resolve(&l, "joão s").unwrap_err().contains("ambíguo"));
        assert!(resolve(&l, "maria").is_err());
        let twins = [c("1@c.us", "Ana", "1", 1), c("2@c.us", "Ana", "2", 2)];
        assert!(resolve(&twins, "ana").unwrap_err().contains("ambíguo"));
    }

    #[test]
    fn merge_fills_blanks_and_keeps_order() {
        let m = |id: &str, t: &str| json!({ "id": id, "text": t, "blank": t.is_empty() });
        let mut all = vec![];
        assert!(merge(&mut all, vec![m("b", ""), m("c", "3"), m("d", "4")]));
        assert!(merge(&mut all, vec![m("a", "1"), m("b", "2"), m("c", ""), m("d", "")]));
        assert_eq!(all.iter().map(|x| x["text"].as_str().unwrap()).collect::<String>(), "1234");
        assert!(!merge(&mut all, vec![m("a", "1"), m("b", "")]));
    }

    #[test]
    fn chat_list_filters_and_marks_unread() {
        let mut a = c("1@c.us", "Ana", "", 1);
        a.unread = 2;
        a.preview = "oi".into();
        let mut b = c("2@g.us", "Grupo", "", 2);
        b.group = true;
        b.muted = true;
        b.unread = 9;
        let out = list_chats(vec![a, b, c("3@c.us", "Só contato", "", 0)], "", true, Some(false), Some(false), 10);
        assert!(out.starts_with("Ana | 1@c.us | 2 não lidas | ") && out.ends_with("| oi") && !out.contains("Grupo"));
    }
}

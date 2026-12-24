//! Janelas novas pedidas pelas páginas (`window.open`, `target=_blank`).
//!
//! `window.open` com características de janela abre numa janela própria do Windows, com a faixa do
//! endereço em cima (`ui/pop.html`); o resto vira aba. Nos dois casos a WebView nova é ligada ao pedido
//! com `SetNewWindow`, o que preserva `window.opener`, `postMessage`, `window.closed` e a sessão.
use super::*;
use std::collections::VecDeque;

/// Altura lógica da faixa do endereço.
const BAR: f64 = 36.0;

/// Características pedidas em `window.open` (medidas em pixels lógicos).
#[derive(Clone, Copy)]
struct Features {
    pos: Option<(i32, i32)>,
    size: Option<(u32, u32)>,
}

pub struct PendingPopup {
    args: ICoreWebView2NewWindowRequestedEventArgs,
    deferral: ICoreWebView2Deferral,
    uri: String,
    opener: String,
    proxy: EventLoopProxy<Ev>,
    attached: bool,
    /// Ctrl+clique ou botão do meio: abre sem roubar o foco
    background: bool,
    /// Some = janela própria; None = aba
    window: Option<Features>,
}

impl Drop for PendingPopup {
    fn drop(&mut self) {
        unsafe {
            let _ = self.deferral.Complete();
        }
        if !self.attached && !self.uri.is_empty() {
            let _ = self.proxy.send_event(Ev::OpenUrl(
                std::mem::take(&mut self.uri),
                Some(std::mem::take(&mut self.opener)),
                self.background,
            ));
        }
    }
}

pub enum Job {
    Open(PendingPopup),
    Tab(PendingPopup, comp::CompWebView),
    Window(PendingPopup, Window, ICoreWebView2Controller),
    /// a faixa do endereço entra depois da página, para não atrasar o login
    Bar(String),
}

/// Pedidos esperando o laço principal. Nada se perde se o App estiver ocupado: a fila só anda com ele livre.
pub type Queue = Rc<RefCell<VecDeque<Job>>>;

pub struct PopWin {
    bar: Option<WebView>,
    pub ctrl: ICoreWebView2Controller,
    pub core: ICoreWebView2,
    pub sh: Rc<TabShared>,
    pub win: Window,
    opener: String,
    url: String,
    fullscreen: bool,
}

impl Drop for PopWin {
    fn drop(&mut self) {
        unsafe {
            let _ = self.ctrl.Close();
        }
    }
}

impl PopWin {
    fn hwnd(&self) -> isize {
        use tao::platform::windows::WindowExtWindows;
        self.win.hwnd() as isize
    }

    fn focus(&self) {
        unsafe {
            let _ = self.ctrl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }

    fn layout(&self) {
        let s = self.win.inner_size();
        let (w, h) = (s.width as i32, s.height as i32);
        unsafe {
            // Minimizada: a página fica oculta, como em qualquer navegador.
            let shown = w > 0 && h > 0;
            let _ = self.ctrl.SetIsVisible(shown);
            if !shown {
                return;
            }
            let top = if self.fullscreen { 0 } else { bar_px(self.win.scale_factor()).min(h - 1) };
            let _ = self.ctrl.SetBounds(windows::Win32::Foundation::RECT { left: 0, top, right: w, bottom: h });
            if let Some(b) = &self.bar {
                let _ = b.set_visible(top > 0);
                let _ = b.set_bounds(Rect {
                    position: tao::dpi::PhysicalPosition::new(0, 0).into(),
                    size: tao::dpi::PhysicalSize::new(w as u32, top.max(1) as u32).into(),
                });
            }
        }
    }

    /// Mostra o endereço confirmado pelo motor, nunca o que a página diz ser.
    fn sync_bar(&self, cfg: &Value) {
        if let Some(b) = &self.bar {
            let _ = b.evaluate_script(&format!("window.pop&&pop.set({})", json!({"url": self.url, "cfg": cfg})));
        }
    }
}

fn bar_px(scale: f64) -> i32 {
    (BAR * scale).round() as i32
}

/// Retângulo externo (x, y, l, a) em pixels físicos, sempre inteiro dentro da área útil `wa`.
/// `extra` = moldura do Windows + faixa do endereço; `over` = janela de origem, para centralizar.
fn place(f: Features, scale: f64, extra: (i32, i32), wa: (i32, i32, i32, i32), over: (i32, i32, i32, i32)) -> (i32, i32, i32, i32) {
    let (l, t, r, b) = wa;
    let (cw, ch) = f.size.unwrap_or((960, 720));
    let px = |v: u32| (v.clamp(100, 20_000) as f64 * scale).round() as i32;
    let w = (px(cw) + extra.0).min(r - l);
    let h = (px(ch) + extra.1).min(b - t);
    let (x, y) = match f.pos {
        Some((x, y)) => ((x as f64 * scale).round() as i32, (y as f64 * scale).round() as i32),
        None => (over.0 + (over.2 - w) / 2, over.1 + (over.3 - h) / 2),
    };
    (x.clamp(l, r - w), y.clamp(t, b - h), w, h)
}

/// `window.open` com características de janela? Links e `window.open` simples devolvem None.
unsafe fn features(args: &ICoreWebView2NewWindowRequestedEventArgs) -> Option<Features> {
    let f = args.WindowFeatures().ok()?;
    let flag = |g: &dyn Fn(*mut windows::core::BOOL) -> windows::core::Result<()>| {
        let mut b = windows::core::BOOL::default();
        g(&mut b).is_ok() && b.as_bool()
    };
    let num = |g: &dyn Fn(*mut u32) -> windows::core::Result<()>| {
        let mut n = 0u32;
        let _ = g(&mut n);
        n
    };
    let (has_pos, has_size) = (flag(&|p| f.HasPosition(p)), flag(&|p| f.HasSize(p)));
    if !has_pos && !has_size && flag(&|p| f.ShouldDisplayToolbar(p)) {
        return None;
    }
    Some(Features {
        // Coordenadas negativas (monitor à esquerda) chegam como u32.
        pos: has_pos.then(|| (num(&|p| f.Left(p)) as i32, num(&|p| f.Top(p)) as i32)),
        size: has_size.then(|| (num(&|p| f.Width(p)), num(&|p| f.Height(p)))),
    })
}

impl App {
    /// Pop-ups e links target=_blank: preserva window.opener (OAuth, logins…) sem reentrância COM.
    pub unsafe fn hook_new_window(&self, core: &ICoreWebView2, tid: &str, sh: &Rc<TabShared>) -> windows::core::Result<()> {
        let (jobs, proxy, opener, sh) = (self.pop_jobs.clone(), self.proxy.clone(), tid.to_string(), sh.clone());
        let mut tok = 0i64;
        core.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |sender, args| {
                let Some(args) = args else { return Ok(()) };
                args.SetHandled(true)?;
                if sh.access.restricted() {
                    let uri = pw(|p| args.Uri(p));
                    if browser::is_allowed_url(&uri) {
                        if let Some(wv) = sender {
                            let _ = wv.Navigate(&HSTRING::from(&uri));
                        }
                    }
                    return Ok(());
                }
                // A janela própria recebe o mouse direto do Windows: ali o Ctrl é lido na hora.
                let background = comp::background_click() || (sh.own_window && key_down(VK_CONTROL.0));
                let mut asked = windows::core::BOOL::default();
                let _ = args.IsUserInitiated(&mut asked);
                // Sem clique do usuário (anúncio, popunder) nunca ganha janela por cima: continua em aba.
                let window = if background || !asked.as_bool() { None } else { features(&args) };
                jobs.borrow_mut().push_back(Job::Open(PendingPopup {
                    uri: pw(|p| args.Uri(p)),
                    deferral: args.GetDeferral()?,
                    args,
                    opener: opener.clone(),
                    proxy: proxy.clone(),
                    attached: false,
                    background,
                    window,
                }));
                let _ = proxy.send_event(Ev::Popup);
                Ok(())
            })),
            &mut tok,
        )
    }

    pub fn popup_run(&mut self, target: &EventLoopWindowTarget<Ev>) {
        let job = self.pop_jobs.borrow_mut().pop_front();
        // Conta desde o pedido: num PC lento a janela demora a ligar e pareceria página de extensão.
        if matches!(job, Some(Job::Open(_))) {
            self.popup_at = Some(Instant::now());
        }
        match job {
            Some(Job::Open(p)) if p.window.is_some() => self.popup_window(target, p),
            Some(Job::Open(p)) => self.popup_tab(p),
            Some(Job::Tab(p, wv)) => self.attach_tab(p, wv),
            Some(Job::Window(p, win, ctrl)) => self.attach_window(p, win, ctrl),
            Some(Job::Bar(id)) => {
                let bar = self.pops.get(&id).and_then(|p| self.sub_webview(&p.win, "pop.html", false, |_| Ev::PopBar));
                if let Some(p) = self.pops.get_mut(&id) {
                    p.bar = bar;
                    p.layout();
                    p.focus();
                }
            }
            None => {}
        }
    }

    /// Os scripts precisam estar registrados antes de vincular a nova WebView; aí `job` entra na fila.
    fn popup_scripts(core: &ICoreWebView2, jobs: Queue, proxy: EventLoopProxy<Ev>, job: Job) {
        unsafe {
            let _ = core.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(extensions::WINDOW_JS),
                &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(|_, _| Ok(()))),
            );
            let _ = core.AddScriptToExecuteOnDocumentCreated(
                &HSTRING::from(passwords::TAB_JS),
                &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |err, _| {
                    err?;
                    jobs.borrow_mut().push_back(job);
                    let _ = proxy.send_event(Ev::Popup);
                    Ok(())
                })),
            );
        }
    }

    fn popup_tab(&self, popup: PendingPopup) {
        let (jobs, proxy) = (self.pop_jobs.clone(), self.proxy.clone());
        let _ = self.comp.create_popup_webview(&self.env, self.tab_background(), move |wv| {
            let Ok(wv) = wv else { return };
            let core = wv.webview();
            unsafe { add_volume_js(&core) };
            Self::popup_scripts(&core, jobs, proxy, Job::Tab(popup, wv));
        });
    }

    fn attach_tab(&mut self, mut popup: PendingPopup, wv: comp::CompWebView) {
        self.popup_seq += 1;
        let id = format!("p{}", self.popup_seq);
        let Ok((tab, _send)) = self.prepare_webview(wv, &id, Some(&popup.uri), false, None) else { return };
        if !self.link_popup(&mut popup, &tab.wv.webview(), &tab.sh) {
            return;
        }
        tab.wv.set_memory_low(true);
        self.tabs.insert(id.clone(), tab);
        self.emit(json!({"t":"popup","id":id,"url":popup.uri,"opener":popup.opener,"bg":popup.background}));
    }

    /// Entrega a WebView ao pedido da página. O WebView2 troca o documento (e o alvo do DevTools) aqui.
    fn link_popup(&mut self, popup: &mut PendingPopup, core: &ICoreWebView2, sh: &Rc<TabShared>) -> bool {
        unsafe {
            if !popup.uri.is_empty() {
                geo::sync_webview(core, &sh.geo_applied, &self.geo.borrow(), &popup.uri, true);
            }
            if popup.args.SetNewWindow(core).is_err() {
                return false;
            }
        }
        popup.attached = true;
        self.popup_at = Some(Instant::now());
        true
    }

    fn popup_window(&mut self, target: &EventLoopWindowTarget<Ev>, popup: PendingPopup) {
        use tao::platform::windows::{IconExtWindows, WindowExtWindows};
        let Some(f) = popup.window else { return };
        let dark = self.sub_cfg["dark"].as_bool().unwrap_or(true);
        let host = host_of(&popup.uri).to_string();
        let Ok(win) = WindowBuilder::new()
            .with_title(if host.is_empty() { "Solas".to_string() } else { host })
            .with_theme(Some(if dark { tao::window::Theme::Dark } else { tao::window::Theme::Light }))
            .with_background_color(if dark { (28, 28, 28, 255) } else { (253, 253, 253, 255) })
            .with_window_icon(tao::window::Icon::from_resource(1, None).ok())
            .with_visible(false)
            .build(target)
        else {
            return;
        };
        // Janela de origem: outro pop-up ou a principal.
        let from = self.pops.get(&popup.opener).map(|p| &p.win).unwrap_or(&self.window);
        let (op, os, scale) = (from.outer_position().unwrap_or_default(), from.outer_size(), from.scale_factor());
        let over = (op.x, op.y, os.width as i32, os.height as i32);
        let (cx, cy) = f.pos.map(|(x, y)| ((x as f64 * scale) as i32, (y as f64 * scale) as i32)).unwrap_or((over.0 + over.2 / 2, over.1 + over.3 / 2));
        let wa = system::work_area_at(cx, cy);
        let scale = system::scale_at(cx, cy);
        let (outer, inner) = (win.outer_size(), win.inner_size());
        let frame = (outer.width as i32 - inner.width as i32, outer.height as i32 - inner.height as i32);
        let (x, y, w, h) = place(f, scale, (frame.0, frame.1 + bar_px(scale)), (wa.left, wa.top, wa.right, wa.bottom), over);
        system::place_hidden(win.hwnd() as isize, x, y, w, h);

        let (jobs, proxy, comp) = (self.pop_jobs.clone(), self.proxy.clone(), self.comp.clone());
        let _ = self.comp.create_window_webview(&self.env, win.hwnd() as isize, move |ctrl| {
            let Ok(ctrl) = ctrl else { return };
            comp.dispatch(move || {
                let Ok(core) = (unsafe { ctrl.CoreWebView2() }) else { return };
                Self::popup_scripts(&core, jobs, proxy, Job::Window(popup, win, ctrl));
            });
        });
    }

    fn attach_window(&mut self, mut popup: PendingPopup, win: Window, ctrl: ICoreWebView2Controller) {
        let Ok(core) = (unsafe { ctrl.CoreWebView2() }) else { return };
        self.popup_seq += 1;
        let id = format!("w{}", self.popup_seq);
        let sh = self.tab_shared(Some(&popup.uri), true, true);
        let pop = PopWin {
            bar: None,
            ctrl,
            core,
            sh,
            win,
            opener: popup.opener.clone(),
            url: "about:blank".into(),
            fullscreen: false,
        };
        let send = self.tab_sender(&id);
        unsafe {
            let _ = configure_wv(&pop.core, false);
            if self.hook_tab(&pop.core, &pop.ctrl, &id, &pop.sh, &send).is_err() {
                return;
            }
        }
        pop.layout();
        if !self.link_popup(&mut popup, &pop.core, &pop.sh) {
            return;
        }
        // Conclui o pedido já: a página abre enquanto a faixa do endereço é montada.
        drop(popup);
        self.track_target(&id, &pop.core, &pop.sh, None);
        pop.win.set_visible(true);
        system::foreground(pop.hwnd());
        pop.focus();
        self.pops.insert(id.clone(), pop);
        self.pop_jobs.borrow_mut().push_back(Job::Bar(id));
        let _ = self.proxy.send_event(Ev::Popup);
    }

    /// Eventos da página de uma janela própria (os mesmos das abas; ela só não passa pela barra).
    pub fn pop_event(&mut self, id: &str, e: TabEv) {
        let cfg = self.sub_cfg.clone();
        let Some(p) = self.pops.get_mut(id) else { return };
        match e {
            TabEv::Title(t) => {
                let t = if t.trim().is_empty() { host_of(&p.url).to_string() } else { t };
                p.win.set_title(&format!("{t} · Solas"));
            }
            TabEv::Url(u, _) => {
                p.url = u;
                p.sync_bar(&cfg);
                let z = zoom_host(&p.url).and_then(|h| self.zooms.get(&h).copied()).unwrap_or(1.0);
                if (p.sh.zoom.get() - z).abs() > 0.001 {
                    p.sh.zoom.set(z);
                    unsafe {
                        let _ = p.ctrl.SetZoomFactor(z);
                    }
                }
            }
            TabEv::Fullscreen(on) => {
                p.fullscreen = on;
                p.win.set_fullscreen(on.then_some(Fullscreen::Borderless(None)));
                p.layout();
            }
            TabEv::Accel(k) if k == "ctrl+w" => self.pop_close(id),
            TabEv::CloseReq => self.pop_close(id),
            TabEv::Crashed(k) if k == "exited" => {
                *p.sh.geo_applied.borrow_mut() = None;
                unsafe {
                    let _ = p.core.Reload();
                }
            }
            TabEv::Pw(m, src) => self.on_tab_pw(id, &m, &src),
            TabEv::Addr(m, src) => self.on_tab_addr(id, &m, &src),
            _ => {}
        }
    }

    pub fn pop_window_event(&mut self, id: &str, event: &WindowEvent) {
        let Some(p) = self.pops.get(id) else { return };
        match event {
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => p.layout(),
            WindowEvent::Moved(_) => unsafe {
                let _ = p.ctrl.NotifyParentWindowPositionChanged();
            },
            WindowEvent::Focused(true) => p.focus(),
            WindowEvent::CloseRequested => self.pop_close(id),
            _ => {}
        }
    }

    pub fn pop_bars(&self) {
        for p in self.pops.values() {
            p.sync_bar(&self.sub_cfg);
        }
    }

    /// Fecha só o pop-up. O foco volta para quem o abriu, se era ele que estava na frente.
    fn pop_close(&mut self, id: &str) {
        use tao::platform::windows::WindowExtWindows;
        let Some(pop) = self.pops.remove(id) else { return };
        // Janela de login que fecha sozinha logo após enviar: deu certo.
        if self.pw_sent.get(id).is_some_and(|p| p.at.elapsed() < Duration::from_secs(10)) {
            self.pw_ask(id);
        }
        self.pw_sent.remove(id);
        self.pw_last.remove(id);
        let front = system::is_foreground(pop.hwnd());
        let opener = pop.opener.clone();
        if front {
            if let Some(p) = self.pops.get(&opener) {
                system::foreground(p.hwnd());
                p.focus();
            } else if !self.in_tray {
                system::foreground(self.window.hwnd() as isize);
                if self.shown.as_deref() == Some(opener.as_str()) && !self.overlay {
                    if let Some(t) = self.shown_tab() {
                        t.wv.focus();
                    }
                }
            }
        }
        if self.bdl.borrow().has_tab_active(id) {
            // Ainda baixando: fica oculta até terminar, como as abas.
            pop.win.set_visible(false);
            self.draining_tabs.insert(id.to_string(), Drain::Pop(pop));
        }
    }

    /// WebView de uma aba ou de uma janela própria.
    pub fn page_core(&self, id: &str) -> Option<ICoreWebView2> {
        self.tabs.get(id).map(|t| t.wv.webview()).or_else(|| self.pops.get(id).map(|p| p.core.clone()))
    }

    /// Descobre o alvo desta WebView no motor (ver `ext_watch_pages`). Com `gone`, só confirma se a página
    /// morreu mesmo: ao ligar um pop-up o WebView2 troca o alvo, e o antigo some com a página viva.
    pub fn track_target(&self, id: &str, core: &ICoreWebView2, sh: &Rc<TabShared>, gone: Option<String>) {
        let (own, shared, send) = (self.own_targets.clone(), sh.clone(), self.tab_sender(id));
        let send2 = send.clone();
        let checking = gone.is_some();
        let r = unsafe {
            core.CallDevToolsProtocolMethod(
                windows::core::w!("Target.getTargetInfo"),
                windows::core::w!("{}"),
                &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_, out| {
                    let v: Value = serde_json::from_str(&out.to_string()).unwrap_or_default();
                    match v["targetInfo"]["targetId"].as_str() {
                        Some(t) if gone.as_deref() != Some(t) => {
                            own.borrow_mut().insert(t.to_string());
                            *shared.target.borrow_mut() = t.to_string();
                        }
                        _ if gone.is_some() => send(TabEv::CloseReq),
                        _ => {}
                    }
                    Ok(())
                })),
            )
        };
        if checking && r.is_err() {
            send2(TabEv::CloseReq);
        }
    }

    pub fn target_gone(&mut self, target: String) {
        self.own_targets.borrow_mut().remove(&target);
        // Aba fechada ou recriada pelo Solas já não está aqui com este alvo.
        let hit = self.pages().find(|(_, _, sh)| *sh.target.borrow() == target).map(|(id, core, sh)| (id.clone(), core, sh.clone()));
        if let Some((id, core, sh)) = hit {
            sh.target.borrow_mut().clear();
            self.track_target(&id, &core, &sh, Some(target));
        }
    }

    /// Todas as páginas do usuário: abas e janelas próprias.
    pub fn pages(&self) -> impl Iterator<Item = (&String, ICoreWebView2, &Rc<TabShared>)> {
        self.tabs.iter().map(|(id, t)| (id, t.wv.webview(), &t.sh)).chain(self.pops.iter().map(|(id, p)| (id, p.core.clone(), &p.sh)))
    }

    /// Um pop-up acabou de abrir e o alvo dele pode ainda não ser conhecido: atualiza antes de julgar
    /// que uma página solta é de extensão. Devolve false se não há o que esperar.
    pub fn popup_settling(&self) -> bool {
        if !self.popup_at.is_some_and(|t| t.elapsed() < Duration::from_secs(30)) {
            return false;
        }
        for (id, core, sh) in self.pages() {
            if id.starts_with(['p', 'w']) && !sh.suspended.get() {
                self.track_target(id, &core, sh, None);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WA: (i32, i32, i32, i32) = (0, 0, 1920, 1040);
    const OVER: (i32, i32, i32, i32) = (100, 100, 1000, 800);

    #[test]
    fn popup_respeita_tamanho_posicao_e_tela() {
        let f = |pos, size| Features { pos, size };
        assert_eq!(place(f(Some((200, 150)), Some((520, 640))), 1.0, (16, 75), WA, OVER), (200, 150, 536, 715));
        // Escala do monitor vale para tamanho e posição.
        assert_eq!(place(f(Some((100, 50)), Some((400, 300))), 1.5, (16, 80), WA, OVER), (150, 75, 616, 530));
        // Sem posição: centralizado na janela de origem.
        assert_eq!(place(f(None, Some((484, 325))), 1.0, (16, 75), WA, OVER), (350, 300, 500, 400));
        // Maior que a tela ou fora dela: cabe inteiro na área útil.
        assert_eq!(place(f(Some((-5000, -5000)), Some((9000, 9000))), 1.0, (16, 75), WA, OVER), (0, 0, 1920, 1040));
        assert_eq!(place(f(Some((5000, 5000)), Some((10, 10))), 1.0, (16, 75), WA, OVER), (1804, 865, 116, 175));
    }
}

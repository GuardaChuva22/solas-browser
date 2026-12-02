//! Composição visual da janela principal (Windows.UI.Composition + WebView2 CompositionController).
//!
//! Árvore de visuais única sobre a janela principal:
//!   root (ContainerVisual)
//!     ├─ tab_slot  (ContainerVisual, deslocado e recortado nos cantos arredondados de #stage)
//!     │    └─ visual da aba ativa (ao vivo, 60/120 fps, sem mover nem esconder HWND)
//!     ├─ blur_slot (ContainerVisual, recortado a #stage, com SpriteVisuals de Gaussian Blur GPU
//!     │             via CompositionBackdropBrush atrás de cada painel .glass aberto)
//!     └─ ui_slot   (ContainerVisual da moldura HTML transparente — SEMPRE por cima das abas)
//!
//! Benefícios:
//! - Zero piscadas ao abrir/fechar painéis, menus ou barra de endereço (nenhum HWND muda de lugar/Z).
//! - Vídeos e animações continuam rodando ao vivo embaixo do vidro desfocado na GPU.
//! - Cantos arredondados reais nas páginas (CompositionRoundedRectangleGeometry).
//! - Mouse, roda, cursor, foco e arrastar-e-soltar (IDropTarget) roteados com precisão entre UI e aba.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc;

use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{implement, Interface, Ref, Result as WinResult, GUID, HSTRING, PCWSTR, PWSTR};
use windows::Foundation::{IPropertyValue, PropertyValue};
use windows::Graphics::Effects::{
    IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectSource_Impl, IGraphicsEffect_Impl,
};
use windows::System::DispatcherQueueController;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::{
    CompositionBrush, CompositionEffectBrush, CompositionEffectSourceParameter,
    CompositionGeometricClip, CompositionRoundedRectangleGeometry, Compositor, ContainerVisual,
    SpriteVisual,
};
use windows::Win32::Foundation::{
    E_INVALIDARG, E_POINTER, E_UNEXPECTED, HWND, LPARAM, LRESULT, POINT, POINTL, RECT, WPARAM,
};
use windows::Win32::Globalization::{GetUserDefaultUILanguage, LCIDToLocaleName, LOCALE_ALLOW_NEUTRAL_NAMES};
use windows::Win32::Graphics::Direct2D::{
    CLSID_D2D1GaussianBlur, D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED,
    D2D1_GAUSSIANBLUR_PROP_BORDER_MODE, D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION,
    D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION,
};
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::{
    CoCreateInstance, IDataObject, CLSCTX_INPROC_SERVER, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL,
};
use windows::Win32::System::Ole::{
    IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop, CF_HDROP,
    DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_NONE,
};
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP, IDropTargetHelper};

/// `CLSID_DragDropHelper` (`{4657278A-411B-11d2-839A-00C04FD918D0}` em ShObjIdl_core.h).
const CLSID_DRAG_DROP_HELPER: GUID = GUID::from_u128(0x4657278a_411b_11d2_839a_00c04fd918d0);
use windows::Win32::System::SystemServices::{
    MK_LBUTTON, MK_MBUTTON, MK_RBUTTON, MK_XBUTTON1, MK_XBUTTON2, MODIFIERKEYS_FLAGS,
};
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::Graphics::Direct2D::{
    IGraphicsEffectD2D1Interop, IGraphicsEffectD2D1Interop_Impl, GRAPHICS_EFFECT_PROPERTY_MAPPING,
    GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT,
};
use windows::Win32::System::WinRT::{
    CreateDispatcherQueueController, DispatcherQueueOptions, DQTAT_COM_NONE, DQTYPE_THREAD_CURRENT,
};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetCapture, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows_numerics::{Vector2, Vector3};

const SUBCLASS_ID: usize = 0x534F_4C41; // "SOLA"
const WM_APP_DISPATCH: u32 = WM_APP + 42;
const MAX_LOCALE_NAME: usize = 85;

// ───────────────────────── efeito Gaussian Blur (Direct2D interop) ─────────────────────────

#[implement(IGraphicsEffect, IGraphicsEffectSource, IGraphicsEffectD2D1Interop)]
struct GaussianBlurEffect {
    name: RefCell<HSTRING>,
    blur_amount: f32,
    source: CompositionEffectSourceParameter,
}

impl IGraphicsEffect_Impl for GaussianBlurEffect_Impl {
    fn Name(&self) -> WinResult<HSTRING> {
        Ok(self.name.borrow().clone())
    }
    fn SetName(&self, name: &HSTRING) -> WinResult<()> {
        *self.name.borrow_mut() = name.clone();
        Ok(())
    }
}

impl IGraphicsEffectSource_Impl for GaussianBlurEffect_Impl {}

impl IGraphicsEffectD2D1Interop_Impl for GaussianBlurEffect_Impl {
    fn GetEffectId(&self) -> WinResult<GUID> {
        Ok(CLSID_D2D1GaussianBlur)
    }

    fn GetNamedPropertyMapping(
        &self,
        name: &PCWSTR,
        index: *mut u32,
        mapping: *mut GRAPHICS_EFFECT_PROPERTY_MAPPING,
    ) -> WinResult<()> {
        let s = unsafe { name.to_string().unwrap_or_default() };
        let prop = match s.as_str() {
            "BlurAmount" => D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0 as u32,
            "Optimization" => D2D1_GAUSSIANBLUR_PROP_OPTIMIZATION.0 as u32,
            "BorderMode" => D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0 as u32,
            _ => return Err(E_INVALIDARG.into()),
        };
        unsafe {
            if !index.is_null() {
                *index = prop;
            }
            if !mapping.is_null() {
                *mapping = GRAPHICS_EFFECT_PROPERTY_MAPPING_DIRECT;
            }
        }
        Ok(())
    }

    fn GetPropertyCount(&self) -> WinResult<u32> {
        Ok(3)
    }

    fn GetProperty(&self, index: u32) -> WinResult<IPropertyValue> {
        let val = match index {
            0 => PropertyValue::CreateSingle(self.blur_amount)?,
            1 => PropertyValue::CreateUInt32(D2D1_GAUSSIANBLUR_OPTIMIZATION_BALANCED.0 as u32)?,
            // D2D1_BORDER_MODE_HARD = 1 (evita borda escura no contorno do vidro)
            2 => PropertyValue::CreateUInt32(1)?,
            _ => return Err(E_INVALIDARG.into()),
        };
        val.cast()
    }

    fn GetSource(&self, index: u32) -> WinResult<IGraphicsEffectSource> {
        if index == 0 {
            self.source.cast()
        } else {
            Err(E_INVALIDARG.into())
        }
    }

    fn GetSourceCount(&self) -> WinResult<u32> {
        Ok(1)
    }
}

fn create_blur_brush(compositor: &Compositor, sigma: f32) -> WinResult<CompositionEffectBrush> {
    let source = CompositionEffectSourceParameter::Create(&HSTRING::from("Backdrop"))?;
    let effect: IGraphicsEffect = GaussianBlurEffect {
        name: RefCell::new(HSTRING::from("Blur")),
        blur_amount: sigma,
        source,
    }
    .into();
    let factory = compositor.CreateEffectFactory(&effect)?;
    let brush = factory.CreateBrush()?;
    let backdrop = compositor.CreateBackdropBrush()?;
    let backdrop_brush: CompositionBrush = backdrop.cast()?;
    brush.SetSourceParameter(&HSTRING::from("Backdrop"), &backdrop_brush)?;
    Ok(brush)
}

// ───────────────────────── ambiente WebView2 compartilhado ─────────────────────────

/// Cria o ambiente WebView2 compartilhado entre a janela principal (composição)
/// e as janelas auxiliares (wry).
pub fn create_environment(data_dir: &Path, browser_args: &str) -> WinResult<ICoreWebView2Environment> {
    let (tx, rx) = mpsc::channel();
    let options = CoreWebView2EnvironmentOptions::default();
    unsafe {
        options.set_additional_browser_arguments(browser_args.to_string());
        let lcid = GetUserDefaultUILanguage();
        let mut lang = [0u16; MAX_LOCALE_NAME];
        let len = LCIDToLocaleName(lcid as u32, Some(&mut lang), LOCALE_ALLOW_NEUTRAL_NAMES);
        if len > 1 {
            options.set_language(String::from_utf16_lossy(&lang[..(len as usize - 1)]));
        }
        options.set_scroll_bar_style(COREWEBVIEW2_SCROLLBAR_STYLE_DEFAULT);

        let dir_h = HSTRING::from(data_dir);
        CreateCoreWebView2EnvironmentWithOptions(
            PCWSTR::null(),
            &dir_h,
            &ICoreWebView2EnvironmentOptions::from(options),
            &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |err, env| {
                let r = (|| {
                    err?;
                    env.ok_or_else(|| windows::core::Error::from(E_POINTER))
                })();
                tx.send(r).map_err(|_| windows::core::Error::from(E_UNEXPECTED))
            })),
        )?;
    }
    webview2_com::wait_with_pump(rx).map_err(|e| match e {
        webview2_com::Error::WindowsError(we) => we,
        _ => windows::core::Error::from(E_UNEXPECTED),
    })?
}

// ───────────────────────── cookie helper (para downloads de vídeo) ─────────────────────────

pub struct CookieEntry {
    pub domain: String,
    pub path: String,
    pub secure: bool,
    pub http_only: bool,
    pub expires: i64,
    pub name: String,
    pub value: String,
}

// ───────────────────────── CompWebView ─────────────────────────

/// Uma WebView2 em modo de composição (UI ou aba).
pub struct CompWebView {
    pub comp: ICoreWebView2CompositionController,
    pub ctrl: ICoreWebView2Controller,
    pub wv: ICoreWebView2,
    pub visual: ContainerVisual,
    cursor: Rc<Cell<isize>>,
}

impl Drop for CompWebView {
    fn drop(&mut self) {
        unsafe {
            let _ = self.comp.SetRootVisualTarget(None);
            let _ = self.ctrl.Close();
        }
    }
}

impl CompWebView {
    pub fn webview(&self) -> ICoreWebView2 {
        self.wv.clone()
    }

    pub fn controller(&self) -> ICoreWebView2Controller {
        self.ctrl.clone()
    }

    pub fn set_bounds(&self, l: i32, t: i32, w: i32, h: i32) {
        unsafe {
            let _ = self.ctrl.SetBounds(RECT {
                left: l,
                top: t,
                right: l + w.max(1),
                bottom: t + h.max(1),
            });
        }
    }

    pub fn set_visible(&self, visible: bool) {
        unsafe {
            let _ = self.ctrl.SetIsVisible(visible);
        }
    }

    pub fn focus(&self) {
        unsafe {
            let _ = self.ctrl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }

    pub fn evaluate_script(&self, js: &str) {
        unsafe {
            let _ = self.wv.ExecuteScript(
                &HSTRING::from(js),
                &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))),
            );
        }
    }

    pub fn load_url(&self, url: &str) {
        unsafe {
            let _ = self.wv.Navigate(&HSTRING::from(url));
        }
    }

    pub fn go_back(&self) {
        unsafe {
            let _ = self.wv.GoBack();
        }
    }

    pub fn go_forward(&self) {
        unsafe {
            let _ = self.wv.GoForward();
        }
    }

    pub fn can_go_back(&self) -> bool {
        let mut b = windows::core::BOOL::default();
        unsafe { self.wv.CanGoBack(&mut b).is_ok() && b.as_bool() }
    }

    pub fn can_go_forward(&self) -> bool {
        let mut b = windows::core::BOOL::default();
        unsafe { self.wv.CanGoForward(&mut b).is_ok() && b.as_bool() }
    }

    pub fn reload(&self) {
        unsafe {
            let _ = self.wv.Reload();
        }
    }

    pub fn stop(&self) {
        unsafe {
            let _ = self.wv.Stop();
        }
    }

    pub fn open_devtools(&self) {
        unsafe {
            let _ = self.wv.OpenDevToolsWindow();
        }
    }

    pub fn print(&self) {
        unsafe {
            if let Ok(w16) = self.wv.cast::<ICoreWebView2_16>() {
                let _ = w16.ShowPrintUI(COREWEBVIEW2_PRINT_DIALOG_KIND_BROWSER);
            }
        }
    }

    pub fn set_memory_low(&self, low: bool) {
        unsafe {
            if let Ok(w19) = self.wv.cast::<ICoreWebView2_19>() {
                let lvl = if low {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
                } else {
                    COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
                };
                let _ = w19.SetMemoryUsageTargetLevel(lvl);
            }
        }
    }

    pub fn cookies_for_url(&self, url: &str) -> Vec<CookieEntry> {
        let Ok(w2) = self.wv.cast::<ICoreWebView2_2>() else { return Vec::new() };
        let Ok(mgr) = (unsafe { w2.CookieManager() }) else { return Vec::new() };
        let (tx, rx) = mpsc::channel();
        let ok = unsafe {
            mgr.GetCookies(
                &HSTRING::from(url),
                &GetCookiesCompletedHandler::create(Box::new(move |err, list| {
                    let mut out = Vec::new();
                    if err.is_ok() {
                        if let Some(list) = list {
                            let mut n = 0u32;
                            if list.Count(&mut n).is_ok() {
                                for i in 0..n {
                                    if let Ok(c) = list.GetValueAtIndex(i) {
                                        let get_s = |f: fn(&ICoreWebView2Cookie, *mut PWSTR) -> WinResult<()>| {
                                            let mut p = PWSTR::null();
                                            if f(&c, &mut p).is_ok() { take_pwstr(p) } else { String::new() }
                                        };
                                        let domain = get_s(|c, p| c.Domain(p));
                                        let path = get_s(|c, p| c.Path(p));
                                        let name = get_s(|c, p| c.Name(p));
                                        let value = get_s(|c, p| c.Value(p));
                                        let mut sec = windows::core::BOOL::default();
                                        let mut http = windows::core::BOOL::default();
                                        let mut sess = windows::core::BOOL::default();
                                        let mut exp = 0.0f64;
                                        let _ = c.IsSecure(&mut sec);
                                        let _ = c.IsHttpOnly(&mut http);
                                        let _ = c.IsSession(&mut sess);
                                        let _ = c.Expires(&mut exp);
                                        let expires = if sess.as_bool() || exp < 0.0 { 0 } else { exp as i64 };
                                        out.push(CookieEntry {
                                            domain,
                                            path,
                                            secure: sec.as_bool(),
                                            http_only: http.as_bool(),
                                            expires,
                                            name,
                                            value,
                                        });
                                    }
                                }
                            }
                        }
                    }
                    let _ = tx.send(out);
                    Ok(())
                })),
            )
            .is_ok()
        };
        if !ok {
            return Vec::new();
        }
        webview2_com::wait_with_pump(rx).unwrap_or_default()
    }

    fn target_ref(&self) -> TargetRef {
        TargetRef {
            comp: self.comp.clone(),
            ctrl: self.ctrl.clone(),
            cursor: self.cursor.clone(),
        }
    }
}

// ───────────────────────── roteador de entrada (mouse, foco, cursor, DnD) ─────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Target {
    Ui,
    Tab,
}

#[derive(Clone)]
struct TargetRef {
    comp: ICoreWebView2CompositionController,
    ctrl: ICoreWebView2Controller,
    cursor: Rc<Cell<isize>>,
}

struct RouterState {
    hwnd: HWND,
    ui: Option<TargetRef>,
    tab: Option<TargetRef>,
    stage_rect: RECT,
    overlay: bool,
    resizable: bool,
    scale: f64,
    hovered: Option<Target>,
    captured: Option<Target>,
    focused: Target,
    tracking_leave: bool,
    dispatch_queue: VecDeque<Box<dyn FnOnce()>>,
    /// Retângulo (px físicos) da Área de IA quando aberta — habilita drop nativo `CF_HDROP` sem latência IPC do Chromium.
    ai_drop_rect: Option<RECT>,
    /// Callback disparado instantaneamente (<1ms) quando arquivos locais são soltos sobre `ai_drop_rect`.
    on_ai_file_drop: Option<Rc<dyn Fn(f64, f64, Vec<String>)>>,
}

impl RouterState {
    fn get(&self, t: Target) -> Option<TargetRef> {
        match t {
            Target::Ui => self.ui.clone(),
            Target::Tab => self.tab.clone(),
        }
    }

    fn hit_test(&self, pt: POINT) -> Target {
        if self.overlay || self.tab.is_none() {
            return Target::Ui;
        }
        if self.resizable {
            let mut wr = RECT::default();
            if unsafe { GetClientRect(self.hwnd, &mut wr) }.is_ok() {
                let e = (5.0 * self.scale).ceil() as i32;
                let c = (12.0 * self.scale).ceil() as i32;
                if pt.x < e || pt.x >= wr.right - e || pt.y < e || pt.y >= wr.bottom - e {
                    return Target::Ui;
                }
                if (pt.x < c || pt.x >= wr.right - c) && (pt.y < c || pt.y >= wr.bottom - c) {
                    return Target::Ui;
                }
            }
        }
        if pt.x >= self.stage_rect.left
            && pt.x < self.stage_rect.right
            && pt.y >= self.stage_rect.top
            && pt.y < self.stage_rect.bottom
        {
            Target::Tab
        } else {
            Target::Ui
        }
    }

    fn to_local(&self, t: Target, pt: POINT) -> POINT {
        match t {
            Target::Ui => pt,
            Target::Tab => POINT {
                x: pt.x - self.stage_rect.left,
                y: pt.y - self.stage_rect.top,
            },
        }
    }

    fn apply_cursor(&self, t: Target) {
        if let Some(tr) = self.get(t) {
            let h = tr.cursor.get();
            if h != 0 {
                unsafe {
                    SetCursor(Some(HCURSOR(h as _)));
                }
            }
        }
    }
}

fn default_arrow_cursor() -> isize {
    unsafe { LoadCursorW(None, IDC_ARROW).map(|c| c.0 as isize).unwrap_or(0) }
}

fn lparam_point(lp: LPARAM) -> POINT {
    let raw = lp.0 as u32;
    POINT {
        x: (raw & 0xFFFF) as u16 as i16 as i32,
        y: ((raw >> 16) & 0xFFFF) as u16 as i16 as i32,
    }
}

unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _uid: usize,
    ref_data: usize,
) -> LRESULT {
    let rc_ptr = ref_data as *const RefCell<RouterState>;
    if rc_ptr.is_null() {
        return DefSubclassProc(hwnd, msg, wp, lp);
    }

    match msg {
        WM_APP_DISPATCH => {
            loop {
                let job = { (*rc_ptr).borrow_mut().dispatch_queue.pop_front() };
                let Some(f) = job else { break };
                f();
            }
            return LRESULT(0);
        }

        WM_DESTROY => {
            let _ = RevokeDragDrop(hwnd);
            let _ = RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID);
            // Solta a referência Rc segurada pela subclasse.
            drop(Rc::from_raw(rc_ptr));
            return DefSubclassProc(hwnd, msg, wp, lp);
        }

        WM_MOVE | WM_MOVING => {
            let (ui, tab) = {
                let r = (*rc_ptr).borrow();
                (r.ui.clone(), r.tab.clone())
            };
            if let Some(u) = ui {
                let _ = u.ctrl.NotifyParentWindowPositionChanged();
            }
            if let Some(t) = tab {
                let _ = t.ctrl.NotifyParentWindowPositionChanged();
            }
            return DefSubclassProc(hwnd, msg, wp, lp);
        }

        WM_SETFOCUS => {
            let res = DefSubclassProc(hwnd, msg, wp, lp);
            let target = {
                let r = (*rc_ptr).borrow();
                let want = if r.overlay || r.tab.is_none() {
                    Target::Ui
                } else {
                    r.focused
                };
                r.get(want).or_else(|| r.ui.clone())
            };
            if let Some(tr) = target {
                let _ = tr.ctrl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
            }
            return res;
        }

        WM_SETCURSOR => {
            if (lp.0 & 0xFFFF) as u32 == HTCLIENT {
                let cursor_h = {
                    let r = (*rc_ptr).borrow();
                    let t = r.captured.or(r.hovered).unwrap_or_else(|| {
                        let mut pt = POINT::default();
                        if GetCursorPos(&mut pt).is_ok() && ScreenToClient(hwnd, &mut pt).as_bool() {
                            r.hit_test(pt)
                        } else {
                            Target::Ui
                        }
                    });
                    r.get(t).map(|tr| tr.cursor.get()).unwrap_or(0)
                };
                if cursor_h != 0 {
                    SetCursor(Some(HCURSOR(cursor_h as _)));
                    return LRESULT(1);
                }
            }
            return DefSubclassProc(hwnd, msg, wp, lp);
        }

        WM_CAPTURECHANGED => {
            (*rc_ptr).borrow_mut().captured = None;
            return DefSubclassProc(hwnd, msg, wp, lp);
        }

        WM_MOUSELEAVE => {
            let prev = {
                let mut r = (*rc_ptr).borrow_mut();
                r.tracking_leave = false;
                r.hovered.take().and_then(|t| r.get(t))
            };
            if let Some(tr) = prev {
                let _ = tr.comp.SendMouseInput(
                    COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE,
                    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE,
                    0,
                    POINT { x: 0, y: 0 },
                );
            }
            return LRESULT(0);
        }

        WM_MOUSEMOVE
        | WM_LBUTTONDOWN
        | WM_LBUTTONUP
        | WM_LBUTTONDBLCLK
        | WM_RBUTTONDOWN
        | WM_RBUTTONUP
        | WM_RBUTTONDBLCLK
        | WM_MBUTTONDOWN
        | WM_MBUTTONUP
        | WM_MBUTTONDBLCLK
        | WM_XBUTTONDOWN
        | WM_XBUTTONUP
        | WM_XBUTTONDBLCLK
        | WM_MOUSEWHEEL
        | WM_MOUSEHWHEEL => {
            let mut pt = lparam_point(lp);
            let is_wheel = msg == WM_MOUSEWHEEL || msg == WM_MOUSEHWHEEL;
            if is_wheel {
                let _ = ScreenToClient(hwnd, &mut pt);
            }
            let is_down = matches!(
                msg,
                WM_LBUTTONDOWN
                    | WM_RBUTTONDOWN
                    | WM_MBUTTONDOWN
                    | WM_XBUTTONDOWN
                    | WM_LBUTTONDBLCLK
                    | WM_RBUTTONDBLCLK
                    | WM_MBUTTONDBLCLK
                    | WM_XBUTTONDBLCLK
            );
            let is_up = matches!(
                msg,
                WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP | WM_XBUTTONUP
            );

            let mouse_data: u32 = match msg {
                WM_MOUSEWHEEL | WM_MOUSEHWHEEL => ((wp.0 >> 16) as u16 as i16 as i32) as u32,
                WM_XBUTTONDOWN | WM_XBUTTONUP | WM_XBUTTONDBLCLK => ((wp.0 >> 16) & 0xFFFF) as u32,
                _ => 0,
            };
            let vkeys = COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS((wp.0 & 0xFFFF) as i32);

            let (leave_prev, target_ref, local_pt, need_focus, need_capture, need_release) = {
                let mut r = (*rc_ptr).borrow_mut();
                if msg == WM_MOUSEMOVE && !r.tracking_leave {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                    r.tracking_leave = true;
                }

                let t = if is_down {
                    r.hit_test(pt)
                } else {
                    r.captured.unwrap_or_else(|| r.hit_test(pt))
                };

                let mut leave_prev = None;
                if msg == WM_MOUSEMOVE && r.hovered != Some(t) {
                    if let Some(old) = r.hovered {
                        leave_prev = r.get(old);
                    }
                    r.hovered = Some(t);
                    r.apply_cursor(t);
                }

                let mut need_focus = false;
                let mut need_capture = false;
                let mut need_release = false;

                if is_down {
                    r.captured = Some(t);
                    need_capture = GetCapture() != hwnd;
                    if r.focused != t {
                        r.focused = t;
                        need_focus = true;
                    }
                } else if is_up {
                    let mask = (MK_LBUTTON | MK_RBUTTON | MK_MBUTTON | MK_XBUTTON1 | MK_XBUTTON2).0 as usize;
                    if (wp.0 & mask) == 0 {
                        r.captured = None;
                        need_release = GetCapture() == hwnd;
                    }
                }

                let local = r.to_local(t, pt);
                (leave_prev, r.get(t), local, need_focus, need_capture, need_release)
            };

            if let Some(old) = leave_prev {
                let _ = old.comp.SendMouseInput(
                    COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE,
                    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE,
                    0,
                    POINT { x: 0, y: 0 },
                );
            }
            if need_capture {
                SetCapture(hwnd);
            }
            if let Some(tr) = target_ref {
                if need_focus {
                    let _ = tr.ctrl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                }
                let _ = tr.comp.SendMouseInput(
                    COREWEBVIEW2_MOUSE_EVENT_KIND(msg as i32),
                    vkeys,
                    mouse_data,
                    local_pt,
                );
            }
            if need_release {
                let _ = ReleaseCapture();
            }
            return LRESULT(0);
        }

        _ => {}
    }

    DefSubclassProc(hwnd, msg, wp, lp)
}

// ───────────────────────── Drag & Drop (IDropTarget) ─────────────────────────

fn hdrop_format() -> FORMATETC {
    FORMATETC {
        cfFormat: CF_HDROP.0,
        ptd: std::ptr::null_mut(),
        dwAspect: DVASPECT_CONTENT.0,
        lindex: -1,
        tymed: TYMED_HGLOBAL.0 as u32,
    }
}

fn has_hdrop(obj: &IDataObject) -> bool {
    let fmt = hdrop_format();
    unsafe { obj.QueryGetData(&fmt).is_ok() }
}

fn extract_hdrop_paths(obj: &IDataObject) -> Vec<String> {
    let fmt = hdrop_format();
    let Ok(mut stg) = (unsafe { obj.GetData(&fmt) }) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    unsafe {
        let hdrop = HDROP(stg.u.hGlobal.0);
        if !hdrop.0.is_null() {
            let count = DragQueryFileW(hdrop, u32::MAX, None);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, None);
                if len > 0 {
                    let mut buf = vec![0u16; len as usize + 1];
                    let got = DragQueryFileW(hdrop, i, Some(&mut buf));
                    if got > 0 {
                        let s = String::from_utf16_lossy(&buf[..got as usize]);
                        if Path::new(&s).is_file() {
                            out.push(s);
                        }
                    }
                }
            }
        }
        ReleaseStgMedium(&mut stg);
    }
    out
}

#[implement(IDropTarget)]
struct CompDropTarget {
    router: Rc<RefCell<RouterState>>,
    active: RefCell<Option<(Target, ICoreWebView2CompositionController3)>>,
    data_obj: RefCell<Option<IDataObject>>,
    has_hdrop: Cell<bool>,
    helper: Option<IDropTargetHelper>,
}

impl CompDropTarget {
    fn resolve(&self, pt: &POINTL) -> (HWND, Target, POINT, Option<ICoreWebView2CompositionController3>) {
        let r = self.router.borrow();
        let mut p = POINT { x: pt.x, y: pt.y };
        unsafe {
            let _ = ScreenToClient(r.hwnd, &mut p);
        }
        let t = r.hit_test(p);
        let local = r.to_local(t, p);
        let c3 = r
            .get(t)
            .and_then(|tr| tr.comp.cast::<ICoreWebView2CompositionController3>().ok());
        (r.hwnd, t, local, c3)
    }

    fn is_in_ai_drop(&self, t: Target, local: POINT) -> bool {
        if t != Target::Ui {
            return false;
        }
        let r = self.router.borrow();
        let Some(rect) = r.ai_drop_rect else {
            return false;
        };
        local.x >= rect.left && local.x < rect.right && local.y >= rect.top && local.y < rect.bottom
    }

    fn read_allowed(pdweffect: *mut DROPEFFECT) -> u32 {
        unsafe {
            if !pdweffect.is_null() {
                (*pdweffect).0
            } else {
                DROPEFFECT_COPY.0
            }
        }
    }

    fn copy_effect(allowed: u32) -> u32 {
        if (allowed & DROPEFFECT_COPY.0) != 0 {
            DROPEFFECT_COPY.0
        } else if allowed != 0 {
            allowed
        } else {
            DROPEFFECT_COPY.0
        }
    }
}

impl IDropTarget_Impl for CompDropTarget_Impl {
    fn DragEnter(
        &self,
        pdataobj: Ref<IDataObject>,
        grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> WinResult<()> {
        let obj = pdataobj.ok()?.clone();
        let is_hdrop = has_hdrop(&obj);
        self.has_hdrop.set(is_hdrop);
        *self.data_obj.borrow_mut() = Some(obj.clone());
        self.router.borrow_mut().captured = None;

        let (hwnd, t, local, c3) = self.resolve(pt);
        let allowed = CompDropTarget::read_allowed(pdweffect);
        // `effect` é [in, out] em OLE e em ICoreWebView2CompositionController3:
        // passar 0 fazia o Chromium intersectar com DROPEFFECT_NONE e recusar todo drop.
        let mut eff = allowed;
        if let Some(c3) = c3 {
            unsafe {
                if c3.DragEnter(&obj, grfkeystate.0, local, &mut eff).is_err() {
                    eff = DROPEFFECT_NONE.0;
                }
            }
            *self.active.borrow_mut() = Some((t, c3));
        } else {
            eff = DROPEFFECT_NONE.0;
            *self.active.borrow_mut() = None;
        }
        // Zero hesitação de cursor: na Área de IA com arquivo CF_HDROP, aceita COPY no 1º frame
        // mesmo antes do IPC assíncrono do Blink responder ao dragenter.
        if is_hdrop && eff == DROPEFFECT_NONE.0 && self.is_in_ai_drop(t, local) {
            eff = CompDropTarget::copy_effect(allowed);
        }
        if let Some(ref helper) = self.helper {
            let scr = POINT { x: pt.x, y: pt.y };
            unsafe {
                let _ = helper.DragEnter(hwnd, &obj, &scr, DROPEFFECT(eff));
            }
        }
        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = DROPEFFECT(eff);
            }
        }
        Ok(())
    }

    fn DragOver(
        &self,
        grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> WinResult<()> {
        let (_, t, local, c3) = self.resolve(pt);
        let allowed = CompDropTarget::read_allowed(pdweffect);
        let mut eff = allowed;
        let switched = self.active.borrow().as_ref().map(|(cur, _)| *cur) != Some(t);
        if switched {
            if let Some((_, old)) = self.active.borrow_mut().take() {
                unsafe {
                    let _ = old.DragLeave();
                }
            }
            if let (Some(c3), Some(obj)) = (c3, self.data_obj.borrow().clone()) {
                unsafe {
                    if c3.DragEnter(&obj, grfkeystate.0, local, &mut eff).is_err() {
                        eff = DROPEFFECT_NONE.0;
                    }
                }
                *self.active.borrow_mut() = Some((t, c3));
            } else {
                eff = DROPEFFECT_NONE.0;
            }
        } else if let Some((_, cur)) = self.active.borrow().as_ref() {
            unsafe {
                if cur.DragOver(grfkeystate.0, local, &mut eff).is_err() {
                    eff = DROPEFFECT_NONE.0;
                }
            }
        } else {
            eff = DROPEFFECT_NONE.0;
        }
        if self.has_hdrop.get() && eff == DROPEFFECT_NONE.0 && self.is_in_ai_drop(t, local) {
            eff = CompDropTarget::copy_effect(allowed);
        }
        if let Some(ref helper) = self.helper {
            let scr = POINT { x: pt.x, y: pt.y };
            unsafe {
                let _ = helper.DragOver(&scr, DROPEFFECT(eff));
            }
        }
        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = DROPEFFECT(eff);
            }
        }
        Ok(())
    }

    fn DragLeave(&self) -> WinResult<()> {
        if let Some((_, old)) = self.active.borrow_mut().take() {
            unsafe {
                let _ = old.DragLeave();
            }
        }
        self.has_hdrop.set(false);
        *self.data_obj.borrow_mut() = None;
        self.router.borrow_mut().captured = None;
        if let Some(ref helper) = self.helper {
            unsafe {
                let _ = helper.DragLeave();
            }
        }
        Ok(())
    }

    fn Drop(
        &self,
        pdataobj: Ref<IDataObject>,
        grfkeystate: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        pdweffect: *mut DROPEFFECT,
    ) -> WinResult<()> {
        let allowed = CompDropTarget::read_allowed(pdweffect);
        let obj = pdataobj.ok().ok().cloned().or_else(|| self.data_obj.borrow().clone());
        let (_, t, local, c3) = self.resolve(pt);
        let prev = self.active.borrow_mut().take();
        self.has_hdrop.set(false);
        *self.data_obj.borrow_mut() = None;
        self.router.borrow_mut().captured = None;

        // Caminho ultrarrápido (<1ms) para arquivos locais soltos na Área de IA:
        // lê CF_HDROP direto do Win32 sem marshaling lento + FileReader/Base64 no WebView2,
        // liberando o cursor do Explorer e disparando o ripple WebGL instantaneamente.
        if self.is_in_ai_drop(t, local) {
            let paths = obj.as_ref().map(extract_hdrop_paths).unwrap_or_default();
            if !paths.is_empty() {
                let eff = CompDropTarget::copy_effect(allowed);
                if let (Some(ref helper), Some(obj)) = (&self.helper, obj.as_ref()) {
                    let scr = POINT { x: pt.x, y: pt.y };
                    unsafe {
                        let _ = helper.Drop(obj, &scr, DROPEFFECT(eff));
                    }
                }
                if let Some((_, old_c)) = prev {
                    unsafe {
                        let _ = old_c.DragLeave();
                    }
                }
                let (cb, scale) = {
                    let r = self.router.borrow();
                    (r.on_ai_file_drop.clone(), r.scale.max(0.5))
                };
                if let Some(cb) = cb {
                    cb(local.x as f64 / scale, local.y as f64 / scale, paths);
                }
                unsafe {
                    if !pdweffect.is_null() {
                        *pdweffect = DROPEFFECT(eff);
                    }
                }
                return Ok(());
            }
        }

        let mut eff = allowed;
        let target = match (prev, c3) {
            (Some((old_t, old_c)), _) if old_t == t => Some(old_c),
            (Some((_, old_c)), Some(new_c)) => {
                unsafe {
                    let _ = old_c.DragLeave();
                }
                if let Some(ref obj) = obj {
                    let mut enter_eff = allowed;
                    unsafe {
                        let _ = new_c.DragEnter(obj, grfkeystate.0, local, &mut enter_eff);
                    }
                }
                Some(new_c)
            }
            (Some((_, old_c)), None) => {
                unsafe {
                    let _ = old_c.DragLeave();
                }
                None
            }
            (None, Some(new_c)) => {
                if let Some(ref obj) = obj {
                    let mut enter_eff = allowed;
                    unsafe {
                        let _ = new_c.DragEnter(obj, grfkeystate.0, local, &mut enter_eff);
                    }
                }
                Some(new_c)
            }
            (None, None) => None,
        };

        // Solta a miniatura fantasma do Explorer imediatamente antes do Drop do Chromium
        if let (Some(ref helper), Some(obj)) = (&self.helper, obj.as_ref()) {
            let scr = POINT { x: pt.x, y: pt.y };
            unsafe {
                let _ = helper.Drop(obj, &scr, DROPEFFECT(eff));
            }
        }
        if let (Some(c3), Some(obj)) = (target, obj.as_ref()) {
            unsafe {
                if c3.Drop(obj, grfkeystate.0, local, &mut eff).is_err() {
                    eff = DROPEFFECT_NONE.0;
                }
            }
        } else {
            eff = DROPEFFECT_NONE.0;
        }
        unsafe {
            if !pdweffect.is_null() {
                *pdweffect = DROPEFFECT(eff);
            }
        }
        Ok(())
    }
}

// ───────────────────────── CompHost ─────────────────────────

#[derive(Clone, Copy, Debug)]
pub struct BlurRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub r: f32,
    pub a: f32,
}

struct BlurSlotItem {
    vis: SpriteVisual,
    geom: CompositionRoundedRectangleGeometry,
    in_tree: bool,
}

/// Gerenciador de composição visual da janela principal.
pub struct CompHost {
    hwnd: HWND,
    #[allow(dead_code)] // mantido vivo durante toda a execução
    dq: DispatcherQueueController,
    compositor: Compositor,
    #[allow(dead_code)] // mantido vivo: soltar desconecta a árvore da janela
    target: DesktopWindowTarget,
    #[allow(dead_code)]
    root: ContainerVisual,
    tab_slot: ContainerVisual,
    tab_clip_geom: CompositionRoundedRectangleGeometry,
    blur_slot: ContainerVisual,
    blur_clip_geom: CompositionRoundedRectangleGeometry,
    blur_brush: RefCell<Option<CompositionEffectBrush>>,
    blur_pool: RefCell<Vec<BlurSlotItem>>,
    blur_sigma: Cell<f32>,
    ui_slot: ContainerVisual,
    router: Rc<RefCell<RouterState>>,
    #[allow(dead_code)]
    drop_target: IDropTarget,
}

impl CompHost {
    pub fn new(hwnd_raw: isize, scale: f64) -> WinResult<Self> {
        let hwnd = HWND(hwnd_raw as _);
        let dq = unsafe {
            CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            })?
        };
        let compositor = Compositor::new()?;
        let interop: ICompositorDesktopInterop = compositor.cast()?;
        let target = unsafe { interop.CreateDesktopWindowTarget(hwnd, false)? };
        let root = compositor.CreateContainerVisual()?;
        target.SetRoot(&root)?;

        // Camada 1 (fundo): aba ativa com recorte de cantos arredondados
        let tab_slot = compositor.CreateContainerVisual()?;
        let tab_clip_geom = compositor.CreateRoundedRectangleGeometry()?;
        let tab_clip: CompositionGeometricClip =
            compositor.CreateGeometricClipWithGeometry(&tab_clip_geom)?;
        tab_slot.SetClip(&tab_clip)?;

        // Camada 2 (meio): desfoque gaussiano GPU atrás dos painéis .glass sobre #stage
        let blur_slot = compositor.CreateContainerVisual()?;
        let _ = blur_slot.SetIsVisible(false);
        let blur_clip_geom = compositor.CreateRoundedRectangleGeometry()?;
        let blur_clip: CompositionGeometricClip =
            compositor.CreateGeometricClipWithGeometry(&blur_clip_geom)?;
        blur_slot.SetClip(&blur_clip)?;

        let sigma = (20.0 * scale as f32).clamp(12.0, 44.0);
        let blur_brush = create_blur_brush(&compositor, sigma).ok();

        // Camada 3 (topo): moldura HTML transparente — SEMPRE por cima
        let ui_slot = compositor.CreateContainerVisual()?;

        let children = root.Children()?;
        children.InsertAtTop(&tab_slot)?;
        children.InsertAtTop(&blur_slot)?;
        children.InsertAtTop(&ui_slot)?;

        let router = Rc::new(RefCell::new(RouterState {
            hwnd,
            ui: None,
            tab: None,
            stage_rect: RECT::default(),
            overlay: false,
            resizable: true,
            scale,
            hovered: None,
            captured: None,
            focused: Target::Ui,
            tracking_leave: false,
            dispatch_queue: VecDeque::new(),
            ai_drop_rect: None,
            on_ai_file_drop: None,
        }));

        // Garante CS_DBLCLKS na janela para que duplo clique selecione palavras em páginas.
        unsafe {
            let st = GetClassLongPtrW(hwnd, GCL_STYLE);
            let _ = SetClassLongPtrW(hwnd, GCL_STYLE, (st as isize) | (CS_DBLCLKS.0 as isize));
        }

        // Subclasse na janela principal: segura um clone de Rc liberado em WM_DESTROY.
        let raw_router = Rc::into_raw(router.clone()) as usize;
        unsafe {
            let _ = SetWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID, raw_router);
        }

        // Substitui o IDropTarget do tao pelo nosso (que encaminha para o WebView sob o cursor).
        let helper = unsafe {
            CoCreateInstance::<_, IDropTargetHelper>(&CLSID_DRAG_DROP_HELPER, None, CLSCTX_INPROC_SERVER).ok()
        };
        let drop_target: IDropTarget = CompDropTarget {
            router: router.clone(),
            active: RefCell::new(None),
            data_obj: RefCell::new(None),
            has_hdrop: Cell::new(false),
            helper,
        }
        .into();
        unsafe {
            let _ = RevokeDragDrop(hwnd);
            let _ = RegisterDragDrop(hwnd, &drop_target);
        }

        Ok(Self {
            hwnd,
            dq,
            compositor,
            target,
            root,
            tab_slot,
            tab_clip_geom,
            blur_slot,
            blur_clip_geom,
            blur_brush: RefCell::new(blur_brush),
            blur_pool: RefCell::new(Vec::new()),
            blur_sigma: Cell::new(sigma),
            ui_slot,
            router,
            drop_target,
        })
    }

    /// Agenda um closure para rodar no laço principal (evita reentrância em callbacks COM).
    pub fn dispatch(&self, f: impl FnOnce() + 'static) {
        self.router.borrow_mut().dispatch_queue.push_back(Box::new(f));
        unsafe {
            let _ = PostMessageW(Some(self.hwnd), WM_APP_DISPATCH, WPARAM(0), LPARAM(0));
        }
    }

    /// Cria uma WebView2 em modo composição (transparente para UI, opaca para abas).
    pub fn create_webview(
        &self,
        env: &ICoreWebView2Environment,
        bg: (u8, u8, u8, u8),
        is_ui: bool,
        visible: bool,
    ) -> WinResult<CompWebView> {
        let (tx, rx) = mpsc::channel();
        let handler = CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(
            move |err, comp| {
                let r = (|| {
                    err?;
                    comp.ok_or_else(|| windows::core::Error::from(E_POINTER))
                })();
                tx.send(r).map_err(|_| windows::core::Error::from(E_UNEXPECTED))
            },
        ));

        unsafe {
            if let Ok(env10) = env.cast::<ICoreWebView2Environment10>() {
                let opts = env10.CreateCoreWebView2ControllerOptions()?;
                if let Ok(opts3) = opts.cast::<ICoreWebView2ControllerOptions3>() {
                    let a = if bg.3 == 0 { 0 } else { 255 };
                    let _ = opts3.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                        R: bg.0,
                        G: bg.1,
                        B: bg.2,
                        A: a,
                    });
                }
                env10.CreateCoreWebView2CompositionControllerWithOptions(
                    self.hwnd, &opts, &handler,
                )?;
            } else {
                let env3: ICoreWebView2Environment3 = env.cast()?;
                env3.CreateCoreWebView2CompositionController(self.hwnd, &handler)?;
            }
        }

        let comp = webview2_com::wait_with_pump(rx).map_err(|e| match e {
            webview2_com::Error::WindowsError(we) => we,
            _ => windows::core::Error::from(E_UNEXPECTED),
        })??;

        let ctrl: ICoreWebView2Controller = comp.cast()?;
        let wv = unsafe { ctrl.CoreWebView2()? };

        if let Ok(c2) = ctrl.cast::<ICoreWebView2Controller2>() {
            let a = if bg.3 == 0 { 0 } else { 255 };
            unsafe {
                let _ = c2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR {
                    R: bg.0,
                    G: bg.1,
                    B: bg.2,
                    A: a,
                });
            }
        }
        if let Ok(c4) = ctrl.cast::<ICoreWebView2Controller4>() {
            unsafe {
                let _ = c4.SetAllowExternalDrop(true);
            }
        }

        let visual = self.compositor.CreateContainerVisual()?;
        let unk: windows::core::IUnknown = visual.cast()?;
        unsafe {
            comp.SetRootVisualTarget(&unk)?;
            let _ = ctrl.SetIsVisible(visible);
        }

        let cursor = Rc::new(Cell::new(default_arrow_cursor()));
        let which = if is_ui { Target::Ui } else { Target::Tab };

        // Atualiza o cursor assim que o Chromium mudar (link, texto, redimensionamento…).
        {
            let cur = cursor.clone();
            let router = self.router.clone();
            let mut tok = 0i64;
            unsafe {
                let _ = comp.add_CursorChanged(
                    &CursorChangedEventHandler::create(Box::new(move |sender, _| {
                        if let Some(c) = sender {
                            let mut h = HCURSOR::default();
                            if c.Cursor(&mut h).is_ok() && !h.0.is_null() {
                                cur.set(h.0 as isize);
                                if router.borrow().hovered == Some(which) {
                                    SetCursor(Some(h));
                                }
                            }
                        }
                        Ok(())
                    })),
                    &mut tok,
                );
            }
        }

        // Mantém `focused` sincronizado com mudanças programáticas de foco.
        {
            let router = self.router.clone();
            let mut tok = 0i64;
            unsafe {
                let _ = ctrl.add_GotFocus(
                    &FocusChangedEventHandler::create(Box::new(move |_, _| {
                        router.borrow_mut().focused = which;
                        Ok(())
                    })),
                    &mut tok,
                );
            }
        }

        let cw = CompWebView { comp, ctrl, wv, visual, cursor };

        if is_ui {
            let _ = self.ui_slot.Children().and_then(|c| {
                let _ = c.RemoveAll();
                c.InsertAtTop(&cw.visual)
            });
            self.router.borrow_mut().ui = Some(cw.target_ref());
        }

        Ok(cw)
    }

    /// Conecta a aba ativa na camada de baixo (ou limpa quando estamos na página inicial).
    pub fn set_active_tab(&self, tab: Option<&CompWebView>) {
        if let Ok(children) = self.tab_slot.Children() {
            let _ = children.RemoveAll();
            if let Some(t) = tab {
                let _ = children.InsertAtTop(&t.visual);
            }
        }
        let mut r = self.router.borrow_mut();
        r.tab = tab.map(|t| t.target_ref());
        if tab.is_none() {
            if r.hovered == Some(Target::Tab) {
                r.hovered = Some(Target::Ui);
            }
            if r.captured == Some(Target::Tab) {
                r.captured = None;
            }
            r.focused = Target::Ui;
        }
        // Sem aba ao vivo, o blur sobre #stage fica oculto (CSS backdrop-filter cuida da home).
        let _ = self.blur_slot.SetIsVisible(tab.is_some());
    }

    /// Atualiza geometria da janela, retângulo de #stage e recorte arredondado.
    pub fn set_layout(
        &self,
        win_w: i32,
        win_h: i32,
        stage_l: i32,
        stage_t: i32,
        stage_w: i32,
        stage_h: i32,
        radius: f32,
        scale: f64,
        resizable: bool,
    ) {
        let (ww, wh) = (win_w.max(1) as f32, win_h.max(1) as f32);
        let _ = self.root.SetSize(Vector2 { X: ww, Y: wh });
        let _ = self.ui_slot.SetSize(Vector2 { X: ww, Y: wh });

        let (sw, sh) = (stage_w.max(1) as f32, stage_h.max(1) as f32);
        let _ = self.tab_slot.SetOffset(Vector3 { X: stage_l as f32, Y: stage_t as f32, Z: 0.0 });
        let _ = self.tab_slot.SetSize(Vector2 { X: sw, Y: sh });
        let _ = self.tab_clip_geom.SetOffset(Vector2 { X: 0.0, Y: 0.0 });
        let _ = self.tab_clip_geom.SetSize(Vector2 { X: sw, Y: sh });
        let _ = self.tab_clip_geom.SetCornerRadius(Vector2 { X: radius, Y: radius });

        // O blur_slot ocupa a janela inteira, mas é recortado exatamente ao retângulo arredondado de #stage.
        let _ = self.blur_slot.SetSize(Vector2 { X: ww, Y: wh });
        let _ = self.blur_clip_geom.SetOffset(Vector2 { X: stage_l as f32, Y: stage_t as f32 });
        let _ = self.blur_clip_geom.SetSize(Vector2 { X: sw, Y: sh });
        let _ = self.blur_clip_geom.SetCornerRadius(Vector2 { X: radius, Y: radius });

        let want_sigma = (20.0 * scale as f32).clamp(12.0, 44.0);
        if (want_sigma - self.blur_sigma.get()).abs() > 1.5 {
            self.blur_sigma.set(want_sigma);
            if let Ok(b) = create_blur_brush(&self.compositor, want_sigma) {
                let b_brush: Option<CompositionBrush> = b.cast().ok();
                if let Some(bb) = b_brush.as_ref() {
                    for item in self.blur_pool.borrow().iter() {
                        let _ = item.vis.SetBrush(bb);
                    }
                }
                *self.blur_brush.borrow_mut() = Some(b);
            }
        }

        let mut r = self.router.borrow_mut();
        r.stage_rect = RECT {
            left: stage_l,
            top: stage_t,
            right: stage_l + stage_w.max(1),
            bottom: stage_t + stage_h.max(1),
        };
        r.scale = scale;
        r.resizable = resizable;
    }

    /// Atualiza a região ativa de drop nativo da Área de IA (px físicos) ou desativa quando fechada.
    pub fn set_ai_drop_rect(&self, rect: Option<(i32, i32, i32, i32)>) {
        self.router.borrow_mut().ai_drop_rect = rect.map(|(x, y, w, h)| RECT {
            left: x,
            top: y,
            right: x + w.max(0),
            bottom: y + h.max(0),
        });
    }

    /// Registra callback nativo (<1ms) para arquivos locais soltos diretamente na Área de IA.
    pub fn set_ai_file_drop_handler(&self, cb: impl Fn(f64, f64, Vec<String>) + 'static) {
        self.router.borrow_mut().on_ai_file_drop = Some(Rc::new(cb));
    }

    /// Pop-up aberto na moldura: desvia toda a entrada de mouse para a UI.
    pub fn set_overlay(&self, on: bool) {
        let leave_tab = {
            let mut r = self.router.borrow_mut();
            r.overlay = on;
            if on {
                r.captured = None;
                let prev = if r.hovered == Some(Target::Tab) {
                    r.hovered = Some(Target::Ui);
                    r.tab.clone()
                } else {
                    None
                };
                r.focused = Target::Ui;
                prev
            } else {
                None
            }
        };
        if let Some(t) = leave_tab {
            unsafe {
                let _ = t.comp.SendMouseInput(
                    COREWEBVIEW2_MOUSE_EVENT_KIND_LEAVE,
                    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE,
                    0,
                    POINT { x: 0, y: 0 },
                );
            }
        }
    }

    /// Atualiza os retângulos de vidro desfocado (Gaussian blur GPU sobre a aba ao vivo).
    pub fn set_blur_rects(&self, rects: &[BlurRect]) {
        let brush: Option<CompositionBrush> = self
            .blur_brush
            .borrow()
            .as_ref()
            .and_then(|b| b.cast().ok());
        let Some(brush) = brush else { return };
        let Ok(children) = self.blur_slot.Children() else { return };

        let mut pool = self.blur_pool.borrow_mut();
        while pool.len() < rects.len() {
            let Ok(vis) = self.compositor.CreateSpriteVisual() else { break };
            let Ok(geom) = self.compositor.CreateRoundedRectangleGeometry() else { break };
            let Ok(clip) = self.compositor.CreateGeometricClipWithGeometry(&geom) else { break };
            let _ = vis.SetBrush(&brush);
            let _ = vis.SetClip(&clip);
            pool.push(BlurSlotItem { vis, geom, in_tree: false });
        }

        for (i, item) in pool.iter_mut().enumerate() {
            if let Some(rc) = rects.get(i) {
                if rc.w > 1.0 && rc.h > 1.0 && rc.a > 0.005 {
                    let _ = item.vis.SetOffset(Vector3 { X: rc.x, Y: rc.y, Z: 0.0 });
                    let _ = item.vis.SetSize(Vector2 { X: rc.w, Y: rc.h });
                    let _ = item.vis.SetOpacity(rc.a.clamp(0.0, 1.0));
                    let _ = item.geom.SetSize(Vector2 { X: rc.w, Y: rc.h });
                    let _ = item.geom.SetCornerRadius(Vector2 { X: rc.r, Y: rc.r });
                    if !item.in_tree {
                        let _ = children.InsertAtTop(&item.vis);
                        item.in_tree = true;
                    }
                    continue;
                }
            }
            if item.in_tree {
                let _ = children.Remove(&item.vis);
                item.in_tree = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};

    #[test]
    fn gaussian_blur_effect_brush_creates_cleanly() {
        let _dq = unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            CreateDispatcherQueueController(DispatcherQueueOptions {
                dwSize: std::mem::size_of::<DispatcherQueueOptions>() as u32,
                threadType: DQTYPE_THREAD_CURRENT,
                apartmentType: DQTAT_COM_NONE,
            })
            .expect("DispatcherQueueController")
        };
        let compositor = Compositor::new().expect("Compositor");
        let brush = create_blur_brush(&compositor, 20.0).expect("GaussianBlur CompositionEffectBrush");
        let vis = compositor.CreateSpriteVisual().expect("SpriteVisual");
        let base: CompositionBrush = brush.cast().expect("cast CompositionBrush");
        vis.SetBrush(&base).expect("SetBrush");
    }
}

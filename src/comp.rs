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
use std::collections::{HashMap, VecDeque};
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
/// Perfil do WebView2 só da interface. Extensões valem por perfil: assim nenhuma delas (nem um
/// Dark Reader, nem uma mal-intencionada) alcança as telas do Solas, com conversas e senhas.
pub const UI_PROFILE: &str = "SolasUI";

thread_local! {
    /// último clique que pede aba em segundo plano (None = o último clique foi comum)
    static BG_CLICK: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
}

/// A janela nova que está abrindo veio de Ctrl+clique ou do botão do meio?
pub fn background_click() -> bool {
    BG_CLICK.with(|c| c.take()).is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(1500))
}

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
        options.set_are_browser_extensions_enabled(true);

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

/// Liga o motor de páginas e o perfil dos sites. O WebView2 recusa a pasta (ERROR_INVALID_STATE) enquanto
/// um motor de uma abertura anterior estiver nela com outros argumentos. Só chame com a pasta reservada a
/// este processo (instância única): espera o antigo sair e, se ele ficou órfão, encerra e tenta de novo.
pub fn start_engine(comp: &CompHost, dir: &Path, args: &str) -> WinResult<(ICoreWebView2Environment, CompWebView)> {
    const BUSY: windows::core::HRESULT = windows::core::HRESULT(0x8007_139Fu32 as i32);
    let mut tries = 0;
    loop {
        let made = create_environment(dir, args).and_then(|env| Ok((comp.create_webview(&env, (0, 0, 0, 0), false, false)?, env)));
        match made {
            Ok((web, env)) => return Ok((env, web)),
            Err(e) if e.code() != BUSY || tries >= 40 => return Err(e),
            Err(_) => tries += 1,
        }
        // Matar cedo demais corta a gravação do perfil (logins, WhatsApp): só depois de 6 s.
        if tries >= 24 && tries % 8 == 0 {
            for pid in crate::system::holders(&dir.join("EBWebView/lockfile")) {
                if pid != std::process::id() { crate::system::kill_tree(pid); }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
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
    /// papel atual no roteador (a gaveta lateral troca `Tab` por `Side`)
    which: Rc<Cell<Target>>,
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

    /// Injeta cookies trazidos de outro navegador na sessão do Solas (migração de contas logadas).
    /// Devolve quantos entraram. Roda na thread da interface (dona da webview).
    pub fn add_cookies(&self, list: &[crate::cookies::Cookie]) -> usize {
        let Ok(w2) = self.wv.cast::<ICoreWebView2_2>() else { return 0 };
        let Ok(mgr) = (unsafe { w2.CookieManager() }) else { return 0 };
        let mut n = 0;
        for c in list {
            let path = if c.path.is_empty() { "/" } else { &c.path };
            unsafe {
                let cookie = match mgr.CreateCookie(
                    &HSTRING::from(&c.name),
                    &HSTRING::from(&c.value),
                    &HSTRING::from(&c.domain),
                    &HSTRING::from(path),
                ) {
                    Ok(c) => c,
                    Err(_) => continue,
                };
                let _ = cookie.SetIsSecure(c.secure.into());
                let _ = cookie.SetIsHttpOnly(c.http_only.into());
                let same = match c.same_site {
                    0 => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_NONE,
                    2 => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_STRICT,
                    _ => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_LAX,
                };
                let _ = cookie.SetSameSite(same);
                if c.expires > 0.0 {
                    let _ = cookie.SetExpires(c.expires);
                }
                if mgr.AddOrUpdateCookie(&cookie).is_ok() {
                    n += 1;
                }
            }
        }
        n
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
    /// segunda página da tela dividida (à direita)
    Split,
    /// webview da gaveta lateral (WhatsApp Web)
    Side,
}

#[derive(Clone)]
struct TargetRef {
    comp: ICoreWebView2CompositionController,
    ctrl: ICoreWebView2Controller,
    cursor: Rc<Cell<isize>>,
}

/// Arrasto de arquivos locais sobre a Área de IA (coordenadas em px CSS).
pub enum AiDrag {
    Enter,
    Leave,
    Drop(f64, f64, Vec<String>),
}

struct RouterState {
    hwnd: HWND,
    ui: Option<TargetRef>,
    tab: Option<TargetRef>,
    split: Option<TargetRef>,
    split_rect: RECT,
    side: Option<TargetRef>,
    side_rect: RECT,
    /// um painel da moldura está por cima da gaveta: o mouse vai para a UI
    side_below: bool,
    side_input: Option<std::time::Instant>,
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
    /// Retângulo (px físicos) de painel acoplado à UI flutuando sobre a aba (ex.: Leitor de Arquivos da IA).
    /// Recebe mouse/roda/foco sem bloquear o restante da página do navegador.
    ui_overlay_rect: Option<RECT>,
    /// cartão flutuante da UI (ex.: "Salvar a senha?"), clicável sem travar a página
    ui_card_rect: Option<RECT>,
    /// Arquivos locais entrando, saindo ou sendo soltos sobre `ai_drop_rect`.
    on_ai_drag: Option<Rc<dyn Fn(AiDrag)>>,
    /// Janela ativada/desativada (`WM_ACTIVATE`).
    on_activate: Option<Rc<dyn Fn(bool)>>,
    /// Clique numa das páginas da tela dividida (`true` = a da direita).
    on_pane: Option<Rc<dyn Fn(bool)>>,
}

impl RouterState {
    fn get(&self, t: Target) -> Option<TargetRef> {
        match t {
            Target::Ui => self.ui.clone(),
            Target::Tab => self.tab.clone(),
            Target::Split => self.split.clone(),
            Target::Side => self.side.clone(),
        }
    }

    fn hit_test(&self, pt: POINT) -> Target {
        let s = &self.side_rect;
        if self.side.is_some() && !self.side_below && pt.x >= s.left && pt.x < s.right && pt.y >= s.top && pt.y < s.bottom {
            return Target::Side;
        }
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
        for rc in [self.ui_overlay_rect, self.ui_card_rect].into_iter().flatten() {
            if pt.x >= rc.left && pt.x < rc.right && pt.y >= rc.top && pt.y < rc.bottom {
                return Target::Ui;
            }
        }
        if pt.x >= self.stage_rect.left
            && pt.x < self.stage_rect.right
            && pt.y >= self.stage_rect.top
            && pt.y < self.stage_rect.bottom
        {
            return Target::Tab;
        }
        let s = &self.split_rect;
        if self.split.is_some() && pt.x >= s.left && pt.x < s.right && pt.y >= s.top && pt.y < s.bottom {
            return Target::Split;
        }
        Target::Ui
    }

    fn to_local(&self, t: Target, pt: POINT) -> POINT {
        match t {
            Target::Ui => pt,
            Target::Side => POINT { x: pt.x - self.side_rect.left, y: pt.y - self.side_rect.top },
            Target::Split => POINT { x: pt.x - self.split_rect.left, y: pt.y - self.split_rect.top },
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
            let (ui, tab, split, side) = {
                let r = (*rc_ptr).borrow();
                (r.ui.clone(), r.tab.clone(), r.split.clone(), r.side.clone())
            };
            if let Some(s) = split {
                let _ = s.ctrl.NotifyParentWindowPositionChanged();
            }
            if let Some(s) = side {
                let _ = s.ctrl.NotifyParentWindowPositionChanged();
            }
            if let Some(u) = ui {
                let _ = u.ctrl.NotifyParentWindowPositionChanged();
            }
            if let Some(t) = tab {
                let _ = t.ctrl.NotifyParentWindowPositionChanged();
            }
            return DefSubclassProc(hwnd, msg, wp, lp);
        }

        // O foco de teclado vive num HWND filho do WebView2: `WM_KILLFOCUS` chega aqui com a
        // janela ainda ativa. Só `WM_ACTIVATE` diz se o Solas está mesmo em primeiro plano.
        WM_ACTIVATE => {
            let cb = (*rc_ptr).borrow().on_activate.clone();
            if let Some(cb) = cb {
                cb((wp.0 & 0xFFFF) != 0);
            }
            return DefSubclassProc(hwnd, msg, wp, lp);
        }

        WM_SETFOCUS => {
            let res = DefSubclassProc(hwnd, msg, wp, lp);
            let target = {
                let r = (*rc_ptr).borrow();
                let want = if r.focused == Target::Side && r.side.is_some() {
                    Target::Side
                } else if r.overlay || r.tab.is_none() {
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
            if is_up {
                // Ctrl+clique ou botão do meio (sem Shift): o link que abrir a seguir vai para o fundo.
                let ctrl = wp.0 & 0x0008 != 0 || msg == WM_MBUTTONUP;
                let shift = wp.0 & 0x0004 != 0;
                BG_CLICK.with(|c| c.set((ctrl && !shift).then(std::time::Instant::now)));
            }

            let mouse_data: u32 = match msg {
                WM_MOUSEWHEEL | WM_MOUSEHWHEEL => ((wp.0 >> 16) as u16 as i16 as i32) as u32,
                WM_XBUTTONDOWN | WM_XBUTTONUP | WM_XBUTTONDBLCLK => ((wp.0 >> 16) & 0xFFFF) as u32,
                _ => 0,
            };
            let vkeys = COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS((wp.0 & 0xFFFF) as i32);

            let mut pane = None;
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

                if t == Target::Side {
                    r.side_input = Some(std::time::Instant::now());
                }

                let mut need_focus = false;
                let mut need_capture = false;
                let mut need_release = false;

                if is_down {
                    r.captured = Some(t);
                    if r.split.is_some() && matches!(t, Target::Tab | Target::Split) {
                        pane = r.on_pane.clone().map(|cb| (cb, t == Target::Split));
                    }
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

            if let Some((cb, right)) = pane {
                cb(right);
            }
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
    /// Arquivos do arrasto atual, lidos uma única vez no DragEnter.
    paths: RefCell<Vec<String>>,
    /// O arrasto está sobre a Área de IA e é tratado aqui, sem passar pelo Chromium.
    over_ai: Cell<bool>,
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

    fn ai_event(&self, ev: AiDrag) {
        let cb = self.router.borrow().on_ai_drag.clone();
        if let Some(cb) = cb {
            cb(ev);
        }
    }

    /// Entra/sai da Área de IA; `true` = o arrasto é nosso e o Chromium não participa
    /// (cada DragEnter/DragOver nele é COM entre processos e segura o cursor do Explorer).
    fn track_ai(&self, t: Target, local: POINT) -> bool {
        let over = !self.paths.borrow().is_empty() && self.is_in_ai_drop(t, local);
        if over != self.over_ai.replace(over) {
            self.ai_event(if over { AiDrag::Enter } else { AiDrag::Leave });
        }
        if over {
            let old = self.active.borrow_mut().take();
            if let Some((_, old)) = old {
                unsafe {
                    let _ = old.DragLeave();
                }
            }
        }
        over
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
        *self.paths.borrow_mut() = if has_hdrop(&obj) { extract_hdrop_paths(&obj) } else { Vec::new() };
        self.over_ai.set(false);
        *self.data_obj.borrow_mut() = Some(obj.clone());
        self.router.borrow_mut().captured = None;

        let (hwnd, t, local, c3) = self.resolve(pt);
        let allowed = CompDropTarget::read_allowed(pdweffect);
        // `effect` é [in, out] em OLE e em ICoreWebView2CompositionController3:
        // passar 0 fazia o Chromium intersectar com DROPEFFECT_NONE e recusar todo drop.
        let mut eff = allowed;
        if self.track_ai(t, local) {
            eff = CompDropTarget::copy_effect(allowed);
        } else if let Some(c3) = c3 {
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
        if self.track_ai(t, local) {
            eff = CompDropTarget::copy_effect(allowed);
        } else if switched {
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
        self.paths.borrow_mut().clear();
        if self.over_ai.replace(false) {
            self.ai_event(AiDrag::Leave);
        }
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
        let over_ai = self.track_ai(t, local);
        self.over_ai.set(false);
        let paths = self.paths.take();
        let prev = self.active.borrow_mut().take();
        *self.data_obj.borrow_mut() = None;
        self.router.borrow_mut().captured = None;

        // Área de IA: avisa a interface antes de qualquer outra coisa. Os caminhos já foram lidos no DragEnter.
        if over_ai {
            let scale = self.router.borrow().scale.max(0.5);
            self.ai_event(AiDrag::Drop(local.x as f64 / scale, local.y as f64 / scale, paths));
            let eff = CompDropTarget::copy_effect(allowed);
            if let (Some(ref helper), Some(obj)) = (&self.helper, obj.as_ref()) {
                let scr = POINT { x: pt.x, y: pt.y };
                unsafe {
                    let _ = helper.Drop(obj, &scr, DROPEFFECT(eff));
                }
            }
            unsafe {
                if !pdweffect.is_null() {
                    *pdweffect = DROPEFFECT(eff);
                }
            }
            return Ok(());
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
    /// intensidade do desfoque (px físicos), igual à do `backdrop-filter` do elemento
    pub b: f32,
}

struct BlurSlotItem {
    vis: SpriteVisual,
    geom: CompositionRoundedRectangleGeometry,
    in_tree: bool,
    sigma: u32,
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
    /// segunda página da tela dividida, na mesma camada da aba
    split_slot: ContainerVisual,
    split_clip: CompositionRoundedRectangleGeometry,
    blur_slot: ContainerVisual,
    /// um pincel por intensidade (px inteiros)
    blur_brushes: RefCell<HashMap<u32, CompositionBrush>>,
    blur_pool: RefCell<Vec<BlurSlotItem>>,
    ui_slot: ContainerVisual,
    /// gaveta lateral ao vivo, acima da moldura (ou abaixo, quando um painel passa por cima)
    side_slot: ContainerVisual,
    side_clip: CompositionRoundedRectangleGeometry,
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

        // Camada 2 (meio): desfoque gaussiano GPU atrás dos painéis de vidro, sobre a página e a gaveta ao vivo.
        // Sem recorte: cada sprite já tem o formato do painel, e um painel pode atravessar as duas.
        let blur_slot = compositor.CreateContainerVisual()?;
        let _ = blur_slot.SetIsVisible(false);

        // Camada 3 (topo): moldura HTML transparente — SEMPRE por cima
        let ui_slot = compositor.CreateContainerVisual()?;

        let split_slot = compositor.CreateContainerVisual()?;
        let split_clip = compositor.CreateRoundedRectangleGeometry()?;
        let sc: CompositionGeometricClip = compositor.CreateGeometricClipWithGeometry(&split_clip)?;
        split_slot.SetClip(&sc)?;

        let side_slot = compositor.CreateContainerVisual()?;
        let side_clip = compositor.CreateRoundedRectangleGeometry()?;
        let sc: CompositionGeometricClip = compositor.CreateGeometricClipWithGeometry(&side_clip)?;
        side_slot.SetClip(&sc)?;

        let children = root.Children()?;
        children.InsertAtTop(&tab_slot)?;
        children.InsertAtTop(&split_slot)?;
        children.InsertAtTop(&blur_slot)?;
        children.InsertAtTop(&ui_slot)?;
        children.InsertAtTop(&side_slot)?;

        let router = Rc::new(RefCell::new(RouterState {
            hwnd,
            ui: None,
            tab: None,
            side: None,
            split: None,
            split_rect: RECT::default(),
            side_rect: RECT::default(),
            side_below: false,
            side_input: None,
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
            ui_overlay_rect: None,
            ui_card_rect: None,
            on_ai_drag: None,
            on_activate: None,
            on_pane: None,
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
            paths: RefCell::new(Vec::new()),
            over_ai: Cell::new(false),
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
            split_slot,
            split_clip,
            blur_slot,
            blur_brushes: RefCell::new(HashMap::new()),
            blur_pool: RefCell::new(Vec::new()),
            ui_slot,
            side_slot,
            side_clip,
            router,
            drop_target,
        })
    }

    /// Devolve o mouse à interface depois de um arrasto do Windows: ela viu o botão descer, mas
    /// quem recebeu o soltar foi o arrasto.
    pub fn ui_releaser(&self) -> impl FnOnce() + 'static {
        let (router, hwnd) = (self.router.clone(), self.hwnd);
        // Já solta a captura: o arrasto precisa dela.
        router.borrow_mut().captured = None;
        move || unsafe {
            let ui = {
                let mut r = router.borrow_mut();
                r.captured = None;
                r.get(Target::Ui).map(|t| t.comp.clone())
            };
            if GetCapture() == hwnd {
                let _ = ReleaseCapture();
            }
            if let Some(ui) = ui {
                let _ = ui.SendMouseInput(
                    COREWEBVIEW2_MOUSE_EVENT_KIND_LEFT_BUTTON_UP,
                    COREWEBVIEW2_MOUSE_EVENT_VIRTUAL_KEYS_NONE,
                    0,
                    POINT { x: -1, y: -1 },
                );
            }
        }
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

        self.start_webview(env, bg, &handler, is_ui.then_some((UI_PROFILE, false)))?;
        let comp = webview2_com::wait_with_pump(rx).map_err(|e| match e {
            webview2_com::Error::WindowsError(we) => we,
            _ => windows::core::Error::from(E_UNEXPECTED),
        })??;
        self.finish_webview(comp, bg, is_ui, visible)
    }

    pub fn create_popup_webview(
        self: &Rc<Self>,
        env: &ICoreWebView2Environment,
        bg: (u8, u8, u8, u8),
        done: impl FnOnce(WinResult<CompWebView>) + 'static,
    ) -> WinResult<()> {
        self.create_background_webview(env, bg, None, done)
    }

    /// WebView2 comum, dentro de uma janela do sistema (pop-ups), no mesmo perfil das abas.
    pub fn create_window_webview(
        &self,
        env: &ICoreWebView2Environment,
        hwnd: isize,
        done: impl FnOnce(WinResult<ICoreWebView2Controller>) + 'static,
    ) -> WinResult<()> {
        let handler = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |err, ctrl| {
            done(err.and_then(|()| ctrl.ok_or_else(|| windows::core::Error::from(E_POINTER))));
            Ok(())
        }));
        unsafe { env.CreateCoreWebView2Controller(HWND(hwnd as _), &handler) }
    }

    pub fn create_background_webview(
        self: &Rc<Self>,
        env: &ICoreWebView2Environment,
        bg: (u8, u8, u8, u8),
        private_profile: Option<&str>,
        done: impl FnOnce(WinResult<CompWebView>) + 'static,
    ) -> WinResult<()> {
        let host = self.clone();
        let handler = CreateCoreWebView2CompositionControllerCompletedHandler::create(Box::new(
            move |err, comp| {
                let result = err.and_then(|()| comp.ok_or_else(|| windows::core::Error::from(E_POINTER)));
                let finish = host.clone();
                host.dispatch(move || {
                    done(result.and_then(|comp| finish.finish_webview(comp, bg, false, false)));
                });
                Ok(())
            },
        ));
        self.start_webview(env, bg, &handler, private_profile.map(|n| (n, true)))
    }

    fn start_webview(
        &self,
        env: &ICoreWebView2Environment,
        bg: (u8, u8, u8, u8),
        handler: &ICoreWebView2CreateCoreWebView2CompositionControllerCompletedHandler,
        profile: Option<(&str, bool)>,
    ) -> WinResult<()> {
        unsafe {
            if let Ok(env10) = env.cast::<ICoreWebView2Environment10>() {
                let opts = env10.CreateCoreWebView2ControllerOptions()?;
                if let Some((name, private)) = profile {
                    opts.SetProfileName(&HSTRING::from(name))?;
                    opts.SetIsInPrivateModeEnabled(private)?;
                }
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
                    self.hwnd, &opts, handler,
                )
            } else {
                if profile.is_some() {
                    return Err(windows::core::Error::from(E_UNEXPECTED));
                }
                let env3: ICoreWebView2Environment3 = env.cast()?;
                env3.CreateCoreWebView2CompositionController(self.hwnd, handler)
            }
        }
    }

    fn finish_webview(
        &self,
        comp: ICoreWebView2CompositionController,
        bg: (u8, u8, u8, u8),
        is_ui: bool,
        visible: bool,
    ) -> WinResult<CompWebView> {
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
        let which = Rc::new(Cell::new(if is_ui { Target::Ui } else { Target::Tab }));

        // Atualiza o cursor assim que o Chromium mudar (link, texto, redimensionamento…).
        {
            let cur = cursor.clone();
            let router = self.router.clone();
            let which = which.clone();
            let mut tok = 0i64;
            unsafe {
                let _ = comp.add_CursorChanged(
                    &CursorChangedEventHandler::create(Box::new(move |sender, _| {
                        if let Some(c) = sender {
                            let mut h = HCURSOR::default();
                            if c.Cursor(&mut h).is_ok() && !h.0.is_null() {
                                cur.set(h.0 as isize);
                                if router.borrow().hovered == Some(which.get()) {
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
            let which = which.clone();
            let mut tok = 0i64;
            unsafe {
                let _ = ctrl.add_GotFocus(
                    &FocusChangedEventHandler::create(Box::new(move |_, _| {
                        router.borrow_mut().focused = which.get();
                        Ok(())
                    })),
                    &mut tok,
                );
            }
        }

        let cw = CompWebView { comp, ctrl, wv, visual, cursor, which };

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
        self.set_panes(tab, None);
    }

    /// Página da esquerda (ou única) e, na tela dividida, a da direita. A posição da primeira vem de `set_layout`.
    pub fn set_panes(&self, tab: Option<&CompWebView>, split: Option<(&CompWebView, (i32, i32, i32, i32), f32)>) {
        if let Some((_, (l, t, w, h), radius)) = split {
            let size = Vector2 { X: w.max(1) as f32, Y: h.max(1) as f32 };
            let _ = self.split_slot.SetOffset(Vector3 { X: l as f32, Y: t as f32, Z: 0.0 });
            let _ = self.split_slot.SetSize(size);
            let _ = self.split_clip.SetSize(size);
            let _ = self.split_clip.SetCornerRadius(Vector2 { X: radius, Y: radius });
            self.router.borrow_mut().split_rect = RECT { left: l, top: t, right: l + w.max(1), bottom: t + h.max(1) };
        }
        let split = split.map(|s| s.0);
        let same = |cur: &Option<TargetRef>, new: Option<&CompWebView>| match (cur, new) {
            (None, None) => true,
            (Some(a), Some(b)) => a.ctrl == b.ctrl,
            _ => false,
        };
        {
            let r = self.router.borrow();
            if same(&r.tab, tab) && same(&r.split, split) {
                return;
            }
        }
        // Um visual só pode ter um pai: esvazia as duas camadas antes de repor.
        let (a, b) = (self.tab_slot.Children(), self.split_slot.Children());
        for c in [&a, &b].into_iter().flatten() {
            let _ = c.RemoveAll();
        }
        if let (Ok(c), Some(t)) = (&a, tab) {
            t.which.set(Target::Tab);
            let _ = c.InsertAtTop(&t.visual);
        }
        if let (Ok(c), Some(t)) = (&b, split) {
            t.which.set(Target::Split);
            let _ = c.InsertAtTop(&t.visual);
        }
        let mut r = self.router.borrow_mut();
        r.tab = tab.map(|t| t.target_ref());
        r.split = split.map(|t| t.target_ref());
        for gone in [(Target::Tab, r.tab.is_none()), (Target::Split, r.split.is_none())].iter().filter(|g| g.1).map(|g| g.0) {
            if r.hovered == Some(gone) {
                r.hovered = None;
            }
            if r.captured == Some(gone) {
                r.captured = None;
            }
            if r.focused == gone {
                r.focused = if gone == Target::Split && r.tab.is_some() { Target::Tab } else { Target::Ui };
            }
        }
        drop(r);
        self.sync_blur_layer();
    }

    /// Avisa em qual página da tela dividida o usuário clicou (`true` = a da direita).
    pub fn set_pane_handler(&self, cb: impl Fn(bool) + 'static) {
        self.router.borrow_mut().on_pane = Some(Rc::new(cb));
    }

    /// Só há o que desfocar aqui com uma página ao vivo por baixo da moldura; o resto é HTML (backdrop-filter).
    fn sync_blur_layer(&self) {
        let r = self.router.borrow();
        let _ = self.blur_slot.SetIsVisible(r.tab.is_some() || (r.side.is_some() && r.side_below));
    }

    /// Mostra (ou tira) a webview da gaveta lateral. `rect` em px físicos; `below` = sob a moldura.
    pub fn set_side(&self, side: Option<(&CompWebView, (i32, i32, i32, i32), f32, bool)>) {
        let Some((wv, (l, t, w, h), radius, below)) = side else {
            if let Ok(c) = self.side_slot.Children() {
                let _ = c.RemoveAll();
            }
            let mut r = self.router.borrow_mut();
            r.side = None;
            if r.hovered == Some(Target::Side) {
                r.hovered = None;
            }
            if r.captured == Some(Target::Side) {
                r.captured = None;
            }
            if r.focused == Target::Side {
                r.focused = Target::Ui;
            }
            drop(r);
            self.sync_blur_layer();
            return;
        };
        wv.which.set(Target::Side);
        let size = Vector2 { X: w.max(1) as f32, Y: h.max(1) as f32 };
        let _ = self.side_slot.SetOffset(Vector3 { X: l as f32, Y: t as f32, Z: 0.0 });
        let _ = self.side_slot.SetSize(size);
        let _ = self.side_clip.SetSize(size);
        let _ = self.side_clip.SetCornerRadius(Vector2 { X: radius, Y: radius });
        let mut r = self.router.borrow_mut();
        if r.side.is_none() {
            if let Ok(c) = self.side_slot.Children() {
                let _ = c.RemoveAll();
                let _ = c.InsertAtTop(&wv.visual);
            }
        }
        if r.side_below != below {
            if let Ok(c) = self.root.Children() {
                let _ = c.Remove(&self.side_slot);
                let _ = if below { c.InsertBelow(&self.side_slot, &self.blur_slot) } else { c.InsertAtTop(&self.side_slot) };
            }
        }
        r.side = Some(wv.target_ref());
        r.side_below = below;
        r.side_rect = RECT { left: l, top: t, right: l + w.max(1), bottom: t + h.max(1) };
        drop(r);
        self.sync_blur_layer();
    }

    /// Tempo desde o último mouse na gaveta lateral.
    pub fn side_idle(&self) -> Option<std::time::Duration> {
        self.router.borrow().side_input.map(|t| t.elapsed())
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

        let _ = self.blur_slot.SetSize(Vector2 { X: ww, Y: wh });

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

    /// Atualiza a região de painel acoplado à UI sobre a aba (ex.: Leitor de Arquivos da IA).
    pub fn set_ui_overlay_rect(&self, rect: Option<(i32, i32, i32, i32)>) {
        self.router.borrow_mut().ui_overlay_rect = rect.map(|(x, y, w, h)| RECT {
            left: x,
            top: y,
            right: x + w.max(0),
            bottom: y + h.max(0),
        });
    }

    pub fn set_ui_card_rect(&self, rect: Option<(i32, i32, i32, i32)>) {
        self.router.borrow_mut().ui_card_rect =
            rect.map(|(x, y, w, h)| RECT { left: x, top: y, right: x + w.max(0), bottom: y + h.max(0) });
    }

    /// Registra o tratamento nativo de arquivos arrastados sobre a Área de IA.
    pub fn set_ai_drag_handler(&self, cb: impl Fn(AiDrag) + 'static) {
        self.router.borrow_mut().on_ai_drag = Some(Rc::new(cb));
    }

    /// Avisa quando a janela ganha ou perde o primeiro plano.
    pub fn set_activate_handler(&self, cb: impl Fn(bool) + 'static) {
        self.router.borrow_mut().on_activate = Some(Rc::new(cb));
    }

    /// Pop-up aberto na moldura: desvia toda a entrada de mouse para a UI.
    pub fn set_overlay(&self, on: bool) {
        let leave_tab = {
            let mut r = self.router.borrow_mut();
            r.overlay = on;
            if on {
                r.captured = None;
                let prev = match r.hovered {
                    Some(t @ (Target::Tab | Target::Split)) => {
                        r.hovered = Some(Target::Ui);
                        r.get(t)
                    }
                    _ => None,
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
        let Ok(children) = self.blur_slot.Children() else { return };

        let mut pool = self.blur_pool.borrow_mut();
        while pool.len() < rects.len() {
            let Ok(vis) = self.compositor.CreateSpriteVisual() else { break };
            let Ok(geom) = self.compositor.CreateRoundedRectangleGeometry() else { break };
            let Ok(clip) = self.compositor.CreateGeometricClipWithGeometry(&geom) else { break };
            let _ = vis.SetClip(&clip);
            pool.push(BlurSlotItem { vis, geom, in_tree: false, sigma: 0 });
        }

        for (i, item) in pool.iter_mut().enumerate() {
            if let Some(rc) = rects.get(i) {
                if rc.w > 1.0 && rc.h > 1.0 && rc.a > 0.005 {
                    let sigma = rc.b.clamp(1.0, 60.0).round() as u32;
                    if item.sigma != sigma {
                        let mut brushes = self.blur_brushes.borrow_mut();
                        if let std::collections::hash_map::Entry::Vacant(e) = brushes.entry(sigma) {
                            if let Some(b) = create_blur_brush(&self.compositor, sigma as f32).ok().and_then(|b| b.cast().ok()) {
                                e.insert(b);
                            }
                        }
                        if let Some(b) = brushes.get(&sigma) {
                            let _ = item.vis.SetBrush(b);
                            item.sigma = sigma;
                        }
                    }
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

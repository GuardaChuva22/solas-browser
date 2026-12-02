//! Conta-gotas ao vivo (Win+C).
//!
//! Nada de congelar a tela: o Windows continua rodando normalmente e uma lente pequena
//! segue o cursor, lendo só os pixels em volta dele (31×31) várias vezes por segundo.
//! Enquanto o conta-gotas está ativo, ganchos de baixo nível pegam o clique, a roda e
//! as teclas (Esc, Enter, setas, +/−) para que não cheguem ao app que está embaixo.

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Lado da amostra (ímpar: o pixel do cursor fica no meio).
pub const N: i32 = 31;

/// O que o usuário fez enquanto o conta-gotas estava ativo.
#[derive(Debug, Clone, Copy)]
pub enum Input {
    /// clique esquerdo / Enter (false) · clique direito / Shift+Enter (true = abrir o painel)
    Pick(bool),
    Cancel,
    /// roda / + − : mais (1) ou menos (−1) zoom
    Zoom(i32),
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
/// a lente já pintou: o amostrador pode mostrá-la e movê-la
static SHOWN: AtomicBool = AtomicBool::new(false);
static LENS: AtomicIsize = AtomicIsize::new(0);
/// tamanho físico da lente (w << 32 | h)
static LENS_SZ: AtomicU64 = AtomicU64::new(0);
static MOUSE_TID: AtomicU32 = AtomicU32::new(0);
static L_EATEN: AtomicBool = AtomicBool::new(false);
static R_EATEN: AtomicBool = AtomicBool::new(false);
static SESSION: AtomicI32 = AtomicI32::new(0);
static INPUT_CB: OnceLock<Box<dyn Fn(Input) + Send + Sync>> = OnceLock::new();

pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

fn fire(i: Input) {
    if let Some(cb) = INPUT_CB.get() {
        cb(i);
    }
}

/// Liga o conta-gotas. `on_input` recebe cliques/teclas; `on_frame(x, y, rgb N×N)` os pixels.
pub fn start(lens: isize, on_input: impl Fn(Input) + Send + Sync + 'static, on_frame: impl Fn(i32, i32, Vec<u8>) + Send + 'static) {
    let _ = INPUT_CB.set(Box::new(on_input));
    if ACTIVE.swap(true, Ordering::SeqCst) {
        return;
    }
    LENS.store(lens, Ordering::Relaxed);
    SHOWN.store(false, Ordering::Relaxed);
    let session = SESSION.fetch_add(1, Ordering::SeqCst) + 1;
    unsafe {
        // a lente nunca aparece nas leituras da tela (nem em gravações/prints)
        let _ = SetWindowDisplayAffinity(HWND(lens as _), WINDOW_DISPLAY_AFFINITY(0x11));
    }
    std::thread::spawn(move || mouse_thread(session));
    std::thread::spawn(move || sampler(session, on_frame));
}

/// Desliga: solta os ganchos e esconde a lente.
pub fn stop() {
    if !ACTIVE.swap(false, Ordering::SeqCst) {
        return;
    }
    SHOWN.store(false, Ordering::Relaxed);
    let tid = MOUSE_TID.swap(0, Ordering::SeqCst);
    unsafe {
        if tid != 0 {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        let lens = LENS.load(Ordering::Relaxed);
        if lens != 0 {
            let _ = ShowWindow(HWND(lens as _), SW_HIDE);
        }
    }
}

/// A página da lente mediu o card (pixels físicos) e já pintou o primeiro quadro.
pub fn lens_ready(w: i32, h: i32) {
    LENS_SZ.store(((w as u64) << 32) | (h as u32 as u64), Ordering::Relaxed);
    SHOWN.store(true, Ordering::Relaxed);
}

/// Move o cursor alguns pixels (setas).
fn nudge(dx: i32, dy: i32) {
    unsafe {
        let mut p = POINT::default();
        if GetCursorPos(&mut p).is_ok() {
            let _ = SetCursorPos(p.x + dx, p.y + dy);
        }
    }
}

// ── teclado (chamado pelo gancho de teclado do Solas) ──

/// true = a tecla é do conta-gotas (consumir).
pub fn key(vk: u32, down: bool, shift: bool) -> bool {
    if !active() {
        return false;
    }
    let step = if shift { 10 } else { 1 };
    let act: Option<Box<dyn Fn()>> = match vk {
        0x1B => Some(Box::new(|| fire(Input::Cancel))),                      // Esc
        0x0D | 0x20 => Some(Box::new(move || fire(Input::Pick(shift)))),     // Enter / espaço
        0x25 => Some(Box::new(move || nudge(-step, 0))),                     // ←
        0x27 => Some(Box::new(move || nudge(step, 0))),                      // →
        0x26 => Some(Box::new(move || nudge(0, -step))),                     // ↑
        0x28 => Some(Box::new(move || nudge(0, step))),                      // ↓
        0xBB | 0x6B => Some(Box::new(|| fire(Input::Zoom(1)))),              // +
        0xBD | 0x6D => Some(Box::new(|| fire(Input::Zoom(-1)))),             // −
        _ => None,
    };
    match act {
        Some(f) => {
            if down {
                f();
            }
            true
        }
        None => false,
    }
}

// ── mouse ──

fn mouse_thread(session: i32) {
    unsafe {
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::System::Threading::GetCurrentThreadId;
        let module = GetModuleHandleW(None).ok().map(|m| windows::Win32::Foundation::HINSTANCE(m.0));
        let Ok(hook) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), module, 0) else { return };
        MOUSE_TID.store(GetCurrentThreadId(), Ordering::SeqCst);
        if !active() || SESSION.load(Ordering::SeqCst) != session {
            let _ = UnhookWindowsHookEx(hook);
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnhookWindowsHookEx(hook);
    }
}

unsafe extern "system" fn mouse_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let msg = wp.0 as u32;
        let on = active();
        match msg {
            WM_LBUTTONDOWN if on => {
                L_EATEN.store(true, Ordering::Relaxed);
                fire(Input::Pick(false));
                return LRESULT(1);
            }
            WM_RBUTTONDOWN if on => {
                R_EATEN.store(true, Ordering::Relaxed);
                fire(Input::Pick(true));
                return LRESULT(1);
            }
            // o "soltar" do clique que consumimos também não pode vazar
            WM_LBUTTONUP if L_EATEN.swap(false, Ordering::Relaxed) => return LRESULT(1),
            WM_RBUTTONUP if R_EATEN.swap(false, Ordering::Relaxed) => return LRESULT(1),
            WM_MOUSEWHEEL if on => {
                let ms = &*(lp.0 as *const MSLLHOOKSTRUCT);
                let delta = (ms.mouseData >> 16) as u16 as i16;
                fire(Input::Zoom(if delta > 0 { 1 } else { -1 }));
                return LRESULT(1);
            }
            _ => {}
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

// ── amostragem e posição da lente ──

fn sampler(session: i32, on_frame: impl Fn(i32, i32, Vec<u8>)) {
    let mut last_pos = (i32::MIN, i32::MIN);
    let mut last_px: Vec<u8> = Vec::new();
    let mut last_sent = Instant::now() - Duration::from_secs(1);
    let mut placed = (i32::MIN, i32::MIN);
    while active() && SESSION.load(Ordering::SeqCst) == session {
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
        }
        let pos = (p.x, p.y);
        // parado: relê a tela de vez em quando (vídeo, animação)
        let due = pos != last_pos || last_sent.elapsed() > Duration::from_millis(90);
        if due {
            if let Some(px) = sample(p.x, p.y) {
                if pos != last_pos || px != last_px {
                    on_frame(p.x, p.y, px.clone());
                    last_px = px;
                    last_pos = pos;
                }
                last_sent = Instant::now();
            }
        }
        if SHOWN.load(Ordering::Relaxed) {
            let at = lens_pos(p.x, p.y);
            if at != placed {
                placed = at;
                unsafe {
                    let lens = HWND(LENS.load(Ordering::Relaxed) as _);
                    let _ = SetWindowPos(
                        lens,
                        Some(HWND_TOPMOST),
                        at.0,
                        at.1,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW,
                    );
                }
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}

/// Lente abaixo e à direita do cursor; vira perto das bordas do monitor.
fn lens_pos(x: i32, y: i32) -> (i32, i32) {
    let sz = LENS_SZ.load(Ordering::Relaxed);
    let (w, h) = ((sz >> 32) as i32, (sz & 0xFFFF_FFFF) as i32);
    let s = crate::system::scale_at(x, y);
    let gap = (22.0 * s) as i32;
    let wa = crate::system::work_area_at(x, y);
    let mut lx = x + gap;
    let mut ly = y + gap;
    if lx + w > wa.right {
        lx = x - w - gap;
    }
    if ly + h > wa.bottom {
        ly = y - h - gap;
    }
    (lx.max(wa.left), ly.max(wa.top))
}

/// Pixels N×N em volta de (x, y), em RGB. Fora da tela fica preto.
fn sample(x: i32, y: i32) -> Option<Vec<u8>> {
    let half = N / 2;
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: N,
                biHeight: -N,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let Ok(dib) = CreateDIBSection(Some(mem), &bi, DIB_RGB_COLORS, &mut bits, None, 0) else {
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            return None;
        };
        let old = SelectObject(mem, dib.into());
        // sem CAPTUREBLT: com ele o cursor pisca a cada leitura
        let ok = BitBlt(mem, 0, 0, N, N, Some(screen), x - half, y - half, SRCCOPY).is_ok();
        let _ = GdiFlush();
        let mut out = None;
        if ok && !bits.is_null() {
            let src = std::slice::from_raw_parts(bits as *const u8, (N * N * 4) as usize);
            let mut rgb = Vec::with_capacity((N * N * 3) as usize);
            for px in src.chunks_exact(4) {
                rgb.extend_from_slice(&[px[2], px[1], px[0]]);
            }
            out = Some(rgb);
        }
        SelectObject(mem, old);
        let _ = DeleteObject(dib.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        out
    }
}

//! Integração com o Windows: instância única, iniciar com o sistema, área de
//! transferência, shell (abrir / mostrar na pasta), monitores e janelas flutuantes.

use std::path::{Path, PathBuf};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::Threading::{CreateEventW, CreateMutexW, OpenEventW, SetEvent, WaitForSingleObject, EVENT_MODIFY_STATE, INFINITE};
use windows::Win32::UI::WindowsAndMessaging::*;

const MUTEX: &str = "Local\\Solas.Instance.v1";
const SHOW_EVENT: &str = "Local\\Solas.Show.v1";
const ACK_EVENT: &str = "Local\\Solas.Shown.v1";

/// Em desenvolvimento, SOLAS_INSTANCE separa a cópia de teste da que está em uso.
fn shared(name: &str) -> HSTRING {
    #[cfg(debug_assertions)]
    if let Ok(x) = std::env::var("SOLAS_INSTANCE") {
        return format!("{name}.{x}").into();
    }
    name.into()
}

/// A cópia aberta confirmou que apareceu? (folga para ela ainda estar iniciando)
pub fn shown_ack() -> bool {
    unsafe {
        let Ok(ev) = CreateEventW(None, false, false, &shared(ACK_EVENT)) else { return true };
        // Pede de novo: a confirmação pode ter saído antes de este evento existir.
        if let Ok(show) = OpenEventW(EVENT_MODIFY_STATE, false, &shared(SHOW_EVENT)) {
            let _ = SetEvent(show);
            let _ = CloseHandle(show);
        }
        let ok = WaitForSingleObject(ev, 15_000).0 == 0;
        let _ = CloseHandle(ev);
        ok
    }
}

pub fn ack_shown() {
    unsafe {
        if let Ok(ev) = OpenEventW(EVENT_MODIFY_STATE, false, &shared(ACK_EVENT)) {
            let _ = SetEvent(ev);
            let _ = CloseHandle(ev);
        }
    }
}

/// Garante uma só cópia do Solas. Se já houver uma, pede para ela aparecer e
/// devolve `None` (esta deve sair). Se for a primeira, devolve o evento que as
/// próximas vão sinalizar.
pub fn single_instance() -> Option<isize> {
    unsafe {
        let m = CreateMutexW(None, true, &shared(MUTEX)).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(ev) = OpenEventW(EVENT_MODIFY_STATE, false, &shared(SHOW_EVENT)) {
                let _ = SetEvent(ev);
                let _ = CloseHandle(ev);
            }
            let _ = CloseHandle(m);
            return None;
        }
        let _ = m; // o handle fica aberto (não fechamos): segura o mutex até o processo acabar
        let ev = CreateEventW(None, false, false, &shared(SHOW_EVENT)).ok()?;
        Some(ev.0 as isize)
    }
}

/// Espera, numa thread, outra instância pedir para mostrar a janela.
pub fn listen_show(ev: isize, f: impl Fn() + Send + 'static) {
    std::thread::spawn(move || loop {
        let r = unsafe { WaitForSingleObject(HANDLE(ev as _), INFINITE) };
        if r.0 != 0 {
            break;
        }
        f();
    });
}

// ───────────────────────── iniciar com o Windows ─────────────────────────

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_NAME: &str = "Solas";

pub fn autostart_get() -> bool {
    use windows::Win32::System::Registry::*;
    unsafe {
        let mut size = 0u32;
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(RUN_KEY),
            &HSTRING::from(RUN_NAME),
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        )
        .is_ok()
    }
}

pub fn autostart_set(on: bool) -> bool {
    use windows::Win32::System::Registry::*;
    unsafe {
        let mut key = HKEY::default();
        if RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(RUN_KEY),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
        .is_err()
        {
            return false;
        }
        let ok = if on {
            let exe = std::env::current_exe().unwrap_or_default();
            let cmd = format!("\"{}\" --tray", exe.display());
            let w: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = std::slice::from_raw_parts(w.as_ptr() as *const u8, w.len() * 2);
            RegSetValueExW(key, &HSTRING::from(RUN_NAME), None, REG_SZ, Some(bytes)).is_ok()
        } else {
            let r = RegDeleteValueW(key, &HSTRING::from(RUN_NAME));
            r.is_ok() || r == windows::Win32::Foundation::ERROR_FILE_NOT_FOUND
        };
        let _ = RegCloseKey(key);
        ok
    }
}

/// O Windows 11 pode reservar a tecla Print Screen para a Ferramenta de Captura
/// (Configurações › Acessibilidade › Teclado). `None` = valor ausente (padrão do sistema).
pub fn prtsc_snipping() -> Option<bool> {
    use windows::Win32::System::Registry::*;
    unsafe {
        let mut v = 0u32;
        let mut size = 4u32;
        let r = RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(r"Control Panel\Keyboard"),
            &HSTRING::from("PrintScreenKeyForSnippingEnabled"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut v as *mut u32 as *mut _),
            Some(&mut size),
        );
        r.is_ok().then_some(v != 0)
    }
}

// ───────────────────────── monitores e janelas ─────────────────────────

/// Área útil (sem a barra de tarefas) do monitor sob o cursor, em pixels físicos.
pub fn work_area_at_cursor() -> RECT {
    unsafe {
        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        work_area_at(pt.x, pt.y)
    }
}

pub fn work_area_at(x: i32, y: i32) -> RECT {
    unsafe {
        let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            mi.rcWork
        } else {
            RECT { left: 0, top: 0, right: 1280, bottom: 720 }
        }
    }
}

/// Retângulo da área de trabalho virtual (todos os monitores), em pixels físicos.
pub fn virtual_screen() -> (i32, i32, i32, i32) {
    unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    }
}

/// Posiciona uma janela por cima de tudo, no retângulo físico exato.
/// `activate`: traz para a frente e dá o foco (senão aparece sem roubar o foco).
pub fn place_topmost(hwnd: isize, x: i32, y: i32, w: i32, h: i32, show: bool, activate: bool) {
    unsafe {
        let hwnd = HWND(hwnd as _);
        let mut flags = SWP_NOOWNERZORDER;
        if !activate {
            flags |= SWP_NOACTIVATE;
        }
        if show {
            flags |= SWP_SHOWWINDOW;
        }
        place_client(hwnd, HWND_TOPMOST, x, y, w, h, flags);
        if activate {
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

/// Põe a janela de modo que a ÁREA CLIENTE (onde a página desenha) ocupe exatamente
/// (x, y, w, h). Qualquer borda invisível ou moldura que o Windows mantenha é medida
/// e compensada — a página nunca fica cortada, em nenhum monitor ou escala.
unsafe fn place_client(hwnd: HWND, after: HWND, x: i32, y: i32, w: i32, h: i32, flags: SET_WINDOW_POS_FLAGS) {
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    let _ = SetWindowPos(hwnd, Some(after), x, y, w, h, flags);
    let (mut wr, mut cr) = (RECT::default(), RECT::default());
    let mut org = POINT { x: 0, y: 0 };
    if GetWindowRect(hwnd, &mut wr).is_err() || GetClientRect(hwnd, &mut cr).is_err() || !ClientToScreen(hwnd, &mut org).as_bool() {
        return;
    }
    let (dx, dy) = (org.x - wr.left, org.y - wr.top);
    let ew = (wr.right - wr.left) - (cr.right - cr.left);
    let eh = (wr.bottom - wr.top) - (cr.bottom - cr.top);
    if dx != 0 || dy != 0 || ew != 0 || eh != 0 {
        let _ = SetWindowPos(hwnd, Some(after), x - dx, y - dy, w + ew, h + eh, flags);
    }
}

pub fn hide(hwnd: isize) {
    unsafe {
        let _ = ShowWindow(HWND(hwnd as _), SW_HIDE);
    }
}

pub fn foreground(hwnd: isize) {
    unsafe {
        let h = HWND(hwnd as _);
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
    }
}

/// Cantos arredondados do Windows 11 numa janela sem moldura.
pub fn round_corners(hwnd: isize, small: bool) {
    use windows::Win32::Graphics::Dwm::*;
    unsafe {
        let pref = if small { DWMWCP_ROUNDSMALL } else { DWMWCP_ROUND };
        let _ = DwmSetWindowAttribute(
            HWND(hwnd as _),
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &pref as *const _ as *const _,
            std::mem::size_of_val(&pref) as u32,
        );
    }
}

/// Janela-ferramenta que não rouba o foco ao ser clicada (cards de notificação).
pub fn make_noactivate(hwnd: isize) {
    unsafe {
        let h = HWND(hwnd as _);
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        SetWindowLongPtrW(h, GWL_EXSTYLE, ex | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize);
    }
}

pub fn set_noactivate(hwnd: isize, on: bool) {
    unsafe {
        let h = HWND(hwnd as _);
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let bit = WS_EX_NOACTIVATE.0 as isize;
        SetWindowLongPtrW(h, GWL_EXSTYLE, if on { ex | bit } else { ex & !bit });
    }
}

// ───────────────────────── shell ─────────────────────────

pub fn open_path(p: &str) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    unsafe {
        ShellExecuteW(None, &HSTRING::from("open"), &HSTRING::from(p), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL);
    }
}

pub fn reveal(p: &str) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &HSTRING::from("explorer.exe"),
            &HSTRING::from(format!("/select,\"{p}\"")),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn pictures_dir() -> PathBuf {
    use windows::Win32::UI::Shell::{FOLDERID_Pictures, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        if let Ok(p) = SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None) {
            let s = p.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
            if !s.is_empty() {
                return PathBuf::from(s);
            }
        }
    }
    std::env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join("Pictures")).unwrap_or_else(|| PathBuf::from("."))
}

/// "2026-11-30 14-03-22" no horário local (nome de arquivo).
pub fn stamp() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02} {:02}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

/// Nome livre na pasta (acrescenta " (2)", " (3)"… se já existir).
pub fn free_name(dir: &Path, base: &str, ext: &str) -> PathBuf {
    let mut p = dir.join(format!("{base}.{ext}"));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{base} ({n}).{ext}"));
        n += 1;
    }
    p
}

// ───────────────────────── área de transferência ─────────────────────────

fn with_clipboard(f: impl FnOnce() -> bool) -> bool {
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard};
    unsafe {
        // outro programa pode estar com ela aberta: tenta algumas vezes
        let mut ok = false;
        for _ in 0..10 {
            if OpenClipboard(None).is_ok() {
                ok = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        if !ok {
            return false;
        }
        let _ = EmptyClipboard();
        let r = f();
        let _ = CloseClipboard();
        r
    }
}

unsafe fn put(format: u32, bytes: &[u8]) -> bool {
    use windows::Win32::System::DataExchange::SetClipboardData;
    use windows::Win32::Foundation::GlobalFree;
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, bytes.len()) else { return false };
    let p = GlobalLock(g);
    if p.is_null() {
        let _ = GlobalFree(Some(g));
        return false;
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), p as *mut u8, bytes.len());
    let _ = GlobalUnlock(g);
    if SetClipboardData(format, Some(HANDLE(g.0))).is_err() {
        let _ = GlobalFree(Some(g));
        return false;
    }
    true
}

/// Copia uma imagem: DIB (todo programa entende) + PNG (preserva qualidade).
pub fn copy_image(png: &[u8], rgba: &[u8], w: u32, h: u32) -> bool {
    use windows::Win32::System::DataExchange::RegisterClipboardFormatW;
    // DIB 32 bits de baixo para cima, BGRA
    let mut dib = Vec::with_capacity(40 + rgba.len());
    let hdr: [u32; 10] = [40, w, (h as i32) as u32, (1 | (32 << 16)), 0, (w * h * 4), 2835, 2835, 0, 0];
    for v in hdr {
        dib.extend_from_slice(&v.to_le_bytes());
    }
    let stride = (w * 4) as usize;
    for row in (0..h as usize).rev() {
        for px in rgba[row * stride..(row + 1) * stride].chunks_exact(4) {
            dib.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
        }
    }
    with_clipboard(|| unsafe {
        let a = put(8, &dib); // CF_DIB
        let fmt = RegisterClipboardFormatW(&HSTRING::from("PNG"));
        let b = fmt != 0 && put(fmt, png);
        a || b
    })
}

pub fn copy_text(s: &str) -> bool {
    let w: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = unsafe { std::slice::from_raw_parts(w.as_ptr() as *const u8, w.len() * 2) };
    with_clipboard(|| unsafe { put(13, bytes) }) // CF_UNICODETEXT
}

// ───────────────────────── teclas globais: PrtSc e Win+C ─────────────────────────
//
// O Windows 11 entrega a PrtSc à Ferramenta de Captura e o Win+C ao Copilot antes de
// qualquer atalho registrado. Um gancho de teclado de baixo nível vê as teclas
// primeiro: quando o recurso do Solas está ligado, a tecla é consumida aqui e não
// chega ao sistema. Alt/Ctrl/Win+PrtSc continuam com o Windows.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

/// O que o gancho pede ao Solas.
#[derive(Clone, Copy, Debug)]
pub enum HookKey {
    /// PrtSc: print rápido
    Quick,
    /// Shift+PrtSc: captura com editor
    Edit,
    /// Win+C: seletor de cor
    Color,
}

static PRT_ON: AtomicBool = AtomicBool::new(false);
static PICK_ON: AtomicBool = AtomicBool::new(false);
/// a descida do C foi consumida: a subida também precisa ser
static C_EATEN: AtomicBool = AtomicBool::new(false);
static HOOK_CB: OnceLock<Box<dyn Fn(HookKey) + Send + Sync>> = OnceLock::new();

/// Liga/desliga a interceptação da PrtSc (o gancho fica instalado; desligado, só repassa).
pub fn prtsc_enable(on: bool) {
    PRT_ON.store(on, Ordering::Relaxed);
}

/// Liga/desliga o Win+C do seletor de cor.
pub fn picker_enable(on: bool) {
    PICK_ON.store(on, Ordering::Relaxed);
}

/// Instala o gancho numa thread própria (com o seu laço de mensagens, para nunca
/// atrasar o teclado do sistema).
pub fn key_hook(f: impl Fn(HookKey) + Send + Sync + 'static) -> bool {
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    if HOOK_CB.set(Box::new(f)).is_err() {
        return true;
    }
    // O trabalho de verdade (avisar o app, tecla vazia) fica fora do gancho: o gancho só
    // decide "come ou repassa" e volta na hora.
    let (wtx, wrx) = std::sync::mpsc::channel::<HookWork>();
    let _ = HOOK_WORK.set(wtx);
    std::thread::spawn(move || {
        for w in wrx {
            match w {
                HookWork::Dummy => unsafe { dummy_key() },
                HookWork::Fire(k) => {
                    if let Some(cb) = HOOK_CB.get() {
                        cb(k);
                    }
                }
            }
        }
    });
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
        let module = GetModuleHandleW(None).ok().map(|m| windows::Win32::Foundation::HINSTANCE(m.0));
        let mut hook = match SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_proc), module, 0) {
            Ok(h) => h,
            Err(_) => {
                let _ = tx.send(false);
                return;
            }
        };
        let _ = tx.send(true);
        // Autorreparo suave a cada 30 s caso o Windows remova o gancho sob carga extrema.
        let _ = SetTimer(None, 0, 30_000, None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if msg.message == WM_TIMER && msg.hwnd.0.is_null() {
                if let Ok(fresh) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(key_proc), module, 0) {
                    let _ = UnhookWindowsHookEx(hook);
                    hook = fresh;
                }
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnhookWindowsHookEx(hook);
    });
    rx.recv().unwrap_or(false)
}

enum HookWork {
    Dummy,
    Fire(HookKey),
}

static HOOK_WORK: OnceLock<std::sync::mpsc::Sender<HookWork>> = OnceLock::new();

fn hook_work(w: HookWork) {
    if let Some(tx) = HOOK_WORK.get() {
        let _ = tx.send(w);
    }
}

/// Tecla "vazia": soltar o Win depois de consumir o C não abre o menu Iniciar.
unsafe fn dummy_key() {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let k = |up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0xFF),
                dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) },
                ..Default::default()
            },
        },
    };
    SendInput(&[k(false), k(true)], std::mem::size_of::<INPUT>() as i32);
}

unsafe extern "system" fn key_proc(code: i32, wp: windows::Win32::Foundation::WPARAM, lp: windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::Foundation::LRESULT;
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    if code == HC_ACTION as i32 {
        let k = &*(lp.0 as *const KBDLLHOOKSTRUCT);
        let msg = wp.0 as u32;
        let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let held = |vk: VIRTUAL_KEY| GetAsyncKeyState(vk.0 as i32) < 0;
        let injected = k.flags.0 & LLKHF_INJECTED.0 != 0;
        if !injected {
            // conta-gotas ativo: Esc, Enter, setas e +/− são dele
            if crate::eyedrop::key(k.vkCode, down, held(VK_SHIFT)) {
                return LRESULT(1);
            }
            if k.vkCode == VK_SNAPSHOT.0 as u32 && PRT_ON.load(Ordering::Relaxed) {
                let other = held(VK_MENU) || held(VK_CONTROL) || held(VK_LWIN) || held(VK_RWIN);
                if !other {
                    if down {
                        hook_work(HookWork::Fire(if held(VK_SHIFT) { HookKey::Edit } else { HookKey::Quick }));
                    }
                    return LRESULT(1); // consome (descer e subir)
                }
            }
            if k.vkCode == 0x43 {
                // C
                if !down && C_EATEN.swap(false, Ordering::Relaxed) {
                    return LRESULT(1);
                }
                let win = held(VK_LWIN) || held(VK_RWIN);
                if down && win && PICK_ON.load(Ordering::Relaxed) && !held(VK_CONTROL) && !held(VK_MENU) && !held(VK_SHIFT) {
                    if !C_EATEN.swap(true, Ordering::Relaxed) {
                        hook_work(HookWork::Dummy);
                        hook_work(HookWork::Fire(HookKey::Color));
                    }
                    return LRESULT(1);
                }
            }
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

/// Posição do cursor, em pixels físicos.
pub fn cursor_pos() -> (i32, i32) {
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    (pt.x, pt.y)
}

/// Mostra uma janela comum (não fica por cima de tudo) no retângulo físico dado.
pub fn place_normal(hwnd: isize, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        let hwnd = HWND(hwnd as _);
        place_client(hwnd, HWND_TOP, x, y, w, h, SWP_SHOWWINDOW);
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Põe a janela (moldura incluída) no retângulo físico, sem mostrar nem ativar.
pub fn place_hidden(hwnd: isize, x: i32, y: i32, w: i32, h: i32) {
    unsafe {
        let hwnd = HWND(hwnd as _);
        // Duas vezes: ao trocar de monitor o Windows refaz o tamanho pela escala nova.
        for _ in 0..2 {
            let _ = SetWindowPos(hwnd, None, x, y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

pub fn is_foreground(hwnd: isize) -> bool {
    unsafe { GetForegroundWindow().0 as isize == hwnd }
}

/// Origem da área cliente na tela (para reposicionar mantendo o lugar).
pub fn client_origin(hwnd: isize) -> Option<(i32, i32)> {
    use windows::Win32::Graphics::Gdi::ClientToScreen;
    let mut p = POINT { x: 0, y: 0 };
    unsafe { ClientToScreen(HWND(hwnd as _), &mut p).as_bool().then_some((p.x, p.y)) }
}

pub fn is_visible(hwnd: isize) -> bool {
    unsafe { IsWindowVisible(HWND(hwnd as _)).as_bool() }
}

// ───────────────────────── downloads de vídeo ─────────────────────────

/// Nome de arquivo que o Windows aceita, a partir de um título livre.
pub fn file_name(title: &str, fallback: &str) -> String {
    let t: String = title.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
    let t: String = t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(90).collect();
    let t = t.trim_matches(|c: char| c == '.' || c == ' ');
    let dev = t.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(dev.as_str(), "CON" | "PRN" | "AUX" | "NUL") || (dev.len() == 4 && (dev.starts_with("COM") || dev.starts_with("LPT")) && dev.ends_with(|c: char| c.is_ascii_digit()));
    if t.is_empty() || reserved { fallback.into() } else { t.into() }
}

/// Pasta Downloads do usuário (respeita a mudança de local feita no Explorer).
pub fn downloads_dir() -> PathBuf {
    // Cópia de teste (só em desenvolvimento): nada vai para a pasta Downloads de verdade.
    if cfg!(debug_assertions) && std::env::var_os("SOLAS_TEST").is_some() {
        if let Some(d) = std::env::var_os("SOLAS_DOWNLOADS") { return PathBuf::from(d); }
    }
    use windows::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        if let Ok(p) = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) {
            let s = p.to_string().unwrap_or_default();
            windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as *const _));
            if !s.is_empty() {
                return PathBuf::from(s);
            }
        }
    }
    std::env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join("Downloads")).unwrap_or_else(|| PathBuf::from("."))
}

static CLIP_ON: AtomicBool = AtomicBool::new(true);

/// Liga/desliga a detecção de links copiados (o vigia continua, só ignora).
pub fn clip_enable(on: bool) {
    CLIP_ON.store(on, Ordering::Relaxed);
}

/// Texto atual da área de transferência (None se não for texto ou estiver ocupada).
pub fn clip_text() -> Option<String> {
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard};
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    unsafe {
        if IsClipboardFormatAvailable(13).is_err() {
            return None;
        }
        let mut opened = false;
        for _ in 0..6 {
            if OpenClipboard(None).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
        if !opened {
            return None;
        }
        let mut out = None;
        if let Ok(hd) = GetClipboardData(13) {
            let hg = windows::Win32::Foundation::HGLOBAL(hd.0);
            let p = GlobalLock(hg) as *const u16;
            if !p.is_null() {
                let max = (GlobalSize(hg) / 2).min(8192);
                let mut n = 0;
                while n < max && *p.add(n) != 0 {
                    n += 1;
                }
                // links são curtos: texto grande nem é lido
                if n < 4096 {
                    out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(p, n)));
                }
                let _ = GlobalUnlock(hg);
            }
        }
        let _ = CloseClipboard();
        out
    }
}

/// Vigia a área de transferência (número de sequência do Windows, sem abrir nada
/// enquanto não muda) e entrega cada texto novo que pareça um link.
pub fn watch_clipboard(f: impl Fn(String) + Send + 'static) {
    use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
    std::thread::spawn(move || {
        let mut last = unsafe { GetClipboardSequenceNumber() };
        loop {
            std::thread::sleep(std::time::Duration::from_millis(300));
            let n = unsafe { GetClipboardSequenceNumber() };
            if n == last {
                continue;
            }
            last = n;
            if !CLIP_ON.load(Ordering::Relaxed) {
                continue;
            }
            // dá tempo ao app que copiou de terminar de escrever
            std::thread::sleep(std::time::Duration::from_millis(60));
            if let Some(t) = clip_text() {
                let t = t.trim();
                if !t.is_empty() && t.len() < 2048 && !t.contains(char::is_whitespace) && t.contains('.') {
                    f(t.to_string());
                }
            }
        }
    });
}

/// Encerra um processo e os filhos dele (yt-dlp → ffmpeg).
pub fn kill_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .creation_flags(0x0800_0000)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

/// Processos que estão com o arquivo aberto.
pub fn holders(file: &Path) -> Vec<u32> {
    use windows::Win32::System::RestartManager::*;
    unsafe {
        let (mut session, mut key) = (0u32, [0u16; CCH_RM_SESSION_KEY as usize + 1]);
        if RmStartSession(&mut session, None, windows::core::PWSTR(key.as_mut_ptr())).is_err() { return vec![]; }
        let name = HSTRING::from(file);
        let mut list = [RM_PROCESS_INFO::default(); 16];
        let (mut need, mut n, mut why) = (0u32, list.len() as u32, 0u32);
        let ok = RmRegisterResources(session, Some(&[PCWSTR(name.as_ptr())]), None, None).is_ok()
            && RmGetList(session, &mut need, &mut n, Some(list.as_mut_ptr()), &mut why).is_ok();
        let _ = RmEndSession(session);
        if ok { list[..n as usize].iter().map(|p| p.Process.dwProcessId).collect() } else { vec![] }
    }
}

/// Aviso do próprio Windows, para quando a interface do Solas nem chegou a existir.
pub fn fatal(text: &str) {
    unsafe { MessageBoxW(None, &HSTRING::from(text), windows::core::w!("Solas"), MB_OK | MB_ICONERROR | MB_SETFOREGROUND); }
}

#[test]
fn acha_quem_segura_o_arquivo() {
    let p = std::env::temp_dir().join(format!("solas-holders-{}", std::process::id()));
    let f = std::fs::File::create(&p).unwrap();
    assert_eq!(holders(&p), [std::process::id()]);
    drop(f);
    assert!(holders(&p).is_empty());
    let _ = std::fs::remove_file(&p);
}

/// Escala (1.0 = 96 DPI) do monitor que contém o ponto — a de destino, não a atual da janela.
pub fn scale_at(x: i32, y: i32) -> f64 {
    use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
    unsafe {
        let mon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
        let (mut dx, mut dy) = (96u32, 96u32);
        if GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_ok() && dx > 0 {
            dx as f64 / 96.0
        } else {
            1.0
        }
    }
}


// ───────────────────────── foco ─────────────────────────

/// Traz a janela para a frente mesmo vindo da bandeja (o Windows costuma recusar
/// SetForegroundWindow de quem não recebeu o último clique/tecla).
pub fn force_foreground(hwnd: isize) {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    unsafe {
        let h = HWND(hwnd as _);
        dummy_key();
        let fg = GetForegroundWindow();
        let fg_tid = GetWindowThreadProcessId(fg, None);
        let me = GetCurrentThreadId();
        let attach = fg_tid != 0 && fg_tid != me;
        if attach {
            let _ = AttachThreadInput(me, fg_tid, true);
        }
        let _ = BringWindowToTop(h);
        let _ = SetForegroundWindow(h);
        if attach {
            let _ = AttachThreadInput(me, fg_tid, false);
        }
    }
}

static OUT_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static OUT_TID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
static OUT_CB: OnceLock<Box<dyn Fn() + Send + Sync>> = OnceLock::new();

/// Avisa quando há um clique fora da janela (fecha menus sem depender do foco).
/// O clique continua normalmente para quem está embaixo.
pub fn watch_outside(hwnd: isize, f: impl Fn() + Send + Sync + 'static) {
    let _ = OUT_CB.set(Box::new(f));
    watch_outside_stop();
    OUT_HWND.store(hwnd, Ordering::SeqCst);
    std::thread::spawn(|| unsafe {
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::System::Threading::GetCurrentThreadId;
        let module = GetModuleHandleW(None).ok().map(|m| windows::Win32::Foundation::HINSTANCE(m.0));
        let Ok(hook) = SetWindowsHookExW(WH_MOUSE_LL, Some(outside_proc), module, 0) else { return };
        let me = GetCurrentThreadId();
        OUT_TID.store(me, Ordering::SeqCst);
        if OUT_HWND.load(Ordering::SeqCst) == 0 {
            let _ = UnhookWindowsHookEx(hook);
            return;
        }
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnhookWindowsHookEx(hook);
        let _ = OUT_TID.compare_exchange(me, 0, Ordering::SeqCst, Ordering::SeqCst);
    });
}

pub fn watch_outside_stop() {
    OUT_HWND.store(0, Ordering::SeqCst);
    let tid = OUT_TID.swap(0, Ordering::SeqCst);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, windows::Win32::Foundation::WPARAM(0), windows::Win32::Foundation::LPARAM(0));
        }
    }
}

unsafe extern "system" fn outside_proc(code: i32, wp: windows::Win32::Foundation::WPARAM, lp: windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LRESULT {
    if code == HC_ACTION as i32 && matches!(wp.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) {
        let h = OUT_HWND.load(Ordering::SeqCst);
        if h != 0 {
            let ms = &*(lp.0 as *const MSLLHOOKSTRUCT);
            let mut r = RECT::default();
            let inside = GetWindowRect(HWND(h as _), &mut r).is_ok()
                && ms.pt.x >= r.left
                && ms.pt.x < r.right
                && ms.pt.y >= r.top
                && ms.pt.y < r.bottom;
            if !inside {
                OUT_HWND.store(0, Ordering::SeqCst);
                if let Some(cb) = OUT_CB.get() {
                    cb();
                }
            }
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

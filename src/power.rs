//! Detecção de "PC ocupado" para o modo ultraeconomia.
//!
//! Sinais (baratos, consultados a cada poucos segundos):
//!  - o Windows diz que há um app Direct3D em tela cheia, apresentação ou "ocupado"
//!    (SHQueryUserNotificationState — o mesmo que silencia notificações em jogos);
//!  - a janela em primeiro plano é de outro programa e cobre o monitor inteiro
//!    (jogos em "tela cheia sem borda");
//!  - a memória do sistema está apertada (>= 90% em uso).
//! Quando o próprio Solas está em primeiro plano nunca conta como ocupado.

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetClassNameW, GetForegroundWindow, GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsZoomed,
    GA_ROOT, GWL_STYLE, WS_CAPTION,
};

/// Motivo da economia, ou `None` se o PC está livre.
pub fn heavy_reason(own: isize) -> Option<&'static str> {
    unsafe {
        let fg = GetForegroundWindow();
        let fg_root = if fg.0.is_null() { fg } else { GetAncestor(fg, GA_ROOT) };
        let ours = !fg_root.0.is_null() && fg_root.0 as isize == own;

        if !ours && !fg_root.0.is_null() && !is_shell(fg_root) {
            if let Ok(state) = SHQueryUserNotificationState() {
                if state == QUNS_RUNNING_D3D_FULL_SCREEN {
                    return Some("game");
                }
                if state == QUNS_PRESENTATION_MODE {
                    return Some("fullscreen");
                }
            }
            if covers_monitor(fg_root) {
                return Some("fullscreen");
            }
        }

        if !ours {
            let mut ms = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
            if GlobalMemoryStatusEx(&mut ms).is_ok() && ms.dwMemoryLoad >= 92 {
                return Some("memory");
            }
        }
        None
    }
}

/// Outro programa está em tela cheia (jogo, vídeo, apresentação)? Pôr uma janela por
/// cima de um jogo em tela cheia exclusiva faz o Windows minimizá-lo.
pub fn fullscreen_app() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() {
            return false;
        }
        let root = GetAncestor(fg, GA_ROOT);
        let mut pid = 0u32;
        GetWindowThreadProcessId(root, Some(&mut pid));
        if root.0.is_null() || pid == std::process::id() || is_shell(root) {
            return false;
        }
        if let Ok(state) = SHQueryUserNotificationState() {
            if state == QUNS_RUNNING_D3D_FULL_SCREEN || state == QUNS_PRESENTATION_MODE {
                return true;
            }
        }
        // janela comum maximizada também cobre o monitor quando não há barra de tarefas nele
        let caption = GetWindowLongPtrW(root, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        !(caption && IsZoomed(root).as_bool()) && covers_monitor(root)
    }
}

unsafe fn covers_monitor(hwnd: HWND) -> bool {
    let mut r = RECT::default();
    if GetWindowRect(hwnd, &mut r).is_err() {
        return false;
    }
    let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    if !GetMonitorInfoW(mon, &mut mi).as_bool() {
        return false;
    }
    let m = mi.rcMonitor;
    r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
}

/// Área de trabalho / barra de tarefas também "cobrem" a tela: não contam.
unsafe fn is_shell(hwnd: HWND) -> bool {
    let mut buf = [0u16; 64];
    let n = GetClassNameW(hwnd, &mut buf) as usize;
    let cls = String::from_utf16_lossy(&buf[..n]);
    matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
}

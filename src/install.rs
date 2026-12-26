//! Presença no Windows (cópia fixa e atalhos) e recuperação de quedas.
//!
//! - Aberto de Downloads ou de dentro do .zip (pasta temporária), o Solas se copia para
//!   `%LOCALAPPDATA%\Programs\Solas` e segue de lá. Em qualquer outra pasta, roda onde está.
//! - Atalhos no Menu Iniciar (é o que a pesquisa do Windows lê) e na Área de Trabalho. Só são
//!   refeitos quando o executável muda de lugar: apagar um atalho é escolha do dono.
//! - Queda do app ou do motor: registra em `<data>/crash.log` e reabre, com limite para não girar em falso.
use serde_json::{json, Value};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::{w, Interface, HSTRING, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Diagnostics::Debug::{SetUnhandledExceptionFilter, EXCEPTION_POINTERS};
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONWARNING, MB_SETFOREGROUND, MB_YESNO};

const VERSION: &str = env!("CARGO_PKG_VERSION");
const RELAUNCH_WINDOW: u64 = 180;
const RELAUNCH_MAX: usize = 3;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn inside(path: &Path, dir: &Path) -> bool {
    let low = |p: &Path| PathBuf::from(std::fs::canonicalize(p).unwrap_or_else(|_| p.into()).to_string_lossy().to_lowercase());
    low(path).starts_with(low(dir))
}

fn marker(data: &Path) -> Value {
    std::fs::read_to_string(data.join("install.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

// ───────────────────────── cópia fixa ─────────────────────────

/// Troca o arquivo mesmo em uso (o antigo vira `.old`, limpo pelo atualizador). Ler e gravar, em vez de
/// copiar, deixa para trás a marca "veio da internet", que o usuário já liberou ao abrir.
fn put(src: &Path, dst: &Path) -> std::io::Result<()> {
    let bytes = std::fs::read(src)?;
    let new = dst.with_extension("new");
    let mut f = std::fs::File::create(&new)?;
    f.write_all(&bytes)?;
    f.sync_all()?;
    drop(f);
    let old = PathBuf::from(format!("{}.old", dst.display()));
    if dst.exists() {
        let _ = std::fs::remove_file(&old);
        std::fs::rename(dst, &old)?;
    }
    std::fs::rename(&new, dst).inspect_err(|_| { let _ = std::fs::rename(&old, dst); })
}

/// `true` = a cópia fixa foi aberta e este processo deve sair.
pub fn settle(base: &Path, data: &Path) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let dir = base.with_file_name("Programs").join("Solas");
    let dst = dir.join("solas.exe");
    if inside(&exe, &dir) || !(inside(&exe, &std::env::temp_dir()) || inside(&exe, &crate::system::downloads_dir())) {
        return false;
    }
    // Reabrir um download antigo não pode rebaixar a versão instalada.
    let m = marker(data);
    // Uma cópia instalada que não abre é sempre substituída.
    let kept = crate::updater::valid_exe(&dst) && m["exe"].as_str().is_some_and(|e| Path::new(e) == dst)
        && !crate::updater::is_newer(VERSION, m["version"].as_str().unwrap_or("0"));
    if !kept {
        if std::fs::create_dir_all(&dir).is_err() || put(&exe, &dst).is_err() { return false; }
    }
    let bridge = exe.with_file_name("avora-bridge.exe");
    if bridge.is_file() && (!kept || !dir.join("avora-bridge.exe").exists()) {
        let _ = put(&bridge, &dir.join("avora-bridge.exe"));
    }
    Command::new(&dst).current_dir(&dir).spawn().is_ok()
}

// ───────────────────────── atalhos ─────────────────────────

fn known(id: &windows::core::GUID) -> Option<PathBuf> {
    #[cfg(debug_assertions)]
    if let Some(d) = std::env::var_os("SOLAS_SHORTCUT_DIR") {
        let d = PathBuf::from(d).join(if *id == FOLDERID_Desktop { "desktop" } else { "programs" });
        let _ = std::fs::create_dir_all(&d);
        return Some(d);
    }
    unsafe {
        let p: PWSTR = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s.map(PathBuf::from)
    }
}

fn link(lnk: &Path, exe: &Path) -> windows::core::Result<()> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe))?;
        l.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap_or(exe)))?;
        l.SetIconLocation(&HSTRING::from(exe), 0)?;
        l.SetDescription(w!("Navegador Solas"))?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(lnk), true)
    }
}

/// Garante os atalhos para este executável. Em desenvolvimento só roda com a pasta de teste.
pub fn shortcuts(data: &Path) {
    if cfg!(debug_assertions) && std::env::var_os("SOLAS_SHORTCUT_DIR").is_none() { return; }
    let Ok(exe) = std::env::current_exe() else { return };
    let m = marker(data);
    let moved = m["exe"].as_str() != exe.to_str();
    if !moved && m["version"] == VERSION { return; }
    let mut ok = true;
    if moved {
        let first = m["exe"].is_null();
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        for (id, always) in [(FOLDERID_Programs, true), (FOLDERID_Desktop, false)] {
            let Some(lnk) = known(&id).map(|d| d.join("Solas.lnk")) else { ok = false; continue };
            if always || first || lnk.exists() { ok &= link(&lnk, &exe).is_ok(); }
        }
        // Quem já iniciava com o Windows ou era o navegador padrão apontava para o lugar antigo.
        if crate::system::autostart_get() { crate::system::autostart_set(true); }
        if crate::default_browser::is_default() { let _ = crate::default_browser::register(); }
    }
    if ok { let _ = std::fs::write(data.join("install.json"), json!({ "exe": exe, "version": VERSION }).to_string()); }
}

// ───────────────────────── quedas ─────────────────────────

pub fn log(data: &Path, what: &str) {
    let f = data.join("crash.log");
    if std::fs::metadata(&f).is_ok_and(|m| m.len() > 256 * 1024) { let _ = std::fs::remove_file(&f); }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(f) {
        let _ = writeln!(f, "[{}] v{VERSION} {what}", now());
    }
}

/// Ainda dá para reabrir sozinho? Conta a tentativa.
fn allowed(data: &Path, t: u64) -> bool {
    let f = data.join("restarts.json");
    let mut l: Vec<u64> = std::fs::read_to_string(&f).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    l.retain(|x| t.saturating_sub(*x) < RELAUNCH_WINDOW);
    if l.len() >= RELAUNCH_MAX { return false; }
    l.push(t);
    std::fs::write(f, json!(l).to_string()).is_ok()
}

/// Agenda a reabertura para quando este processo acabar. Uma vez por processo.
pub fn relaunch(data: &Path, tray: bool) -> bool {
    static DONE: AtomicBool = AtomicBool::new(false);
    if DONE.swap(true, Ordering::SeqCst) { return true; }
    if !allowed(data, now()) { return false; }
    let Ok(exe) = std::env::current_exe() else { return false };
    let mut c = Command::new(exe);
    if tray { c.arg("--tray"); }
    c.args(["--after", &std::process::id().to_string()]).spawn().is_ok()
}

/// `--after <pid>`: espera o processo que caiu soltar a trava de instância única.
pub fn wait_previous() {
    let a: Vec<String> = std::env::args().collect();
    let Some(pid) = a.iter().position(|x| x == "--after").and_then(|i| a.get(i + 1)?.parse().ok()) else { return };
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            WaitForSingleObject(h, 15_000);
            let _ = CloseHandle(h);
        }
    }
}

static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

unsafe extern "system" fn on_native(p: *const EXCEPTION_POINTERS) -> i32 {
    if let (Some(d), Some(r)) = (DATA.get(), p.as_ref().and_then(|p| p.ExceptionRecord.as_ref())) {
        log(d, &format!("falha nativa {:#x} em {:?}", r.ExceptionCode.0, r.ExceptionAddress));
        relaunch(d, false);
    }
    0 // segue para o Relatório de Erros do Windows
}

pub fn watch_crashes(data: &Path) {
    let _ = DATA.set(data.into());
    let main = std::thread::current().id();
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        if let Some(d) = DATA.get() {
            log(d, &format!("panic: {i}"));
        }
        prev(i);
        // Numa thread de fundo só ela termina; na da interface não há como seguir: reabre.
        if std::thread::current().id() == main {
            if let Some(d) = DATA.get() { relaunch(d, false); }
            std::process::exit(101);
        }
    }));
    unsafe { SetUnhandledExceptionFilter(Some(on_native)); }
}

// ───────────────────────── modo gráfico seguro ─────────────────────────
//
// Com o driver de vídeo falhando, o Chromium reinicia o processo gráfico algumas vezes e depois encerra o
// motor inteiro. O modo seguro desenha pelo WARP (Direct3D por software, sem driver) e vale até a próxima
// versão do Solas, que tenta a placa de novo.

static GPU_FAILS: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(Vec::new());

pub fn safe_graphics(data: &Path) -> bool {
    std::fs::read_to_string(data.join("safe-graphics")).is_ok_and(|v| v.trim() == VERSION)
}

fn go_safe(data: &Path) {
    if safe_graphics(data) { return; }
    let _ = std::fs::write(data.join("safe-graphics"), VERSION);
    log(data, "modo gráfico seguro ligado para a próxima abertura");
}

/// O processo gráfico caiu. Três vezes em 10 min: a próxima abertura já é no modo seguro.
pub fn gpu_failed(data: &Path) {
    let n = GPU_FAILS.lock().map(|mut l| {
        l.retain(|t| now().saturating_sub(*t) < 600);
        l.push(now());
        l.len()
    }).unwrap_or(0);
    if n >= 3 { go_safe(data); }
}

/// O motor inteiro caiu: com falha gráfica antes, ou pela segunda vez seguida, reabre no modo seguro.
pub fn engine_failed(data: &Path) {
    log(data, "o motor de páginas (WebView2) encerrou");
    let recent = std::fs::read_to_string(data.join("restarts.json")).ok().and_then(|s| serde_json::from_str::<Vec<u64>>(&s).ok())
        .is_some_and(|l| l.iter().any(|t| now().saturating_sub(*t) < 1800));
    if recent || GPU_FAILS.lock().is_ok_and(|l| !l.is_empty()) { go_safe(data); }
}

// ───────────────────────── cópia aberta que não responde ─────────────────────────

pub fn save_pid(data: &Path) {
    let _ = std::fs::write(data.join("run.pid"), std::process::id().to_string());
}

/// A cópia aberta não respondeu: oferece encerrá-la. `true` = encerrada, pode abrir.
pub fn offer_kill(data: &Path) -> bool {
    let Some(pid) = std::fs::read_to_string(data.join("run.pid")).ok().and_then(|s| s.trim().parse::<u32>().ok()) else { return false };
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, false, pid) else { return false };
        let (mut b, mut n) = ([0u16; 1024], 1024u32);
        let named = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let name = PathBuf::from(String::from_utf16_lossy(&b[..n as usize]));
        let ours = named && name.file_name() == std::env::current_exe().ok().as_deref().and_then(Path::file_name);
        let yes = ours && MessageBoxW(None::<HWND>, w!("O Solas já está aberto, mas não está respondendo.\n\nEncerrar e abrir de novo?"), w!("Solas"),
            MB_YESNO | MB_ICONWARNING | MB_SETFOREGROUND) == IDYES;
        if yes {
            log(data, "cópia aberta não respondeu; encerrada pelo usuário");
            crate::system::kill_tree(pid);
            WaitForSingleObject(h, 5_000);
        }
        let _ = CloseHandle(h);
        yes
    }
}

#[test]
fn reabertura_tem_limite() {
    let d = std::env::temp_dir().join(format!("solas-restarts-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    assert!((0..3).all(|i| allowed(&d, 1000 + i)));
    assert!(!allowed(&d, 1010));
    assert!(allowed(&d, 1000 + RELAUNCH_WINDOW + 5));
    std::fs::remove_dir_all(d).unwrap();
}

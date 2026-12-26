//! O que o Explorer faz com arquivo, dentro do Solas: miniatura, ícone, arrastar para fora,
//! Lixeira e a marca de "veio da internet".

use base64::Engine as _;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Mutex, OnceLock};
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, SIZE};
use windows::Win32::Graphics::Gdi::{
    DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IDataObject, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK};
use windows::Win32::UI::Controls::{IImageList, ILD_TRANSPARENT};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};

/// Uma imagem pronta para a tela: (é miniatura do conteúdo?, `data:` PNG).
type Reply = Box<dyn FnOnce(Option<(bool, String)>) + Send>;

struct Job {
    path: PathBuf,
    size: i32,
    reply: Reply,
}

/// Pede a miniatura (foto, vídeo, PDF) ou o ícone do Windows. Responde de outra linha de execução.
pub fn thumb(path: PathBuf, size: i32, reply: Reply) {
    static Q: OnceLock<Mutex<Sender<Job>>> = OnceLock::new();
    let q = Q.get_or_init(|| {
        let (tx, rx) = channel::<Job>();
        let rx = std::sync::Arc::new(Mutex::new(rx));
        // Duas filas: um vídeo lento não segura os ícones do resto da lista.
        for _ in 0..2 {
            let rx = rx.clone();
            std::thread::spawn(move || {
                unsafe {
                    let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                }
                loop {
                    let Ok(job) = rx.lock().map_err(|_| ()).and_then(|r| r.recv().map_err(|_| ())) else { break };
                    (job.reply)(render(&job.path, job.size.clamp(16, 512)));
                }
            });
        }
        Mutex::new(tx)
    });
    if let Ok(q) = q.lock() {
        let _ = q.send(Job { path, size, reply });
    }
}

fn render(path: &Path, size: i32) -> Option<(bool, String)> {
    // Caminho de rede pode travar por muito tempo e entrega a conta do Windows ao servidor.
    let local = !path.to_string_lossy().starts_with("\\\\");
    if local && path.exists() {
        let item: Option<IShellItemImageFactory> = unsafe { SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None) }.ok();
        if let Some(f) = item {
            for (flags, content) in [(SIIGBF_THUMBNAILONLY, true), (SIIGBF_ICONONLY, false)] {
                let want = if content { size } else { size.min(96) };
                if let Ok(bmp) = unsafe { f.GetImage(SIZE { cx: want, cy: want }, flags) } {
                    let png = png_of(bmp);
                    unsafe {
                        let _ = DeleteObject(bmp.into());
                    }
                    if let Some(p) = png {
                        return Some((content, p));
                    }
                }
            }
        }
    }
    icon_of_ext(path).map(|p| (false, p))
}

/// Ícone do tipo, sem precisar do arquivo (baixando, apagado ou dentro de um torrent).
fn icon_of_ext(path: &Path) -> Option<String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let fake = HSTRING::from(if ext.is_empty() { "arquivo".to_string() } else { format!("arquivo.{ext}") });
    unsafe {
        let mut info = SHFILEINFOW::default();
        SHGetFileInfoW(&fake, FILE_ATTRIBUTE_NORMAL, Some(&mut info), size_of::<SHFILEINFOW>() as u32, SHGFI_SYSICONINDEX | SHGFI_USEFILEATTRIBUTES);
        let list: IImageList = SHGetImageList(SHIL_EXTRALARGE as i32).ok()?;
        let icon = HICON(list.GetIcon(info.iIcon, ILD_TRANSPARENT.0).ok()?.0);
        let mut parts = ICONINFO::default();
        let got = GetIconInfo(icon, &mut parts);
        let _ = DestroyIcon(icon);
        got.ok()?;
        let png = png_of(parts.hbmColor);
        let _ = DeleteObject(parts.hbmColor.into());
        let _ = DeleteObject(parts.hbmMask.into());
        png
    }
}

fn png_of(bmp: HBITMAP) -> Option<String> {
    let (w, h, mut px) = unsafe {
        let mut b = BITMAP::default();
        if GetObjectW(bmp.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut c_void)) == 0 {
            return None;
        }
        let (w, h) = (b.bmWidth, b.bmHeight.abs());
        if w <= 0 || h <= 0 || w > 2048 || h > 2048 {
            return None;
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let dc = GetDC(None);
        let n = GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut c_void), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if n == 0 {
            return None;
        }
        (w as u32, h as u32, px)
    };
    straight(&mut px);
    let mut out = vec![];
    {
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.set_compression(png::Compression::Fast);
        e.write_header().ok()?.write_image_data(&px).ok()?;
    }
    Some(format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(out)))
}

/// BGRA pré-multiplicado (como o Windows entrega) → RGBA normal. Sem canal alfa = opaco.
fn straight(px: &mut [u8]) {
    let opaque = px.chunks_exact(4).all(|p| p[3] == 0);
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
        if opaque {
            p[3] = 255;
        } else if p[3] != 0 && p[3] != 255 {
            let a = p[3] as u32;
            for c in &mut p[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}

struct Pidls(Vec<*const ITEMIDLIST>);
impl Drop for Pidls {
    fn drop(&mut self) {
        for p in &self.0 {
            unsafe { CoTaskMemFree(Some(*p as *const c_void)) };
        }
    }
}

/// Os arquivos do jeito que o Explorer os entrega aos outros programas.
fn data_of(paths: &[PathBuf]) -> Option<IDataObject> {
    let mut ids = Pidls(vec![]);
    for p in paths.iter().filter(|p| p.exists()) {
        let mut id = std::ptr::null_mut();
        if unsafe { SHParseDisplayName(&HSTRING::from(p.as_os_str()), None, &mut id, 0, None) }.is_ok() && !id.is_null() {
            ids.0.push(id);
        }
    }
    if ids.0.is_empty() {
        return None;
    }
    unsafe { SHCreateShellItemArrayFromIDLists(&ids.0).and_then(|a| a.BindToHandler(None, &BHID_DataObject)) }.ok()
}

/// Copia os arquivos: Ctrl+V cola em sites, conversas e pastas. Chame do laço principal.
pub fn copy(paths: &[PathBuf]) -> bool {
    use windows::Win32::System::Ole::{OleFlushClipboard, OleSetClipboard};
    data_of(paths).is_some_and(|d| unsafe { OleSetClipboard(&d).and_then(|_| OleFlushClipboard()) }.is_ok())
}

/// Entrega os arquivos ao arrasto do Windows: valem em sites, pastas e outros programas.
/// Bloqueia até soltar; chame do laço principal, com o botão ainda apertado. `true` = alguém recebeu.
pub fn drag(hwnd: HWND, paths: &[PathBuf]) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    let Some(data) = data_of(paths) else { return false };
    if unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } >= 0 {
        return false;
    }
    // Só cópia ou atalho: soltar numa pasta nunca tira o arquivo da lista de downloads.
    unsafe { SHDoDragDrop(Some(hwnd), &data, None, DROPEFFECT_COPY | DROPEFFECT_LINK) }.is_ok_and(|e| e.0 != 0)
}

/// Manda para a Lixeira. Se não couber lá, é o Windows que pergunta antes de apagar de vez.
pub fn recycle(paths: &[PathBuf]) -> Result<(), String> {
    let paths = paths.to_vec();
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let run = || -> windows::core::Result<bool> {
            let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            op.SetOperationFlags(FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_NOERRORUI | FOF_SILENT)?;
            for p in &paths {
                let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(p.as_os_str()), None)?;
                op.DeleteItem(&item, None)?;
            }
            op.PerformOperations()?;
            Ok(op.GetAnyOperationsAborted()?.as_bool())
        };
        let r = run();
        CoUninitialize();
        match r {
            Ok(false) => Ok(()),
            Ok(true) => Err("a operação foi interrompida".to_string()),
            Err(e) => Err(e.message().to_string()),
        }
    })
    .join()
    .unwrap_or_else(|_| Err("falha ao falar com a Lixeira".into()))
}

/// O mesmo aviso que o navegador deixa em tudo que baixa: o Windows confere antes de executar.
pub fn mark_web(path: &Path, url: &str) {
    if !path.is_file() {
        return;
    }
    let host: String = url.chars().filter(|c| !c.is_control()).take(2000).collect();
    let mut ads = path.as_os_str().to_os_string();
    ads.push(":Zone.Identifier");
    let _ = std::fs::write(ads, format!("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl={host}\r\n"));
}

/// Segura a suspensão do Windows enquanto algo baixa. A tela pode apagar normalmente.
/// Vale para a linha de execução que chamou: use sempre a principal.
pub fn keep_awake(on: bool) {
    use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
    unsafe {
        SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
    }
}

/// Abre com o programa que a pessoa escolher.
pub fn open_with(hwnd: HWND, path: &Path) {
    let file = HSTRING::from(path.as_os_str());
    let info = OPENASINFO { pcszFile: PCWSTR(file.as_ptr()), pcszClass: PCWSTR::null(), oaifInFlags: OAIF_EXEC | OAIF_ALLOW_REGISTRATION };
    unsafe {
        let _ = SHOpenWithDialog(Some(hwnd), &info);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("solas-fx-{}-{name}", std::process::id()))
    }

    #[test]
    fn cor_volta_ao_normal() {
        let mut px = vec![0, 0, 128, 128, 10, 20, 30, 255, 9, 9, 9, 0];
        straight(&mut px);
        assert_eq!(px, [255, 0, 0, 128, 30, 20, 10, 255, 9, 9, 9, 0]);
        let mut sem_alfa = vec![1, 2, 3, 0];
        straight(&mut sem_alfa);
        assert_eq!(sem_alfa, [3, 2, 1, 255]);
    }

    #[test]
    fn miniatura_de_foto_e_icone_do_resto() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let foto = temp("foto.png");
        let mut e = png::Encoder::new(std::fs::File::create(&foto).unwrap(), 64, 64);
        e.set_color(png::ColorType::Rgb);
        e.write_header().unwrap().write_image_data(&[200u8; 64 * 64 * 3]).unwrap();
        let (content, url) = render(&foto, 96).expect("foto");
        assert!(content && url.starts_with("data:image/png;base64,"));
        // Sem o arquivo, sobra o ícone do tipo.
        std::fs::remove_file(&foto).unwrap();
        let (content, url) = render(&foto, 96).expect("ícone");
        assert!(!content && url.len() > 200);
        assert!(render(Path::new("\\\\servidor\\pasta\\x.pdf"), 96).is_some_and(|(c, _)| !c));
    }

    #[test]
    fn marca_da_internet() {
        let f = temp("setup.exe");
        std::fs::write(&f, "x").unwrap();
        mark_web(&f, "https://exemplo.com/a\r\nZoneId=0");
        let z = std::fs::read_to_string(format!("{}:Zone.Identifier", f.display())).unwrap();
        assert!(z.contains("ZoneId=3") && !z.contains("\nZoneId=0"));
        std::fs::remove_file(f).unwrap();
    }
}

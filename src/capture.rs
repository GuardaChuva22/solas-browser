//! Captura de tela do Windows inteiro: congela a área de trabalho virtual
//! (todos os monitores) num buffer RGBA e finaliza o resultado
//! (área de transferência + arquivo).

use std::sync::Mutex;
use windows::Win32::Graphics::Gdi::*;

/// Quadros trocados com a WebView da captura via protocolo `solas://`.
#[derive(Default)]
pub struct Store {
    /// quadro congelado (RGBA cru), servido uma vez em `__cap/frame`
    pub frame: Mutex<Option<Vec<u8>>>,
    /// último PNG finalizado, servido em `__cap/last.png` (miniatura do card)
    pub last: Mutex<Option<Vec<u8>>>,
}

pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub rgba: Vec<u8>,
}

/// Copia a tela inteira (todos os monitores) em pixels físicos.
pub fn grab() -> Option<Frame> {
    let (x, y, w, h) = crate::system::virtual_screen();
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // de cima para baixo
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
        let ok = BitBlt(mem, 0, 0, w, h, Some(screen), x, y, SRCCOPY | CAPTUREBLT).is_ok();
        let _ = GdiFlush();
        let mut rgba = Vec::new();
        if ok && !bits.is_null() {
            let n = (w as usize) * (h as usize) * 4;
            let src = std::slice::from_raw_parts(bits as *const u8, n);
            rgba = src.to_vec();
            // BGRA → RGBA opaco
            for px in rgba.chunks_exact_mut(4) {
                px.swap(0, 2);
                px[3] = 255;
            }
        }
        SelectObject(mem, old);
        let _ = DeleteObject(dib.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        if rgba.is_empty() {
            return None;
        }
        Some(Frame { x, y, w, h, rgba })
    }
}

/// Recebe o PNG final da interface: copia, salva e devolve o caminho salvo.
pub fn finish(png: Vec<u8>, copy: bool, save: bool) -> (bool, Option<String>) {
    let mut copied = false;
    if copy {
        let dec = png::Decoder::new(std::io::Cursor::new(&png[..]));
        if let Ok(mut r) = dec.read_info() {
            let mut buf = vec![0; r.output_buffer_size().unwrap_or(0)];
            if let Ok(info) = r.next_frame(&mut buf) {
                let px = &buf[..info.buffer_size()];
                let rgba: Vec<u8> = match info.color_type {
                    png::ColorType::Rgba => px.to_vec(),
                    png::ColorType::Rgb => px.chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
                    _ => Vec::new(),
                };
                if !rgba.is_empty() && info.bit_depth == png::BitDepth::Eight {
                    copied = crate::system::copy_image(&png, &rgba, info.width, info.height);
                }
            }
        }
    }
    let mut path = None;
    if save {
        let dir = crate::system::pictures_dir().join("Solas");
        let _ = std::fs::create_dir_all(&dir);
        let p = crate::system::free_name(&dir, &format!("Solas {}", crate::system::stamp()), "png");
        if std::fs::write(&p, &png).is_ok() {
            path = Some(p.to_string_lossy().into_owned());
        }
    }
    (copied, path)
}

//! Lê o que há dentro de um arquivo sem gastar tokens: texto puro, Office, PDF e imagens (leitor de texto do próprio Windows).

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use windows::core::HSTRING;
use windows::Data::Pdf::PdfDocument;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapInterpolationMode, BitmapPixelFormat, BitmapTransform, ColorManagementMode, ExifOrientationMode, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::{DataWriter, IRandomAccessStream, InMemoryRandomAccessStream};
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

const LIMIT: usize = 400_000;
const PAGES: u32 = 40;

pub(super) fn text(p: &Path) -> String {
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let t = match ext.as_str() {
        "pdf" | "png" | "jpg" | "jpeg" | "jfif" | "webp" | "bmp" | "gif" | "avif" => {
            let Ok(data) = std::fs::read(p) else { return String::new() };
            // O leitor do Windows exige uma linha própria; se um arquivo ruim a derrubar, só ela cai.
            std::thread::spawn(move || { let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }; (if ext == "pdf" { pdf(&data) } else { image(&data) }).unwrap_or_default() }).join().unwrap_or_default()
        }
        "docx" | "pptx" | "xlsx" | "odt" | "ods" | "odp" => office(p, &ext),
        "html" | "htm" => std::fs::read(p).map(|b| html_text(&String::from_utf8_lossy(&b))).unwrap_or_default(),
        _ => {
            let mut b = Vec::new();
            let _ = std::fs::File::open(p).and_then(|f| f.take(LIMIT as u64).read_to_end(&mut b));
            // Byte zero no começo = arquivo binário.
            if b.iter().take(4096).any(|c| *c == 0) { String::new() } else { String::from_utf8_lossy(&b).into_owned() }
        }
    };
    t.chars().take(LIMIT).collect()
}

fn stream(data: &[u8]) -> windows::core::Result<InMemoryRandomAccessStream> {
    let s = InMemoryRandomAccessStream::new()?;
    let w = DataWriter::CreateDataWriter(&s.GetOutputStreamAt(0)?)?;
    w.WriteBytes(data)?;
    w.StoreAsync()?.join()?;
    w.FlushAsync()?.join()?;
    s.Seek(0)?;
    Ok(s)
}

fn engine() -> windows::core::Result<OcrEngine> {
    use windows::Globalization::Language;
    ["pt-BR", "pt-PT"].iter().find_map(|l| OcrEngine::TryCreateFromLanguage(&Language::CreateLanguage(&HSTRING::from(*l)).ok()?).ok()).map_or_else(OcrEngine::TryCreateFromUserProfileLanguages, Ok)
}

fn ocr(s: &IRandomAccessStream) -> windows::core::Result<String> {
    let dec = BitmapDecoder::CreateAsync(s)?.join()?;
    let (w, h) = (dec.PixelWidth()?, dec.PixelHeight()?);
    // Letra de tela é miúda para o leitor: ampliada, ele erra bem menos; o motor recusa imagem acima do limite dele.
    let max = OcrEngine::MaxImageDimension()? as f64;
    let side = w.max(h).max(1) as f64;
    let k = (4600.0 / side).clamp(1.0, 2.5).min(max / side);
    let t = BitmapTransform::new()?;
    t.SetScaledWidth(((w as f64 * k) as u32).max(1))?;
    t.SetScaledHeight(((h as f64 * k) as u32).max(1))?;
    t.SetInterpolationMode(BitmapInterpolationMode::Cubic)?;
    let bmp: SoftwareBitmap = dec.GetSoftwareBitmapTransformedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied, &t, ExifOrientationMode::RespectExifOrientation, ColorManagementMode::DoNotColorManage)?.join()?;
    let r = engine()?.RecognizeAsync(&bmp)?.join()?;
    Ok(r.Lines()?.into_iter().filter_map(|l| l.Text().ok()).map(|t| t.to_string_lossy()).collect::<Vec<_>>().join("\n"))
}

fn image(data: &[u8]) -> windows::core::Result<String> {
    let s: IRandomAccessStream = windows::core::Interface::cast(&stream(data)?)?;
    let look = colors(&s).unwrap_or_default();
    let words = s.Seek(0).and_then(|_| ocr(&s)).unwrap_or_default();
    Ok([look, if words.trim().is_empty() { String::new() } else { format!("Texto na imagem:\n{words}") }].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join("\n"))
}

/// "aquele print azul" precisa achar o print azul.
fn colors(s: &IRandomAccessStream) -> windows::core::Result<String> {
    const N: u32 = 48;
    let dec = BitmapDecoder::CreateAsync(s)?.join()?;
    let t = BitmapTransform::new()?;
    t.SetScaledWidth(N)?;
    t.SetScaledHeight(N)?;
    t.SetInterpolationMode(BitmapInterpolationMode::Fant)?;
    let px = dec.GetPixelDataTransformedAsync(BitmapPixelFormat::Rgba8, BitmapAlphaMode::Straight, &t, ExifOrientationMode::IgnoreExifOrientation, ColorManagementMode::DoNotColorManage)?.join()?.DetachPixelData()?;
    Ok(describe_colors(px.as_slice()))
}

pub(super) fn describe_colors(rgba: &[u8]) -> String {
    let mut n: HashMap<&str, usize> = HashMap::new();
    let (mut dark, mut total) = (0usize, 0usize);
    for p in rgba.chunks_exact(4).filter(|p| p[3] > 40) {
        let (r, g, b) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        let (max, min) = (r.max(g).max(b), r.min(g).min(b));
        let (l, c) = ((max + min) / 2.0, max - min);
        total += 1;
        dark += usize::from(0.21 * r + 0.72 * g + 0.07 * b < 0.4);
        let hue = if c < 0.001 { 0.0 } else if max == r { 60.0 * (((g - b) / c).rem_euclid(6.0)) } else if max == g { 60.0 * ((b - r) / c + 2.0) } else { 60.0 * ((r - g) / c + 4.0) };
        let name = if c < 0.12 { if l < 0.18 { "preto" } else if l > 0.85 { "branco" } else { "cinza" } } else {
            match hue as u32 { 0..=14 | 345..=360 => if l > 0.75 { "rosa" } else { "vermelho" }, 15..=40 => if l < 0.4 { "marrom" } else { "laranja" }, 41..=68 => "amarelo", 69..=165 => "verde", 166..=192 => "ciano", 193..=250 => "azul", 251..=290 => "roxo", _ => "rosa" }
        };
        *n.entry(name).or_default() += 1;
    }
    if total == 0 { return String::new(); }
    let mut l: Vec<(&str, usize)> = n.into_iter().filter(|(k, c)| c * 100 / total >= if matches!(*k, "preto" | "branco" | "cinza") { 12 } else { 5 }).collect();
    l.sort_by_key(|x| (std::cmp::Reverse(x.1), x.0));
    format!("Cores: {}. Fundo {}.", l.iter().take(4).map(|x| x.0).collect::<Vec<_>>().join(", "), if dark * 2 > total { "escuro" } else { "claro" })
}

/// O Windows desenha cada página e lê o que está nela: serve também para PDF escaneado.
fn pdf(data: &[u8]) -> windows::core::Result<String> {
    let doc = PdfDocument::LoadFromStreamAsync(&stream(data)?)?.join()?;
    let mut out = String::new();
    for i in 0..doc.PageCount()?.min(PAGES) {
        let page = || -> windows::core::Result<String> {
            let p = doc.GetPage(i)?;
            let s = InMemoryRandomAccessStream::new()?;
            let o = windows::Data::Pdf::PdfPageRenderOptions::new()?;
            o.SetDestinationWidth(1800)?;
            p.RenderWithOptionsToStreamAsync(&s, &o)?.join()?;
            s.Seek(0)?;
            ocr(&windows::core::Interface::cast(&s)?)
        };
        if let Ok(t) = page() { if !t.trim().is_empty() { out.push_str(&t); out.push_str("\n\n"); } }
    }
    Ok(out)
}

/// Arquivos do Office são um ZIP com XML dentro.
fn office(p: &Path, ext: &str) -> String {
    let Ok(data) = std::fs::read(p) else { return String::new() };
    let wanted = |n: &str| match ext { "docx" => n == "word/document.xml", "pptx" => n.starts_with("ppt/slides/slide"), "xlsx" => n == "xl/sharedStrings.xml" || n.starts_with("xl/worksheets/sheet"), _ => n == "content.xml" };
    let mut parts = unzip(&data, &wanted).unwrap_or_default();
    parts.sort_by(|a, b| (a.0.len(), &a.0).cmp(&(b.0.len(), &b.0)));
    if ext == "xlsx" { return sheets(parts); }
    parts.iter().map(|(_, x)| {
        let x = ["</w:p>", "</a:p>", "</text:p>", "</text:h>", "<w:br/>", "</table:table-row>"].iter().fold(x.clone(), |x, t| x.replace(t, &format!("{t}\n")));
        tags_out(&x.replace("</w:tc>", " | ").replace("<w:tab/>", " "))
    }).collect::<Vec<_>>().join("\n\n")
}

fn sheets(parts: Vec<(String, String)>) -> String {
    let words: Vec<String> = parts.iter().filter(|p| p.0.ends_with("sharedStrings.xml")).flat_map(|p| p.1.split("</si>").map(|s| tags_out(s).trim().to_string()).collect::<Vec<_>>()).collect();
    parts.iter().filter(|p| !p.0.ends_with("sharedStrings.xml")).map(|(_, x)| x.split("</row>").map(|r| r.split("<c ").skip(1).filter_map(|c| {
        let v = c.split("<v>").nth(1).and_then(|v| v.split("</v>").next()).map(String::from).or_else(|| c.contains("<is>").then(|| tags_out(&format!("<c {c}"))))?;
        Some(if c.split('>').next().unwrap_or("").contains("t=\"s\"") { v.parse::<usize>().ok().and_then(|i| words.get(i).cloned()).unwrap_or_default() } else { v })
    }).collect::<Vec<_>>().join(", ")).filter(|r| !r.is_empty()).collect::<Vec<_>>().join("\n")).collect::<Vec<_>>().join("\n\n")
}

fn unzip(d: &[u8], wanted: &dyn Fn(&str) -> bool) -> Option<Vec<(String, String)>> {
    let u16at = |i: usize| Some(u16::from_le_bytes(d.get(i..i + 2)?.try_into().ok()?) as usize);
    let u32at = |i: usize| Some(u32::from_le_bytes(d.get(i..i + 4)?.try_into().ok()?) as usize);
    let end = (d.len().saturating_sub(66_000)..d.len().saturating_sub(21)).rev().find(|i| d[*i..].starts_with(b"PK\x05\x06"))?;
    let (count, mut at) = (u16at(end + 10)?, u32at(end + 16)?);
    let mut out = Vec::new();
    for _ in 0..count {
        if !d.get(at..)?.starts_with(b"PK\x01\x02") { break; }
        let (method, size, nl, xl, cl, off) = (u16at(at + 10)?, u32at(at + 20)?, u16at(at + 28)?, u16at(at + 30)?, u16at(at + 32)?, u32at(at + 42)?);
        let name = String::from_utf8_lossy(d.get(at + 46..at + 46 + nl)?).into_owned();
        at += 46 + nl + xl + cl;
        if !wanted(&name) { continue; }
        let start = off + 30 + u16at(off + 26)? + u16at(off + 28)?;
        let raw = d.get(start..start.checked_add(size)?)?;
        let mut s = Vec::new();
        // Limite na saída: um arquivo malicioso de poucos KB pode virar gigabytes.
        if method == 8 { let _ = flate2::read::DeflateDecoder::new(raw).take(24 << 20).read_to_end(&mut s); } else { s.extend_from_slice(raw); }
        out.push((name, String::from_utf8_lossy(&s).into_owned()));
    }
    Some(out)
}

fn unescape(s: &str) -> String {
    s.replace("&nbsp;", " ").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&apos;", "'").replace("&amp;", "&")
}

fn tags_out(x: &str) -> String {
    let mut out = String::with_capacity(x.len() / 2);
    let mut inside = false;
    for c in x.chars() { match c { '<' => inside = true, '>' if inside => inside = false, _ if !inside => out.push(c), _ => {} } }
    unescape(&out)
}

pub(super) fn html_text(h: &str) -> String {
    let low = h.to_ascii_lowercase();
    let mut s = String::with_capacity(h.len());
    let mut at = 0;
    // Código e estilo não são texto da página.
    while let Some((i, end)) = ["script", "style", "svg", "head"].iter().filter_map(|t| low[at..].find(&format!("<{t}")).filter(|i| !low.as_bytes().get(at + i + t.len() + 1).is_some_and(u8::is_ascii_alphanumeric)).map(|i| (at + i, format!("</{t}>")))).min_by_key(|x| x.0) {
        s.push_str(&h[at..i]);
        at = low[i..].find(&end).map_or(h.len(), |e| i + e + end.len());
    }
    s.push_str(&h[at..]);
    let s = ["</p>", "</div>", "</li>", "</h1>", "</h2>", "</h3>", "</h4>", "</tr>", "<br>", "<br/>", "<br />", "</section>", "</button>"].iter().fold(s, |s, t| s.replace(t, &format!("{t}\n")));
    let t = tags_out(&s.replace("</td>", " ").replace("</th>", " "));
    t.lines().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

use super::*;
use base64::engine::general_purpose::STANDARD;

fn decode(data: &str) -> Option<(usize, usize, Vec<u8>)> {
    let raw = STANDARD.decode(data).ok()?;
    let mut decoder = png::Decoder::new(std::io::Cursor::new(raw))
        .read_info()
        .ok()?;
    let size = decoder.output_buffer_size()?;
    if size > 40_000_000 {
        return None;
    }
    let mut buf = vec![0; size];
    let info = decoder.next_frame(&mut buf).ok()?;
    if info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    let rgb = match info.color_type {
        png::ColorType::Rgb => buf,
        png::ColorType::Rgba => buf
            .chunks_exact(4)
            .flat_map(|p| p[..3].iter().copied())
            .collect(),
        _ => return None,
    };
    Some((info.width as usize, info.height as usize, rgb))
}
fn encode(w: usize, h: usize, rgb: &[u8]) -> Option<String> {
    let mut buf = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut out = enc.write_header().ok()?;
        out.write_image_data(rgb).ok()?;
    }
    Some(STANDARD.encode(buf))
}
pub(super) fn compare(before: &str, after: &str) -> Reply {
    let err = "PNG inválido ou imagem grande demais.";
    let (w, h, a) = decode(before).ok_or(err)?;
    let (x, y, b) = decode(after).ok_or(err)?;
    if (w, h) != (x, y) {
        return Err("Tamanho mudou. Faça uma nova captura inicial.".into());
    }
    let stride = w.div_ceil(640).max(h.div_ceil(720));
    let cols = w.div_ceil(stride);
    let rows = h.div_ceil(stride);
    let mut pixels = vec![0; cols * rows * 9];
    let mut changed = 0;
    for i in 0..w * h {
        let old = &a[i * 3..i * 3 + 3];
        let new = &b[i * 3..i * 3 + 3];
        let pos = ((i / w / stride) * cols * 3 + (i % w) / stride) * 3;
        if (i / w) % stride == 0 && (i % w) % stride == 0 {
            pixels[pos..pos + 3].copy_from_slice(old);
            pixels[pos + cols * 3..pos + cols * 3 + 3].copy_from_slice(new);
        }
        if old != new {
            changed += 1;
            pixels[pos + cols * 6..pos + cols * 6 + 3].copy_from_slice(&[255, 72, 99]);
        }
    }
    Ok(
        json!({"png":encode(cols*3,rows,&pixels).ok_or(err)?,"order":["before","after","diff"],
        "width":w,"height":h,"changedPixels":changed,"percent":100.*changed as f64/(w*h) as f64}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_diff() {
        let a = encode(2, 1, &[0; 6]).unwrap();
        let b = encode(2, 1, &[0, 0, 0, 1, 2, 3]).unwrap();
        assert_eq!(compare(&a, &a).unwrap()["changedPixels"], 0);
        assert_eq!(compare(&a, &b).unwrap()["percent"], 50.);
        assert!(compare(&a, "oops").is_err());
    }
}

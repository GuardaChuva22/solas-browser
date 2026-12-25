//! Ações do Solas sobre a página aberta: menu do botão direito, miniatura da aba, texto para a IA e modo leitura.

use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{Interface, Result, BOOL, HSTRING, PWSTR};
use windows::Win32::System::Com::STREAM_SEEK_SET;
use windows::Win32::UI::Shell::SHCreateMemStream;

const READER_JS: &str = include_str!("reader.js");
const PAGE_JS: &str = include_str!("doc_page.js");

fn text(f: impl FnOnce(&mut PWSTR) -> Result<()>) -> String {
    let mut p = PWSTR::null();
    if f(&mut p).is_ok() { take_pwstr(p) } else { String::new() }
}

fn flag(f: impl FnOnce(*mut BOOL) -> Result<()>) -> bool {
    let mut b = BOOL::default();
    f(&mut b).is_ok() && b.as_bool()
}

pub fn web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Rótulo de menu numa linha só; `&` viraria tecla de acesso.
fn short(s: &str, max: usize) -> String {
    let one = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = one.chars().take(max).collect();
    format!("{}{}", cut.trim_end(), if one.chars().count() > max { "…" } else { "" }).replace('&', "&&")
}

type Act = Rc<dyn Fn(&'static str, Value)>;

struct Menu {
    env: ICoreWebView2Environment9,
    act: Act,
}

impl Menu {
    unsafe fn item(&self, label: &str, act: &'static str, v: Value) -> Result<ICoreWebView2ContextMenuItem> {
        let it = self.env.CreateContextMenuItem(&HSTRING::from(label), None, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND)?;
        let (f, v) = (self.act.clone(), RefCell::new(Some(v)));
        let mut tok = 0i64;
        it.add_CustomItemSelected(&CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
            if let Some(v) = v.borrow_mut().take() { f(act, v); }
            Ok(())
        })), &mut tok)?;
        Ok(it)
    }

    unsafe fn line(&self) -> Result<ICoreWebView2ContextMenuItem> {
        self.env.CreateContextMenuItem(&HSTRING::new(), None, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SEPARATOR)
    }

    unsafe fn sub(&self, label: &str, items: Vec<ICoreWebView2ContextMenuItem>) -> Result<ICoreWebView2ContextMenuItem> {
        let it = self.env.CreateContextMenuItem(&HSTRING::from(label), None, COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_SUBMENU)?;
        let kids = it.Children()?;
        for (i, k) in items.iter().enumerate() { kids.InsertValueAtIndex(i as u32, k)?; }
        Ok(it)
    }
}

/// Junta as ações do Solas ao menu do próprio navegador, antes de "Inspecionar".
pub unsafe fn hook_menu(core: &ICoreWebView2, env: &ICoreWebView2Environment, act: impl Fn(&'static str, Value) + 'static) -> Result<()> {
    let m = Menu { env: env.cast()?, act: Rc::new(act) };
    let mut tok = 0i64;
    core.cast::<ICoreWebView2_11>()?.add_ContextMenuRequested(&ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
        if let Some(a) = args {
            let r = fill(&m, &a);
            if cfg!(debug_assertions) { if let Err(e) = r { eprintln!("menu da página: {e}"); } }
        }
        Ok(())
    })), &mut tok)
}

unsafe fn fill(m: &Menu, args: &ICoreWebView2ContextMenuRequestedEventArgs) -> Result<()> {
    let target = args.ContextMenuTarget()?;
    if flag(|p| target.IsEditable(p)) { return Ok(()); }
    let page = text(|p| target.PageUri(p));
    if !web(&page) { return Ok(()); }
    let link = if flag(|p| target.HasLinkUri(p)) { text(|p| target.LinkUri(p)) } else { String::new() };
    let sel = if flag(|p| target.HasSelection(p)) { text(|p| target.SelectionText(p)) } else { String::new() };
    let sel = sel.trim().chars().take(20_000).collect::<String>();
    let mut kind = COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND::default();
    let _ = target.Kind(&mut kind);

    let mut add = Vec::new();
    if web(&link) {
        let name = if flag(|p| target.HasLinkText(p)) { text(|p| target.LinkText(p)) } else { String::new() };
        let v = json!({"url": link, "title": name.trim()});
        add.push(m.item("Abrir link na tela dividida", "split", v.clone())?);
        add.push(m.item("Ler o link depois", "later", v)?);
    }
    if !sel.is_empty() {
        let v = |how: &str| json!({"how": how, "text": sel});
        add.push(m.item(&format!("Pesquisar “{}”", short(&sel, 28)), "search", json!({"text": sel.chars().take(400).collect::<String>()}))?);
        add.push(m.sub("Perguntar à IA sobre a seleção", vec![
            m.item("Perguntar…", "ask", v(""))?,
            m.line()?,
            m.item("Explicar", "ask", v("explain"))?,
            m.item("Resumir", "ask", v("summary"))?,
            m.item("Traduzir para português", "ask", v("translate"))?,
            m.item("Revisar o texto", "ask", v("review"))?,
        ])?);
    } else if link.is_empty() && kind == COREWEBVIEW2_CONTEXT_MENU_TARGET_KIND_PAGE {
        let v = |how: &str| json!({"page": true, "how": how});
        add.push(m.sub("Perguntar à IA sobre a página", vec![
            m.item("Perguntar…", "ask", v(""))?,
            m.line()?,
            m.item("Resumir", "ask", v("summary"))?,
            m.item("Pontos importantes", "ask", v("points"))?,
        ])?);
        add.push(m.item("Modo leitura", "reader", Value::Null)?);
        add.push(m.item("Ler depois", "later", Value::Null)?);
        add.push(m.item("Dividir a tela…", "split", Value::Null)?);
    }
    if add.is_empty() { return Ok(()); }

    let items = args.MenuItems()?;
    let mut n = 0u32;
    items.Count(&mut n)?;
    let at = (0..n).find(|i| items.GetValueAtIndex(*i).is_ok_and(|it| text(|p| it.Name(p)) == "inspectElement"));
    let mut i = match at {
        Some(i) => i,
        None => { items.InsertValueAtIndex(n, &m.line()?)?; n + 1 }
    };
    for it in &add { items.InsertValueAtIndex(i, it)?; i += 1; }
    if at.is_some() { items.InsertValueAtIndex(i, &m.line()?)?; }
    Ok(())
}

/// Foto da aba (JPEG em base64). Só funciona com a página na tela.
pub unsafe fn thumb(core: &ICoreWebView2, done: impl FnOnce(String) + 'static) -> Result<()> {
    let stream = SHCreateMemStream(None).ok_or_else(windows::core::Error::from_thread)?;
    let s = stream.clone();
    core.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG, &stream, &CapturePreviewCompletedHandler::create(Box::new(move |r| {
        r?;
        s.Seek(0, STREAM_SEEK_SET, None)?;
        let (mut out, mut buf) = (Vec::new(), vec![0u8; 64 * 1024]);
        loop {
            let mut got = 0u32;
            let hr = s.Read(buf.as_mut_ptr() as *mut _, buf.len() as u32, Some(&mut got));
            if hr.is_err() || got == 0 || out.len() > 24 << 20 { break; }
            out.extend_from_slice(&buf[..got as usize]);
        }
        if !out.is_empty() {
            use base64::Engine;
            done(base64::engine::general_purpose::STANDARD.encode(out));
        }
        Ok(())
    })))
}

/// Texto da página em Markdown (`{title,url,body,login}`).
pub unsafe fn read(core: &ICoreWebView2, done: impl FnOnce(Value) + 'static) {
    run(core, PAGE_JS, done);
}

/// Modo leitura: `check` só diz se a página parece um artigo; `toggle` abre ou fecha.
pub unsafe fn reader(core: &ICoreWebView2, mode: &str, cfg: &Value, done: impl FnOnce(Value) + 'static) {
    run(core, &format!("{}({}, {})", READER_JS.trim().trim_end_matches(';'), json!(mode), if cfg.is_object() { cfg.clone() } else { json!({}) }), done);
}

unsafe fn run(core: &ICoreWebView2, js: &str, done: impl FnOnce(Value) + 'static) {
    let _ = core.ExecuteScript(&HSTRING::from(js), &ExecuteScriptCompletedHandler::create(Box::new(move |r, out| {
        done(if r.is_ok() { serde_json::from_str(&out).unwrap_or(Value::Null) } else { Value::Null });
        Ok(())
    })));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_labels_stay_on_one_line() {
        assert_eq!(short("a  b\n c", 20), "a b c");
        assert_eq!(short("Tom & Jerry", 20), "Tom && Jerry");
        assert_eq!(short(&"á".repeat(40), 5), "ááááá…");
    }

    #[test]
    fn only_web_pages_get_the_menu() {
        assert!(web("https://a.b") && web("http://localhost:3000"));
        assert!(!web("chrome-extension://x") && !web("file:///c:/a") && !web(""));
    }
}

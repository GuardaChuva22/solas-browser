//! Dados e permissões dos sites: painel do site, limpeza por período e sugestões de busca.

use base64::Engine;
use serde_json::{json, Value};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{Interface, HSTRING, PWSTR};
use windows::Win32::Security::Cryptography::{
    CertCreateCertificateContext, CertFreeCertificateContext, CertGetNameStringW, CERT_NAME_ISSUER_FLAG,
    CERT_NAME_SIMPLE_DISPLAY_TYPE, X509_ASN_ENCODING,
};

fn text(f: impl FnOnce(&mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut p = PWSTR::null();
    match f(&mut p) {
        Ok(()) => take_pwstr(p),
        Err(_) => String::new(),
    }
}

pub fn origin(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    matches!(u.scheme(), "http" | "https").then(|| u.origin().ascii_serialization())
}

unsafe fn profile(core: &ICoreWebView2) -> windows::core::Result<ICoreWebView2Profile> {
    core.cast::<ICoreWebView2_13>()?.Profile()
}

/// Nome, emissor e validade (ms) do certificado em DER.
fn certificate(der: &[u8]) -> Option<Value> {
    unsafe {
        let ctx = CertCreateCertificateContext(X509_ASN_ENCODING, der);
        if ctx.is_null() {
            return None;
        }
        let name = |flags: u32| {
            let mut buf = [0u16; 256];
            let n = CertGetNameStringW(ctx, CERT_NAME_SIMPLE_DISPLAY_TYPE, flags, None, Some(&mut buf)) as usize;
            String::from_utf16_lossy(&buf[..n.saturating_sub(1)])
        };
        let end = (*(*ctx).pCertInfo).NotAfter;
        let ticks = ((end.dwHighDateTime as i64) << 32) | end.dwLowDateTime as i64;
        let out = json!({ "name": name(0), "issuer": name(CERT_NAME_ISSUER_FLAG), "until": ticks / 10_000 - 11_644_473_600_000 });
        let _ = CertFreeCertificateContext(Some(ctx));
        Some(out)
    }
}

/// Manda para a interface, em partes, o que o painel do site mostra: permissões, cookies e certificado.
pub unsafe fn info(core: &ICoreWebView2, url: &str, post: impl Fn(Value) + Clone + 'static) -> windows::core::Result<()> {
    let Some(site) = origin(url) else { return Ok(()) };
    {
        let (post, site) = (post.clone(), site.clone());
        profile(core)?.cast::<ICoreWebView2Profile4>()?.GetNonDefaultPermissionSettings(
            &GetNonDefaultPermissionSettingsCompletedHandler::create(Box::new(move |_, list| {
                let mut perms = serde_json::Map::new();
                if let Some(list) = list {
                    let mut n = 0;
                    list.Count(&mut n)?;
                    for i in 0..n {
                        let p = list.GetValueAtIndex(i)?;
                        if origin(&text(|s| p.PermissionOrigin(s))).as_deref() != Some(site.as_str()) {
                            continue;
                        }
                        let (mut k, mut st) = (COREWEBVIEW2_PERMISSION_KIND::default(), COREWEBVIEW2_PERMISSION_STATE::default());
                        p.PermissionKind(&mut k)?;
                        p.PermissionState(&mut st)?;
                        perms.insert(k.0.to_string(), st.0.into());
                    }
                }
                post(json!({ "perms": perms }));
                Ok(())
            })),
        )?;
    }
    {
        let post = post.clone();
        core.cast::<ICoreWebView2_2>()?.CookieManager()?.GetCookies(
            &HSTRING::from(url),
            &GetCookiesCompletedHandler::create(Box::new(move |_, list| {
                let mut n = 0;
                if let Some(list) = list {
                    list.Count(&mut n)?;
                }
                post(json!({ "cookies": n }));
                Ok(())
            })),
        )?;
    }
    if site.starts_with("https:") {
        core.CallDevToolsProtocolMethod(
            windows::core::w!("Network.getCertificate"),
            &HSTRING::from(json!({ "origin": site }).to_string()),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_, out| {
                let v: Value = serde_json::from_str(&out).unwrap_or_default();
                let der = v["tableNames"][0].as_str().and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok());
                if let Some(c) = der.and_then(|d| certificate(&d)) {
                    post(json!({ "cert": c }));
                }
                Ok(())
            })),
        )?;
    }
    Ok(())
}

pub unsafe fn set_permission(core: &ICoreWebView2, url: &str, kind: i32, state: i32) -> windows::core::Result<()> {
    let Some(site) = origin(url) else { return Ok(()) };
    profile(core)?.cast::<ICoreWebView2Profile4>()?.SetPermissionState(
        COREWEBVIEW2_PERMISSION_KIND(kind),
        &HSTRING::from(site),
        COREWEBVIEW2_PERMISSION_STATE(state),
        &SetPermissionStateCompletedHandler::create(Box::new(|_| Ok(()))),
    )
}

/// Apaga cookies e dados guardados de um site e recarrega a página.
pub unsafe fn clear_site(core: &ICoreWebView2, url: &str) -> windows::core::Result<()> {
    let Some(site) = origin(url) else { return Ok(()) };
    let (c, params) = (core.clone(), json!({ "origin": site, "storageTypes": "all" }).to_string());
    let manager = core.cast::<ICoreWebView2_2>()?.CookieManager()?;
    let m = manager.clone();
    manager.GetCookies(
        &HSTRING::from(url),
        &GetCookiesCompletedHandler::create(Box::new(move |_, list| {
            if let Some(list) = list {
                let mut n = 0;
                list.Count(&mut n)?;
                for i in 0..n {
                    m.DeleteCookie(&list.GetValueAtIndex(i)?)?;
                }
            }
            let page = c.clone();
            c.CallDevToolsProtocolMethod(
                windows::core::w!("Storage.clearDataForOrigin"),
                &HSTRING::from(params),
                &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |_, _| page.Reload())),
            )
        })),
    )
}

/// Limpa cookies e/ou cache do perfil dos sites. `since` em segundos (0 = tudo).
pub unsafe fn clear(core: &ICoreWebView2, cookies: bool, cache: bool, since: f64, done: impl Fn(bool) + 'static) -> windows::core::Result<()> {
    let mut kinds = 0;
    if cookies {
        kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_SITE.0;
    }
    if cache {
        kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0;
    }
    let p = profile(core)?.cast::<ICoreWebView2Profile2>()?;
    let kinds = COREWEBVIEW2_BROWSING_DATA_KINDS(kinds);
    let handler = ClearBrowsingDataCompletedHandler::create(Box::new(move |r| {
        done(r.is_ok());
        Ok(())
    }));
    if since <= 0.0 {
        return p.ClearBrowsingData(kinds, &handler);
    }
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(since);
    p.ClearBrowsingDataInTimeRange(kinds, since, now + 1.0, &handler)
}

/// Sugestões do buscador escolhido (formato OpenSearch: `[busca, [sugestões]]`).
pub fn suggest(engine: &str, q: &str) -> Vec<String> {
    let (base, key) = match engine {
        "google" => ("https://suggestqueries.google.com/complete/search?client=chrome&hl=pt-BR&ie=utf-8&oe=utf-8", "q"),
        "duck" => ("https://duckduckgo.com/ac/?type=list", "q"),
        "brave" => ("https://search.brave.com/api/suggest", "q"),
        "bing" => ("https://api.bing.com/osjson.aspx", "query"),
        _ => return Vec::new(),
    };
    let Ok(mut u) = url::Url::parse(base) else { return Vec::new() };
    u.query_pairs_mut().append_pair(key, q);
    let body = ureq::get(u.as_str())
        .timeout(std::time::Duration::from_secs(3))
        .call()
        .ok()
        .and_then(|r| r.into_string().ok())
        .unwrap_or_default();
    parse_suggestions(&body)
}

fn parse_suggestions(body: &str) -> Vec<String> {
    let v: Value = serde_json::from_str(body).unwrap_or_default();
    v[1].as_array()
        .map(|a| a.iter().filter_map(|s| s.as_str()).take(8).map(String::from).collect())
        .unwrap_or_default()
}

#[test]
fn suggestions_and_origin() {
    assert_eq!(parse_suggestions(r#"["ga",["gatos","gato 1"],[],{}]"#), ["gatos", "gato 1"]);
    assert!(parse_suggestions("<html>").is_empty());
    assert_eq!(origin("https://a.com:8443/x?y").as_deref(), Some("https://a.com:8443"));
    assert_eq!(origin("chrome-extension://abc/x"), None);
}

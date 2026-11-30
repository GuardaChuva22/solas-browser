//! Bloqueio de anúncios e rastreadores (adblock-rust, o motor do Brave).
//!
//! - Na partida, carrega o motor já compilado do disco (deserialize é muito
//!   mais rápido e usa menos pico de RAM que compilar as listas).
//! - Em segundo plano, baixa EasyList + EasyPrivacy + lista PT-BR quando o cache
//!   tiver mais de 4 dias, compila fora da thread da interface e troca a
//!   geração de regras de forma atômica.

use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use adblock::Engine;
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime};

pub type SharedEngine = Arc<RwLock<Option<Engine>>>;

const LISTS: &[&str] = &[
    "https://easylist.to/easylist/easylist.txt",
    "https://easylist.to/easylist/easyprivacy.txt",
    "https://easylist-downloads.adblockplus.org/easylistportuguese.txt",
];

const MAX_AGE: Duration = Duration::from_secs(4 * 24 * 3600);

pub fn new_shared() -> SharedEngine {
    Arc::new(RwLock::new(None))
}

/// Carrega o cache e, se preciso, atualiza as listas. Chama `on_ready(n_listas)`.
pub fn start(dir: PathBuf, engine: SharedEngine, on_ready: impl Fn(bool) + Send + 'static) {
    std::thread::Builder::new()
        .name("solas-shield".into())
        .spawn(move || {
            let _ = std::fs::create_dir_all(&dir);
            let cache = dir.join("engine.dat");
            let mut fresh = false;
            if let Ok(bytes) = std::fs::read(&cache) {
                let mut e = Engine::default();
                if e.deserialize(&bytes).is_ok() {
                    *engine.write().unwrap() = Some(e);
                    on_ready(false);
                    fresh = std::fs::metadata(&cache)
                        .and_then(|m| m.modified())
                        .ok()
                        .and_then(|t| SystemTime::now().duration_since(t).ok())
                        .map(|age| age < MAX_AGE)
                        .unwrap_or(false);
                }
            }
            if fresh {
                return;
            }
            // Baixa e compila uma nova geração.
            let mut set = FilterSet::new(false);
            let mut got = 0;
            for url in LISTS {
                match ureq::get(url)
                    .timeout(Duration::from_secs(30))
                    .call()
                    .and_then(|r| Ok(r.into_string()?))
                {
                    Ok(text) if text.len() > 1000 => {
                        set.add_filter_list(text, ParseOptions::default());
                        got += 1;
                    }
                    _ => {}
                }
            }
            if got == 0 {
                return; // mantém a última geração válida
            }
            let e = Engine::new_with_filter_set(set);
            let bytes = e.serialize();
            let tmp = dir.join("engine.dat.tmp");
            if std::fs::write(&tmp, &bytes).is_ok() {
                let _ = std::fs::rename(&tmp, &cache);
            }
            *engine.write().unwrap() = Some(e);
            on_ready(true);
        })
        .ok();
}

/// Decide se uma requisição deve ser bloqueada. Caminho quente: sem I/O.
pub fn should_block(engine: &SharedEngine, url: &str, source: &str, kind: &str) -> bool {
    let Ok(guard) = engine.try_read() else { return false };
    let Some(e) = guard.as_ref() else { return false };
    match Request::new(url, source, kind, "GET") {
        Ok(req) => e.check_network_request(&req).should_block(),
        Err(_) => false,
    }
}

/// CSS cosmético específico do site (seletores a esconder).
pub fn cosmetic_css(engine: &SharedEngine, url: &str) -> Option<String> {
    let guard = engine.try_read().ok()?;
    let e = guard.as_ref()?;
    let res = e.url_cosmetic_resources(url);
    if res.hide_selectors.is_empty() {
        return None;
    }
    let sels: Vec<&str> = res.hide_selectors.iter().map(|s| s.as_str()).collect();
    // Em blocos, para que um seletor inválido não derrube os outros.
    let mut css = String::new();
    for chunk in sels.chunks(64) {
        css.push_str(&chunk.join(","));
        css.push_str("{display:none!important}\n");
    }
    Some(css)
}

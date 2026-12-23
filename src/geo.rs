//! Spoofer de localização por site (persistido em disco e aplicado nativamente no WebView2 via CDP).
//!
//! Estratégia:
//! - Chave normalizada por domínio-raiz (`www.youtube.com` / `m.youtube.com` → `youtube.com`,
//!   `www.tinder.com` → `tinder.com`, `maps.google.com.br` → `google.com.br`).
//! - Regras gravadas atomicamente em `data/geo.json`: nunca desativam sozinhas ao trocar de aba,
//!   abrir nova aba, clicar em link, fechar/reabrir abas, suspender aba ou reiniciar o Solas.
//! - Aplicado via CDP `Emulation.setGeolocationOverride` (motor nativo do Chromium: cobre frame
//!   principal, iframes, `getCurrentPosition` e `watchPosition` sem adulterar protótipos JS),
//!   com `DeferralGuard` no `NavigationStarting` para garantir aplicação antes de qualquer script
//!   da página rodar, além de permissão automática de geolocalização apenas para sites ativos.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{Interface, HSTRING};

const DEFAULT_ACCURACY: f64 = 25.0;
const USER_AGENT: &str = "SolasBrowser/0.2 (+https://github.com/GuardaChuva22/solas-browser)";

fn default_accuracy() -> f64 {
    DEFAULT_ACCURACY
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeoRule {
    pub enabled: bool,
    pub lat: f64,
    pub lng: f64,
    #[serde(default = "default_accuracy")]
    pub accuracy: f64,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GeoPlace {
    pub id: String,
    pub name: String,
    pub lat: f64,
    pub lng: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GeoData {
    #[serde(default)]
    pub sites: BTreeMap<String, GeoRule>,
    #[serde(default)]
    pub saved: Vec<GeoPlace>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AppliedGeo {
    pub site: String,
    pub lat: f64,
    pub lng: f64,
    pub accuracy: f64,
}

impl AppliedGeo {
    pub fn matches(&self, site: &str, rule: &GeoRule) -> bool {
        self.site == site
            && (self.lat - rule.lat).abs() < 1e-7
            && (self.lng - rule.lng).abs() < 1e-7
            && (self.accuracy - rule.accuracy).abs() < 1e-3
    }
}

pub struct GeoStore {
    path: PathBuf,
    persist: bool,
    pub data: GeoData,
}

impl GeoStore {
    pub fn load(path: PathBuf, persist: bool) -> Self {
        let data = std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str::<GeoData>(&s).ok())
            .unwrap_or_default();
        Self { path, persist, data }
    }

    pub fn save(&self) {
        if !self.persist {
            return;
        }
        let Ok(body) = serde_json::to_string_pretty(&self.data) else {
            return;
        };
        let path = self.path.clone();
        std::thread::spawn(move || {
            let tmp = path.with_extension("tmp");
            if std::fs::write(&tmp, body).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        });
    }

    pub fn snapshot(&self) -> Value {
        serde_json::to_value(&self.data).unwrap_or_else(|_| json!({ "sites": {}, "saved": [] }))
    }

    /// Retorna `(site_key, GeoRule)` se a URL pertencer a um site com spoofer ATIVO.
    pub fn match_url(&self, url: &str) -> Option<(String, GeoRule)> {
        let key = site_key(url);
        if key.is_empty() {
            return None;
        }
        let rule = self.data.sites.get(&key)?;
        if rule.enabled {
            Some((key, rule.clone()))
        } else {
            None
        }
    }

    pub fn set_site(
        &mut self,
        host_or_url: &str,
        enabled: bool,
        lat: f64,
        lng: f64,
        accuracy: f64,
        label: String,
    ) -> Option<(String, GeoRule)> {
        let key = site_key(host_or_url);
        if key.is_empty() || !lat.is_finite() || !lng.is_finite() {
            return None;
        }
        let rule = GeoRule {
            enabled,
            lat: lat.clamp(-90.0, 90.0),
            lng: lng.clamp(-180.0, 180.0),
            accuracy: if accuracy.is_finite() {
                accuracy.clamp(1.0, 10000.0)
            } else {
                DEFAULT_ACCURACY
            },
            label: label.trim().chars().take(120).collect(),
            updated_at: now_ms(),
        };
        self.data.sites.insert(key.clone(), rule.clone());
        self.save();
        Some((key, rule))
    }

    pub fn remove_site(&mut self, host_or_url: &str) -> Option<String> {
        let key = site_key(host_or_url);
        if key.is_empty() {
            return None;
        }
        self.data.sites.remove(&key);
        self.save();
        Some(key)
    }

    pub fn save_place(&mut self, name: String, lat: f64, lng: f64) -> bool {
        let name: String = name.trim().chars().take(80).collect();
        if name.is_empty() || !lat.is_finite() || !lng.is_finite() {
            return false;
        }
        let lat = lat.clamp(-90.0, 90.0);
        let lng = lng.clamp(-180.0, 180.0);
        if let Some(existing) = self
            .data
            .saved
            .iter_mut()
            .find(|p| (p.lat - lat).abs() < 1e-4 && (p.lng - lng).abs() < 1e-4)
        {
            existing.name = name;
        } else {
            let id = format!("gp_{}", now_ms());
            self.data.saved.insert(0, GeoPlace { id, name, lat, lng });
            self.data.saved.truncate(30);
        }
        self.save();
        true
    }

    pub fn delete_place(&mut self, id: &str) -> bool {
        let before = self.data.saved.len();
        self.data.saved.retain(|p| p.id != id);
        if self.data.saved.len() != before {
            self.save();
            true
        } else {
            false
        }
    }
}

/// Sufixos públicos compostos comuns para extrair o domínio-raiz corretamente.
const MULTI_TLD: &[&str] = &[
    "com.br", "org.br", "net.br", "gov.br", "edu.br", "mil.br", "art.br", "ind.br", "inf.br",
    "co.uk", "org.uk", "ac.uk", "gov.uk", "me.uk",
    "com.au", "net.au", "org.au", "edu.au",
    "co.jp", "ne.jp", "or.jp", "ac.jp",
    "com.ar", "com.mx", "com.co", "com.pe", "com.cl", "com.uy", "com.py", "com.ec", "com.ve",
    "com.pt", "org.pt", "edu.pt",
    "co.nz", "co.za", "co.in", "net.in", "org.in",
    "com.tr", "com.cn", "com.tw", "com.hk", "com.sg", "co.kr", "com.es", "co.il", "com.ua", "com.pl",
];

/// Normaliza uma URL ou domínio para a chave persistente de site (eTLD+1).
/// Retorna string vazia para esquemas internos (`solas://`, `about:`, `chrome-extension://`, etc.).
pub fn site_key(input: &str) -> String {
    let raw = input.trim();
    if raw.is_empty() {
        return String::new();
    }
    let parsed = if raw.contains("://") {
        url::Url::parse(raw).ok()
    } else if raw.contains(':') && !raw.contains('/') && !raw.contains('.') {
        // Esquemas sem barras como `about:blank` ou `data:...`
        return String::new();
    } else {
        url::Url::parse(&format!("https://{raw}")).ok()
    };
    let Some(u) = parsed else {
        return String::new();
    };
    if !matches!(u.scheme(), "http" | "https") {
        return String::new();
    }
    let Some(host) = u.host_str() else {
        return String::new();
    };
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host.is_empty() {
        return String::new();
    }
    if host == "localhost"
        || host.starts_with('[')
        || host.parse::<std::net::IpAddr>().is_ok()
    {
        return host;
    }
    let parts: Vec<&str> = host.split('.').filter(|p| !p.is_empty()).collect();
    if parts.len() <= 2 {
        return parts.join(".");
    }
    let tail2 = format!("{}.{}", parts[parts.len() - 2], parts[parts.len() - 1]);
    if MULTI_TLD.contains(&tail2.as_str()) && parts.len() >= 3 {
        format!("{}.{tail2}", parts[parts.len() - 3])
    } else {
        tail2
    }
}

pub fn origin_of(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    let o = u.origin().ascii_serialization();
    if o.starts_with("http://") || o.starts_with("https://") {
        Some(o)
    } else {
        None
    }
}

unsafe fn set_profile_geo_permission(
    core: &ICoreWebView2,
    origin: &str,
    state: COREWEBVIEW2_PERMISSION_STATE,
) {
    let Ok(c13) = core.cast::<ICoreWebView2_13>() else {
        return;
    };
    let Ok(profile) = c13.Profile() else {
        return;
    };
    let Ok(p4) = profile.cast::<ICoreWebView2Profile4>() else {
        return;
    };
    let _ = p4.SetPermissionState(
        COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION,
        &HSTRING::from(origin),
        state,
        &SetPermissionStateCompletedHandler::create(Box::new(|_| Ok(()))),
    );
}

/// Restaura a permissão de geolocalização do perfil compartilhado para `DEFAULT` ao desativar um site,
/// mesmo quando nenhuma aba dele estiver aberta no momento.
pub unsafe fn reset_site_permission(core: &ICoreWebView2, site: &str) {
    if site.is_empty() {
        return;
    }
    set_profile_geo_permission(core, &format!("https://{site}"), COREWEBVIEW2_PERMISSION_STATE_DEFAULT);
    set_profile_geo_permission(core, &format!("https://www.{site}"), COREWEBVIEW2_PERMISSION_STATE_DEFAULT);
}

/// Aplica `Emulation.setGeolocationOverride` no WebView2 e libera a permissão de geolocalização
/// para a origem atual (evitando bloqueios prévios ou prompts que travam o Tinder).
pub unsafe fn apply_to_webview(
    core: &ICoreWebView2,
    applied: &RefCell<Option<AppliedGeo>>,
    url: &str,
    site: &str,
    rule: &GeoRule,
) {
    let acc = rule.accuracy.clamp(1.0, 10000.0);
    *applied.borrow_mut() = Some(AppliedGeo {
        site: site.to_string(),
        lat: rule.lat,
        lng: rule.lng,
        accuracy: acc,
    });

    if let Some(origin) = origin_of(url) {
        set_profile_geo_permission(core, &origin, COREWEBVIEW2_PERMISSION_STATE_ALLOW);
    }

    let params = json!({
        "latitude": rule.lat,
        "longitude": rule.lng,
        "accuracy": acc,
    })
    .to_string();

    let _ = core.CallDevToolsProtocolMethod(
        windows::core::w!("Emulation.setGeolocationOverride"),
        &HSTRING::from(params),
        &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
    );
}

/// Remove a simulação ativa do WebView2. Se `reset_origin` for passado (desativação explícita
/// pelo usuário), volta a permissão de geolocalização do perfil para `DEFAULT` para não vazar
/// a localização real sem aviso.
pub unsafe fn clear_on_webview(
    core: &ICoreWebView2,
    applied: &RefCell<Option<AppliedGeo>>,
    reset_origin: Option<&str>,
) {
    *applied.borrow_mut() = None;

    if let Some(origin) = reset_origin {
        set_profile_geo_permission(core, origin, COREWEBVIEW2_PERMISSION_STATE_DEFAULT);
    }

    let _ = core.CallDevToolsProtocolMethod(
        windows::core::w!("Emulation.clearGeolocationOverride"),
        windows::core::w!("{}"),
        &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
    );
}

/// Sincroniza uma aba com a regra atual da URL (reaplica se `force` ou se houver divergência).
pub unsafe fn sync_webview(
    core: &ICoreWebView2,
    applied: &RefCell<Option<AppliedGeo>>,
    store: &GeoStore,
    url: &str,
    force: bool,
) {
    if let Some((site, rule)) = store.match_url(url) {
        let already = applied
            .borrow()
            .as_ref()
            .is_some_and(|a| a.matches(&site, &rule));
        if force || !already {
            apply_to_webview(core, applied, url, &site, &rule);
        }
    } else if applied.borrow().is_some() {
        clear_on_webview(core, applied, None);
    }
}

// ───────────────────────────── geocodificação (thread de fundo) ─────────────────────────────

fn http_agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(5))
        .timeout_read(Duration::from_secs(6))
        .user_agent(USER_AGENT)
        .build()
}

fn format_nominatim_label(v: &Value) -> (String, String) {
    let addr = &v["address"];
    let neighbourhood = addr["suburb"]
        .as_str()
        .or_else(|| addr["neighbourhood"].as_str())
        .or_else(|| addr["quarter"].as_str())
        .or_else(|| addr["city_district"].as_str());
    let city = addr["city"]
        .as_str()
        .or_else(|| addr["town"].as_str())
        .or_else(|| addr["municipality"].as_str())
        .or_else(|| addr["village"].as_str())
        .or_else(|| addr["county"].as_str());
    let state = addr["state"].as_str();
    let country = addr["country"].as_str();

    let name = v["name"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or(neighbourhood)
        .or(city)
        .or(state)
        .or(country)
        .map(String::from)
        .unwrap_or_else(|| {
            v["display_name"]
                .as_str()
                .unwrap_or("")
                .split(',')
                .next()
                .unwrap_or("")
                .trim()
                .to_string()
        });

    let mut sub_parts: Vec<&str> = Vec::new();
    for cand in [city, state, country].into_iter().flatten() {
        if !cand.eq_ignore_ascii_case(&name) && !sub_parts.iter().any(|x| x.eq_ignore_ascii_case(cand)) {
            sub_parts.push(cand);
        }
    }
    let sub = if !sub_parts.is_empty() {
        sub_parts.into_iter().take(3).collect::<Vec<_>>().join(", ")
    } else {
        v["display_name"]
            .as_str()
            .unwrap_or("")
            .split(',')
            .skip(1)
            .take(3)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    };
    (name, sub)
}

/// Busca lugares por nome (Nominatim com fallback para Photon).
pub fn search_places(query: &str) -> Vec<Value> {
    let q = query.trim();
    if q.is_empty() {
        return Vec::new();
    }
    let agent = http_agent();

    // 1) Nominatim (OSM)
    if let Ok(mut u) = url::Url::parse("https://nominatim.openstreetmap.org/search") {
        u.query_pairs_mut()
            .append_pair("format", "jsonv2")
            .append_pair("addressdetails", "1")
            .append_pair("limit", "6")
            .append_pair("accept-language", "pt-BR,pt,en")
            .append_pair("q", q);
        if let Ok(resp) = agent.get(u.as_str()).call() {
            if let Some(arr) = resp
                .into_string()
                .ok()
                .and_then(|s| serde_json::from_str::<Vec<Value>>(&s).ok())
            {
                let mut out = Vec::new();
                for item in arr {
                    let lat = item["lat"].as_str().and_then(|s| s.parse::<f64>().ok());
                    let lng = item["lon"].as_str().and_then(|s| s.parse::<f64>().ok());
                    if let (Some(lat), Some(lng)) = (lat, lng) {
                        let (name, sub) = format_nominatim_label(&item);
                        if !name.is_empty() {
                            out.push(json!({ "name": name, "sub": sub, "lat": lat, "lng": lng }));
                        }
                    }
                }
                if !out.is_empty() {
                    return out;
                }
            }
        }
    }

    // 2) Fallback: Photon (Komoot/OSM)
    if let Ok(mut u) = url::Url::parse("https://photon.komoot.io/api/") {
        u.query_pairs_mut()
            .append_pair("limit", "6")
            .append_pair("q", q);
        if let Ok(resp) = agent.get(u.as_str()).call() {
            if let Some(v) = resp
                .into_string()
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            {
                if let Some(feats) = v["features"].as_array() {
                    let mut out = Vec::new();
                    for f in feats {
                        let coords = f["geometry"]["coordinates"].as_array();
                        let (Some(lng), Some(lat)) = (
                            coords.and_then(|c| c.first()).and_then(Value::as_f64),
                            coords.and_then(|c| c.get(1)).and_then(Value::as_f64),
                        ) else {
                            continue;
                        };
                        let p = &f["properties"];
                        let name = p["name"]
                            .as_str()
                            .or_else(|| p["city"].as_str())
                            .or_else(|| p["state"].as_str())
                            .or_else(|| p["country"].as_str())
                            .unwrap_or("")
                            .to_string();
                        if name.is_empty() {
                            continue;
                        }
                        let mut parts = Vec::new();
                        for k in ["city", "state", "country"] {
                            if let Some(s) = p[k].as_str() {
                                if !s.eq_ignore_ascii_case(&name) && !parts.contains(&s) {
                                    parts.push(s);
                                }
                            }
                        }
                        out.push(json!({
                            "name": name,
                            "sub": parts.join(", "),
                            "lat": lat,
                            "lng": lng,
                        }));
                    }
                    return out;
                }
            }
        }
    }
    Vec::new()
}

/// Geocodificação reversa: converte `(lat, lng)` em rótulo curto legível (bairro/cidade/país).
pub fn reverse_place(lat: f64, lng: f64) -> String {
    if !lat.is_finite() || !lng.is_finite() {
        return String::new();
    }
    let agent = http_agent();
    if let Ok(mut u) = url::Url::parse("https://nominatim.openstreetmap.org/reverse") {
        u.query_pairs_mut()
            .append_pair("format", "jsonv2")
            .append_pair("zoom", "13")
            .append_pair("addressdetails", "1")
            .append_pair("accept-language", "pt-BR,pt,en")
            .append_pair("lat", &format!("{lat:.6}"))
            .append_pair("lon", &format!("{lng:.6}"));
        if let Ok(resp) = agent.get(u.as_str()).call() {
            if let Some(v) = resp
                .into_string()
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(&s).ok())
            {
                let addr = &v["address"];
                let hood = addr["suburb"]
                    .as_str()
                    .or_else(|| addr["neighbourhood"].as_str())
                    .or_else(|| addr["quarter"].as_str());
                let city = addr["city"]
                    .as_str()
                    .or_else(|| addr["town"].as_str())
                    .or_else(|| addr["municipality"].as_str())
                    .or_else(|| addr["village"].as_str());
                let state = addr["state"].as_str();
                let country = addr["country"].as_str();

                let mut parts: Vec<&str> = Vec::new();
                for cand in [hood, city, state, country].into_iter().flatten() {
                    if !parts.iter().any(|x| x.eq_ignore_ascii_case(cand)) {
                        parts.push(cand);
                    }
                    if parts.len() >= 2 {
                        break;
                    }
                }
                if !parts.is_empty() {
                    return parts.join(", ");
                }
            }
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_site_keys_consistently() {
        assert_eq!(site_key("https://www.youtube.com/watch?v=123"), "youtube.com");
        assert_eq!(site_key("https://m.youtube.com/shorts/abc"), "youtube.com");
        assert_eq!(site_key("https://music.youtube.com/"), "youtube.com");
        assert_eq!(site_key("https://tinder.com/app/recs"), "tinder.com");
        assert_eq!(site_key("https://www.tinder.com/"), "tinder.com");
        assert_eq!(site_key("tinder.com"), "tinder.com");
        assert_eq!(site_key("https://maps.google.com.br/maps"), "google.com.br");
        assert_eq!(site_key("https://www.ifood.com.br/inicio"), "ifood.com.br");
        assert_eq!(site_key("http://localhost:3000/test"), "localhost");
        assert_eq!(site_key("http://127.0.0.1:8080/a"), "127.0.0.1");
        assert_eq!(site_key("solas://downloads"), "");
        assert_eq!(site_key("about:blank"), "");
        assert_eq!(site_key("chrome-extension://abc/dashboard.html"), "");
        assert_eq!(site_key(""), "");
    }

    #[test]
    fn store_persists_rules_across_reloads_and_matches_subdomains() {
        let dir = std::env::temp_dir().join(format!("solas_geo_test_{}", now_ms()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("geo.json");

        let mut st = GeoStore::load(file.clone(), true);
        let (k, r) = st
            .set_site("https://www.tinder.com/app/recs", true, -23.5505, -46.6333, 25.0, "São Paulo".into())
            .expect("valid site");
        assert_eq!(k, "tinder.com");
        assert!(r.enabled);
        assert!(st.match_url("https://tinder.com/app/matches").is_some());
        assert!(st.match_url("https://app.tinder.com/").is_some());
        assert!(st.match_url("https://google.com/").is_none());

        // Simula gravação síncrona e recarregamento após reiniciar o navegador.
        std::fs::write(&file, serde_json::to_string(&st.data).unwrap()).unwrap();
        let reloaded = GeoStore::load(file.clone(), true);
        let (rk, rr) = reloaded.match_url("https://tinder.com/").expect("persisted rule");
        assert_eq!(rk, "tinder.com");
        assert!((rr.lat - (-23.5505)).abs() < 1e-6);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

//! Proxy local de "fetch pelo navegador".
//!
//! Algumas APIs (ex.: www.ifood.com.br/site-api) ficam atrás do desafio anti-robô do Cloudflare,
//! que barra qualquer cliente HTTP fora de um navegador. Os servidores de conector (ifood-mcp,
//! em Node) chamam então `http://127.0.0.1:<porta>/<segredo>/<host>/<caminho>`; o Solas repassa
//! o pedido para uma WebView2 oculta aberta no site, que faz o `fetch` de verdade (TLS do Edge,
//! cookies da sessão, cf_clearance) e devolve a resposta.
//!
//! Só aceita conexões locais, com o segredo no caminho e para hosts da lista `SITES`.
//!
//! Cada site tem a sua WebView2 oculta (mesmo perfil das abas: a sessão é a do usuário no Solas).
//! Para sites que precisam de automação na página (Google Flow), há também
//! `POST /<segredo>/__cdp/<site>/<Método>` com os parâmetros em JSON: repassa à WebView do site um
//! método do DevTools Protocol de uma lista fechada (`CDP_METHODS`).

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

/// Site atendido pelo proxy: página onde a WebView2 oculta fica aberta e hosts permitidos.
pub struct Site {
    pub id: &'static str,
    pub home: &'static str,
    pub hosts: &'static [&'static str],
    /// Renderiza como uma página visível (sem throttling de aba oculta), mas a visual nunca entra
    /// na árvore da janela, então o usuário não a vê. Necessário para automação de interface.
    pub live: bool,
}

pub const SITES: &[Site] = &[
    Site {
        id: "ifood",
        home: "https://www.ifood.com.br/",
        hosts: &["www.ifood.com.br", "wsloja.ifood.com.br", "marketplace.ifood.com.br"],
        live: false,
    },
    Site {
        id: "flow",
        home: "https://flow.google.com/?hl=en",
        hosts: &["flow.google.com", "labs.google", "aisandbox-pa.googleapis.com", "accounts.google.com"],
        live: true,
    },
    Site {
        id: "tinder",
        home: "https://tinder.com/app/recs",
        hosts: &["tinder.com", "api.gotinder.com"],
        live: true,
    },
];

/// Métodos do DevTools Protocol aceitos em `/__cdp/` (automação da página do site).
const CDP_METHODS: &[&str] = &[
    "Runtime.evaluate",
    "Runtime.queryObjects",
    "Runtime.callFunctionOn",
    "Runtime.releaseObjectGroup",
    "Input.dispatchMouseEvent",
    "Page.navigate",
];

fn site_of_host(host: &str) -> Option<usize> {
    SITES.iter().position(|s| s.hosts.contains(&host))
}

#[derive(Clone, Debug)]
pub struct Req {
    pub url: String,
    pub method: String,
    pub headers: Value,
    pub body: String,
    /// índice em `SITES`
    pub site: usize,
    /// Chamada direta do DevTools Protocol (método, parâmetros JSON) em vez de `fetch`.
    pub cdp: Option<(String, String)>,
    /// (status, content-type, corpo)
    pub reply: mpsc::Sender<(u16, String, String)>,
    /// quantas vezes já foi refeito porque a página recarregou no meio
    pub tries: u8,
}

/// Tentativas extras quando a página navega durante o `fetch`.
pub const MAX_TRIES: u8 = 6;

impl Req {
    /// Só leitura pode ser refeita: um POST interrompido talvez já tenha chegado ao site.
    pub fn can_retry(&self) -> bool {
        self.cdp.is_none() && self.tries < MAX_TRIES && matches!(self.method.as_str(), "GET" | "HEAD")
    }
}

fn secret() -> String {
    let mut b = [0u8; 18];
    unsafe {
        use windows::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
        let _ = BCryptGenRandom(None, &mut b, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    }
    b.iter().map(|x| format!("{:02x}", x)).collect()
}

/// Sobe o servidor e grava `<ai_dir>/webfetch.json` = {port, secret}.
pub fn start(ai_dir: PathBuf, send: impl Fn(Req) + Send + Sync + Clone + 'static) {
    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else { return };
    let Ok(port) = listener.local_addr().map(|a| a.port()) else { return };
    let key = secret();
    let _ = std::fs::create_dir_all(&ai_dir);
    let _ = std::fs::write(ai_dir.join("webfetch.json"), json!({ "port": port, "secret": key }).to_string());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let send = send.clone();
            let key = key.clone();
            std::thread::spawn(move || {
                let _ = handle(stream, &key, &send);
            });
        }
    });
}

/// Base da URL do proxy para um host (lida pelos conectores), se o Solas estiver rodando.
pub fn base_for(ai_dir: &std::path::Path, host: &str) -> Option<String> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(ai_dir.join("webfetch.json")).ok()?).ok()?;
    let port = v["port"].as_u64()?;
    let key = v["secret"].as_str()?;
    // o servidor pode ter caído (Solas fechado): confere a porta
    TcpStream::connect_timeout(&format!("127.0.0.1:{}", port).parse().ok()?, Duration::from_millis(300)).ok()?;
    Some(format!("http://127.0.0.1:{}/{}/{}", port, key, host))
}

fn respond(s: &mut TcpStream, status: u16, ctype: &str, body: &str) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {} X\r\ncontent-type: {}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        status,
        if ctype.is_empty() { "application/json" } else { ctype },
        body.len()
    );
    s.write_all(head.as_bytes())?;
    s.write_all(body.as_bytes())?;
    s.flush()
}

fn handle(mut stream: TcpStream, key: &str, send: &impl Fn(Req)) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    let mut rd = BufReader::new(stream.try_clone()?);
    let mut line = String::new();
    rd.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_string();
    let target = parts.next().unwrap_or("/").to_string();
    let mut headers = serde_json::Map::new();
    let mut len = 0usize;
    loop {
        let mut h = String::new();
        if rd.read_line(&mut h)? == 0 || h == "\r\n" || h == "\n" {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            let k = k.trim().to_ascii_lowercase();
            let v = v.trim().to_string();
            if k == "content-length" {
                len = v.parse().unwrap_or(0);
            }
            // cabeçalhos que o navegador controla sozinho
            if !matches!(
                k.as_str(),
                "host" | "connection" | "content-length" | "accept-encoding" | "user-agent" | "cookie" | "origin" | "referer" | "keep-alive" | "transfer-encoding"
            ) {
                headers.insert(k, Value::String(v));
            }
        }
    }
    let mut body = vec![0u8; len.min(4 << 20)];
    rd.read_exact(&mut body)?;

    // /<segredo>/<host>/<resto>
    let rest = target.trim_start_matches('/');
    let Some(rest) = rest.strip_prefix(key).and_then(|r| r.strip_prefix('/')) else {
        return respond(&mut stream, 403, "", r#"{"message":"forbidden"}"#);
    };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (tx, rx) = mpsc::channel();
    let body = String::from_utf8_lossy(&body).into_owned();
    let wait = if host == "__cdp" {
        // /__cdp/<site>/<Método>
        let (sid, cdp_method) = path.split_once('/').unwrap_or((path, ""));
        let Some(site) = SITES.iter().position(|s| s.id == sid) else {
            return respond(&mut stream, 403, "", r#"{"message":"site not allowed"}"#);
        };
        if !CDP_METHODS.contains(&cdp_method) {
            return respond(&mut stream, 403, "", r#"{"message":"method not allowed"}"#);
        }
        let params: Value = serde_json::from_str(if body.trim().is_empty() { "{}" } else { &body }).unwrap_or_default();
        if !params.is_object() {
            return respond(&mut stream, 400, "", r#"{"message":"params must be a JSON object"}"#);
        }
        if cdp_method == "Page.navigate" {
            let target = params["url"].as_str().unwrap_or("");
            let nav_host = target.strip_prefix("https://").and_then(|r| r.split(['/', '?', '#']).next()).unwrap_or("");
            if !SITES[site].hosts.contains(&nav_host) {
                return respond(&mut stream, 403, "", r#"{"message":"navigation host not allowed"}"#);
            }
        }
        send(Req {
            url: SITES[site].home.to_string(),
            method,
            headers: Value::Null,
            body: String::new(),
            site,
            cdp: Some((cdp_method.to_string(), params.to_string())),
            reply: tx,
            tries: 0,
        });
        180
    } else {
        let Some(site) = site_of_host(host) else {
            return respond(&mut stream, 403, "", r#"{"message":"host not allowed"}"#);
        };
        send(Req {
            url: format!("https://{}/{}", host, path),
            method,
            headers: Value::Object(headers),
            body,
            site,
            cdp: None,
            reply: tx,
            tries: 0,
        });
        60
    };
    match rx.recv_timeout(Duration::from_secs(wait)) {
        Ok((st, ct, b)) => respond(&mut stream, st, &ct, &b),
        Err(_) => respond(&mut stream, 504, "", r#"{"message":"Solas: o navegador não respondeu a tempo"}"#),
    }
}

/// Script executado na página (Runtime.evaluate com awaitPromise). Espera passar o desafio do
/// Cloudflare se ele aparecer (e, em envios, a página recém-aberta assentar) e devolve {s, ct, b} em JSON.
pub fn script(req: &Req) -> String {
    let q = json!({
        "url": req.url,
        "method": req.method,
        "headers": req.headers,
        "body": if req.body.is_empty() || req.method == "GET" || req.method == "HEAD" { Value::Null } else { Value::String(req.body.clone()) },
    });
    format!(
        r#"(async()=>{{const q={q};const wait=ms=>new Promise(z=>setTimeout(z,ms));
if(q.method!=='GET'&&q.method!=='HEAD')while(performance.now()<5000)await wait(250);
for(let i=0;i<8;i++){{if(/just a moment|um momento/i.test(document.title)){{await wait(1500);continue}}
let r,t;try{{r=await fetch(q.url,{{method:q.method,headers:q.headers,body:q.body??undefined,credentials:'include',cache:'no-store'}});t=await r.text()}}catch(e){{await wait(800);continue}}
if(r.status===403&&/_cf_chl|Just a moment/i.test(t)){{await wait(2000);continue}}
return JSON.stringify({{s:r.status,ct:r.headers.get('content-type')||'',b:t}})}}
return JSON.stringify({{s:403,ct:'application/json',b:'{{"message":"Bloqueado pelo anti-robô do site mesmo no navegador do Solas. Abra o site numa aba e tente de novo."}}'}})}})()"#,
        q = q
    )
}

/// Resultado bruto de uma chamada `/__cdp/` (JSON do DevTools Protocol, ou o erro).
pub fn cdp_result(ok: bool, raw: &str) -> (u16, String, String) {
    if ok {
        (200, "application/json".into(), if raw.is_empty() { "{}".into() } else { raw.to_string() })
    } else {
        (502, "application/json".into(), json!({ "message": format!("Solas: {}", if raw.is_empty() { "falha no DevTools Protocol" } else { raw }) }).to_string())
    }
}

/// Interpreta o resultado do Runtime.evaluate.
pub fn parse_result(ok: bool, raw: &str) -> (u16, String, String) {
    let v: Value = serde_json::from_str(raw).unwrap_or_default();
    if let Some(s) = v["result"]["value"].as_str() {
        let r: Value = serde_json::from_str(s).unwrap_or_default();
        return (
            r["s"].as_u64().unwrap_or(502) as u16,
            r["ct"].as_str().unwrap_or("").to_string(),
            r["b"].as_str().unwrap_or("").to_string(),
        );
    }
    let msg = v["exceptionDetails"]["exception"]["description"]
        .as_str()
        .or(v["exceptionDetails"]["text"].as_str())
        .unwrap_or(if ok { "resposta vazia" } else { "a página do site recarregou no meio da consulta; tente de novo" });
    (503, "application/json".into(), json!({ "message": format!("Solas: {}", msg) }).to_string())
}

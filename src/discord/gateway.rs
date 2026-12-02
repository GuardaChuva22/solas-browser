//! Gateway WebSocket nativo do Discord em Rust (rustls + tungstenite + zlib-stream persistente).
//!
//! Sem Tokio, sem Electron, sem Discord Web: uma única thread leve mantém a conexão
//! TLS + WebSocket com descompressão zlib-stream, Heartbeat com jitter, Resume (OP 6),
//! Lazy Guild Subscriptions (OP 14) e reconexão com backoff exponencial.

use super::protocol::*;
use flate2::{Decompress, FlushDecompress};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use serde_json::{json, Value};
use std::io;
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tungstenite::handshake::client::generate_key;
use tungstenite::http::Request;
use tungstenite::protocol::frame::coding::CloseCode;
use tungstenite::{Message, WebSocket};

const ZLIB_SUFFIX: [u8; 4] = [0x00, 0x00, 0xFF, 0xFF];

pub enum GwCmd {
    Send(Value),
    Shutdown,
}

pub enum GwOut {
    Status { state: &'static str, detail: String },
    Ping(u64),
    Dispatch { event: String, data: Value },
    FatalAuth(String),
}

fn tls_config() -> Arc<ClientConfig> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let cfg = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .expect("tls versions")
        .with_root_certificates(roots)
        .with_no_client_auth();
    Arc::new(cfg)
}

fn parse_wss_url(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .strip_prefix("wss://")
        .or_else(|| url.strip_prefix("https://"))
        .ok_or_else(|| "URL de gateway inválida".to_string())?;
    let (host_port, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/?encoding=json&v=9&compress=zlib-stream"),
    };
    let (host, port) = match host_port.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse::<u16>().unwrap_or(443)),
        None => (host_port.to_string(), 443),
    };
    let full_path = if path.contains("encoding=") {
        path.to_string()
    } else if path.contains('?') {
        format!("{path}&encoding=json&v=9&compress=zlib-stream")
    } else {
        format!("{path}?encoding=json&v=9&compress=zlib-stream")
    };
    Ok((host, port, full_path))
}

fn connect_ws(
    url: &str,
    tls_cfg: &Arc<ClientConfig>,
) -> Result<WebSocket<StreamOwned<ClientConnection, TcpStream>>, String> {
    let (host, port, path) = parse_wss_url(url)?;
    let addr = format!("{host}:{port}")
        .to_socket_addrs()
        .map_err(|_| "Falha ao resolver gateway.discord.gg".to_string())?
        .next()
        .ok_or_else(|| "Endereço DNS não encontrado".to_string())?;

    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(10))
        .map_err(|_| "Tempo esgotado ao conectar ao Gateway".to_string())?;
    let _ = tcp.set_nodelay(true);
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(12)));
    let _ = tcp.set_write_timeout(Some(Duration::from_secs(12)));

    let server_name = ServerName::try_from(host.clone())
        .map_err(|_| "Nome TLS inválido".to_string())?;
    let conn = ClientConnection::new(tls_cfg.clone(), server_name)
        .map_err(|_| "Erro ao iniciar sessão TLS".to_string())?;
    let stream = StreamOwned::new(conn, tcp);

    let full_uri = format!("wss://{host}{path}");
    let req = Request::builder()
        .uri(&full_uri)
        .header("Host", &host)
        .header("Connection", "Upgrade")
        .header("Upgrade", "websocket")
        .header("Sec-WebSocket-Version", "13")
        .header("Sec-WebSocket-Key", generate_key())
        .header("Origin", "https://discord.com")
        .header("User-Agent", USER_AGENT)
        .body(())
        .map_err(|_| "Erro ao montar handshake WebSocket".to_string())?;

    let mut ws_cfg = tungstenite::protocol::WebSocketConfig::default();
    ws_cfg.max_message_size = None;
    ws_cfg.max_frame_size = None;
    let (ws, _) = tungstenite::client::client_with_config(req, stream, Some(ws_cfg))
        .map_err(|e| format!("Falha no handshake WebSocket: {e}"))?;

    // Modo de leitura com timeout curto para drenar comandos e heartbeats sem latência
    let _ = ws.get_ref().sock.set_read_timeout(Some(Duration::from_millis(60)));
    let _ = ws.get_ref().sock.set_write_timeout(Some(Duration::from_secs(10)));
    Ok(ws)
}

struct ZlibInflater {
    dec: Decompress,
    buf: Vec<u8>,
}

impl ZlibInflater {
    fn new() -> Self {
        Self { dec: Decompress::new(true), buf: Vec::with_capacity(8192) }
    }

    fn push(&mut self, chunk: &[u8]) -> Result<Option<String>, String> {
        self.buf.extend_from_slice(chunk);
        if self.buf.len() < 4 || !self.buf.ends_with(&ZLIB_SUFFIX) {
            return Ok(None);
        }
        let mut out = Vec::with_capacity(self.buf.len() * 4);
        let mut offset = 0usize;
        let mut scratch = [0u8; 16384];
        loop {
            let before_in = self.dec.total_in();
            let before_out = self.dec.total_out();
            let slice = if offset < self.buf.len() { &self.buf[offset..] } else { &[] };
            let status = self
                .dec
                .decompress(slice, &mut scratch, FlushDecompress::Sync)
                .map_err(|e| format!("Erro zlib-stream: {e}"))?;
            let consumed = (self.dec.total_in() - before_in) as usize;
            let produced = (self.dec.total_out() - before_out) as usize;
            out.extend_from_slice(&scratch[..produced]);
            offset += consumed;
            if status == flate2::Status::StreamEnd {
                break;
            }
            if offset >= self.buf.len() && produced < scratch.len() {
                break;
            }
            if consumed == 0 && produced == 0 {
                break;
            }
        }
        self.buf.clear();
        String::from_utf8(out).map(Some).map_err(|_| "Frame UTF-8 inválido".into())
    }
}

fn identify_payload(creds: &AuthCreds, initial_status: &str) -> Value {
    if creds.is_bot {
        json!({
            "op": OP_IDENTIFY,
            "d": {
                "token": creds.token,
                "intents": 3276799,
                "properties": {
                    "os": "windows",
                    "browser": "solas",
                    "device": "solas"
                },
                "presence": {
                    "status": initial_status,
                    "since": 0,
                    "activities": [],
                    "afk": false
                }
            }
        })
    } else {
        json!({
            "op": OP_IDENTIFY,
            "d": {
                "token": creds.token,
                "capabilities": USER_CAPABILITIES,
                "properties": super_properties_value(),
                "presence": {
                    "status": initial_status,
                    "since": 0,
                    "activities": [],
                    "afk": false
                },
                "compress": false,
                "client_state": {
                    "guild_versions": {},
                    "highest_last_message_id": "0",
                    "read_state_version": 0,
                    "user_guild_settings_version": -1,
                    "user_settings_version": -1,
                    "private_channels_version": "0",
                    "api_code_version": 0
                }
            }
        })
    }
}

pub fn run_gateway(
    creds: AuthCreds,
    stop: Arc<AtomicBool>,
    cmd_rx: Receiver<GwCmd>,
    emit: impl Fn(GwOut) + Send + 'static,
) {
    let tls_cfg = tls_config();
    let mut session_id: Option<String> = None;
    let mut resume_url: Option<String> = None;
    let mut last_seq: Option<u64> = None;
    let mut backoff_ms: u64 = 1000;

    while !stop.load(Ordering::Relaxed) {
        let can_resume = session_id.is_some() && last_seq.is_some();
        let target_url = if can_resume {
            resume_url.as_deref().unwrap_or(GATEWAY_URL)
        } else {
            GATEWAY_URL
        };

        emit(GwOut::Status {
            state: if can_resume { "reconnecting" } else { "connecting" },
            detail: if can_resume {
                "Retomando sessão…".into()
            } else {
                "Conectando ao Discord…".into()
            },
        });

        let mut ws = match connect_ws(target_url, &tls_cfg) {
            Ok(w) => w,
            Err(err) => {
                emit(GwOut::Status { state: "reconnecting", detail: err });
                if sleep_interruptible(Duration::from_millis(backoff_ms), &stop, &cmd_rx) {
                    break;
                }
                backoff_ms = (backoff_ms * 2).min(30_000);
                continue;
            }
        };

        let mut inflater = ZlibInflater::new();
        let mut hb_interval = Duration::from_millis(41_250);
        let mut next_hb: Option<Instant> = None;
        let mut last_hb_sent = Instant::now();
        let mut ack_received = true;
        let mut identified = false;
        let mut should_stop = false;

        'session: loop {
            if stop.load(Ordering::Relaxed) {
                should_stop = true;
                let _ = ws.close(None);
                break 'session;
            }

            // Drena comandos pendentes (OP 14, OP 3, etc.)
            while let Ok(cmd) = cmd_rx.try_recv() {
                match cmd {
                    GwCmd::Shutdown => {
                        should_stop = true;
                        let _ = ws.close(None);
                        break 'session;
                    }
                    GwCmd::Send(payload) => {
                        if ws.send(Message::Text(payload.to_string().into())).is_err() {
                            break 'session;
                        }
                    }
                }
            }

            // Heartbeat programado
            if let Some(due) = next_hb {
                if Instant::now() >= due {
                    if !ack_received {
                        // Conexão zumbi sem ACK: força reconexão + Resume
                        let _ = ws.close(None);
                        break 'session;
                    }
                    let hb = json!({ "op": OP_HEARTBEAT, "d": last_seq });
                    if ws.send(Message::Text(hb.to_string().into())).is_err() {
                        break 'session;
                    }
                    ack_received = false;
                    last_hb_sent = Instant::now();
                    next_hb = Some(Instant::now() + hb_interval);
                }
            }

            // Leitura com timeout curto
            let msg = match ws.read() {
                Ok(m) => m,
                Err(tungstenite::Error::Io(ref e))
                    if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) =>
                {
                    continue 'session;
                }
                Err(_) => {
                    break 'session;
                }
            };

            let json_text = match msg {
                Message::Binary(bytes) => match inflater.push(&bytes) {
                    Ok(Some(txt)) => txt,
                    Ok(None) => continue 'session,
                    Err(_) => break 'session,
                },
                Message::Text(txt) => txt.to_string(),
                Message::Ping(p) => {
                    let _ = ws.send(Message::Pong(p));
                    continue 'session;
                }
                Message::Pong(_) => continue 'session,
                Message::Close(frame) => {
                    if let Some(cf) = frame {
                        if let CloseCode::Library(code) = cf.code {
                            match code {
                                4004 => {
                                    emit(GwOut::FatalAuth("Token inválido ou revogado pelo Discord.".into()));
                                    should_stop = true;
                                }
                                4010..=4014 => {
                                    emit(GwOut::FatalAuth(format!("Sessão rejeitada pelo Discord (código {code}).")));
                                    should_stop = true;
                                }
                                4007 | 4009 => {
                                    // Sessão expirada: re-identifica do zero
                                    session_id = None;
                                    last_seq = None;
                                }
                                _ => {}
                            }
                        }
                    }
                    break 'session;
                }
                _ => continue 'session,
            };

            let Ok(v) = serde_json::from_str::<Value>(&json_text) else {
                continue 'session;
            };

            if let Some(s) = v["s"].as_u64() {
                last_seq = Some(s);
            }

            let op = v["op"].as_u64().unwrap_or(99);
            match op {
                OP_HELLO => {
                    let ms = v["d"]["heartbeat_interval"].as_u64().unwrap_or(41_250).max(5_000);
                    hb_interval = Duration::from_millis(ms);
                    // Jitter real (20%–70% do intervalo) usando subsec_nanos do relógio do sistema
                    let nanos = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.subsec_nanos())
                        .unwrap_or(37);
                    let jitter_frac = ((nanos % 50) + 20) as f64 / 100.0;
                    next_hb = Some(Instant::now() + Duration::from_millis((ms as f64 * jitter_frac) as u64));
                    ack_received = true;

                    if !identified {
                        identified = true;
                        let payload = if let (Some(ref sid), Some(seq)) = (&session_id, last_seq) {
                            json!({
                                "op": OP_RESUME,
                                "d": {
                                    "token": creds.token,
                                    "session_id": sid,
                                    "seq": seq
                                }
                            })
                        } else {
                            identify_payload(&creds, "online")
                        };
                        if ws.send(Message::Text(payload.to_string().into())).is_err() {
                            break 'session;
                        }
                    }
                }
                OP_HEARTBEAT => {
                    let hb = json!({ "op": OP_HEARTBEAT, "d": last_seq });
                    let _ = ws.send(Message::Text(hb.to_string().into()));
                }
                OP_HEARTBEAT_ACK => {
                    ack_received = true;
                    let ping = last_hb_sent.elapsed().as_millis() as u64;
                    emit(GwOut::Ping(ping));
                }
                OP_RECONNECT => {
                    let _ = ws.close(None);
                    break 'session;
                }
                OP_INVALID_SESSION => {
                    let resumable = v["d"].as_bool().unwrap_or(false);
                    if !resumable {
                        session_id = None;
                        last_seq = None;
                    }
                    let _ = ws.close(None);
                    if sleep_interruptible(Duration::from_secs(2), &stop, &cmd_rx) {
                        should_stop = true;
                    }
                    break 'session;
                }
                OP_DISPATCH => {
                    let event = v["t"].as_str().unwrap_or("").to_string();
                    let data = v.get("d").cloned().unwrap_or(Value::Null);
                    if event == "READY" {
                        backoff_ms = 1000;
                        if let Some(sid) = data["session_id"].as_str() {
                            session_id = Some(sid.to_string());
                        }
                        if let Some(rurl) = data["resume_gateway_url"].as_str() {
                            resume_url = Some(rurl.to_string());
                        }
                        emit(GwOut::Status { state: "connected", detail: "Conectado".into() });
                    } else if event == "RESUMED" {
                        backoff_ms = 1000;
                        emit(GwOut::Status { state: "connected", detail: "Sessão retomada".into() });
                    }
                    emit(GwOut::Dispatch { event, data });
                }
                _ => {}
            }
        }

        if should_stop || stop.load(Ordering::Relaxed) {
            break;
        }
        if sleep_interruptible(Duration::from_millis(backoff_ms), &stop, &cmd_rx) {
            break;
        }
        backoff_ms = (backoff_ms * 2).min(30_000);
    }

    emit(GwOut::Status { state: "disconnected", detail: "Desconectado".into() });
}

fn sleep_interruptible(dur: Duration, stop: &AtomicBool, rx: &Receiver<GwCmd>) -> bool {
    let deadline = Instant::now() + dur;
    while Instant::now() < deadline {
        if stop.load(Ordering::Relaxed) {
            return true;
        }
        if let Ok(GwCmd::Shutdown) = rx.try_recv() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    stop.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compress, Compression, FlushCompress};

    fn compress_sync(comp: &mut Compress, data: &[u8]) -> Vec<u8> {
        let mut out = vec![0u8; data.len() + 1024];
        let mut in_off = 0;
        let mut out_off = 0;
        loop {
            let bi = comp.total_in();
            let bo = comp.total_out();
            if out_off + 1024 > out.len() {
                out.resize(out.len() * 2, 0);
            }
            comp.compress(&data[in_off..], &mut out[out_off..], FlushCompress::Sync).unwrap();
            let ci = (comp.total_in() - bi) as usize;
            let co = (comp.total_out() - bo) as usize;
            in_off += ci;
            out_off += co;
            if in_off >= data.len() && out[..out_off].ends_with(&ZLIB_SUFFIX) {
                break;
            }
        }
        out.truncate(out_off);
        out
    }

    #[test]
    fn zlib_stream_large_multi_payload() {
        // Simula READY enorme (>100 KB) seguido de MESSAGE_CREATE no mesmo stream zlib persistente
        let mut comp = Compress::new(Compression::default(), true);
        let mut inf = ZlibInflater::new();

        let big_payload = format!("{{\"t\":\"READY\",\"d\":\"{}\"}}", "solas-discord-".repeat(9000));
        let z1 = compress_sync(&mut comp, big_payload.as_bytes());
        assert!(z1.ends_with(&ZLIB_SUFFIX));
        // Envia fragmentado em 2 pedaços (como frames WebSocket reais)
        let mid = z1.len() / 2;
        assert!(inf.push(&z1[..mid]).unwrap().is_none());
        let out1 = inf.push(&z1[mid..]).unwrap().unwrap();
        assert_eq!(out1, big_payload);

        let msg2 = "{\"t\":\"MESSAGE_CREATE\",\"d\":{\"id\":\"123\",\"content\":\"olá solas\"}}";
        let z2 = compress_sync(&mut comp, msg2.as_bytes());
        let out2 = inf.push(&z2).unwrap().unwrap();
        assert_eq!(out2, msg2);
    }

    #[test]
    fn parse_resume_urls() {
        let (h, p, path) = parse_wss_url("wss://gateway-us-east1-b.discord.gg").unwrap();
        assert_eq!(h, "gateway-us-east1-b.discord.gg");
        assert_eq!(p, 443);
        assert!(path.contains("compress=zlib-stream"));
    }
}

//! Motor de Voz nativo do Discord em Rust puro para o Solas.
//!
//! - Voice Gateway v8 sobre TLS (`rustls` + `tungstenite`) com Heartbeat `seq_ack` e latência real.
//! - Criptografia ponta a ponta obrigatória **DAVE v1 (MLS + SFrame)** via `davey` (100% Rust).
//! - Transporte UDP com IP Discovery + AEAD **`aead_xchacha20_poly1305_rtpsize`** (`chacha20poly1305`).
//! - Codec **Opus** 48 kHz estéreo em Rust puro (`rusty-opus`, SIMD AVX2/SSE2, zero C/CMake).
//! - Captura e reprodução de áudio nativas do Windows via **WASAPI** (`cpal`), com seleção de
//!   dispositivos, volume individual por participante, mute local, VAD / Push-to-Talk e teste de mic.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use davey::{DaveSession, MediaType, ProposalsOperationType, OPUS_SILENCE_PACKET};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use rusty_opus::{Application, OpusDecoder, OpusEncoder};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::io;
use std::net::{TcpStream, ToSocketAddrs, UdpSocket};
use std::num::NonZeroU16;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tungstenite::handshake::client::generate_key;
use tungstenite::http::Request;
use tungstenite::{Message, WebSocket};

use super::protocol::USER_AGENT;

const OPUS_RATE: i32 = 48_000;
const OPUS_CHANNELS: usize = 2;
const OPUS_FRAME: usize = 960; // 20 ms @ 48 kHz (TX)
const OPUS_FRAME_SAMPLES: usize = OPUS_FRAME * OPUS_CHANNELS; // 1920 f32
const MAX_OPUS_FRAME: usize = 5760; // 120 ms @ 48 kHz (RFC 6716 máx. — suporta 10/20/40/60/120ms!)
const MAX_OPUS_SAMPLES: usize = MAX_OPUS_FRAME * OPUS_CHANNELS; // 11520 f32
const MIX_FRAME: usize = 480; // 10 ms @ 48 kHz (tick de mistura suave)
const MIX_FRAME_SAMPLES: usize = MIX_FRAME * OPUS_CHANNELS; // 960 f32
const VOICE_OP_IDENTIFY: u64 = 0;
const VOICE_OP_SELECT_PROTOCOL: u64 = 1;
const VOICE_OP_READY: u64 = 2;
const VOICE_OP_HEARTBEAT: u64 = 3;
const VOICE_OP_SESSION_DESC: u64 = 4;
const VOICE_OP_SPEAKING: u64 = 5;
const VOICE_OP_HEARTBEAT_ACK: u64 = 6;
const VOICE_OP_HELLO: u64 = 8;
const VOICE_OP_CLIENTS_CONNECT: u64 = 11;
const VOICE_OP_CLIENT_CONNECT: u64 = 12;
const VOICE_OP_CLIENT_DISCONNECT: u64 = 13;
const VOICE_OP_DAVE_PREPARE_TRANSITION: u64 = 21;
const VOICE_OP_DAVE_EXECUTE_TRANSITION: u64 = 22;
const VOICE_OP_DAVE_TRANSITION_READY: u64 = 23;
const VOICE_OP_DAVE_PREPARE_EPOCH: u64 = 24;
const VOICE_OP_DAVE_INVALID_COMMIT_WELCOME: u64 = 31;

const BIN_OP_EXT_SENDER: u8 = 25;
const BIN_OP_KEY_PACKAGE: u8 = 26;
const BIN_OP_PROPOSALS: u8 = 27;
const BIN_OP_COMMIT_WELCOME: u8 = 28;
const BIN_OP_ANNOUNCE_COMMIT: u8 = 29;
const BIN_OP_WELCOME: u8 = 30;

pub type VoiceEmit = Arc<dyn Fn(&str, Value) + Send + Sync>;

#[derive(Clone, Debug)]
pub struct VoiceSettings {
    pub input_device: Option<String>,
    pub output_device: Option<String>,
    pub input_volume: f32,    // 0.0 ..= 2.0
    pub output_volume: f32,   // 0.0 ..= 2.0
    pub vad_threshold: f32,   // 0.002 ..= 0.15
    pub ptt_mode: bool,
    pub ptt_vk: u32,          // Windows Virtual-Key para Push-to-Talk global (0 = desativado)
    pub ptm_vk: u32,          // Windows Virtual-Key para Push-to-Mute global (0 = desativado)
    pub self_mute: bool,
    pub self_deaf: bool,
    pub user_volumes: HashMap<String, f32>, // user_id -> 0.0 ..= 2.0
    pub muted_users: HashMap<String, bool>, // user_id -> local mute
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            input_device: None,
            output_device: None,
            input_volume: 1.0,
            output_volume: 1.0,
            vad_threshold: 0.015,
            ptt_mode: false,
            ptt_vk: 0,
            ptm_vk: 0,
            self_mute: false,
            self_deaf: false,
            user_volumes: HashMap::new(),
            muted_users: HashMap::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct VoiceTarget {
    pub guild_id: Option<String>, // None para chamada em DM / Grupo
    pub channel_id: String,
    pub user_id: String,
    pub session_id: String,
    pub token: String,
    pub endpoint: String,
}

enum VoiceCmd {
    SendSpeaking(bool),
    RebuildAudio,
    Shutdown,
}

struct ActiveVoice {
    target: VoiceTarget,
    stop: Arc<AtomicBool>,
    tx: Sender<VoiceCmd>,
}

#[derive(Clone)]
struct PendingServer {
    user_id: String,
    guild_id: Option<String>,
    channel_id: Option<String>,
    token: String,
    endpoint: String,
}

pub struct VoiceManager {
    settings: Arc<Mutex<VoiceSettings>>,
    ptt_active: Arc<AtomicBool>,
    active: Mutex<Option<ActiveVoice>>,
    pending_guild: Mutex<Option<Option<String>>>,
    pending_channel: Mutex<Option<String>>,
    pending_session: Mutex<Option<String>>,
    pending_server: Mutex<Option<PendingServer>>,
    mic_test_stop: Mutex<Option<Arc<AtomicBool>>>,
    emit: VoiceEmit,
}

impl VoiceManager {
    pub fn new(emit: VoiceEmit) -> Self {
        Self {
            settings: Arc::new(Mutex::new(VoiceSettings::default())),
            ptt_active: Arc::new(AtomicBool::new(false)),
            active: Mutex::new(None),
            pending_guild: Mutex::new(None),
            pending_channel: Mutex::new(None),
            pending_session: Mutex::new(None),
            pending_server: Mutex::new(None),
            mic_test_stop: Mutex::new(None),
            emit,
        }
    }

    pub fn list_devices(&self) -> Value {
        let host = cpal::default_host();
        let def_in = host.default_input_device().map(|d| d.to_string());
        let def_out = host.default_output_device().map(|d| d.to_string());
        let mut inputs = Vec::new();
        if let Ok(devs) = host.input_devices() {
            for d in devs {
                let name = d.to_string();
                if !name.is_empty() && !inputs.iter().any(|x: &Value| x["name"].as_str() == Some(&name)) {
                    inputs.push(json!({ "name": name, "default": def_in.as_deref() == Some(&name) }));
                }
            }
        }
        let mut outputs = Vec::new();
        if let Ok(devs) = host.output_devices() {
            for d in devs {
                let name = d.to_string();
                if !name.is_empty() && !outputs.iter().any(|x: &Value| x["name"].as_str() == Some(&name)) {
                    outputs.push(json!({ "name": name, "default": def_out.as_deref() == Some(&name) }));
                }
            }
        }
        let cur = self.settings.lock().unwrap().clone();
        json!({
            "inputs": inputs,
            "outputs": outputs,
            "inputDevice": cur.input_device,
            "outputDevice": cur.output_device,
            "inputVolume": cur.input_volume,
            "outputVolume": cur.output_volume,
            "vadThreshold": cur.vad_threshold,
            "pttMode": cur.ptt_mode,
        })
    }

    pub fn begin_join(&self, guild_id: Option<String>, channel_id: String) {
        self.stop_active(false);
        *self.pending_guild.lock().unwrap() = Some(guild_id.clone());
        *self.pending_channel.lock().unwrap() = Some(channel_id.clone());
        *self.pending_session.lock().unwrap() = None;
        (self.emit)(
            "voiceConn",
            json!({
                "state": "connecting",
                "guild_id": guild_id,
                "channel_id": channel_id,
                "detail": "Aguardando servidor de voz…",
                "self_mute": self.settings.lock().unwrap().self_mute,
                "self_deaf": self.settings.lock().unwrap().self_deaf,
            }),
        );
    }

    pub fn on_my_voice_state(&self, channel_id: Option<&str>, session_id: Option<&str>) {
        if channel_id.is_none() {
            // Fomos desconectados do canal pelo servidor ou por outro cliente
            let was_active = self.active.lock().unwrap().is_some() || self.pending_channel.lock().unwrap().is_some();
            if was_active {
                self.stop_active(true);
            }
            return;
        }
        if let Some(sid) = session_id {
            if !sid.is_empty() {
                *self.pending_session.lock().unwrap() = Some(sid.to_string());
            }
        }
        if let Some(cid) = channel_id {
            *self.pending_channel.lock().unwrap() = Some(cid.to_string());
        }
        self.try_launch_pending();
    }

    pub fn on_voice_server_update(
        &self,
        user_id: &str,
        guild_id: Option<&str>,
        channel_id_from_ev: Option<&str>,
        token: &str,
        endpoint: Option<&str>,
    ) {
        let Some(ep) = endpoint.filter(|s| !s.is_empty()) else {
            return;
        };
        if user_id.is_empty() || token.is_empty() {
            return;
        }
        *self.pending_server.lock().unwrap() = Some(PendingServer {
            user_id: user_id.to_string(),
            guild_id: guild_id.map(String::from),
            channel_id: channel_id_from_ev.map(String::from),
            token: token.to_string(),
            endpoint: ep.to_string(),
        });
        self.try_launch_pending();
    }

    fn try_launch_pending(&self) {
        let sid = self.pending_session.lock().unwrap().clone();
        let srv = self.pending_server.lock().unwrap().clone();
        let (Some(sid), Some(srv)) = (sid, srv) else {
            return;
        };
        let pend_ch = self.pending_channel.lock().unwrap().clone();
        let pend_g = self.pending_guild.lock().unwrap().clone().flatten();
        let channel_id = srv.channel_id.or(pend_ch).unwrap_or_default();
        if channel_id.is_empty() {
            return;
        }
        *self.pending_server.lock().unwrap() = None;
        let target = VoiceTarget {
            guild_id: srv.guild_id.or(pend_g),
            channel_id,
            user_id: srv.user_id,
            session_id: sid,
            token: srv.token,
            endpoint: srv.endpoint,
        };
        self.start_session(target);
    }

    fn start_session(&self, target: VoiceTarget) {
        self.stop_active(false);
        self.stop_mic_test();

        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        *self.active.lock().unwrap() = Some(ActiveVoice {
            target: target.clone(),
            stop: stop.clone(),
            tx: tx.clone(),
        });

        let settings = self.settings.clone();
        let ptt = self.ptt_active.clone();
        let emit = self.emit.clone();

        std::thread::Builder::new()
            .name("solas-discord-voice".into())
            .spawn(move || {
                run_voice_session(target, settings, ptt, stop, tx, rx, emit);
            })
            .ok();
    }

    pub fn leave(&self) {
        self.stop_active(true);
    }

    pub fn stop_active(&self, notify_ui: bool) {
        *self.pending_guild.lock().unwrap() = None;
        *self.pending_channel.lock().unwrap() = None;
        *self.pending_session.lock().unwrap() = None;
        *self.pending_server.lock().unwrap() = None;
        if let Some(av) = self.active.lock().unwrap().take() {
            av.stop.store(true, Ordering::Relaxed);
            let _ = av.tx.send(VoiceCmd::Shutdown);
        }
        if notify_ui {
            (self.emit)(
                "voiceConn",
                json!({ "state": "disconnected", "guild_id": Value::Null, "channel_id": Value::Null }),
            );
        }
    }

    pub fn current_channel(&self) -> Option<(Option<String>, String)> {
        if let Some(av) = self.active.lock().unwrap().as_ref() {
            return Some((av.target.guild_id.clone(), av.target.channel_id.clone()));
        }
        let ch = self.pending_channel.lock().unwrap().clone()?;
        let g = self.pending_guild.lock().unwrap().clone().flatten();
        Some((g, ch))
    }

    pub fn get_mute_deaf(&self) -> (bool, bool) {
        let s = self.settings.lock().unwrap();
        (s.self_mute, s.self_deaf)
    }

    pub fn set_mute_deaf(&self, mute: Option<bool>, deaf: Option<bool>) -> (bool, bool) {
        let mut s = self.settings.lock().unwrap();
        if let Some(m) = mute {
            s.self_mute = m;
        }
        if let Some(d) = deaf {
            s.self_deaf = d;
            if d {
                s.self_mute = true;
            } else if mute.is_none() {
                s.self_mute = false;
            }
        }
        let res = (s.self_mute, s.self_deaf);
        drop(s);
        if res.0 {
            if let Some(av) = self.active.lock().unwrap().as_ref() {
                let _ = av.tx.send(VoiceCmd::SendSpeaking(false));
            }
        }
        res
    }

    pub fn update_settings(&self, v: &Value) {
        let mut rebuild = false;
        {
            let mut s = self.settings.lock().unwrap();
            if let Some(id) = v.get("inputDevice") {
                let nv = id.as_str().filter(|x| !x.is_empty()).map(String::from);
                if s.input_device != nv {
                    s.input_device = nv;
                    rebuild = true;
                }
            }
            if let Some(od) = v.get("outputDevice") {
                let nv = od.as_str().filter(|x| !x.is_empty()).map(String::from);
                if s.output_device != nv {
                    s.output_device = nv;
                    rebuild = true;
                }
            }
            if let Some(iv) = v["inputVolume"].as_f64() {
                s.input_volume = (iv as f32).clamp(0.0, 2.0);
            }
            if let Some(ov) = v["outputVolume"].as_f64() {
                s.output_volume = (ov as f32).clamp(0.0, 2.0);
            }
            if let Some(vt) = v["vadThreshold"].as_f64() {
                s.vad_threshold = (vt as f32).clamp(0.001, 0.25);
            }
            if let Some(pm) = v["pttMode"].as_bool() {
                s.ptt_mode = pm;
            }
        }
        if rebuild {
            if let Some(av) = self.active.lock().unwrap().as_ref() {
                let _ = av.tx.send(VoiceCmd::RebuildAudio);
            }
        }
    }

    pub fn set_ptt_active(&self, active: bool) {
        self.ptt_active.store(active, Ordering::Relaxed);
    }

    pub fn set_global_hold_keys(&self, ptt_vk: u32, ptm_vk: u32) {
        let mut s = self.settings.lock().unwrap();
        s.ptt_vk = ptt_vk;
        s.ptm_vk = ptm_vk;
    }

    pub fn set_user_audio(&self, user_id: &str, volume: Option<f32>, muted: Option<bool>) {
        let mut s = self.settings.lock().unwrap();
        if let Some(vol) = volume {
            s.user_volumes.insert(user_id.to_string(), vol.clamp(0.0, 2.0));
        }
        if let Some(m) = muted {
            s.muted_users.insert(user_id.to_string(), m);
        }
    }

    pub fn start_mic_test(&self) {
        self.stop_mic_test();
        let stop = Arc::new(AtomicBool::new(false));
        *self.mic_test_stop.lock().unwrap() = Some(stop.clone());
        let settings = self.settings.clone();
        let emit = self.emit.clone();
        std::thread::Builder::new()
            .name("solas-dc-mictest".into())
            .spawn(move || {
                let host = cpal::default_host();
                let dev_name = settings.lock().unwrap().input_device.clone();
                let dev = pick_input_device(&host, dev_name.as_deref());
                let Some(dev) = dev else {
                    (emit)("micLevel", json!({ "level": 0.0, "error": "Nenhum microfone encontrado." }));
                    return;
                };
                let Ok(cfg) = dev.default_input_config() else { return };
                let chs = cfg.channels() as usize;
                let last_emit = Arc::new(Mutex::new(Instant::now() - Duration::from_secs(1)));
                let stream = build_input_f32(&dev, &cfg, {
                    let settings = settings.clone();
                    let emit = emit.clone();
                    let last_emit = last_emit.clone();
                    move |samples: &[f32]| {
                        let gain = settings.lock().unwrap().input_volume;
                        let rms = compute_rms(samples, chs) * gain;
                        let mut le = last_emit.lock().unwrap();
                        if le.elapsed() >= Duration::from_millis(55) {
                            *le = Instant::now();
                            (emit)("micLevel", json!({ "level": rms.min(1.0) }));
                        }
                    }
                });
                let Ok(stream) = stream else { return };
                let _ = stream.play();
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(80));
                }
                drop(stream);
                (emit)("micLevel", json!({ "level": 0.0 }));
            })
            .ok();
    }

    pub fn stop_mic_test(&self) {
        if let Some(flag) = self.mic_test_stop.lock().unwrap().take() {
            flag.store(true, Ordering::Relaxed);
        }
    }
}

// ───────────────────────── Sessão de Voz (Gateway v8 + DAVE + UDP + Áudio) ─────────────────────────

fn voice_tls_config() -> Arc<ClientConfig> {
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

fn connect_voice_ws(
    endpoint: &str,
) -> Result<WebSocket<StreamOwned<ClientConnection, TcpStream>>, String> {
    let clean = endpoint
        .trim()
        .trim_start_matches("wss://")
        .trim_start_matches("https://");
    let (host, port) = match clean.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.parse::<u16>().unwrap_or(443)),
        None => (clean.to_string(), 443),
    };
    let addr = format!("{host}:{port}")
        .to_socket_addrs()
        .map_err(|_| format!("Falha DNS no servidor de voz ({host})"))?
        .next()
        .ok_or_else(|| "Servidor de voz sem endereço".to_string())?;
    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(10))
        .map_err(|_| "Tempo esgotado ao conectar ao servidor de voz".to_string())?;
    let _ = tcp.set_nodelay(true);
    let _ = tcp.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = tcp.set_write_timeout(Some(Duration::from_secs(10)));

    let server_name = ServerName::try_from(host.clone()).map_err(|_| "Host TLS inválido".to_string())?;
    let conn = ClientConnection::new(voice_tls_config(), server_name)
        .map_err(|_| "Falha TLS na voz".to_string())?;
    let stream = StreamOwned::new(conn, tcp);

    let uri = format!("wss://{host}/?v=8");
    let req = Request::builder()
        .uri(&uri)
        .header("Host", &host)
        .header("Connection", "Upgrade")
        .header("Upgrade", "websocket")
        .header("Sec-WebSocket-Version", "13")
        .header("Sec-WebSocket-Key", generate_key())
        .header("Origin", "https://discord.com")
        .header("User-Agent", USER_AGENT)
        .body(())
        .map_err(|_| "Erro no handshake Voice WS".to_string())?;

    let (ws, _) = tungstenite::client::client(req, stream)
        .map_err(|e| format!("Falha ao conectar Voice WS: {e}"))?;
    let _ = ws.get_ref().sock.set_read_timeout(Some(Duration::from_millis(40)));
    Ok(ws)
}

fn send_ws_json(ws: &mut WebSocket<StreamOwned<ClientConnection, TcpStream>>, val: &Value) -> bool {
    ws.send(Message::Text(val.to_string().into())).is_ok()
}

fn send_ws_bin(ws: &mut WebSocket<StreamOwned<ClientConnection, TcpStream>>, op: u8, payload: &[u8]) -> bool {
    let mut buf = Vec::with_capacity(1 + payload.len());
    buf.push(op);
    buf.extend_from_slice(payload);
    ws.send(Message::Binary(buf.into())).is_ok()
}

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Descobre IP e porta públicos via protocolo IP Discovery do Discord (74 bytes).
fn udp_ip_discovery(sock: &UdpSocket, remote: &str, ssrc: u32) -> Result<(String, u16), String> {
    sock.connect(remote)
        .map_err(|e| format!("Falha UDP connect ({remote}): {e}"))?;
    let mut req = [0u8; 74];
    req[0..2].copy_from_slice(&1u16.to_be_bytes());
    req[2..4].copy_from_slice(&70u16.to_be_bytes());
    req[4..8].copy_from_slice(&ssrc.to_be_bytes());

    let _ = sock.set_read_timeout(Some(Duration::from_secs(3)));
    let mut resp = [0u8; 74];
    for _ in 0..3 {
        let _ = sock.send(&req);
        if let Ok(n) = sock.recv(&mut resp) {
            if n >= 74 && u16::from_be_bytes([resp[0], resp[1]]) == 2 {
                let end = resp[8..72].iter().position(|&b| b == 0).unwrap_or(64);
                let ip = String::from_utf8_lossy(&resp[8..8 + end]).to_string();
                let port = u16::from_be_bytes([resp[72], resp[73]]);
                return Ok((ip, port));
            }
        }
    }
    Err("Tempo esgotado no UDP IP Discovery".into())
}

/// Cifra um pacote RTP de voz no modo `aead_xchacha20_poly1305_rtpsize`.
pub fn encrypt_rtp_xchacha(
    cipher: &XChaCha20Poly1305,
    ssrc: u32,
    seq: u16,
    timestamp: u32,
    nonce_ctr: u32,
    opus_payload: &[u8],
) -> Result<Vec<u8>, ()> {
    let mut hdr = [0u8; 12];
    hdr[0] = 0x80;
    hdr[1] = 0x78; // Opus PT=120
    hdr[2..4].copy_from_slice(&seq.to_be_bytes());
    hdr[4..8].copy_from_slice(&timestamp.to_be_bytes());
    hdr[8..12].copy_from_slice(&ssrc.to_be_bytes());

    let mut nonce = [0u8; 24];
    nonce[..4].copy_from_slice(&nonce_ctr.to_be_bytes());

    let ct = cipher
        .encrypt(
            XNonce::from_slice(&nonce),
            Payload { msg: opus_payload, aad: &hdr },
        )
        .map_err(|_| ())?;

    let mut pkt = Vec::with_capacity(12 + ct.len() + 4);
    pkt.extend_from_slice(&hdr);
    pkt.extend_from_slice(&ct);
    pkt.extend_from_slice(&nonce_ctr.to_be_bytes());
    Ok(pkt)
}

/// Decifra um pacote RTP recebido no modo `aead_xchacha20_poly1305_rtpsize` retornando `(ssrc, seq, timestamp, opus_payload)`.
pub fn decrypt_rtp_xchacha(cipher: &XChaCha20Poly1305, pkt: &[u8]) -> Option<(u32, u16, u32, Vec<u8>)> {
    if pkt.len() < 32 {
        return None;
    }
    // Verifica versão RTP=2 e descarta pacotes RTCP (PT 72..=76 / 200..=204)
    if (pkt[0] >> 6) != 2 {
        return None;
    }
    let pt = pkt[1] & 0x7F;
    if (72..=76).contains(&pt) {
        return None;
    }
    let cc = (pkt[0] & 0x0F) as usize;
    let has_ext = (pkt[0] & 0x10) != 0;
    let has_pad = (pkt[0] & 0x20) != 0;
    let mut aad_len = 12 + cc * 4;
    let mut ext_body_len = 0usize;
    if has_ext {
        if pkt.len() < aad_len + 4 + 20 {
            return None;
        }
        ext_body_len = u16::from_be_bytes([pkt[aad_len + 2], pkt[aad_len + 3]]) as usize * 4;
        aad_len += 4;
    }
    if pkt.len() < aad_len + 16 + 4 {
        return None;
    }

    let seq = u16::from_be_bytes([pkt[2], pkt[3]]);
    let ts = u32::from_be_bytes([pkt[4], pkt[5], pkt[6], pkt[7]]);
    let ssrc = u32::from_be_bytes([pkt[8], pkt[9], pkt[10], pkt[11]]);
    let mut nonce = [0u8; 24];
    nonce[..4].copy_from_slice(&pkt[pkt.len() - 4..]);

    let aad = &pkt[..aad_len];
    let ct = &pkt[aad_len..pkt.len() - 4];
    let mut plain = cipher
        .decrypt(XNonce::from_slice(&nonce), Payload { msg: ct, aad })
        .ok()?;

    if ext_body_len > 0 {
        if plain.len() < ext_body_len {
            return None;
        }
        plain.drain(0..ext_body_len);
    }
    if has_pad && !plain.is_empty() {
        let pad = *plain.last().unwrap() as usize;
        if pad > 0 && pad <= plain.len() {
            plain.truncate(plain.len() - pad);
        }
    }
    Some((ssrc, seq, ts, plain))
}

struct SharedAudioRuntime {
    dave: Arc<Mutex<Option<DaveSession>>>,
    dave_ver: Arc<AtomicU32>,
    ssrc_to_user: Arc<Mutex<HashMap<u32, u64>>>,
    audio_stop: Arc<AtomicBool>,
    udp: Arc<UdpSocket>,
    cipher: Arc<XChaCha20Poly1305>,
    my_ssrc: u32,
}

fn run_voice_session(
    target: VoiceTarget,
    settings: Arc<Mutex<VoiceSettings>>,
    ptt_active: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    cmd_tx: Sender<VoiceCmd>,
    cmd_rx: Receiver<VoiceCmd>,
    emit: VoiceEmit,
) {
    let emit_state = |st: &str, detail: &str, ping: Option<u64>, e2ee: bool, code: Option<&str>| {
        let (mute, deaf) = {
            let s = settings.lock().unwrap();
            (s.self_mute, s.self_deaf)
        };
        (emit)(
            "voiceConn",
            json!({
                "state": st,
                "guild_id": target.guild_id,
                "channel_id": target.channel_id,
                "detail": detail,
                "ping": ping,
                "e2ee": e2ee,
                "privacyCode": code,
                "self_mute": mute,
                "self_deaf": deaf,
            }),
        );
    };

    emit_state("connecting", "Conectando ao Voice Gateway v8…", None, false, None);

    let mut ws = match connect_voice_ws(&target.endpoint) {
        Ok(w) => w,
        Err(e) => {
            emit_state("error", &e, None, false, None);
            return;
        }
    };

    let server_id = target
        .guild_id
        .as_deref()
        .unwrap_or(&target.channel_id)
        .to_string();
    let user_id_u64 = target.user_id.parse::<u64>().unwrap_or(0);
    let channel_id_u64 = target.channel_id.parse::<u64>().unwrap_or(0);

    // OP 0 Identify com suporte a DAVE v1 (obrigatório desde março/2026)
    let identify = json!({
        "op": VOICE_OP_IDENTIFY,
        "d": {
            "server_id": server_id,
            "user_id": target.user_id,
            "session_id": target.session_id,
            "token": target.token,
            "max_dave_protocol_version": 1,
        }
    });
    if !send_ws_json(&mut ws, &identify) {
        emit_state("error", "Falha ao enviar Identify de voz", None, false, None);
        return;
    }

    let dave: Arc<Mutex<Option<DaveSession>>> = Arc::new(Mutex::new(
        NonZeroU16::new(1).and_then(|v| {
            let mut s = DaveSession::new(v, user_id_u64, channel_id_u64, None).ok()?;
            s.set_passthrough_mode(true, Some(10));
            Some(s)
        }),
    ));
    let dave_ver = Arc::new(AtomicU32::new(0));
    let ssrc_to_user: Arc<Mutex<HashMap<u32, u64>>> = Arc::new(Mutex::new(HashMap::new()));

    let mut hb_interval = Duration::from_secs(15);
    let mut last_hb = Instant::now();
    let mut hb_sent_at: Option<Instant> = None;
    let mut last_ping: Option<u64> = None;
    let mut seq_ack: i64 = -1;
    let mut my_ssrc: u32 = 0;
    let mut voice_udp: Option<Arc<UdpSocket>> = None;
    let mut audio_rt: Option<SharedAudioRuntime> = None;
    let mut key_pkg_sent = false;
    let mut protocol_selected = false;

    let send_key_pkg = |ws: &mut WebSocket<StreamOwned<ClientConnection, TcpStream>>,
                        dave: &Arc<Mutex<Option<DaveSession>>>,
                        sent_flag: &mut bool| {
        if let Ok(mut guard) = dave.lock() {
            if let Some(ds) = guard.as_mut() {
                if let Ok(kp) = ds.create_key_package() {
                    let _ = send_ws_bin(ws, BIN_OP_KEY_PACKAGE, &kp);
                    *sent_flag = true;
                }
            }
        }
    };

    while !stop.load(Ordering::Relaxed) {
        // Comandos internos (fala, troca de dispositivo, shutdown)
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                VoiceCmd::Shutdown => {
                    stop.store(true, Ordering::Relaxed);
                    break;
                }
                VoiceCmd::SendSpeaking(on) => {
                    if my_ssrc != 0 {
                        let _ = send_ws_json(
                            &mut ws,
                            &json!({
                                "op": VOICE_OP_SPEAKING,
                                "d": { "speaking": if on { 1 } else { 0 }, "delay": 0, "ssrc": my_ssrc }
                            }),
                        );
                        (emit)(
                            "voiceSpeaking",
                            json!({ "user_id": target.user_id, "speaking": on }),
                        );
                    }
                }
                VoiceCmd::RebuildAudio => {
                    if let Some(rt) = audio_rt.take() {
                        rt.audio_stop.store(true, Ordering::Relaxed);
                        std::thread::sleep(Duration::from_millis(60));
                        audio_rt = Some(spawn_audio_threads(
                            rt.udp,
                            rt.cipher,
                            rt.my_ssrc,
                            rt.dave,
                            rt.dave_ver,
                            rt.ssrc_to_user,
                            settings.clone(),
                            ptt_active.clone(),
                            cmd_tx.clone(),
                            emit.clone(),
                        ));
                    }
                }
            }
        }
        if stop.load(Ordering::Relaxed) {
            break;
        }

        // Heartbeat v8 com `seq_ack`
        if last_hb.elapsed() >= hb_interval {
            last_hb = Instant::now();
            hb_sent_at = Some(last_hb);
            let hb = json!({
                "op": VOICE_OP_HEARTBEAT,
                "d": { "t": now_millis(), "seq_ack": seq_ack }
            });
            if !send_ws_json(&mut ws, &hb) {
                break;
            }
        }

        match ws.read() {
            Ok(Message::Text(txt)) => {
                let Ok(v) = serde_json::from_str::<Value>(&txt) else { continue };
                if let Some(seq) = v["seq"].as_i64() {
                    seq_ack = seq;
                }
                let op = v["op"].as_u64().unwrap_or(999);
                let d = &v["d"];

                match op {
                    VOICE_OP_HELLO => {
                        let ms = d["heartbeat_interval"].as_u64().unwrap_or(13750).clamp(3000, 45000);
                        hb_interval = Duration::from_millis(ms);
                        last_hb = Instant::now() - hb_interval + Duration::from_millis(400);
                    }

                    VOICE_OP_HEARTBEAT_ACK => {
                        if let Some(t0) = hb_sent_at.take() {
                            let ms = t0.elapsed().as_millis() as u64;
                            last_ping = Some(ms);
                            let (e2ee, code) = dave
                                .lock()
                                .ok()
                                .and_then(|g| {
                                    g.as_ref().map(|ds| (ds.can_encrypt(), ds.voice_privacy_code().map(String::from)))
                                })
                                .unwrap_or((false, None));
                            emit_state("connected", "Voz conectada", Some(ms), e2ee, code.as_deref());
                        }
                    }

                    VOICE_OP_READY => {
                        if protocol_selected {
                            continue;
                        }
                        my_ssrc = d["ssrc"].as_u64().unwrap_or(0) as u32;
                        let ip = d["ip"].as_str().unwrap_or("");
                        let port = d["port"].as_u64().unwrap_or(0) as u16;
                        emit_state("connecting", "Negociando UDP e criptografia…", last_ping, false, None);

                        let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
                            emit_state("error", "Falha ao abrir socket UDP local", None, false, None);
                            break;
                        };
                        let remote = format!("{ip}:{port}");
                        match udp_ip_discovery(&sock, &remote, my_ssrc) {
                            Ok((ext_ip, ext_port)) => {
                                let _ = sock.set_read_timeout(Some(Duration::from_millis(12)));
                                voice_udp = Some(Arc::new(sock));
                                protocol_selected = true;
                                let sel = json!({
                                    "op": VOICE_OP_SELECT_PROTOCOL,
                                    "d": {
                                        "protocol": "udp",
                                        "data": {
                                            "address": ext_ip,
                                            "port": ext_port,
                                            "mode": "aead_xchacha20_poly1305_rtpsize",
                                        }
                                    }
                                });
                                let _ = send_ws_json(&mut ws, &sel);
                            }
                            Err(e) => {
                                emit_state("error", &e, None, false, None);
                                break;
                            }
                        }
                    }

                    VOICE_OP_SESSION_DESC => {
                        let dv = d["dave_protocol_version"].as_u64().unwrap_or(0) as u32;
                        dave_ver.store(dv, Ordering::Relaxed);
                        if dv > 0 && !key_pkg_sent {
                            if let Some(nz) = NonZeroU16::new(dv as u16) {
                                if let Ok(mut g) = dave.lock() {
                                    if g.is_none() {
                                        if let Ok(mut ds) = DaveSession::new(nz, user_id_u64, channel_id_u64, None) {
                                            ds.set_passthrough_mode(true, Some(10));
                                            *g = Some(ds);
                                        }
                                    }
                                }
                            }
                            send_key_pkg(&mut ws, &dave, &mut key_pkg_sent);
                        }

                        if let Some(arr) = d["secret_key"].as_array() {
                            if arr.len() == 32 {
                                let mut key = [0u8; 32];
                                for (i, b) in arr.iter().enumerate() {
                                    key[i] = b.as_u64().unwrap_or(0) as u8;
                                }
                                let cipher = Arc::new(XChaCha20Poly1305::new((&key).into()));
                                if let Some(sock) = voice_udp.clone() {
                                    if let Some(old) = audio_rt.take() {
                                        old.audio_stop.store(true, Ordering::Relaxed);
                                    }
                                    audio_rt = Some(spawn_audio_threads(
                                        sock,
                                        cipher,
                                        my_ssrc,
                                        dave.clone(),
                                        dave_ver.clone(),
                                        ssrc_to_user.clone(),
                                        settings.clone(),
                                        ptt_active.clone(),
                                        cmd_tx.clone(),
                                        emit.clone(),
                                    ));
                                    let (e2ee, code) = dave
                                        .lock()
                                        .ok()
                                        .and_then(|g| g.as_ref().map(|ds| (ds.can_encrypt(), ds.voice_privacy_code().map(String::from))))
                                        .unwrap_or((false, None));
                                    emit_state("connected", "Voz conectada", last_ping, e2ee, code.as_deref());
                                }
                            }
                        }
                    }

                    VOICE_OP_SPEAKING => {
                        let ssrc = d["ssrc"].as_u64().unwrap_or(0) as u32;
                        let uid_str = d["user_id"].as_str().unwrap_or("");
                        let speaking = d["speaking"].as_u64().unwrap_or(0) != 0;
                        if let Ok(uid) = uid_str.parse::<u64>() {
                            if ssrc != 0 {
                                ssrc_to_user.lock().unwrap().insert(ssrc, uid);
                            }
                            (emit)(
                                "voiceSpeaking",
                                json!({ "user_id": uid_str, "speaking": speaking }),
                            );
                        }
                    }

                    VOICE_OP_CLIENT_CONNECT => {
                        let ssrc = d["audio_ssrc"]
                            .as_u64()
                            .or_else(|| d["ssrc"].as_u64())
                            .unwrap_or(0) as u32;
                        if let Some(uid_str) = d["user_id"].as_str() {
                            if let Ok(uid) = uid_str.parse::<u64>() {
                                if ssrc != 0 {
                                    ssrc_to_user.lock().unwrap().insert(ssrc, uid);
                                }
                            }
                        }
                    }

                    VOICE_OP_CLIENTS_CONNECT => {
                        // Lista de usuários conectados na chamada (usada pelo DAVE se necessário)
                    }

                    VOICE_OP_CLIENT_DISCONNECT => {
                        if let Some(uid_str) = d["user_id"].as_str() {
                            if let Ok(uid) = uid_str.parse::<u64>() {
                                ssrc_to_user.lock().unwrap().retain(|_, v| *v != uid);
                            }
                            (emit)("voiceSpeaking", json!({ "user_id": uid_str, "speaking": false }));
                        }
                    }

                    VOICE_OP_DAVE_PREPARE_TRANSITION => {
                        let pv = d["protocol_version"].as_u64().unwrap_or(0) as u16;
                        let tid = d["transition_id"].as_u64().unwrap_or(0) as u16;
                        dave_ver.store(pv as u32, Ordering::Relaxed);
                        if let Ok(mut g) = dave.lock() {
                            if let Some(ds) = g.as_mut() {
                                if pv == 0 {
                                    ds.set_passthrough_mode(true, Some(10));
                                }
                                let _ = ds.prepare_transition(tid, pv);
                            }
                        }
                        if tid != 0 {
                            let _ = send_ws_json(&mut ws, &json!({ "op": VOICE_OP_DAVE_TRANSITION_READY, "d": { "transition_id": tid } }));
                        }
                    }

                    VOICE_OP_DAVE_EXECUTE_TRANSITION => {
                        let tid = d["transition_id"].as_u64().unwrap_or(0) as u16;
                        let (e2ee, code) = if let Ok(mut g) = dave.lock() {
                            if let Some(ds) = g.as_mut() {
                                let _ = ds.execute_transition(tid);
                                if ds.can_encrypt() {
                                    ds.set_passthrough_mode(false, Some(10));
                                }
                                (ds.can_encrypt(), ds.voice_privacy_code().map(String::from))
                            } else {
                                (false, None)
                            }
                        } else {
                            (false, None)
                        };
                        emit_state("connected", "Voz conectada", last_ping, e2ee, code.as_deref());
                    }

                    VOICE_OP_DAVE_PREPARE_EPOCH => {
                        let pv = d["protocol_version"].as_u64().unwrap_or(0) as u16;
                        let epoch = d["epoch"].as_u64().unwrap_or(0);
                        dave_ver.store(pv as u32, Ordering::Relaxed);
                        if epoch == 1 && pv > 0 {
                            if let Some(nz) = NonZeroU16::new(pv) {
                                if let Ok(mut g) = dave.lock() {
                                    match g.as_mut() {
                                        Some(ds) => {
                                            let _ = ds.reinit(nz, user_id_u64, channel_id_u64, None);
                                        }
                                        None => {
                                            if let Ok(mut ds) = DaveSession::new(nz, user_id_u64, channel_id_u64, None) {
                                                ds.set_passthrough_mode(true, Some(10));
                                                *g = Some(ds);
                                            }
                                        }
                                    }
                                }
                                key_pkg_sent = false;
                                send_key_pkg(&mut ws, &dave, &mut key_pkg_sent);
                            }
                        }
                    }

                    _ => {}
                }
            }

            Ok(Message::Binary(bin)) => {
                if bin.len() < 3 {
                    continue;
                }
                let seq = u16::from_be_bytes([bin[0], bin[1]]) as i64;
                seq_ack = seq;
                let op = bin[2];
                let payload = &bin[3..];

                match op {
                    BIN_OP_EXT_SENDER => {
                        if let Ok(mut g) = dave.lock() {
                            if g.is_none() {
                                if let Some(nz) = NonZeroU16::new(1) {
                                    if let Ok(mut ds) = DaveSession::new(nz, user_id_u64, channel_id_u64, None) {
                                        ds.set_passthrough_mode(true, Some(10));
                                        *g = Some(ds);
                                    }
                                }
                            }
                            if let Some(ds) = g.as_mut() {
                                let _ = ds.set_external_sender(payload);
                            }
                        }
                        if !key_pkg_sent {
                            send_key_pkg(&mut ws, &dave, &mut key_pkg_sent);
                        }
                    }

                    BIN_OP_PROPOSALS => {
                        if payload.len() < 2 {
                            continue;
                        }
                        let op_type = if payload[0] == 1 {
                            ProposalsOperationType::REVOKE
                        } else {
                            ProposalsOperationType::APPEND
                        };
                        let res = dave
                            .lock()
                            .ok()
                            .and_then(|mut g| g.as_mut().and_then(|ds| ds.process_proposals(op_type, &payload[1..], None).ok()))
                            .flatten();
                        if let Some(cw) = res {
                            let mut body = cw.commit;
                            if let Some(w) = cw.welcome {
                                body.extend_from_slice(&w);
                            }
                            let _ = send_ws_bin(&mut ws, BIN_OP_COMMIT_WELCOME, &body);
                        }
                    }

                    BIN_OP_ANNOUNCE_COMMIT => {
                        if payload.len() < 3 {
                            continue;
                        }
                        let tid = u16::from_be_bytes([payload[0], payload[1]]);
                        let dv = dave_ver.load(Ordering::Relaxed).max(1) as u16;
                        let ok = dave
                            .lock()
                            .ok()
                            .and_then(|mut g| {
                                let ds = g.as_mut()?;
                                match ds.process_commit(&payload[2..]) {
                                    Ok(true) => {
                                        let _ = ds.prepare_transition(tid, dv);
                                        Some(true)
                                    }
                                    Ok(false) => Some(false),
                                    Err(_) => None,
                                }
                            });
                        match ok {
                            Some(true) => {
                                if tid != 0 {
                                    let _ = send_ws_json(&mut ws, &json!({ "op": VOICE_OP_DAVE_TRANSITION_READY, "d": { "transition_id": tid } }));
                                } else if let Ok(mut g) = dave.lock() {
                                    if let Some(ds) = g.as_mut() {
                                        let _ = ds.execute_transition(0);
                                        if ds.can_encrypt() {
                                            ds.set_passthrough_mode(false, Some(5));
                                        }
                                        let code = ds.voice_privacy_code().map(String::from);
                                        emit_state("connected", "Voz conectada", last_ping, ds.can_encrypt(), code.as_deref());
                                    }
                                }
                            }
                            Some(false) => {}
                            None => {
                                let _ = send_ws_json(&mut ws, &json!({ "op": VOICE_OP_DAVE_INVALID_COMMIT_WELCOME, "d": { "transition_id": tid } }));
                                if let Some(nz) = NonZeroU16::new(dv) {
                                    if let Ok(mut g) = dave.lock() {
                                        if let Some(ds) = g.as_mut() {
                                            let _ = ds.reinit(nz, user_id_u64, channel_id_u64, None);
                                        }
                                    }
                                    key_pkg_sent = false;
                                    send_key_pkg(&mut ws, &dave, &mut key_pkg_sent);
                                }
                            }
                        }
                    }

                    BIN_OP_WELCOME => {
                        if payload.len() < 3 {
                            continue;
                        }
                        let tid = u16::from_be_bytes([payload[0], payload[1]]);
                        let dv = dave_ver.load(Ordering::Relaxed).max(1) as u16;
                        let ok = dave
                            .lock()
                            .ok()
                            .map(|mut g| {
                                if let Some(ds) = g.as_mut() {
                                    if ds.process_welcome(&payload[2..], None).is_ok() {
                                        let _ = ds.prepare_transition(tid, dv);
                                        return true;
                                    }
                                }
                                false
                            })
                            .unwrap_or(false);
                        if ok {
                            if tid != 0 {
                                let _ = send_ws_json(&mut ws, &json!({ "op": VOICE_OP_DAVE_TRANSITION_READY, "d": { "transition_id": tid } }));
                            } else if let Ok(mut g) = dave.lock() {
                                if let Some(ds) = g.as_mut() {
                                    let _ = ds.execute_transition(0);
                                    if ds.can_encrypt() {
                                        ds.set_passthrough_mode(false, Some(5));
                                    }
                                    let code = ds.voice_privacy_code().map(String::from);
                                    emit_state("connected", "Voz conectada", last_ping, ds.can_encrypt(), code.as_deref());
                                }
                            }
                        } else {
                            let _ = send_ws_json(&mut ws, &json!({ "op": VOICE_OP_DAVE_INVALID_COMMIT_WELCOME, "d": { "transition_id": tid } }));
                            if let Some(nz) = NonZeroU16::new(dv) {
                                if let Ok(mut g) = dave.lock() {
                                    if let Some(ds) = g.as_mut() {
                                        let _ = ds.reinit(nz, user_id_u64, channel_id_u64, None);
                                    }
                                }
                                key_pkg_sent = false;
                                send_key_pkg(&mut ws, &dave, &mut key_pkg_sent);
                            }
                        }
                    }

                    _ => {}
                }
            }

            Ok(Message::Ping(p)) => {
                let _ = ws.send(Message::Pong(p));
            }
            Ok(Message::Close(frame)) => {
                let code = frame.as_ref().map(|f| u16::from(f.code)).unwrap_or(0);
                if !stop.load(Ordering::Relaxed) {
                    emit_state("error", &format!("Conexão de voz encerrada (código {code})"), None, false, None);
                }
                break;
            }
            Err(tungstenite::Error::Io(ref e))
                if e.kind() == io::ErrorKind::WouldBlock || e.kind() == io::ErrorKind::TimedOut => {}
            Err(_) => {
                if !stop.load(Ordering::Relaxed) {
                    emit_state("error", "Conexão de voz interrompida", None, false, None);
                }
                break;
            }
            _ => {}
        }
    }

    if let Some(rt) = audio_rt.take() {
        rt.audio_stop.store(true, Ordering::Relaxed);
    }
    let _ = ws.close(None);
}

// ───────────────────────── Threads de Áudio WASAPI + Opus + UDP ─────────────────────────

#[allow(clippy::too_many_arguments)]
fn spawn_audio_threads(
    udp: Arc<UdpSocket>,
    cipher: Arc<XChaCha20Poly1305>,
    my_ssrc: u32,
    dave: Arc<Mutex<Option<DaveSession>>>,
    dave_ver: Arc<AtomicU32>,
    ssrc_to_user: Arc<Mutex<HashMap<u32, u64>>>,
    settings: Arc<Mutex<VoiceSettings>>,
    ptt_active: Arc<AtomicBool>,
    cmd_tx: Sender<VoiceCmd>,
    emit: VoiceEmit,
) -> SharedAudioRuntime {
    let audio_stop = Arc::new(AtomicBool::new(false));
    let nonce_ctr = Arc::new(AtomicU32::new(1));

    // Buffer de mistura de saída (48 kHz estéreo) compartilhado entre UDP RX e WASAPI Output
    let out_ring: Arc<Mutex<VecDeque<f32>>> = Arc::new(Mutex::new(VecDeque::with_capacity(OPUS_FRAME_SAMPLES * 8)));

    // 1. Thread de Captura (WASAPI Input -> resample 48kHz -> VAD/PTT -> Opus -> DAVE -> XChaCha20 -> UDP)
    {
        let stop = audio_stop.clone();
        let udp = udp.clone();
        let cipher = cipher.clone();
        let dave = dave.clone();
        let dave_ver = dave_ver.clone();
        let settings = settings.clone();
        let ptt_active = ptt_active.clone();
        let cmd_tx = cmd_tx.clone();
        let nonce_ctr = nonce_ctr.clone();
        let emit = emit.clone();

        std::thread::Builder::new()
            .name("solas-dc-voice-tx".into())
            .spawn(move || {
                let host = cpal::default_host();
                let dev_name = settings.lock().unwrap().input_device.clone();
                let Some(dev) = pick_input_device(&host, dev_name.as_deref()) else {
                    return;
                };
                let Ok(cfg) = dev.default_input_config() else { return };
                let in_rate = cfg.sample_rate() as f64;
                let in_chs = cfg.channels() as usize;

                let (pcm_tx, pcm_rx) = mpsc::sync_channel::<Vec<f32>>(16);
                let stream = build_input_f32(&dev, &cfg, move |samples: &[f32]| {
                    let _ = pcm_tx.try_send(samples.to_vec());
                });
                let Ok(stream) = stream else { return };
                let _ = stream.play();

                let Ok(mut enc) = OpusEncoder::new(OPUS_RATE, OPUS_CHANNELS, Application::Voip) else {
                    return;
                };
                enc.bitrate_bps = 64_000;
                enc.use_inband_fec = true;
                enc.packet_loss_perc = 5;

                let mut resamp_buf: Vec<f32> = Vec::with_capacity(OPUS_FRAME_SAMPLES * 4);
                let mut resamp_pos: f64 = 0.0;
                let ratio = in_rate / (OPUS_RATE as f64);
                let mut stereo_in: Vec<f32> = Vec::new();
                let mut opus_out = [0u8; 1500];
                let mut rtp_seq: u16 = 1;
                let mut rtp_ts: u32 = 0;
                let mut speaking = false;
                let mut hangover: u32 = 0;
                let mut silence_left: u8 = 0;
                let mut prev_ptt_down = false;
                let mut last_meter = Instant::now();
                let mut last_keepalive = Instant::now();

                while !stop.load(Ordering::Relaxed) {
                    match pcm_rx.recv_timeout(Duration::from_millis(25)) {
                        Ok(chunk) => {
                            // Converte entrada para estéreo intercalado no sample rate original
                            let frames = chunk.len() / in_chs.max(1);
                            stereo_in.reserve(frames * 2);
                            for f in 0..frames {
                                let l = chunk[f * in_chs];
                                let r = if in_chs > 1 { chunk[f * in_chs + 1] } else { l };
                                stereo_in.push(l);
                                stereo_in.push(r);
                            }
                            // Reamostragem linear para 48 kHz estéreo
                            let avail_frames = stereo_in.len() / 2;
                            if avail_frames >= 2 {
                                while (resamp_pos as usize) + 1 < avail_frames {
                                    let idx = resamp_pos as usize;
                                    let frac = (resamp_pos - idx as f64) as f32;
                                    let l0 = stereo_in[idx * 2];
                                    let r0 = stereo_in[idx * 2 + 1];
                                    let l1 = stereo_in[(idx + 1) * 2];
                                    let r1 = stereo_in[(idx + 1) * 2 + 1];
                                    resamp_buf.push(l0 + (l1 - l0) * frac);
                                    resamp_buf.push(r0 + (r1 - r0) * frac);
                                    resamp_pos += ratio;
                                }
                                let consumed = resamp_pos as usize;
                                if consumed > 0 {
                                    let drain = (consumed * 2).min(stereo_in.len());
                                    stereo_in.drain(0..drain);
                                    resamp_pos -= consumed as f64;
                                }
                            }

                            while resamp_buf.len() >= OPUS_FRAME_SAMPLES {
                                let mut frame: Vec<f32> = resamp_buf.drain(0..OPUS_FRAME_SAMPLES).collect();
                                let (gain, vad_th, ptt_mode, base_muted, ptt_vk, ptm_vk) = {
                                    let s = settings.lock().unwrap();
                                    (s.input_volume, s.vad_threshold, s.ptt_mode, s.self_mute || s.self_deaf, s.ptt_vk, s.ptm_vk)
                                };
                                // Polling global do Windows para Push-to-Talk e Push-to-Mute (funciona até dentro de jogos!)
                                let win_key_down = |vk: u32| -> bool {
                                    if vk == 0 {
                                        return false;
                                    }
                                    unsafe {
                                        (windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vk as i32) as u16 & 0x8000) != 0
                                    }
                                };
                                let ptm_held = win_key_down(ptm_vk);
                                let muted = base_muted || ptm_held;
                                let ptt_down = if ptt_mode {
                                    ptt_active.load(Ordering::Relaxed) || win_key_down(ptt_vk)
                                } else {
                                    false
                                };
                                if ptt_mode && !muted {
                                    if ptt_down && !prev_ptt_down {
                                        (emit)("playSound", json!({ "name": "ptt_start" }));
                                    } else if !ptt_down && prev_ptt_down {
                                        (emit)("playSound", json!({ "name": "ptt_stop" }));
                                    }
                                    prev_ptt_down = ptt_down;
                                } else {
                                    prev_ptt_down = false;
                                }
                                for x in &mut frame {
                                    *x = (*x * gain).clamp(-1.0, 1.0);
                                }
                                let rms = compute_rms(&frame, 2);
                                if last_meter.elapsed() >= Duration::from_millis(80) {
                                    last_meter = Instant::now();
                                    (emit)("micLevel", json!({ "level": if muted { 0.0 } else { rms.min(1.0) } }));
                                }

                                let active_now = if muted {
                                    hangover = 0;
                                    false
                                } else if ptt_mode {
                                    ptt_down
                                } else {
                                    if rms >= vad_th {
                                        hangover = 16; // ~320ms de cauda suave
                                    } else if hangover > 0 {
                                        hangover -= 1;
                                    }
                                    hangover > 0
                                };

                                if active_now && !speaking {
                                    speaking = true;
                                    silence_left = 0;
                                    let _ = cmd_tx.send(VoiceCmd::SendSpeaking(true));
                                } else if !active_now && speaking {
                                    speaking = false;
                                    silence_left = 5; // 5 quadros de silêncio Opus padrão Discord
                                }

                                let payload_opt: Option<Vec<u8>> = if speaking {
                                    enc.encode(&frame, OPUS_FRAME, &mut opus_out)
                                        .ok()
                                        .map(|n| opus_out[..n].to_vec())
                                } else if silence_left > 0 {
                                    silence_left -= 1;
                                    if silence_left == 0 {
                                        let _ = cmd_tx.send(VoiceCmd::SendSpeaking(false));
                                    }
                                    Some(OPUS_SILENCE_PACKET.to_vec())
                                } else {
                                    None
                                };

                                if let Some(opus_bytes) = payload_opt {
                                    let final_payload = if dave_ver.load(Ordering::Relaxed) > 0
                                        && opus_bytes.as_slice() != OPUS_SILENCE_PACKET
                                    {
                                        match dave.lock().ok().and_then(|mut g| {
                                            g.as_mut().and_then(|ds| {
                                                if ds.can_encrypt() {
                                                    ds.encrypt_opus(&opus_bytes).ok().map(|c| c.into_owned())
                                                } else {
                                                    None
                                                }
                                            })
                                        }) {
                                            Some(enc_b) => enc_b,
                                            None => continue, // Aguarda chave DAVE ficar pronta
                                        }
                                    } else {
                                        opus_bytes
                                    };

                                    let nc = nonce_ctr.fetch_add(1, Ordering::Relaxed);
                                    if let Ok(pkt) = encrypt_rtp_xchacha(&cipher, my_ssrc, rtp_seq, rtp_ts, nc, &final_payload) {
                                        let _ = udp.send(&pkt);
                                        last_keepalive = Instant::now();
                                    }
                                    rtp_seq = rtp_seq.wrapping_add(1);
                                    rtp_ts = rtp_ts.wrapping_add(OPUS_FRAME as u32);
                                }
                            }
                        }
                        Err(_) => {
                            // Keepalive silencioso a cada 5s para manter o mapeamento NAT/UDP aberto
                            if last_keepalive.elapsed() >= Duration::from_secs(5) {
                                last_keepalive = Instant::now();
                                let nc = nonce_ctr.fetch_add(1, Ordering::Relaxed);
                                if let Ok(pkt) = encrypt_rtp_xchacha(&cipher, my_ssrc, rtp_seq, rtp_ts, nc, &OPUS_SILENCE_PACKET) {
                                    let _ = udp.send(&pkt);
                                }
                                rtp_seq = rtp_seq.wrapping_add(1);
                                rtp_ts = rtp_ts.wrapping_add(OPUS_FRAME as u32);
                            }
                        }
                    }
                }
                drop(stream);
            })
            .ok();
    }

    // Fila de jitter por SSRC compartilhada entre RX (UDP+DAVE) e Mixer (Opus+FEC/PLC+Mix)
    let jitter_map: Arc<Mutex<HashMap<u32, VoiceJitterStream>>> = Arc::new(Mutex::new(HashMap::new()));

    // 2. Thread de Recepção UDP dedicada (UDP -> XChaCha20 -> DAVE decrypt -> Jitter Buffer por SSRC)
    // Desacoplada do mixer para que o timeout do socket nunca trave o clock de saída!
    {
        let stop = audio_stop.clone();
        let udp = udp.clone();
        let cipher = cipher.clone();
        let dave = dave.clone();
        let dave_ver = dave_ver.clone();
        let ssrc_to_user = ssrc_to_user.clone();
        let jitter_map = jitter_map.clone();

        std::thread::Builder::new()
            .name("solas-dc-voice-rx".into())
            .spawn(move || {
                let mut buf = [0u8; 4096];
                while !stop.load(Ordering::Relaxed) {
                    match udp.recv(&mut buf) {
                        Ok(n) => {
                            let Some((ssrc, seq, _ts, raw_opus)) = decrypt_rtp_xchacha(&cipher, &buf[..n]) else {
                                continue;
                            };
                            let uid_opt = ssrc_to_user.lock().unwrap().get(&ssrc).copied();
                            let opus_frame = if dave_ver.load(Ordering::Relaxed) > 0
                                && raw_opus.as_slice() != OPUS_SILENCE_PACKET
                            {
                                let Some(uid) = uid_opt else { continue };
                                match dave.lock().ok().and_then(|mut g| {
                                    g.as_mut().and_then(|ds| ds.decrypt(uid, MediaType::AUDIO, &raw_opus).ok())
                                }) {
                                    Some(dec) => dec,
                                    None => continue,
                                }
                            } else {
                                raw_opus
                            };

                            if let Ok(mut jm) = jitter_map.lock() {
                                let stream = jm.entry(ssrc).or_insert_with(VoiceJitterStream::new);
                                stream.push_packet(seq, opus_frame);
                            }
                        }
                        Err(_) => {}
                    }
                }
            })
            .ok();
    }

    // 3. Thread Mixer dedicada com clock travado em 10 ms + auto-sincronização pelo nível do `out_ring`
    // Suporta quadros Opus de 2.5ms a 120ms (incluindo 20/40/60ms!), reordenação RTP, Opus FEC e PLC.
    {
        let stop = audio_stop.clone();
        let jitter_map = jitter_map.clone();
        let ssrc_to_user = ssrc_to_user.clone();
        let settings = settings.clone();
        let out_ring = out_ring.clone();

        std::thread::Builder::new()
            .name("solas-dc-voice-mix".into())
            .spawn(move || {
                let mut pcm_scratch = vec![0.0f32; MAX_OPUS_SAMPLES];
                let mut mix = vec![0.0f32; MIX_FRAME_SAMPLES];
                let mut next_tick = Instant::now();
                let mut cleanup_counter: u32 = 0;

                while !stop.load(Ordering::Relaxed) {
                    // Auto-sincronização com o clock real de hardware do WASAPI (evita drift e estalos!)
                    let ring_len = out_ring.lock().unwrap().len();
                    if ring_len >= MIX_FRAME_SAMPLES * 5 {
                        std::thread::sleep(Duration::from_millis(4));
                        next_tick = Instant::now();
                        continue;
                    }
                    if ring_len >= MIX_FRAME_SAMPLES * 2 {
                        let now = Instant::now();
                        if next_tick > now {
                            let wait = (next_tick - now).min(Duration::from_millis(10));
                            std::thread::sleep(wait);
                        }
                        next_tick += Duration::from_millis(10);
                        if next_tick + Duration::from_millis(40) < Instant::now() {
                            next_tick = Instant::now();
                        }
                    } else {
                        next_tick = Instant::now() + Duration::from_millis(10);
                    }

                    let (deaf, master_vol, u_vols, u_mutes) = {
                        let s = settings.lock().unwrap();
                        (s.self_deaf, s.output_volume, s.user_volumes.clone(), s.muted_users.clone())
                    };
                    let map_snap = ssrc_to_user.lock().unwrap().clone();

                    mix.fill(0.0);
                    let mut any = false;
                    {
                        let mut jm = jitter_map.lock().unwrap();
                        for (&ssrc, stream) in jm.iter_mut() {
                            let uid_str = map_snap.get(&ssrc).map(|u| u.to_string()).unwrap_or_default();
                            let gain = if deaf || *u_mutes.get(&uid_str).unwrap_or(&false) {
                                0.0
                            } else {
                                *u_vols.get(&uid_str).unwrap_or(&1.0) * master_vol
                            };
                            if stream.pull_10ms(&mut pcm_scratch, &mut mix, gain) && gain > 0.0 {
                                any = true;
                            }
                        }
                        cleanup_counter = cleanup_counter.wrapping_add(1);
                        if cleanup_counter % 200 == 0 {
                            jm.retain(|_, s| s.last_rx_at.elapsed() < Duration::from_secs(30));
                        }
                    }

                    if any {
                        // Limitador suave (soft-knee tanh) evita distorção metálica quando 2+ pessoas falam alto
                        for x in &mut mix {
                            let a = x.abs();
                            if a > 0.85 {
                                *x = x.signum() * (0.85 + 0.14 * ((a - 0.85) / 0.14).tanh());
                            }
                        }
                        let mut ring = out_ring.lock().unwrap();
                        // Mantém latência controlada (<= 110 ms no buffer de saída)
                        while ring.len() > MIX_FRAME_SAMPLES * 10 {
                            ring.drain(0..MIX_FRAME_SAMPLES);
                        }
                        ring.extend(mix.iter().copied());
                    }
                }
            })
            .ok();
    }

    // 4. Thread de Reprodução WASAPI (out_ring 48kHz estéreo -> interpolação linear -> saída)
    {
        let stop = audio_stop.clone();
        let settings = settings.clone();
        let out_ring = out_ring.clone();

        std::thread::Builder::new()
            .name("solas-dc-voice-out".into())
            .spawn(move || {
                let host = cpal::default_host();
                let dev_name = settings.lock().unwrap().output_device.clone();
                let Some(dev) = pick_output_device(&host, dev_name.as_deref()) else {
                    return;
                };
                let Ok(cfg) = dev.default_output_config() else { return };
                let out_rate = cfg.sample_rate() as f64;
                let out_chs = cfg.channels() as usize;
                let step = (OPUS_RATE as f64) / out_rate;
                let pos = Arc::new(Mutex::new(0.0f64));
                let prev_lr = Arc::new(Mutex::new([0.0f32, 0.0f32]));
                let next_lr = Arc::new(Mutex::new([0.0f32, 0.0f32]));

                let stream = build_output_f32(&dev, &cfg, {
                    let out_ring = out_ring.clone();
                    let pos = pos.clone();
                    let prev_lr = prev_lr.clone();
                    let next_lr = next_lr.clone();
                    move |out: &mut [f32]| {
                        let frames = out.len() / out_chs.max(1);
                        let mut ring = out_ring.lock().unwrap();
                        let mut p = pos.lock().unwrap();
                        let mut prev = prev_lr.lock().unwrap();
                        let mut next = next_lr.lock().unwrap();

                        for f in 0..frames {
                            while *p >= 1.0 {
                                *p -= 1.0;
                                *prev = *next;
                                if ring.len() >= 2 {
                                    next[0] = ring.pop_front().unwrap_or(0.0);
                                    next[1] = ring.pop_front().unwrap_or(0.0);
                                } else {
                                    next[0] *= 0.92;
                                    next[1] *= 0.92;
                                }
                            }
                            let frac = *p as f32;
                            let l = prev[0] + (next[0] - prev[0]) * frac;
                            let r = prev[1] + (next[1] - prev[1]) * frac;
                            if out_chs == 1 {
                                out[f] = (l + r) * 0.5;
                            } else {
                                out[f * out_chs] = l;
                                out[f * out_chs + 1] = r;
                                for c in 2..out_chs {
                                    out[f * out_chs + c] = 0.0;
                                }
                            }
                            *p += step;
                        }
                    }
                });
                let Ok(stream) = stream else { return };
                let _ = stream.play();
                while !stop.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(80));
                }
                drop(stream);
            })
            .ok();
    }

    SharedAudioRuntime {
        dave,
        dave_ver,
        ssrc_to_user,
        audio_stop,
        udp,
        cipher,
        my_ssrc,
    }
}

// ───────────────────────── Jitter Buffer por SSRC (RTP Order + Opus 120ms + FEC/PLC) ─────────────────────────

struct VoiceJitterStream {
    decoder: OpusDecoder,
    packets: BTreeMap<i64, Vec<u8>>,
    last_rx_ext: Option<i64>,
    next_play_seq: Option<i64>,
    primed: bool,
    first_buffered_at: Option<Instant>,
    last_rx_at: Instant,
    pcm_fifo: VecDeque<f32>,
    last_frame_samples: usize,
    plc_streak: u8,
}

impl VoiceJitterStream {
    fn new() -> Self {
        Self {
            decoder: OpusDecoder::new(OPUS_RATE, OPUS_CHANNELS).expect("opus decoder"),
            packets: BTreeMap::new(),
            last_rx_ext: None,
            next_play_seq: None,
            primed: false,
            first_buffered_at: None,
            last_rx_at: Instant::now(),
            pcm_fifo: VecDeque::with_capacity(OPUS_FRAME_SAMPLES * 4),
            last_frame_samples: OPUS_FRAME,
            plc_streak: 0,
        }
    }

    fn push_packet(&mut self, seq: u16, opus: Vec<u8>) {
        let now = Instant::now();
        let idle = self.last_rx_at.elapsed() > Duration::from_millis(400);
        self.last_rx_at = now;

        let ext_seq = match self.last_rx_ext {
            None => seq as i64,
            Some(prev) => {
                let prev_u16 = (prev & 0xFFFF) as u16;
                let diff = seq.wrapping_sub(prev_u16) as i16 as i64;
                prev + diff
            }
        };
        self.last_rx_ext = Some(match self.last_rx_ext {
            Some(prev) if !idle => prev.max(ext_seq),
            _ => ext_seq,
        });

        if idle {
            self.packets.clear();
            self.next_play_seq = Some(ext_seq);
            self.primed = false;
            self.first_buffered_at = Some(now);
            self.plc_streak = 0;
        } else if let Some(np) = self.next_play_seq {
            if ext_seq < np {
                if np - ext_seq > 50 {
                    // Remetente reiniciou a sequência RTP
                    self.packets.clear();
                    self.next_play_seq = Some(ext_seq);
                    self.primed = false;
                    self.first_buffered_at = Some(now);
                    self.plc_streak = 0;
                } else {
                    // Pacote atrasado que já foi reproduzido/ocultado por PLC
                    return;
                }
            }
        } else {
            self.next_play_seq = Some(ext_seq);
            self.primed = false;
            self.first_buffered_at = Some(now);
            self.plc_streak = 0;
        }

        self.packets.insert(ext_seq, opus);
        if self.first_buffered_at.is_none() {
            self.first_buffered_at = Some(now);
        }

        // Evita acúmulo de latência caso a rede entregue uma rajada atrasada
        while self.packets.len() > 24 {
            if let Some((&k, _)) = self.packets.iter().next() {
                self.packets.remove(&k);
            }
            if let Some(&new_first) = self.packets.keys().next() {
                self.next_play_seq = Some(new_first);
            }
        }
    }

    fn pull_10ms(&mut self, pcm_scratch: &mut [f32], out_mix: &mut [f32], gain: f32) -> bool {
        // Pré-buffer adaptativo (2 pacotes ou 35ms) no início da fala para absorver jitter sem picotar
        if self.pcm_fifo.len() < MIX_FRAME_SAMPLES {
            if !self.primed {
                let ready = self.packets.len() >= 2
                    || (!self.packets.is_empty()
                        && self
                            .first_buffered_at
                            .is_some_and(|t| t.elapsed() >= Duration::from_millis(35)));
                if !ready {
                    return false;
                }
                self.primed = true;
            }

            let mut guard_iters = 0;
            while self.pcm_fifo.len() < MIX_FRAME_SAMPLES && guard_iters < 6 {
                guard_iters += 1;
                let Some(np) = self.next_play_seq else { break };

                if let Some(opus) = self.packets.remove(&np) {
                    self.next_play_seq = Some(np + 1);
                    self.plc_streak = 0;
                    if opus.as_slice() == OPUS_SILENCE_PACKET {
                        if self.packets.is_empty() {
                            self.primed = false;
                            self.next_play_seq = None;
                            self.first_buffered_at = None;
                            break;
                        }
                        continue;
                    }
                    // Decodifica qualquer duração válida do RFC 6716 (2.5ms a 120ms: 10/20/40/60/120ms!)
                    if let Ok(samples_per_ch) = self.decoder.decode(&opus, MAX_OPUS_FRAME, pcm_scratch) {
                        if samples_per_ch > 0 {
                            self.last_frame_samples = samples_per_ch.clamp(120, MAX_OPUS_FRAME);
                            let count = (samples_per_ch * OPUS_CHANNELS).min(pcm_scratch.len());
                            self.pcm_fifo.extend(&pcm_scratch[..count]);
                        }
                    }
                } else if let Some(next_pkt) = self.packets.get(&(np + 1)).cloned() {
                    // 1 pacote perdido e o próximo já chegou -> tenta recuperação in-band Opus FEC!
                    let fs = self.last_frame_samples.clamp(120, MAX_OPUS_FRAME);
                    let decoded = self
                        .decoder
                        .decode_fec(&next_pkt, fs, pcm_scratch)
                        .or_else(|_| self.decoder.decode(&[], fs, pcm_scratch));
                    if let Ok(n) = decoded {
                        let count = (n * OPUS_CHANNELS).min(pcm_scratch.len());
                        self.pcm_fifo.extend(&pcm_scratch[..count]);
                    }
                    self.next_play_seq = Some(np + 1);
                    self.plc_streak = self.plc_streak.saturating_add(1);
                } else if let Some(&first_key) = self.packets.keys().next() {
                    if first_key > np + 4 || self.plc_streak >= 3 {
                        self.next_play_seq = Some(first_key);
                        self.plc_streak = 0;
                        continue;
                    }
                    let fs = self.last_frame_samples.clamp(120, MAX_OPUS_FRAME);
                    if let Ok(n) = self.decoder.decode(&[], fs, pcm_scratch) {
                        let count = (n * OPUS_CHANNELS).min(pcm_scratch.len());
                        self.pcm_fifo.extend(&pcm_scratch[..count]);
                    }
                    self.next_play_seq = Some(np + 1);
                    self.plc_streak = self.plc_streak.saturating_add(1);
                } else {
                    // Fila vazia: oculta brevemente 1–2 quadros atrasados com Opus PLC, depois encerra fala
                    if self.plc_streak < 2 && self.last_rx_at.elapsed() < Duration::from_millis(120) {
                        let fs = self.last_frame_samples.clamp(120, MAX_OPUS_FRAME);
                        if let Ok(n) = self.decoder.decode(&[], fs, pcm_scratch) {
                            let count = (n * OPUS_CHANNELS).min(pcm_scratch.len());
                            self.pcm_fifo.extend(&pcm_scratch[..count]);
                        }
                        self.plc_streak = self.plc_streak.saturating_add(1);
                    } else {
                        self.primed = false;
                        self.next_play_seq = None;
                        self.first_buffered_at = None;
                        self.plc_streak = 0;
                        break;
                    }
                }
            }
        }

        if self.pcm_fifo.is_empty() {
            return false;
        }
        let n = self.pcm_fifo.len().min(out_mix.len());
        if gain > 0.0 {
            for m in out_mix.iter_mut().take(n) {
                let s = self.pcm_fifo.pop_front().unwrap_or(0.0);
                *m += s * gain;
            }
        } else {
            self.pcm_fifo.drain(0..n);
        }
        // Evita FIFO gigante se houve rajada de pacotes de 60–120ms
        while self.pcm_fifo.len() > OPUS_FRAME_SAMPLES * 12 {
            self.pcm_fifo.drain(0..MIX_FRAME_SAMPLES);
        }
        true
    }
}

// ───────────────────────── Helpers CPAL (WASAPI) ─────────────────────────

fn pick_input_device(host: &cpal::Host, wanted: Option<&str>) -> Option<cpal::Device> {
    if let Some(name) = wanted {
        if let Ok(mut devs) = host.input_devices() {
            if let Some(d) = devs.find(|d| d.to_string() == name) {
                return Some(d);
            }
        }
    }
    host.default_input_device()
}

fn pick_output_device(host: &cpal::Host, wanted: Option<&str>) -> Option<cpal::Device> {
    if let Some(name) = wanted {
        if let Ok(mut devs) = host.output_devices() {
            if let Some(d) = devs.find(|d| d.to_string() == name) {
                return Some(d);
            }
        }
    }
    host.default_output_device()
}

fn compute_rms(samples: &[f32], chs: usize) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let step = chs.max(1);
    let mut sum = 0.0f64;
    let mut n = 0usize;
    let mut i = 0;
    while i < samples.len() {
        let s = samples[i] as f64;
        sum += s * s;
        n += 1;
        i += step;
    }
    if n == 0 { 0.0 } else { (sum / n as f64).sqrt() as f32 }
}

fn build_input_f32(
    dev: &cpal::Device,
    cfg: &cpal::SupportedStreamConfig,
    mut on_f32: impl FnMut(&[f32]) + Send + 'static,
) -> Result<cpal::Stream, cpal::Error> {
    let sc: cpal::StreamConfig = cfg.clone().into();
    match cfg.sample_format() {
        cpal::SampleFormat::F32 => dev.build_input_stream(
            sc,
            move |data: &[f32], _| on_f32(data),
            |_| {},
            None,
        ),
        cpal::SampleFormat::I16 => dev.build_input_stream(
            sc,
            move |data: &[i16], _| {
                let tmp: Vec<f32> = data.iter().map(|&s| s as f32 / 32768.0).collect();
                on_f32(&tmp);
            },
            |_| {},
            None,
        ),
        cpal::SampleFormat::U16 => dev.build_input_stream(
            sc,
            move |data: &[u16], _| {
                let tmp: Vec<f32> = data.iter().map(|&s| (s as f32 - 32768.0) / 32768.0).collect();
                on_f32(&tmp);
            },
            |_| {},
            None,
        ),
        _ => dev.build_input_stream(sc, move |data: &[f32], _| on_f32(data), |_| {}, None),
    }
}

fn build_output_f32(
    dev: &cpal::Device,
    cfg: &cpal::SupportedStreamConfig,
    mut fill_f32: impl FnMut(&mut [f32]) + Send + 'static,
) -> Result<cpal::Stream, cpal::Error> {
    let sc: cpal::StreamConfig = cfg.clone().into();
    match cfg.sample_format() {
        cpal::SampleFormat::F32 => dev.build_output_stream(
            sc,
            move |data: &mut [f32], _| fill_f32(data),
            |_| {},
            None,
        ),
        cpal::SampleFormat::I16 => dev.build_output_stream(
            sc,
            move |data: &mut [i16], _| {
                let mut tmp = vec![0.0f32; data.len()];
                fill_f32(&mut tmp);
                for (o, &s) in data.iter_mut().zip(tmp.iter()) {
                    *o = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
                }
            },
            |_| {},
            None,
        ),
        cpal::SampleFormat::U16 => dev.build_output_stream(
            sc,
            move |data: &mut [u16], _| {
                let mut tmp = vec![0.0f32; data.len()];
                fill_f32(&mut tmp);
                for (o, &s) in data.iter_mut().zip(tmp.iter()) {
                    *o = ((s.clamp(-1.0, 1.0) * 32767.0) + 32768.0) as u16;
                }
            },
            |_| {},
            None,
        ),
        _ => dev.build_output_stream(sc, move |data: &mut [f32], _| fill_f32(data), |_| {}, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xchacha20_rtpsize_roundtrip_and_extension() {
        let key = [0x42u8; 32];
        let cipher = XChaCha20Poly1305::new((&key).into());
        let opus = b"\xF8\xFF\xFE\x11\x22\x33\x44";
        let pkt = encrypt_rtp_xchacha(&cipher, 0x11223344, 7, 9600, 99, opus).unwrap();
        let (ssrc, seq, ts, dec) = decrypt_rtp_xchacha(&cipher, &pkt).unwrap();
        assert_eq!(ssrc, 0x11223344);
        assert_eq!(seq, 7);
        assert_eq!(ts, 9600);
        assert_eq!(dec.as_slice(), opus);

        // Simula pacote recebido com RTP header extension (1 word = 4 bytes cifrados no início do payload)
        let mut hdr = [0u8; 16];
        hdr[0] = 0x90; // V=2, X=1
        hdr[1] = 0x78;
        hdr[2..4].copy_from_slice(&42u16.to_be_bytes());
        hdr[8..12].copy_from_slice(&0xAABBCCDDu32.to_be_bytes());
        hdr[12..14].copy_from_slice(&0xBEDEu16.to_be_bytes());
        hdr[14..16].copy_from_slice(&1u16.to_be_bytes()); // 1 word (4 bytes)
        let mut msg = vec![0xDE, 0xAD, 0xBE, 0xEF];
        msg.extend_from_slice(opus);
        let mut nonce = [0u8; 24];
        nonce[..4].copy_from_slice(&5u32.to_be_bytes());
        let ct = cipher.encrypt(XNonce::from_slice(&nonce), Payload { msg: &msg, aad: &hdr }).unwrap();
        let mut ext_pkt = Vec::new();
        ext_pkt.extend_from_slice(&hdr);
        ext_pkt.extend_from_slice(&ct);
        ext_pkt.extend_from_slice(&5u32.to_be_bytes());
        let (s2, seq2, _ts2, d2) = decrypt_rtp_xchacha(&cipher, &ext_pkt).unwrap();
        assert_eq!(s2, 0xAABBCCDD);
        assert_eq!(seq2, 42);
        assert_eq!(d2.as_slice(), opus);
    }

    #[test]
    fn opus_encode_decode_48k_stereo_20ms() {
        let mut enc = OpusEncoder::new(OPUS_RATE, OPUS_CHANNELS, Application::Voip).unwrap();
        enc.bitrate_bps = 64_000;
        let mut pcm = vec![0.0f32; OPUS_FRAME_SAMPLES];
        for i in 0..OPUS_FRAME {
            let v = ((i as f32) * 440.0 * std::f32::consts::TAU / 48000.0).sin() * 0.25;
            pcm[i * 2] = v;
            pcm[i * 2 + 1] = v;
        }
        let mut pkt = [0u8; 1500];
        let n = enc.encode(&pcm, OPUS_FRAME, &mut pkt).unwrap();
        assert!(n > 2);
        let mut dec = OpusDecoder::new(OPUS_RATE, OPUS_CHANNELS).unwrap();
        let mut out = vec![0.0f32; MAX_OPUS_SAMPLES];
        let decoded = dec.decode(&pkt[..n], MAX_OPUS_FRAME, &mut out).unwrap();
        assert_eq!(decoded, OPUS_FRAME);
    }

    #[test]
    fn jitter_reorder_40ms_60ms_and_fec_plc() {
        let mut enc = OpusEncoder::new(OPUS_RATE, OPUS_CHANNELS, Application::Voip).unwrap();
        enc.bitrate_bps = 64_000;
        enc.use_inband_fec = true;
        enc.packet_loss_perc = 10;

        let make_pkt = |enc: &mut OpusEncoder, frames_per_ch: usize| -> Vec<u8> {
            let mut pcm = vec![0.0f32; frames_per_ch * OPUS_CHANNELS];
            for i in 0..frames_per_ch {
                let v = ((i as f32) * 330.0 * std::f32::consts::TAU / 48000.0).sin() * 0.3;
                pcm[i * 2] = v;
                pcm[i * 2 + 1] = v;
            }
            let mut buf = [0u8; 2000];
            let n = enc.encode(&pcm, frames_per_ch, &mut buf).unwrap();
            buf[..n].to_vec()
        };

        // Simula participante alternando entre 20ms, 40ms e 60ms + fora de ordem + 1 pacote perdido!
        let p0 = make_pkt(&mut enc, 960);  // 20ms (seq 65535 -> testa wraparound u16!)
        let p1 = make_pkt(&mut enc, 1920); // 40ms (seq 0)
        let _p2_lost = make_pkt(&mut enc, 960); // 20ms (seq 1 - perdido!)
        let p3 = make_pkt(&mut enc, 2880); // 60ms (seq 2)

        let mut js = VoiceJitterStream::new();
        js.push_packet(65535, p0);
        js.push_packet(2, p3); // chegou antes do seq 0!
        js.push_packet(0, p1);

        let mut scratch = vec![0.0f32; MAX_OPUS_SAMPLES];
        let mut mix = vec![0.0f32; MIX_FRAME_SAMPLES];
        let mut ticks_with_audio = 0;
        for _ in 0..16 {
            mix.fill(0.0);
            if js.pull_10ms(&mut scratch, &mut mix, 1.0) {
                ticks_with_audio += 1;
            }
        }
        // 20ms + 40ms + 40ms(FEC/PLC) + 60ms = ~160ms = 14..16 ticks de 10ms contínuos!
        assert!(ticks_with_audio >= 12, "esperava >=12 ticks contínuos, obteve {ticks_with_audio}");
    }
}

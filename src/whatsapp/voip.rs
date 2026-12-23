//! Motor nativo de Ligações de Voz & Vídeo do WhatsApp no Solas (1:1 e Grupo).
//!
//! - Áudio nativo via Windows WASAPI (`cpal`) com reamostragem linear para/de 16 kHz mono (960 samples / 60ms)
//!   compatível com MLOW (Rust puro em `whatsapp-rust`) + decodificador fallback Opus (`rusty-opus`)
//!   para pacotes `ForeignAudio` / `ForeignGroupAudio`.
//! - Vídeo H.264 Annex-B (`avc1.42E01F`) via ponte bidirecional para WebCodecs (`VideoEncoder` / `VideoDecoder`)
//!   da WebView2 — zero dependência de FFmpeg externo.

use super::store::{normalize_jid, WaStore};
use super::EventCallback;
use base64::Engine as _;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use rusty_opus::OpusDecoder;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use whatsapp_rust::async_channel;
use whatsapp_rust::prelude::*;
use whatsapp_rust::voip::{
    depacketize_opus_from_mlow, AudioFormat, AudioSink, AudioSource, CallEvent, CallHandle,
    KeyframeUrgency, VideoFrame, VideoSink, VideoSource, VideoState, VideoUpgradeToken,
};
use whatsapp_rust::wacore::types::call::{CallAction, IncomingCall};

const WA_RATE: u32 = 16_000;
const WA_FRAME: usize = 960; // 60ms @ 16kHz
const MAX_SRC_BUF: usize = WA_RATE as usize / 4; // 250ms por fonte para baixa latência sem overflow

/* ───────────────────────────── AudioSource & AudioSink (cpal WASAPI) ───────────────────────────── */

pub struct WaAudioSource {
    rx: async_channel::Receiver<Vec<i16>>,
}

impl AudioSource for WaAudioSource {
    fn frames(&self) -> async_channel::Receiver<Vec<i16>> {
        self.rx.clone()
    }
}

pub struct WaAudioSink {
    tx: async_channel::Sender<Vec<i16>>,
}

impl AudioSink for WaAudioSink {
    fn playout(&self) -> async_channel::Sender<Vec<i16>> {
        self.tx.clone()
    }
}

/// Mantém as streams `cpal` vivas em uma thread dedicada (porque `cpal::Stream` é `!Send` no Windows).
struct AudioIoGuard {
    stop: Arc<AtomicBool>,
}

impl Drop for AudioIoGuard {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Mixer multi-fonte em 16 kHz mono (`f32`): mantém a fila MLOW (`AudioSink::playout`) separada
/// das filas de áudio Opus decodificado (`ForeignAudio` / `ForeignGroupAudio`) para somar
/// participantes simultâneos corretamente em vez de concatená-los na mesma fila.
#[derive(Default)]
struct AudioMixer {
    mlow: VecDeque<f32>,
    foreign: HashMap<String, VecDeque<f32>>,
}

impl AudioMixer {
    fn push_mlow_i16(&mut self, samples: &[i16]) {
        for &s in samples {
            if self.mlow.len() >= MAX_SRC_BUF {
                self.mlow.pop_front();
            }
            self.mlow.push_back(s as f32 / 32768.0);
        }
    }

    fn push_foreign_f32(&mut self, key: &str, samples: &[f32]) {
        let q = self
            .foreign
            .entry(key.to_string())
            .or_insert_with(|| VecDeque::with_capacity(WA_FRAME * 2));
        for &s in samples {
            if q.len() >= MAX_SRC_BUF {
                q.pop_front();
            }
            q.push_back(s.clamp(-1.0, 1.0));
        }
    }

    fn clear_excess(&mut self) {
        if self.mlow.len() > WA_FRAME {
            self.mlow.drain(..self.mlow.len() - WA_FRAME / 2);
        }
        for q in self.foreign.values_mut() {
            if q.len() > WA_FRAME {
                q.drain(..q.len() - WA_FRAME / 2);
            }
        }
    }

    /// Retira 1 amostra mixada (16 kHz) somando MLOW + todos os participantes Opus ativos.
    /// Retorna `None` quando nenhuma fonte tem dados (permite decay suave sem estalo).
    fn pop_mixed(&mut self) -> Option<f32> {
        let mut sum = 0.0f32;
        let mut any = false;
        if let Some(s) = self.mlow.pop_front() {
            sum += s;
            any = true;
        }
        for q in self.foreign.values_mut() {
            if let Some(s) = q.pop_front() {
                sum += s;
                any = true;
            }
        }
        if any {
            Some(if sum.abs() > 0.95 { sum.tanh() } else { sum })
        } else {
            None
        }
    }
}

struct AudioRig {
    source: WaAudioSource,
    sink: WaAudioSink,
    mixer: Arc<Mutex<AudioMixer>>,
    muted: Arc<AtomicBool>,
    deafened: Arc<AtomicBool>,
    _guard: AudioIoGuard,
}

fn spawn_audio_rig() -> AudioRig {
    let (mic_tx, mic_rx) = async_channel::bounded::<Vec<i16>>(8);
    let (spk_tx, spk_rx) = async_channel::bounded::<Vec<i16>>(16);
    let mixer: Arc<Mutex<AudioMixer>> = Arc::new(Mutex::new(AudioMixer::default()));
    let muted = Arc::new(AtomicBool::new(false));
    let deafened = Arc::new(AtomicBool::new(false));
    let stop = Arc::new(AtomicBool::new(false));

    // Pump async spk_rx -> mixer.mlow
    let mx_pump = mixer.clone();
    let stop_pump = stop.clone();
    tokio::spawn(async move {
        while let Ok(frame) = spk_rx.recv().await {
            if stop_pump.load(Ordering::Relaxed) { break; }
            if let Ok(mut mx) = mx_pump.lock() {
                mx.push_mlow_i16(&frame);
            }
        }
    });

    // Thread dedicada para streams cpal (WASAPI)
    let muted_th = muted.clone();
    let deaf_th = deafened.clone();
    let mx_th = mixer.clone();
    let stop_th = stop.clone();
    let _ = std::thread::Builder::new()
        .name("solas-wa-audio".into())
        .spawn(move || {
            let host = cpal::default_host();
            let _in_stream = start_mic_stream(&host, mic_tx, muted_th);
            let _out_stream = start_spk_stream(&host, mx_th, deaf_th);
            while !stop_th.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
        });

    AudioRig {
        source: WaAudioSource { rx: mic_rx },
        sink: WaAudioSink { tx: spk_tx },
        mixer,
        muted,
        deafened,
        _guard: AudioIoGuard { stop },
    }
}

fn start_mic_stream(
    host: &cpal::Host,
    tx: async_channel::Sender<Vec<i16>>,
    muted: Arc<AtomicBool>,
) -> Option<Stream> {
    let dev = host.default_input_device()?;
    let cfg = dev.default_input_config().ok()?;
    let in_rate = cfg.sample_rate() as f64;
    let channels = cfg.channels() as usize;
    let fmt = cfg.sample_format();
    let stream_cfg: StreamConfig = cfg.into();

    let step = in_rate / WA_RATE as f64;
    let state = Arc::new(Mutex::new((0.0f64, Vec::<i16>::with_capacity(WA_FRAME * 2))));

    let push_mono = move |mono_f32: &[f32]| {
        let is_muted = muted.load(Ordering::Relaxed);
        let Ok(mut st) = state.lock() else { return };
        let (ref mut pos, ref mut acc) = *st;
        let len = mono_f32.len();
        if len == 0 { return; }
        let mut p = *pos;
        while (p as usize) < len {
            let idx = p as usize;
            let frac = (p - idx as f64) as f32;
            let s0 = mono_f32[idx];
            let s1 = if idx + 1 < len { mono_f32[idx + 1] } else { s0 };
            let sample = if is_muted { 0.0 } else { s0 + (s1 - s0) * frac };
            acc.push((sample.clamp(-1.0, 1.0) * 32767.0) as i16);
            p += step;
            if acc.len() >= WA_FRAME {
                let frame: Vec<i16> = acc.drain(..WA_FRAME).collect();
                let _ = tx.try_send(frame);
            }
        }
        *pos = p - len as f64;
    };

    let err_fn = |_| {};
    let stream = match fmt {
        SampleFormat::F32 => dev.build_input_stream(
            stream_cfg,
            move |data: &[f32], _| {
                if channels <= 1 {
                    push_mono(data);
                } else {
                    let mono: Vec<f32> = data
                        .chunks(channels)
                        .map(|ch| ch.iter().sum::<f32>() / channels as f32)
                        .collect();
                    push_mono(&mono);
                }
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => dev.build_input_stream(
            stream_cfg,
            move |data: &[i16], _| {
                let mono: Vec<f32> = data
                    .chunks(channels.max(1))
                    .map(|ch| ch.iter().map(|&s| s as f32 / 32768.0).sum::<f32>() / channels.max(1) as f32)
                    .collect();
                push_mono(&mono);
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => dev.build_input_stream(
            stream_cfg,
            move |data: &[u16], _| {
                let mono: Vec<f32> = data
                    .chunks(channels.max(1))
                    .map(|ch| ch.iter().map(|&s| (s as f32 - 32768.0) / 32768.0).sum::<f32>() / channels.max(1) as f32)
                    .collect();
                push_mono(&mono);
            },
            err_fn,
            None,
        ),
        _ => return None,
    }
    .ok()?;
    stream.play().ok()?;
    Some(stream)
}

fn render_audio_block(
    mixer: &Arc<Mutex<AudioMixer>>,
    deafened: &Arc<AtomicBool>,
    state: &Arc<Mutex<(f64, f32, f32)>>,
    ratio: f64,
    frames: usize,
    mut write_frame: impl FnMut(usize, f32),
) {
    if deafened.load(Ordering::Relaxed) {
        if let Ok(mut mx) = mixer.lock() {
            mx.clear_excess();
        }
        for f in 0..frames {
            write_frame(f, 0.0);
        }
        return;
    }
    let Ok(mut st) = state.lock() else {
        for f in 0..frames { write_frame(f, 0.0); }
        return;
    };
    let Ok(mut mx) = mixer.lock() else {
        for f in 0..frames { write_frame(f, 0.0); }
        return;
    };
    let (ref mut frac, ref mut s0, ref mut s1) = *st;
    for f in 0..frames {
        while *frac >= 1.0 {
            *frac -= 1.0;
            *s0 = *s1;
            *s1 = match mx.pop_mixed() {
                Some(v) => v,
                None => *s1 * 0.92,
            };
        }
        let s = (*s0 + (*s1 - *s0) * (*frac as f32)).clamp(-1.0, 1.0);
        write_frame(f, s);
        *frac += ratio;
    }
}

fn start_spk_stream(
    host: &cpal::Host,
    mixer: Arc<Mutex<AudioMixer>>,
    deafened: Arc<AtomicBool>,
) -> Option<Stream> {
    let dev = host.default_output_device()?;
    let cfg = dev.default_output_config().ok()?;
    let out_rate = cfg.sample_rate() as f64;
    let channels = (cfg.channels() as usize).max(1);
    let fmt = cfg.sample_format();
    let stream_cfg: StreamConfig = cfg.into();

    let ratio = WA_RATE as f64 / out_rate;
    let state = Arc::new(Mutex::new((0.0f64, 0.0f32, 0.0f32))); // (frac, prev_s, cur_s)

    let err_fn = |_| {};
    let stream = match fmt {
        SampleFormat::F32 => dev.build_output_stream(
            stream_cfg,
            move |out: &mut [f32], _| {
                let frames = out.len() / channels;
                render_audio_block(&mixer, &deafened, &state, ratio, frames, |f, s| {
                    if channels == 1 {
                        out[f] = s;
                    } else {
                        let base = f * channels;
                        out[base] = s;
                        out[base + 1] = s;
                        for c in 2..channels { out[base + c] = 0.0; }
                    }
                });
            },
            err_fn,
            None,
        ),
        SampleFormat::I16 => dev.build_output_stream(
            stream_cfg,
            move |out: &mut [i16], _| {
                let frames = out.len() / channels;
                render_audio_block(&mixer, &deafened, &state, ratio, frames, |f, s| {
                    let v = (s * 32767.0) as i16;
                    if channels == 1 {
                        out[f] = v;
                    } else {
                        let base = f * channels;
                        out[base] = v;
                        out[base + 1] = v;
                        for c in 2..channels { out[base + c] = 0; }
                    }
                });
            },
            err_fn,
            None,
        ),
        SampleFormat::U16 => dev.build_output_stream(
            stream_cfg,
            move |out: &mut [u16], _| {
                let frames = out.len() / channels;
                render_audio_block(&mixer, &deafened, &state, ratio, frames, |f, s| {
                    let v = ((s * 32767.0) + 32768.0) as u16;
                    if channels == 1 {
                        out[f] = v;
                    } else {
                        let base = f * channels;
                        out[base] = v;
                        out[base + 1] = v;
                        for c in 2..channels { out[base + c] = 32768; }
                    }
                });
            },
            err_fn,
            None,
        ),
        _ => return None,
    }
    .ok()?;
    stream.play().ok()?;
    Some(stream)
}

/* ───────────────────────────── VideoSource & VideoSink (WebCodecs H.264) ───────────────────────────── */

#[derive(Clone)]
pub struct WaVideoSource {
    tx: async_channel::Sender<Vec<u8>>,
    rx: async_channel::Receiver<Vec<u8>>,
}

impl WaVideoSource {
    pub fn new() -> Self {
        let (tx, rx) = async_channel::bounded(6);
        Self { tx, rx }
    }

    pub fn push_clean(&self, au: Vec<u8>) {
        if let Err(async_channel::TrySendError::Full(au_back)) = self.tx.try_send(au) {
            let _ = self.rx.try_recv();
            let _ = self.tx.try_send(au_back);
        }
    }
}

impl VideoSource for WaVideoSource {
    fn frames(&self) -> async_channel::Receiver<Vec<u8>> {
        self.rx.clone()
    }
}

#[derive(Clone)]
pub struct WaVideoSink {
    tx: async_channel::Sender<VideoFrame>,
}

impl VideoSink for WaVideoSink {
    fn playout(&self) -> async_channel::Sender<VideoFrame> {
        self.tx.clone()
    }
}

fn spawn_video_pair(
    call_id: String,
    emit: EventCallback,
    store: Arc<Mutex<WaStore>>,
) -> (WaVideoSource, WaVideoSink) {
    let source = WaVideoSource::new();
    let (sink_tx, sink_rx) = async_channel::bounded::<VideoFrame>(8);
    tokio::spawn(async move {
        while let Ok(frame) = sink_rx.recv().await {
            if frame.data.is_empty() { continue; }
            let (sender_jid, sender_name) = if let Some(sj) = frame.sender.as_ref() {
                let raw = normalize_jid(&sj.to_string());
                store
                    .lock()
                    .ok()
                    .map(|st| {
                        let c = st.canonical_jid(&raw);
                        let n = st.resolve_name(&c, "");
                        (c, n)
                    })
                    .unwrap_or_else(|| (raw, String::new()))
            } else {
                (String::new(), String::new())
            };
            let b64 = base64::engine::general_purpose::STANDARD.encode(&frame.data);
            (emit)(json!({
                "t": "wa",
                "ev": "callVideoRx",
                "d": {
                    "callId": call_id,
                    "dataB64": b64,
                    "keyframe": frame.keyframe,
                    "orientation": frame.orientation,
                    "sender": sender_jid,
                    "senderName": sender_name,
                }
            }));
        }
    });
    (source, WaVideoSink { tx: sink_tx })
}

/* ───────────────────────────── CallManager ───────────────────────────── */

pub(crate) struct ActiveCall {
    pub call_id: String,
    pub _chat_jid: String,
    pub _is_group: bool,
    pub is_video: bool,
    pub handle: CallHandle,
    pub muted: Arc<AtomicBool>,
    pub deafened: Arc<AtomicBool>,
    _audio_guard: AudioIoGuard,
    pub video_source: Option<WaVideoSource>,
    pub pending_upgrade: Arc<Mutex<Option<VideoUpgradeToken>>>,
}

#[derive(Default)]
pub struct CallManager {
    pub incoming: HashMap<String, IncomingCall>,
    pub active: Option<ActiveCall>,
}

fn emit_wa(emit: &EventCallback, ev: &str, d: Value) {
    (emit)(json!({ "t": "wa", "ev": ev, "d": d }));
}

impl CallManager {
    pub fn on_incoming_call(
        &mut self,
        incoming: IncomingCall,
        store: &Arc<Mutex<WaStore>>,
        emit: &EventCallback,
    ) {
        if incoming.offline {
            return;
        }
        match &incoming.action {
            CallAction::Offer { call_id, is_video, group_jid, caller_pn, .. } => {
                let call_id = call_id.clone();
                let is_video = *is_video;
                let is_group = group_jid.is_some() || incoming.group.is_some();
                let raw_from = caller_pn
                    .as_ref()
                    .map(|j| normalize_jid(&j.to_string()))
                    .unwrap_or_else(|| normalize_jid(&incoming.from.to_string()));
                let raw_chat = group_jid
                    .as_ref()
                    .map(|j| normalize_jid(&j.to_string()))
                    .unwrap_or_else(|| raw_from.clone());

                let (chat_jid, caller_jid, title, subtitle, avatar) = if let Ok(st) = store.lock() {
                    let cj = st.canonical_jid(&raw_chat);
                    let fj = st.canonical_jid(&raw_from);
                    let caller_name = st.resolve_name(&fj, incoming.notify.as_deref().unwrap_or(""));
                    if is_group {
                        let gname = st
                            .chats
                            .get(&cj)
                            .map(|c| c.name.clone())
                            .filter(|s| !s.is_empty())
                            .unwrap_or_else(|| "Ligação em grupo".into());
                        let av = st.avatar_for(&cj);
                        (cj, fj, gname, format!("Ligação de {caller_name}"), av)
                    } else {
                        let av = st.avatar_for(&fj);
                        (cj, fj, caller_name, if is_video { "Chamada de vídeo".into() } else { "Chamada de voz".into() }, av)
                    }
                } else {
                    (raw_chat, raw_from, "WhatsApp".into(), "Chamada recebida".into(), String::new())
                };

                self.incoming.insert(call_id.clone(), incoming);
                emit_wa(emit, "callIncoming", json!({
                    "callId": call_id,
                    "chatJid": chat_jid,
                    "callerJid": caller_jid,
                    "title": title,
                    "subtitle": subtitle,
                    "avatar": avatar,
                    "isGroup": is_group,
                    "isVideo": is_video,
                }));
            }
            CallAction::OfferNotice { call_id, is_video, is_group, .. } => {
                // Notificação informativa de grupo — guarda caso o offer principal já tenha chegado
                let cid = call_id.clone();
                let raw_from = normalize_jid(&incoming.from.to_string());
                let (title, avatar) = store
                    .lock()
                    .ok()
                    .map(|st| {
                        let c = st.canonical_jid(&raw_from);
                        let name = st.chats.get(&c).map(|ch| ch.name.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| st.resolve_name(&c, ""));
                        (name, st.avatar_for(&c))
                    })
                    .unwrap_or_else(|| ("Ligação em grupo".into(), String::new()));
                if !self.incoming.contains_key(&cid) {
                    emit_wa(emit, "callNotice", json!({
                        "callId": cid,
                        "chatJid": raw_from,
                        "title": title,
                        "avatar": avatar,
                        "isGroup": *is_group,
                        "isVideo": *is_video,
                    }));
                }
            }
            CallAction::Terminate { call_id, .. } | CallAction::Reject { call_id, .. } => {
                let had_inc = self.incoming.remove(call_id).is_some();
                let had_act = self.active.as_ref().is_some_and(|a| a.call_id == *call_id);
                if had_act {
                    self.active = None;
                }
                if had_inc || had_act {
                    emit_wa(emit, "callEnded", json!({ "callId": call_id, "reason": "Encerrada" }));
                }
            }
            _ => {}
        }
    }

    pub fn on_call_ended_elsewhere(&mut self, call_id: &str, emit: &EventCallback) {
        if self.incoming.remove(call_id).is_some() {
            emit_wa(emit, "callEnded", json!({ "callId": call_id, "reason": "Atendida em outro dispositivo" }));
        }
    }

    pub fn on_missed_call(&mut self, call_id: &str, emit: &EventCallback) {
        if self.incoming.remove(call_id).is_some() {
            emit_wa(emit, "callEnded", json!({ "callId": call_id, "reason": "Chamada perdida" }));
        }
    }
}

/// Liga para contato 1:1 ou grupo (voz ou vídeo).
pub async fn start_outgoing_call(
    client: &Client,
    calls: &Arc<Mutex<CallManager>>,
    store: &Arc<Mutex<WaStore>>,
    emit: &EventCallback,
    jid: String,
    is_video: bool,
) {
    let Ok(target_jid) = Jid::from_str(&jid) else {
        emit_wa(emit, "error", json!({ "msg": "Destinatário inválido para ligação" }));
        return;
    };
    let is_group = jid.ends_with("@g.us");

    // Encerra eventual chamada anterior
    let prev = calls.lock().ok().and_then(|mut m| m.active.take());
    if let Some(old) = prev {
        let _ = old.handle.terminate().await;
    }

    let (title, avatar) = store
        .lock()
        .ok()
        .map(|st| {
            let cj = st.canonical_jid(&jid);
            let name = st.chats.get(&cj)
                .map(|c| if c.is_group && !c.name.is_empty() { c.name.clone() } else { st.resolve_name(&cj, &c.name) })
                .unwrap_or_else(|| st.resolve_name(&cj, ""));
            (name, st.avatar_for(&cj))
        })
        .unwrap_or_else(|| (jid.clone(), String::new()));

    emit_wa(emit, "callState", json!({
        "state": "calling",
        "chatJid": jid,
        "title": title,
        "avatar": avatar,
        "isGroup": is_group,
        "isVideo": is_video,
        "muted": false,
        "deafened": false,
        "cameraOn": is_video,
    }));

    let rig = spawn_audio_rig();
    let mixer = rig.mixer.clone();
    let muted = rig.muted.clone();
    let deafened = rig.deafened.clone();
    let audio_guard = rig._guard;

    let (vsrc_opt, vsink_opt) = if is_video {
        let (vs, vk) = spawn_video_pair("outgoing".into(), emit.clone(), store.clone());
        (Some(vs), Some(vk))
    } else {
        (None, None)
    };

    let voip_api = client.voip();
    let res = if is_group {
        let b = voip_api.group_call_by_id(&target_jid).audio(rig.source, rig.sink);
        let b = if let (Some(vs), Some(vk)) = (vsrc_opt.clone(), vsink_opt) { b.video(vs, vk) } else { b };
        b.start().await
    } else {
        let b = voip_api.call(&target_jid).audio(rig.source, rig.sink);
        let b = if let (Some(vs), Some(vk)) = (vsrc_opt.clone(), vsink_opt) { b.video(vs, vk) } else { b };
        b.start().await
    };

    match res {
        Ok(handle) => {
            let call_id = handle.call_id().to_string();
            let pending_upgrade = Arc::new(Mutex::new(None));
            let events = handle.take_events();
            let handle_watch = handle.clone();

            if let Ok(mut mgr) = calls.lock() {
                mgr.active = Some(ActiveCall {
                    call_id: call_id.clone(),
                    _chat_jid: jid.clone(),
                    _is_group: is_group,
                    is_video,
                    handle,
                    muted,
                    deafened,
                    _audio_guard: audio_guard,
                    video_source: vsrc_opt,
                    pending_upgrade: pending_upgrade.clone(),
                });
            }

            emit_wa(emit, "callState", json!({
                "callId": call_id,
                "state": "ringing",
                "chatJid": jid,
                "title": title,
                "avatar": avatar,
                "isGroup": is_group,
                "isVideo": is_video,
                "muted": false,
                "deafened": false,
                "cameraOn": is_video,
            }));

            spawn_call_event_pump(
                call_id,
                handle_watch,
                events,
                mixer,
                pending_upgrade,
                calls.clone(),
                store.clone(),
                emit.clone(),
            );
        }
        Err(e) => {
            emit_wa(emit, "callEnded", json!({ "callId": "", "reason": format!("Não foi possível ligar: {e}") }));
        }
    }
}

/// Atende uma chamada recebida (1:1 ou grupo, voz ou vídeo).
pub async fn accept_incoming_call(
    client: &Client,
    calls: &Arc<Mutex<CallManager>>,
    store: &Arc<Mutex<WaStore>>,
    emit: &EventCallback,
    call_id: String,
    with_video: bool,
) {
    let incoming = calls.lock().ok().and_then(|mut m| m.incoming.remove(&call_id));
    let Some(incoming) = incoming else {
        emit_wa(emit, "callEnded", json!({ "callId": call_id, "reason": "Chamada não está mais disponível" }));
        return;
    };

    // Encerra chamada anterior se existir
    let prev = calls.lock().ok().and_then(|mut m| m.active.take());
    if let Some(old) = prev {
        let _ = old.handle.terminate().await;
    }

    let (is_group, raw_chat, offer_video) = match &incoming.action {
        CallAction::Offer { is_video, group_jid, caller_pn, .. } => {
            let g = group_jid.is_some() || incoming.group.is_some();
            let cj = group_jid
                .as_ref()
                .or(caller_pn.as_ref())
                .map(|j| normalize_jid(&j.to_string()))
                .unwrap_or_else(|| normalize_jid(&incoming.from.to_string()));
            (g, cj, *is_video)
        }
        _ => (incoming.group.is_some(), normalize_jid(&incoming.from.to_string()), false),
    };
    let use_video = with_video || offer_video;

    let (chat_jid, title, avatar) = store
        .lock()
        .ok()
        .map(|st| {
            let cj = st.canonical_jid(&raw_chat);
            let name = st.chats.get(&cj)
                .map(|c| if c.is_group && !c.name.is_empty() { c.name.clone() } else { st.resolve_name(&cj, &c.name) })
                .unwrap_or_else(|| st.resolve_name(&cj, incoming.notify.as_deref().unwrap_or("")));
            (cj.clone(), name, st.avatar_for(&cj))
        })
        .unwrap_or_else(|| (raw_chat.clone(), "WhatsApp".into(), String::new()));

    emit_wa(emit, "callState", json!({
        "callId": call_id,
        "state": "connecting",
        "chatJid": chat_jid,
        "title": title,
        "avatar": avatar,
        "isGroup": is_group,
        "isVideo": use_video,
        "muted": false,
        "deafened": false,
        "cameraOn": with_video,
    }));

    let rig = spawn_audio_rig();
    let mixer = rig.mixer.clone();
    let muted = rig.muted.clone();
    let deafened = rig.deafened.clone();
    let audio_guard = rig._guard;

    let (vsrc_opt, vsink_opt) = if use_video {
        let (vs, vk) = spawn_video_pair(call_id.clone(), emit.clone(), store.clone());
        (Some(vs), Some(vk))
    } else {
        (None, None)
    };

    let voip_api = client.voip();
    let b = voip_api.accept(&incoming).audio(rig.source, rig.sink);
    let b = if let (Some(vs), Some(vk)) = (vsrc_opt.clone(), vsink_opt) { b.video(vs, vk) } else { b };

    match b.start().await {
        Ok(handle) => {
            let cid = handle.call_id().to_string();
            let pending_upgrade = Arc::new(Mutex::new(None));
            let events = handle.take_events();
            let handle_watch = handle.clone();

            if let Ok(mut mgr) = calls.lock() {
                mgr.active = Some(ActiveCall {
                    call_id: cid.clone(),
                    _chat_jid: chat_jid.clone(),
                    _is_group: is_group,
                    is_video: use_video,
                    handle,
                    muted,
                    deafened,
                    _audio_guard: audio_guard,
                    video_source: vsrc_opt,
                    pending_upgrade: pending_upgrade.clone(),
                });
            }

            emit_wa(emit, "callState", json!({
                "callId": cid,
                "state": "connected",
                "chatJid": chat_jid,
                "title": title,
                "avatar": avatar,
                "isGroup": is_group,
                "isVideo": use_video,
                "muted": false,
                "deafened": false,
                "cameraOn": with_video,
            }));

            spawn_call_event_pump(
                cid,
                handle_watch,
                events,
                mixer,
                pending_upgrade,
                calls.clone(),
                store.clone(),
                emit.clone(),
            );
        }
        Err(e) => {
            emit_wa(emit, "callEnded", json!({ "callId": call_id, "reason": format!("Falha ao atender: {e}") }));
        }
    }
}

pub async fn reject_incoming_call(
    client: &Client,
    calls: &Arc<Mutex<CallManager>>,
    emit: &EventCallback,
    call_id: String,
) {
    let incoming = calls.lock().ok().and_then(|mut m| m.incoming.remove(&call_id));
    if let Some(inc) = incoming {
        let _ = client.voip().reject(&inc).await;
    }
    emit_wa(emit, "callEnded", json!({ "callId": call_id, "reason": "Chamada recusada" }));
}

pub async fn hangup_active_call(calls: &Arc<Mutex<CallManager>>, emit: &EventCallback) {
    let active = calls.lock().ok().and_then(|mut m| m.active.take());
    if let Some(a) = active {
        let cid = a.call_id.clone();
        let _ = a.handle.terminate().await;
        emit_wa(emit, "callEnded", json!({ "callId": cid, "reason": "Ligação encerrada" }));
    }
}

pub async fn set_call_muted(calls: &Arc<Mutex<CallManager>>, muted: bool) {
    let h = calls.lock().ok().and_then(|m| {
        let a = m.active.as_ref()?;
        a.muted.store(muted, Ordering::Relaxed);
        Some(a.handle.clone())
    });
    if let Some(handle) = h {
        let _ = handle.set_muted(muted).await;
    }
}

pub fn set_call_deafened(calls: &Arc<Mutex<CallManager>>, deafened: bool) {
    if let Ok(m) = calls.lock() {
        if let Some(a) = m.active.as_ref() {
            a.deafened.store(deafened, Ordering::Relaxed);
        }
    }
}

pub async fn toggle_call_camera(
    calls: &Arc<Mutex<CallManager>>,
    store: &Arc<Mutex<WaStore>>,
    emit: &EventCallback,
    on: bool,
) {
    let info = calls.lock().ok().and_then(|m| {
        let a = m.active.as_ref()?;
        Some((a.call_id.clone(), a.handle.clone(), a.video_source.is_some(), a.pending_upgrade.clone()))
    });
    let Some((call_id, handle, had_video, pending_upg)) = info else { return };

    if on {
        let (vsrc, vsink) = spawn_video_pair(call_id.clone(), emit.clone(), store.clone());
        let tok = pending_upg.lock().ok().and_then(|mut g| g.take());
        let res = if let Some(token) = tok {
            handle.accept_video(token, vsrc.clone(), vsink).await
        } else if had_video {
            handle.resume_video(vsrc.clone(), vsink).await
        } else {
            handle.start_video(vsrc.clone(), vsink).await
        };
        match res {
            Ok(_) => {
                if let Ok(mut m) = calls.lock() {
                    if let Some(a) = m.active.as_mut() {
                        a.video_source = Some(vsrc);
                        a.is_video = true;
                    }
                }
                emit_wa(emit, "callCameraState", json!({ "callId": call_id, "cameraOn": true }));
            }
            Err(e) => {
                emit_wa(emit, "error", json!({ "msg": format!("Não foi possível ligar a câmera: {e}") }));
                emit_wa(emit, "callCameraState", json!({ "callId": call_id, "cameraOn": false }));
            }
        }
    } else {
        let _ = handle.stop_video().await;
        emit_wa(emit, "callCameraState", json!({ "callId": call_id, "cameraOn": false }));
    }
}

pub fn push_outbound_video_au(calls: &Arc<Mutex<CallManager>>, data_b64: &str) {
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data_b64) else { return };
    if bytes.is_empty() { return; }
    if let Ok(m) = calls.lock() {
        if let Some(vs) = m.active.as_ref().and_then(|a| a.video_source.as_ref()) {
            vs.push_clean(bytes);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_call_event_pump(
    call_id: String,
    handle: CallHandle,
    events: Option<whatsapp_rust::voip::CallEvents>,
    mixer: Arc<Mutex<AudioMixer>>,
    pending_upgrade: Arc<Mutex<Option<VideoUpgradeToken>>>,
    calls: Arc<Mutex<CallManager>>,
    store: Arc<Mutex<WaStore>>,
    emit: EventCallback,
) {
    // 1. Espera encerramento da chamada
    let cid_end = call_id.clone();
    let calls_end = calls.clone();
    let emit_end = emit.clone();
    let handle_end = handle.clone();
    tokio::spawn(async move {
        handle_end.wait_ended().await;
        let still_mine = calls_end
            .lock()
            .ok()
            .map(|mut m| {
                if m.active.as_ref().is_some_and(|a| a.call_id == cid_end) {
                    m.active = None;
                    true
                } else {
                    false
                }
            })
            .unwrap_or(false);
        if still_mine {
            emit_wa(&emit_end, "callEnded", json!({ "callId": cid_end, "reason": "Ligação encerrada" }));
        }
    });

    // 2. Consome CallEvents (MediaConnected, ForeignAudio Opus, VideoState, KeyframeNeeded, GroupUpdated)
    let Some(mut evs) = events else { return };
    tokio::spawn(async move {
        let mut opus_single = OpusDecoder::new(WA_RATE as i32, 1).ok();
        let mut opus_group: HashMap<String, OpusDecoder> = HashMap::new();
        let mut pcm_tmp = vec![0.0f32; 1920];

        while let Ok(ev) = evs.recv().await {
            match ev {
                CallEvent::MediaConnected => {
                    emit_wa(&emit, "callConnected", json!({ "callId": call_id }));
                }
                CallEvent::ForeignAudio(pkt) => {
                    if let Some(dec) = opus_single.as_mut() {
                        let mut buf = pkt.to_vec();
                        if AudioFormat::MLOW_16KHZ_60MS.payload_is_mlow_escape(&buf)
                            && depacketize_opus_from_mlow(&mut buf).is_err()
                        {
                            continue;
                        }
                        if let Ok(n) = dec.decode(&buf, 1920, &mut pcm_tmp) {
                            if let Ok(mut mx) = mixer.lock() {
                                mx.push_foreign_f32("direct", &pcm_tmp[..n.min(pcm_tmp.len())]);
                            }
                        }
                    }
                }
                CallEvent::ForeignGroupAudio(frame) => {
                    let mut buf = frame.data.to_vec();
                    if frame.format.payload_is_mlow_escape(&buf)
                        && depacketize_opus_from_mlow(&mut buf).is_err()
                    {
                        continue;
                    }
                    let key = frame
                        .device
                        .as_ref()
                        .or(frame.sender.as_ref())
                        .map(|j| j.to_string())
                        .or_else(|| frame.pid.map(|p| format!("pid:{p}")))
                        .unwrap_or_else(|| "group".into());
                    let dec = opus_group
                        .entry(key.clone())
                        .or_insert_with(|| OpusDecoder::new(WA_RATE as i32, 1).expect("opus dec"));
                    if let Ok(n) = dec.decode(&buf, 1920, &mut pcm_tmp) {
                        if let Ok(mut mx) = mixer.lock() {
                            mx.push_foreign_f32(&key, &pcm_tmp[..n.min(pcm_tmp.len())]);
                        }
                    }
                }
                CallEvent::VideoKeyframeNeeded => {
                    emit_wa(&emit, "callRequestKeyframe", json!({ "callId": call_id }));
                }
                CallEvent::PeerVideoStateChanged { source, state, upgrade_token, .. } => {
                    if let Some(tok) = upgrade_token {
                        if let Ok(mut g) = pending_upgrade.lock() {
                            *g = Some(tok);
                        }
                    }
                    let st_str = match state {
                        VideoState::Enabled | VideoState::UpgradeAccept => "enabled",
                        VideoState::Paused => "paused",
                        VideoState::UpgradeRequest => "upgrade_request",
                        VideoState::Disabled | VideoState::UpgradeReject => "disabled",
                        _ => "unknown",
                    };
                    if matches!(state, VideoState::Enabled | VideoState::UpgradeAccept) {
                        handle.request_peer_keyframe(KeyframeUrgency::Immediate);
                    }
                    let raw = normalize_jid(&source.to_string());
                    let (jid, name) = store
                        .lock()
                        .ok()
                        .map(|st| {
                            let c = st.canonical_jid(&raw);
                            (c.clone(), st.resolve_name(&c, ""))
                        })
                        .unwrap_or((raw, String::new()));
                    emit_wa(&emit, "callPeerVideo", json!({
                        "callId": call_id,
                        "jid": jid,
                        "name": name,
                        "state": st_str,
                    }));
                }
                CallEvent::GroupUpdated(gu) => {
                    let participants: Vec<Value> = if let Ok(st) = store.lock() {
                        gu.participants
                            .iter()
                            .map(|p| {
                                let raw = p.pn.as_ref().unwrap_or(&p.jid).to_string();
                                let c = st.canonical_jid(&raw);
                                json!({
                                    "jid": c,
                                    "name": st.resolve_name(&c, ""),
                                    "avatar": st.avatar_for(&c),
                                    "state": p.state.clone().unwrap_or_default(),
                                })
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };
                    emit_wa(&emit, "callGroupUpdate", json!({
                        "callId": call_id,
                        "participants": participants,
                    }));
                }
                CallEvent::RelayAllocateFailed(code) => {
                    // 401 é challenge normal de autenticação TURN durante negociação; não alertar o usuário
                    if code != 401 {
                        eprintln!("[wa-voip] relay allocate falhou: {code}");
                    }
                }
                CallEvent::MediaSetupFailed(reason) => {
                    emit_wa(&emit, "error", json!({ "msg": format!("Falha ao configurar mídia da ligação: {reason}") }));
                }
                _ => {}
            }
        }
    });
}

//! Motor local do cérebro: dois modelos pequenos num `llama-server`, sem nuvem.
//!
//! - **Bekko** (137 MB, MIT) transforma texto em vetor, no processador: uns 6 ms por pergunta.
//! - **multilingual-reranker-small** (164 MB, Apache 2.0) lê pergunta e trecho juntos e dá a nota final. Usa a
//!   placa de vídeo quando existe e sai da memória dela depois de alguns minutos parado.
//!
//! Só a janela do Solas sobe os servidores, presos a ela por um job do Windows: se o Solas cair, eles caem junto.
//! Os processos `--mcp-hub` usam os que já estão de pé ou pedem um por arquivo.
use super::{dir, load, save, Duration};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::net::TcpListener;
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

const NO_WINDOW: u32 = 0x0800_0000;
const BELOW_NORMAL: u32 = 0x0000_4000;
/// Dimensões guardadas: o modelo foi treinado para perder quase nada ao cortar aqui.
pub(super) const DIMS: usize = 256;

struct File { name: &'static str, url: &'static str, sha: &'static str, mb: u32, label: &'static str }
const FILES: [File; 3] = [
    File { name: "llama.zip", url: "https://github.com/ggml-org/llama.cpp/releases/download/b13638/llama-b13638-bin-win-vulkan-x64.zip",
        sha: "3fcf65cb3fcf67e4d8f5aef195891af0b5f789bd2da34deddda16f36cd773b05", mb: 31, label: "Baixando o motor" },
    File { name: "sentido.gguf", url: "https://huggingface.co/hotchpotch/bekko-embedding-v1-a25m-GGUF/resolve/e66a79ccc629ecce20a9c54c55bf3d5a8d7a4b13/bekko-embedding-v1-a25m-Q8_0.gguf",
        sha: "f905325002c0ac60729f0abefaf5ea515a8e233f74fe07445ec2a613b5694795", mb: 137, label: "Baixando o modelo de sentido" },
    File { name: "ordem.gguf", url: "https://huggingface.co/Q-P1NG/multilingual-reranker-small-GGUF/resolve/a0e2e10622415f99f31393a13e22c9fb53a2f08e/multilingual-reranker-small-v1.2-Q8_0.gguf",
        sha: "fdc769dc038e490edba23cb6313c96d7272e93e7be5945487fb7f136af27478d", mb: 164, label: "Baixando o modelo de ordenação" },
];

#[derive(Clone, Copy, PartialEq)]
enum Role { Embed, Rank }
impl Role {
    fn name(self) -> &'static str { if self == Self::Embed { "embed" } else { "rank" } }
    fn idle(self) -> u64 { if self == Self::Embed { 40 * 60 } else { 6 * 60 } }
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Live { port: u16, key: String }

/// Este processo é a janela do Solas, que cuida dos servidores.
static ALONE: AtomicBool = AtomicBool::new(false);
static OWNER: AtomicBool = AtomicBool::new(false);
static NUDGE: AtomicBool = AtomicBool::new(false);
static KIDS: Mutex<[Option<Child>; 2]> = Mutex::new([None, None]);
static USED: [AtomicU64; 2] = [AtomicU64::new(0), AtomicU64::new(0)];
static BUSY: AtomicBool = AtomicBool::new(false);
/// Quanto a última ordenação levou por trecho (µs): em máquina lenta, manda menos trechos.
static PACE: AtomicU64 = AtomicU64::new(0);

pub(super) fn nudge() { NUDGE.store(true, Ordering::Relaxed); }
pub(super) fn nudged() -> bool { NUDGE.swap(false, Ordering::Relaxed) }

fn home(base: &Path) -> PathBuf { dir(base).join("engine") }
fn live_file(base: &Path, r: Role) -> PathBuf { home(base).join(format!("{}.live.json", r.name())) }
fn want_file(base: &Path, r: Role) -> PathBuf { home(base).join(format!("{}.want", r.name())) }
fn server(base: &Path) -> PathBuf { home(base).join("bin").join("llama-server.exe") }

pub(super) fn installed(base: &Path) -> bool {
    server(base).exists() && FILES[1..].iter().all(|f| home(base).join(f.name).metadata().is_ok_and(|m| m.len() > 50 << 20))
}

/// Já está de pé: responde sem esperar carregar.
pub(super) fn ready(base: &Path) -> bool { live_file(base, Role::Embed).exists() }

pub(super) fn state(base: &Path) -> Value {
    json!({ "installed": installed(base), "installing": BUSY.load(Ordering::Relaxed), "mb": FILES.iter().map(|f| f.mb).sum::<u32>(),
        "slow": PACE.load(Ordering::Relaxed) > 25_000 })
}

fn sha(p: &Path) -> Result<String, String> {
    let mut f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let (mut h, mut buf) = (Sha256::new(), vec![0u8; 1 << 20]);
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Baixa o que falta e confere cada arquivo antes de usar.
pub(super) fn install(base: &Path, progress: &dyn Fn(&str, f64)) -> Result<(), String> {
    if BUSY.swap(true, Ordering::SeqCst) { return Err("A instalação já está em andamento.".into()); }
    let r = (|| {
        let home = home(base);
        std::fs::create_dir_all(&home).map_err(|e| e.to_string())?;
        for (i, f) in FILES.iter().enumerate() {
            let dest = home.join(f.name);
            if if i == 0 { server(base).exists() } else { dest.exists() } { continue; }
            let tmp = home.join(format!("{}.novo", f.name));
            super::super::stt::download(f.url, &tmp, f.label, progress)?;
            progress("Conferindo o arquivo", 1.0);
            if sha(&tmp)? != f.sha {
                let _ = std::fs::remove_file(&tmp);
                return Err(format!("{}: o arquivo veio diferente do esperado. Tente de novo.", f.label));
            }
            if i == 0 {
                let new = home.join("bin.novo");
                let _ = std::fs::remove_dir_all(&new);
                std::fs::create_dir_all(&new).map_err(|e| e.to_string())?;
                let ok = Command::new("tar").arg("-xf").arg(&tmp).arg("-C").arg(&new).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
                let _ = std::fs::remove_file(&tmp);
                if !ok || !new.join("llama-server.exe").exists() { return Err("Não deu para abrir o pacote do motor.".into()); }
                std::fs::rename(&new, home.join("bin")).map_err(|e| e.to_string())?;
            } else {
                std::fs::rename(&tmp, &dest).map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    })();
    BUSY.store(false, Ordering::SeqCst);
    r
}

/// Filhos morrem com o Solas, mesmo que ele seja encerrado à força.
fn leash(child: &Child) {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::JobObjects::{AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE};
    static JOB: OnceLock<usize> = OnceLock::new();
    let job = *JOB.get_or_init(|| unsafe {
        let Ok(j) = CreateJobObjectW(None, None) else { return 0 };
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let _ = SetInformationJobObject(j, JobObjectExtendedLimitInformation, (&raw const info).cast(), size_of_val(&info) as u32);
        j.0 as usize
    });
    if job != 0 { unsafe { let _ = AssignProcessToJobObject(HANDLE(job as *mut _), HANDLE(child.as_raw_handle())); } }
}

/// Chamado uma vez pela janela do Solas: endereço que sobrou de outra execução não vale mais.
pub(super) fn own(base: &Path) {
    OWNER.store(true, Ordering::SeqCst);
    for r in [Role::Embed, Role::Rank] { let _ = std::fs::remove_file(live_file(base, r)); let _ = std::fs::remove_file(want_file(base, r)); }
}

fn spawn(base: &Path, r: Role) -> Option<Live> {
    let mut kids = KIDS.lock().ok()?;
    let slot = &mut kids[r as usize];
    if let Some(c) = slot.as_mut() {
        if matches!(c.try_wait(), Ok(None)) {
            let l: Live = load(&live_file(base, r));
            if l.port > 0 { return Some(l); }
            let _ = c.kill();
        }
    }
    if !installed(base) { return None; }
    let port = TcpListener::bind("127.0.0.1:0").ok()?.local_addr().ok()?.port();
    let live = Live { port, key: super::new_id("k") + &super::new_id("s") };
    let cpus = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut cmd = Command::new(server(base));
    cmd.current_dir(home(base).join("bin")).args(["--host", "127.0.0.1", "--port", &port.to_string(), "--api-key", &live.key, "--no-webui", "-b", "2048", "-ub", "2048", "-np", "4"]);
    match r {
        Role::Embed => cmd.arg("-m").arg(home(base).join(FILES[1].name)).args(["--embedding", "--pooling", "mean", "-c", "8192", "--device", "none", "-t", &(cpus / 3).clamp(2, 6).to_string()]),
        Role::Rank => cmd.arg("-m").arg(home(base).join(FILES[2].name)).args(["--reranking", "-c", "8192", "-ngl", "99", "-t", &(cpus / 2).clamp(2, 8).to_string()]),
    };
    let child = cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .creation_flags(NO_WINDOW | if r == Role::Embed { BELOW_NORMAL } else { 0 }).spawn().ok()?;
    leash(&child);
    *slot = Some(child);
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(25) {
        let up = ureq::get(&format!("http://127.0.0.1:{port}/health")).timeout(Duration::from_millis(400)).call().is_ok();
        if up {
            USED[r as usize].store(super::now_secs(), Ordering::Relaxed);
            save(&live_file(base, r), &live);
            return Some(live);
        }
        if slot.as_mut().is_none_or(|c| !matches!(c.try_wait(), Ok(None))) { break; }
        std::thread::sleep(Duration::from_millis(60));
    }
    if let Some(mut c) = slot.take() { let _ = c.kill(); }
    None
}

fn stop(base: &Path, r: Role) {
    let _ = std::fs::remove_file(live_file(base, r));
    if let Some(mut c) = KIDS.lock().ok().and_then(|mut k| k[r as usize].take()) { let _ = c.kill(); let _ = c.wait(); }
}
pub(super) fn stop_all(base: &Path) { for r in [Role::Embed, Role::Rank] { stop(base, r); } }

/// O tempo todo, na janela: atende pedido de outro processo e desliga o que está parado.
pub(super) fn tick(base: &Path) {
    for r in [Role::Embed, Role::Rank] {
        let want = want_file(base, r);
        if want.exists() {
            let _ = std::fs::remove_file(&want);
            USED[r as usize].store(super::now_secs(), Ordering::Relaxed);
            spawn(base, r);
        }
        let on = KIDS.lock().is_ok_and(|k| k[r as usize].is_some());
        if on && USED[r as usize].load(Ordering::Relaxed) + r.idle() < super::now_secs() { stop(base, r); }
    }
}

fn call(base: &Path, r: Role, path: &str, body: &Value, limit: Duration) -> Option<Value> {
    let post = |l: &Live| ureq::post(&format!("http://127.0.0.1:{}{path}", l.port)).timeout(limit)
        .set("Authorization", &format!("Bearer {}", l.key)).set("Content-Type", "application/json")
        .send_string(&body.to_string()).ok()
        .and_then(|r| { let mut s = String::new(); r.into_reader().take(64 << 20).read_to_string(&mut s).ok()?; serde_json::from_str(&s).ok() });
    let owner = OWNER.load(Ordering::Relaxed);
    let live: Live = load(&live_file(base, r));
    if live.port > 0 {
        if let Some(v) = post(&live) { USED[r as usize].store(super::now_secs(), Ordering::Relaxed); return Some(v); }
    }
    if owner {
        if live.port > 0 { stop(base, r); }
        return spawn(base, r).and_then(|l| post(&l));
    }
    // Ninguém atendeu antes e nada mudou desde então: responde sem o motor, na hora.
    if !installed(base) || (ALONE.load(Ordering::Relaxed) && !ready(base)) { return None; }
    let want = want_file(base, r);
    let _ = std::fs::write(&want, "");
    let t = Instant::now();
    while t.elapsed() < Duration::from_secs(8) {
        std::thread::sleep(Duration::from_millis(120));
        // A janela recolhe o pedido em menos de um segundo (ou assim que acaba de ligar outro motor).
        // Se ele continua ali, o Solas está fechado.
        if t.elapsed() > Duration::from_secs(4) && want.exists() {
            let _ = std::fs::remove_file(want);
            if live.port > 0 { let _ = std::fs::remove_file(live_file(base, r)); }
            ALONE.store(true, Ordering::Relaxed);
            return None;
        }
        let l: Live = load(&live_file(base, r));
        if l.port > 0 && (l.port != live.port || l.key != live.key) { return post(&l); }
    }
    None
}

/// Um vetor de 256 bytes por texto. `None` = motor ausente ou fora do ar.
pub(super) fn embed(base: &Path, texts: &[String]) -> Option<Vec<Vec<u8>>> {
    if texts.is_empty() || !installed(base) { return None; }
    let input: Vec<String> = texts.iter().map(|t| t.chars().take(2400).collect()).collect();
    let v = call(base, Role::Embed, "/v1/embeddings", &json!({ "input": input }), Duration::from_secs(60))?;
    let mut out = vec![Vec::new(); texts.len()];
    for d in v["data"].as_array()? {
        let e: Vec<f32> = d["embedding"].as_array()?.iter().take(DIMS).filter_map(|x| x.as_f64().map(|x| x as f32)).collect();
        if e.len() < DIMS { return None; }
        let top = e.iter().fold(1e-9f32, |m, x| m.max(x.abs()));
        *out.get_mut(d["index"].as_u64()? as usize)? = e.iter().map(|x| (x / top * 127.0).round() as i8 as u8).collect();
    }
    out.iter().all(|v| v.len() == DIMS).then_some(out)
}

/// Quantos trechos dá para ordenar sem o usuário sentir.
pub(super) fn room(want: usize) -> usize {
    match PACE.load(Ordering::Relaxed) { 0 => want, p => ((900_000 / p) as usize).clamp(10, want) }
}

/// Nota de cada trecho para a pergunta (quanto maior, melhor).
pub(super) fn rank(base: &Path, q: &str, docs: &[String]) -> Option<Vec<f32>> {
    if docs.is_empty() || !installed(base) { return None; }
    let q: String = q.chars().take(600).collect();
    let docs: Vec<String> = docs.iter().map(|d| d.chars().take(1000).collect()).collect();
    let warm = USED[Role::Rank as usize].load(Ordering::Relaxed) > 0;
    let t = Instant::now();
    let v = call(base, Role::Rank, "/v1/rerank", &json!({ "query": q, "documents": docs }), Duration::from_secs(12))?;
    if warm { PACE.store((t.elapsed().as_micros() as u64 / docs.len() as u64).max(1), Ordering::Relaxed); }
    let mut out = vec![f32::NAN; docs.len()];
    for r in v["results"].as_array()? { *out.get_mut(r["index"].as_u64()? as usize)? = r["relevance_score"].as_f64()? as f32; }
    out.iter().all(|s| s.is_finite()).then_some(out)
}

/// Gemini Decision 2: a chance de cada trecho responder à pergunta, calibrada, sem gastar tokens de saída.
/// Opcional: precisa da chave do usuário, e os trechos vão para o Google.
pub(super) fn decide(key: &str, q: &str, docs: &[String]) -> Option<Vec<f32>> {
    let q: String = q.chars().take(600).collect();
    let mut input = format!("Message from the user: {q}\n\n");
    let mut asks = serde_json::Map::new();
    for (i, d) in docs.iter().enumerate() {
        input.push_str(&format!("[Note {i}]\n{}\n\n", d.chars().take(800).collect::<String>()));
        asks.insert(format!("n{i}"), json!({ "type": "noul", "instructions": format!("Does note {i} contain information that directly helps to answer or act on the user's message?") }));
    }
    let r = ureq::post("https://generativelanguage.googleapis.com/v1beta/decisions").timeout(Duration::from_secs(4))
        .set("x-goog-api-key", key).set("Content-Type", "application/json")
        .send_string(&json!({ "model": "gemini-decision-2", "input": input, "questions": asks }).to_string()).ok()?;
    let v: Value = serde_json::from_str(&r.into_string().ok()?).ok()?;
    // Mesma escala do modelo local: a chance vira logit.
    (0..docs.len()).map(|i| v["answers"][format!("n{i}")]["noul"].as_f64().map(|p| { let p = p.clamp(0.003, 0.997); (p / (1.0 - p)).ln() as f32 })).collect()
}

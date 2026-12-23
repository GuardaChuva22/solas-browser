//! Transcrição de mensagens de voz da Área de IA.
//! Ordem: Deepgram Nova-3 → ElevenLabs Scribe (contas com API Key) → Whisper large-v3-turbo local (whisper.cpp).

use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const WHISPER_BIN_URL: &str =
    "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip";
const WHISPER_MODEL_URL: &str =
    "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3-turbo.bin";
const WHISPER_MODEL_FILE: &str = "ggml-large-v3-turbo.bin";
const WHISPER_MODEL_MIN_BYTES: u64 = 1_500_000_000;

static SETUP_LOCK: Mutex<()> = Mutex::new(());

/// Resultado: (texto, motor usado: "deepgram" | "elevenlabs" | "whisper").
pub fn transcribe(
    base_dir: &Path,
    audio_path: &str,
    mime: &str,
    progress: &dyn Fn(&str, f64),
) -> Result<(String, &'static str), String> {
    let mut errs: Vec<String> = Vec::new();
    for (kind, name) in [("deepgram", "Deepgram"), ("elevenlabs", "ElevenLabs")] {
        match super::mcp::native_transcribe(base_dir, kind, audio_path, mime) {
            Some(Ok(t)) if !t.is_empty() => return Ok((t, kind)),
            Some(Ok(_)) => errs.push(format!("{name}: não entendeu a fala")),
            Some(Err(e)) => errs.push(format!("{name}: {e}")),
            None => {}
        }
    }
    whisper_local(base_dir, audio_path, progress).map(|t| (t, "whisper")).map_err(|e| {
        errs.push(format!("Whisper: {e}"));
        errs.join(" · ")
    })
}

fn whisper_dir(base_dir: &Path) -> PathBuf {
    base_dir.join("whisper")
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_file(&p, name) {
                return Some(f);
            }
        } else if p.file_name().map(|n| n.eq_ignore_ascii_case(name)).unwrap_or(false) {
            return Some(p);
        }
    }
    None
}

pub(super) fn download(url: &str, dest: &Path, label: &str, progress: &dyn Fn(&str, f64)) -> Result<(), String> {
    let resp = ureq::get(url)
        .timeout(std::time::Duration::from_secs(60 * 60))
        .call()
        .map_err(|e| format!("download falhou ({label}): {e}"))?;
    let total: u64 = resp.header("Content-Length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let tmp = dest.with_extension("part");
    let mut out = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let mut rd = resp.into_reader();
    let mut buf = vec![0u8; 1 << 16];
    let (mut got, mut last) = (0u64, 0u64);
    loop {
        let n = rd.read(&mut buf).map_err(|e| format!("download interrompido ({label}): {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        got += n as u64;
        if total > 0 && got - last > total / 200 {
            last = got;
            progress(label, got as f64 / total as f64);
        }
    }
    drop(out);
    if total > 0 && got < total {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("download incompleto ({label})"));
    }
    std::fs::rename(&tmp, dest).map_err(|e| e.to_string())
}

/// Garante whisper-cli.exe + modelo large-v3-turbo (baixa na 1ª vez, com progresso).
fn ensure_whisper(base_dir: &Path, progress: &dyn Fn(&str, f64)) -> Result<(PathBuf, PathBuf), String> {
    let _g = SETUP_LOCK.lock().unwrap_or_else(|p| p.into_inner());
    let dir = whisper_dir(base_dir);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;

    let bin_dir = dir.join("bin");
    let cli = match find_file(&bin_dir, "whisper-cli.exe") {
        Some(p) => p,
        None => {
            progress("Baixando Whisper", 0.0);
            let zip = dir.join("whisper-bin-x64.zip");
            download(WHISPER_BIN_URL, &zip, "Baixando Whisper", progress)?;
            let _ = std::fs::create_dir_all(&bin_dir);
            let st = Command::new("tar")
                .arg("-xf").arg(&zip).arg("-C").arg(&bin_dir)
                .creation_flags(CREATE_NO_WINDOW)
                .status()
                .map_err(|e| format!("falha ao extrair Whisper: {e}"))?;
            let _ = std::fs::remove_file(&zip);
            if !st.success() {
                return Err("falha ao extrair Whisper".into());
            }
            find_file(&bin_dir, "whisper-cli.exe").ok_or("whisper-cli.exe não encontrado no pacote")?
        }
    };

    let model = dir.join(WHISPER_MODEL_FILE);
    let ok = std::fs::metadata(&model).map(|m| m.len() >= WHISPER_MODEL_MIN_BYTES).unwrap_or(false);
    if !ok {
        progress("Baixando modelo Whisper large (1,6 GB)", 0.0);
        download(WHISPER_MODEL_URL, &model, "Baixando modelo Whisper large (1,6 GB)", progress)?;
    }
    Ok((cli, model))
}

fn whisper_local(base_dir: &Path, audio_path: &str, progress: &dyn Fn(&str, f64)) -> Result<String, String> {
    let (cli, model) = ensure_whisper(base_dir, progress)?;
    progress("Transcrevendo", -1.0);
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(16);
    let out = Command::new(&cli)
        .current_dir(cli.parent().unwrap_or(Path::new(".")))
        .arg("-m").arg(&model)
        .arg("-f").arg(audio_path)
        .arg("-l").arg("auto")
        .arg("-t").arg(threads.to_string())
        .arg("-nt").arg("-np")
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("falha ao executar Whisper: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('[') )
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string();
    if text.is_empty() {
        let err = String::from_utf8_lossy(&out.stderr);
        let tail: String = err.lines().rev().take(2).collect::<Vec<_>>().join(" | ");
        return Err(if out.status.success() { "não deu para entender a fala".into() } else { format!("Whisper falhou: {tail}") });
    }
    Ok(text)
}

//! Mídia, anexos de arquivos/fotos e detecção multi-origem de imagens na Área de IA.
//!
//! Cobre:
//! - Anexos do usuário (picker nativo multi-arquivo, drag-and-drop, paste) persistidos em `<ai>/attachments/`
//! - Entrega robusta para Claude Code (stream-json + --add-dir), Codex (-i + paths) e Antigravity (--add-dir + trustedWorkspaces)
//! - Detecção em tempo real de geração/busca de imagens (Google Flow, Antigravity image-generator, Codex image_generation, MCPs)
//! - Extração de imagens produzidas/baixadas em disco ou URLs sem falsos positivos em listagens antigas
//! - Download/salvamento e cache local para cópia de imagens remotas para a área de transferência

use base64::Engine as _;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_COPY_ATTACH_BYTES: u64 = 50 * 1024 * 1024; // 50 MB: acima disso mantém referência ao caminho original
const MAX_UPLOAD_STAGE_BYTES: usize = 45 * 1024 * 1024; // 45 MB via IPC drag-and-drop / paste
const MAX_CLAUDE_INLINE_IMAGE_BYTES: u64 = 3_500_000; // ~4.7 MB em base64 (abaixo do limite de 5 MB da Anthropic)
const MAX_CLAUDE_INLINE_IMAGES: usize = 5;
const MAX_INLINE_TEXT_FILE_BYTES: u64 = 16 * 1024;
const MAX_INLINE_TEXT_TOTAL_BYTES: usize = 32 * 1024;

// ───────────────────────────── modelos de dados ─────────────────────────────

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiAttachment {
    pub id: String,
    pub name: String,
    pub path: String,
    /// "image" | "document" | "code" | "audio" | "video" | "archive" | "file"
    pub kind: String,
    #[serde(default)]
    pub mime: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub ext: String,
}

fn default_media_status() -> String {
    "ready".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiMediaItem {
    pub id: String,
    /// "image"
    pub kind: String,
    /// "local" | "url" | "data"
    pub source: String,
    /// Caminho absoluto local ou URL https://
    pub src: String,
    #[serde(default)]
    pub caption: String,
    #[serde(default)]
    pub mime: String,
    /// "generating" | "ready" | "error"
    #[serde(default = "default_media_status")]
    pub status: String,
    #[serde(default)]
    pub tool_id: String,
    #[serde(default)]
    pub aspect: String,
    #[serde(default)]
    pub origin: String,
    /// Imagem só "vista" no percurso (saída de tool genérica, não de geração). Some no fim do turno
    /// se a resposta final não a citar.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub incidental: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageGenSpec {
    pub count: usize,
    pub aspect: String,
    pub caption: String,
    pub origin: String,
    pub verb: String,
}

// ───────────────────────────── utilidades básicas ─────────────────────────────

fn new_media_id(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    format!("{}_{}_{}", prefix, ms, n)
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let cut: String = s.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

pub fn is_image_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "jfif" | "webp" | "gif" | "bmp" | "svg" | "avif" | "ico" | "tif" | "tiff"
    )
}

pub fn is_vision_image_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "jfif" | "webp" | "gif"
    )
}

fn is_inline_text_ext(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "txt"
            | "md"
            | "markdown"
            | "json"
            | "jsonl"
            | "yaml"
            | "yml"
            | "toml"
            | "ini"
            | "cfg"
            | "conf"
            | "env"
            | "csv"
            | "tsv"
            | "xml"
            | "html"
            | "htm"
            | "css"
            | "scss"
            | "less"
            | "js"
            | "mjs"
            | "cjs"
            | "jsx"
            | "ts"
            | "tsx"
            | "py"
            | "rs"
            | "go"
            | "java"
            | "kt"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "cs"
            | "php"
            | "rb"
            | "swift"
            | "sql"
            | "sh"
            | "bash"
            | "ps1"
            | "bat"
            | "cmd"
            | "log"
            | "diff"
            | "patch"
            | "dockerfile"
            | "gitignore"
            | "vue"
            | "svelte"
    )
}

pub fn classify_file(name: &str, mime_hint: &str) -> (String, String, String) {
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    let mime_l = mime_hint
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    let ext = if ext.is_empty() && !mime_l.is_empty() {
        match mime_l.as_str() {
            "image/png" => "png".into(),
            "image/jpeg" | "image/jpg" => "jpg".into(),
            "image/webp" => "webp".into(),
            "image/gif" => "gif".into(),
            "image/svg+xml" => "svg".into(),
            "image/bmp" => "bmp".into(),
            "image/avif" => "avif".into(),
            "application/pdf" => "pdf".into(),
            "text/plain" => "txt".into(),
            "text/markdown" => "md".into(),
            "application/json" => "json".into(),
            "text/csv" => "csv".into(),
            "audio/mpeg" => "mp3".into(),
            "audio/wav" | "audio/x-wav" => "wav".into(),
            "audio/ogg" => "ogg".into(),
            "video/mp4" => "mp4".into(),
            "video/webm" => "webm".into(),
            _ => String::new(),
        }
    } else {
        ext
    };

    let mime = if !mime_l.is_empty() && mime_l != "application/octet-stream" {
        mime_l
    } else {
        match ext.as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" | "jfif" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            "bmp" => "image/bmp",
            "svg" => "image/svg+xml",
            "avif" => "image/avif",
            "ico" => "image/x-icon",
            "tif" | "tiff" => "image/tiff",
            "pdf" => "application/pdf",
            "txt" | "log" => "text/plain",
            "md" | "markdown" => "text/markdown",
            "json" | "jsonl" => "application/json",
            "csv" => "text/csv",
            "html" | "htm" => "text/html",
            "css" => "text/css",
            "js" | "mjs" | "cjs" => "text/javascript",
            "ts" | "tsx" => "text/typescript",
            "xml" => "application/xml",
            "zip" => "application/zip",
            "mp3" => "audio/mpeg",
            "wav" => "audio/wav",
            "ogg" | "opus" => "audio/ogg",
            "m4a" => "audio/mp4",
            "flac" => "audio/flac",
            "mp4" => "video/mp4",
            "webm" => "video/webm",
            "mov" => "video/quicktime",
            "mkv" => "video/x-matroska",
            "glb" => "model/gltf-binary",
            "gltf" => "model/gltf+json",
            "obj" | "mtl" => "text/plain",
            "stl" => "model/stl",
            "ply" => "application/octet-stream",
            _ => "application/octet-stream",
        }
        .to_string()
    };

    let kind = if is_image_ext(&ext) || mime.starts_with("image/") {
        "image"
    } else if matches!(
        ext.as_str(),
        "pdf" | "doc" | "docx" | "odt" | "rtf" | "xls" | "xlsx" | "ods" | "csv" | "tsv" | "ppt" | "pptx" | "txt" | "md" | "markdown" | "epub"
    ) {
        "document"
    } else if matches!(
        ext.as_str(),
        "rs" | "js" | "mjs" | "cjs" | "jsx" | "ts" | "tsx" | "py" | "go" | "java" | "kt" | "c" | "h" | "cpp" | "hpp" | "cs" | "php" | "rb" | "swift" | "html" | "htm" | "css" | "scss" | "less" | "json" | "jsonl" | "yaml" | "yml" | "toml" | "xml" | "sql" | "sh" | "bash" | "ps1" | "bat" | "cmd" | "vue" | "svelte" | "ini" | "cfg" | "conf" | "log" | "diff" | "patch"
    ) {
        "code"
    } else if matches!(ext.as_str(), "mp3" | "wav" | "ogg" | "opus" | "m4a" | "flac" | "aac" | "wma")
        || mime.starts_with("audio/")
    {
        "audio"
    } else if matches!(ext.as_str(), "mp4" | "webm" | "mov" | "mkv" | "avi" | "wmv" | "m4v")
        || mime.starts_with("video/")
    {
        "video"
    } else if matches!(ext.as_str(), "glb" | "gltf" | "obj" | "stl" | "ply" | "fbx") {
        "model3d"
    } else if matches!(ext.as_str(), "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz") {
        "archive"
    } else {
        "file"
    };

    (kind.to_string(), mime, ext)
}

fn sanitize_filename(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("arquivo");
    let cleaned: String = base
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "arquivo".to_string()
    } else {
        truncate_chars(trimmed, 100)
    }
}

pub fn format_bytes(n: u64) -> String {
    if n < 1024 {
        format!("{} B", n)
    } else if n < 1024 * 1024 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else if n < 1024 * 1024 * 1024 {
        format!("{:.1} MB", n as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", n as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

// ───────────────────────────── seletor nativo multi-arquivo Windows ─────────────────────────────

pub fn pick_files_native(initial: &str) -> Vec<String> {
    pick_local_files(initial, false)
}

pub(crate) fn pick_devtools_source() -> Option<String> {
    pick_local_files("", true).into_iter().next()
}

fn pick_local_files(initial: &str, project: bool) -> Vec<String> {
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName,
        FOS_ALLOWMULTISELECT, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH,
    };

    unsafe {
        let hr_init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let result = (|| -> Vec<String> {
            let Ok(dialog) = CoCreateInstance::<_, IFileOpenDialog>(&FileOpenDialog, None, CLSCTX_ALL) else {
                return Vec::new();
            };
            if let Ok(mut opts) = dialog.GetOptions() {
                opts |= FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST;
                if !project { opts |= FOS_ALLOWMULTISELECT; }
                let _ = dialog.SetOptions(opts);
            }
            let _ = dialog.SetTitle(&HSTRING::from(if project {
                "DevTools IA · Escolha um arquivo CSS ou HTML para visualizar o diff"
            } else {
                "Anexar fotos ou arquivos"
            }));
            if !initial.is_empty() && Path::new(initial).is_dir() {
                if let Ok(item) =
                    SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(initial), None)
                {
                    let _ = dialog.SetFolder(&item);
                }
            }
            if dialog.Show(None).is_err() {
                return Vec::new();
            }
            let Ok(items) = dialog.GetResults() else {
                return Vec::new();
            };
            let count = items.GetCount().unwrap_or(0);
            let mut out = Vec::with_capacity(count as usize);
            for i in 0..count {
                if let Ok(item) = items.GetItemAt(i) {
                    if let Ok(pw) = item.GetDisplayName(SIGDN_FILESYSPATH) {
                        let pw: PWSTR = pw;
                        if let Ok(s) = pw.to_string() {
                            if !s.is_empty() {
                                out.push(s);
                            }
                        }
                        CoTaskMemFree(Some(pw.0 as _));
                    }
                }
            }
            out
        })();
        if hr_init.is_ok() {
            CoUninitialize();
        }
        result
    }
}

// ───────────────────────────── staging de anexos ─────────────────────────────

pub fn attachments_dir(base_dir: &Path) -> PathBuf {
    let d = base_dir.join("attachments");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn generated_dir(base_dir: &Path) -> PathBuf {
    let d = base_dir.join("files").join("generated");
    let _ = std::fs::create_dir_all(&d);
    d
}

pub fn stage_local_path(base_dir: &Path, src_path: &str) -> Result<AiAttachment, String> {
    let src = Path::new(src_path.trim());
    if !src.is_file() {
        return Err("Arquivo não encontrado.".into());
    }
    let meta = std::fs::metadata(src).map_err(|e| format!("Não consegui ler o arquivo: {}", e))?;
    let size = meta.len();
    let orig_name = src
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("arquivo")
        .to_string();
    let (kind, mime, ext) = classify_file(&orig_name, "");
    let id = new_media_id("att");

    let final_path = if size <= MAX_COPY_ATTACH_BYTES {
        let dir = attachments_dir(base_dir);
        let safe = sanitize_filename(&orig_name);
        let dest = dir.join(format!("{}_{}", id, safe));
        match std::fs::copy(src, &dest) {
            Ok(_) => dest.to_string_lossy().to_string(),
            Err(_) => src.to_string_lossy().to_string(),
        }
    } else {
        src.to_string_lossy().to_string()
    };

    Ok(AiAttachment {
        id,
        name: orig_name,
        path: final_path,
        kind,
        mime,
        size,
        ext,
    })
}

pub fn stage_uploaded_bytes(
    base_dir: &Path,
    name: &str,
    mime_hint: &str,
    data_b64: &str,
) -> Result<AiAttachment, String> {
    let clean = data_b64
        .trim()
        .split_once(',')
        .map(|(_, b)| b)
        .unwrap_or(data_b64.trim());
    let raw = base64::engine::general_purpose::STANDARD
        .decode(clean.as_bytes())
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(clean.as_bytes()))
        .map_err(|_| "Não consegui decodificar o arquivo enviado.".to_string())?;
    if raw.len() > MAX_UPLOAD_STAGE_BYTES {
        return Err("Arquivo excede 45 MB para arrastar/colar — use o botão de clipe para anexar arquivos maiores.".into());
    }
    let (kind, mime, ext) = classify_file(name, mime_hint);
    let mut display_name = if name.trim().is_empty() {
        if ext.is_empty() {
            "anexo".to_string()
        } else {
            format!("anexo.{}", ext)
        }
    } else {
        name.trim().to_string()
    };
    if Path::new(&display_name).extension().is_none() && !ext.is_empty() {
        display_name = format!("{}.{}", display_name, ext);
    }

    let id = new_media_id("att");
    let dir = attachments_dir(base_dir);
    let safe = sanitize_filename(&display_name);
    let dest = dir.join(format!("{}_{}", id, safe));
    std::fs::write(&dest, &raw).map_err(|e| format!("Falha ao salvar anexo: {}", e))?;

    Ok(AiAttachment {
        id,
        name: display_name,
        path: dest.to_string_lossy().to_string(),
        kind,
        mime,
        size: raw.len() as u64,
        ext,
    })
}

pub fn save_generated_base64_image(
    base_dir: &Path,
    mime: &str,
    data_b64: &str,
    prefix: &str,
) -> Option<String> {
    let clean = data_b64
        .trim()
        .split_once(',')
        .map(|(_, b)| b)
        .unwrap_or(data_b64.trim());
    let raw = base64::engine::general_purpose::STANDARD
        .decode(clean.as_bytes())
        .or_else(|_| base64::engine::general_purpose::STANDARD_NO_PAD.decode(clean.as_bytes()))
        .ok()?;
    if raw.is_empty() || raw.len() > 40 * 1024 * 1024 {
        return None;
    }
    let m = mime
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    let ext = match m.as_str() {
        "image/jpeg" | "image/jpg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/svg+xml" => "svg",
        "image/bmp" => "bmp",
        "image/avif" => "avif",
        _ => "png",
    };
    let dir = generated_dir(base_dir);
    let id = new_media_id(prefix);
    let path = dir.join(format!("{}.{}", id, ext));
    std::fs::write(&path, raw).ok()?;
    Some(path.to_string_lossy().to_string())
}

// ───────────────────────────── download / cópia de imagens ─────────────────────────────

fn fetch_remote_image(url: &str) -> Result<(Vec<u8>, String), String> {
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err("URL inválida.".into());
    }
    let agent = ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(30))
        .build();
    let resp = agent
        .get(url)
        .set("User-Agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Solas/1.0")
        .call()
        .map_err(|e| format!("Falha ao baixar imagem: {}", e))?;
    let ct = resp
        .header("content-type")
        .unwrap_or("image/png")
        .split(';')
        .next()
        .unwrap_or("image/png")
        .trim()
        .to_ascii_lowercase();
    let mut reader = resp.into_reader();
    let mut bytes = Vec::new();
    let mut chunk = [0u8; 16384];
    loop {
        let n = std::io::Read::read(&mut reader, &mut chunk)
            .map_err(|e| format!("Erro lendo imagem: {}", e))?;
        if n == 0 {
            break;
        }
        if bytes.len() + n > 40 * 1024 * 1024 {
            return Err("Imagem muito grande (máx. 40 MB).".into());
        }
        bytes.extend_from_slice(&chunk[..n]);
    }
    if bytes.is_empty() {
        return Err("Imagem vazia.".into());
    }
    Ok((bytes, ct))
}

fn ext_from_mime_or_url(mime: &str, src: &str) -> String {
    let m = mime
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    match m.as_str() {
        "image/png" => return "png".into(),
        "image/jpeg" | "image/jpg" => return "jpg".into(),
        "image/webp" => return "webp".into(),
        "image/gif" => return "gif".into(),
        "image/svg+xml" => return "svg".into(),
        "image/bmp" => return "bmp".into(),
        "image/avif" => return "avif".into(),
        _ => {}
    }
    let clean = src.split(['?', '#']).next().unwrap_or(src);
    if let Some(ext) = Path::new(clean).extension().and_then(|e| e.to_str()) {
        let low = ext.to_ascii_lowercase();
        if is_image_ext(&low) {
            return low;
        }
    }
    "png".into()
}

pub fn save_image_to_downloads(
    src: &str,
    source: &str,
    suggested_name: &str,
) -> Result<String, String> {
    let dl_dir = crate::system::downloads_dir();
    let _ = std::fs::create_dir_all(&dl_dir);

    let (bytes, ext, base_stem) = if source == "url" || src.starts_with("http://") || src.starts_with("https://") {
        let (b, ct) = fetch_remote_image(src)?;
        let ext = ext_from_mime_or_url(&ct, src);
        let stem = if !suggested_name.trim().is_empty() {
            Path::new(&sanitize_filename(suggested_name))
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("imagem")
                .to_string()
        } else {
            format!("solas-{}", crate::system::stamp())
        };
        (b, ext, stem)
    } else if src.starts_with("data:image/") {
        let (head, b64) = src
            .split_once(',')
            .ok_or_else(|| "Data URI inválida.".to_string())?;
        let mime = head
            .strip_prefix("data:")
            .unwrap_or("image/png")
            .split(';')
            .next()
            .unwrap_or("image/png");
        let b = base64::engine::general_purpose::STANDARD
            .decode(b64.as_bytes())
            .map_err(|_| "Base64 inválido.".to_string())?;
        let ext = ext_from_mime_or_url(mime, "");
        (b, ext, format!("solas-{}", crate::system::stamp()))
    } else {
        let p = Path::new(src);
        if !p.is_file() {
            return Err("Arquivo de imagem não encontrado no disco.".into());
        }
        let b = std::fs::read(p).map_err(|e| format!("Falha ao ler imagem: {}", e))?;
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_else(|| "png".into());
        let stem = if !suggested_name.trim().is_empty() {
            Path::new(&sanitize_filename(suggested_name))
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("imagem")
                .to_string()
        } else {
            p.file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("imagem")
                .to_string()
        };
        (b, ext, stem)
    };

    let dest = crate::system::free_name(&dl_dir, &sanitize_filename(&base_stem), &ext);
    std::fs::write(&dest, bytes).map_err(|e| format!("Falha ao salvar em Downloads: {}", e))?;
    Ok(dest.to_string_lossy().to_string())
}

pub fn cache_remote_image_for_copy(base_dir: &Path, url: &str) -> Result<String, String> {
    let (bytes, ct) = fetch_remote_image(url)?;
    let ext = ext_from_mime_or_url(&ct, url);
    let dir = base_dir.join("cache");
    let _ = std::fs::create_dir_all(&dir);
    let dest = dir.join(format!("{}.{}", new_media_id("cp"), ext));
    std::fs::write(&dest, bytes).map_err(|e| format!("Falha ao preparar imagem: {}", e))?;
    Ok(dest.to_string_lossy().to_string())
}

// ───────────────────────────── entrega dos anexos aos agentes ─────────────────────────────

pub fn attachment_extra_dirs(base_dir: &Path, attachments: &[AiAttachment]) -> Vec<String> {
    if attachments.is_empty() {
        return Vec::new();
    }
    let mut dirs = Vec::new();
    let mut seen = HashSet::new();
    let att_dir = attachments_dir(base_dir);
    let att_dir_s = att_dir.to_string_lossy().to_string();
    seen.insert(att_dir_s.to_ascii_lowercase());
    dirs.push(att_dir_s);

    for a in attachments {
        if let Some(parent) = Path::new(&a.path).parent() {
            if parent.is_dir() {
                let ps = parent.to_string_lossy().to_string();
                let key = ps.to_ascii_lowercase();
                if seen.insert(key) {
                    dirs.push(ps);
                }
            }
        }
    }
    dirs
}

pub fn codex_image_paths(attachments: &[AiAttachment]) -> Vec<String> {
    attachments
        .iter()
        .filter(|a| a.kind == "image" && is_vision_image_ext(&a.ext) && Path::new(&a.path).is_file())
        .map(|a| a.path.clone())
        .collect()
}

pub fn format_attachments_prompt(attachments: &[AiAttachment], provider: &str) -> String {
    if attachments.is_empty() {
        return String::new();
    }
    let mut out = String::from("<attached_files>\n");
    out.push_str("The user attached the following local file(s) to this message:\n");

    let mut inline_used = 0usize;
    let mut inlined_sections: Vec<(String, String)> = Vec::new();

    for (idx, a) in attachments.iter().enumerate() {
        out.push_str(&format!(
            "{}. name=\"{}\" kind=\"{}\" mime=\"{}\" size=\"{}\" path=\"{}\"\n",
            idx + 1,
            a.name,
            a.kind,
            a.mime,
            format_bytes(a.size),
            a.path
        ));

        // Para pequenos arquivos texto/código UTF-8, já entrega o conteúdo inline (zero turnos extras)
        if a.kind != "image"
            && a.size > 0
            && a.size <= MAX_INLINE_TEXT_FILE_BYTES
            && is_inline_text_ext(&a.ext)
            && inline_used < MAX_INLINE_TEXT_TOTAL_BYTES
        {
            if let Ok(raw) = std::fs::read(&a.path) {
                if !raw.contains(&0) {
                    if let Ok(text) = String::from_utf8(raw) {
                        if inline_used + text.len() <= MAX_INLINE_TEXT_TOTAL_BYTES {
                            inline_used += text.len();
                            inlined_sections.push((a.name.clone(), text));
                        }
                    }
                }
            }
        }
    }

    let has_images = attachments.iter().any(|a| a.kind == "image");
    let has_docs = attachments.iter().any(|a| a.kind != "image");
    match provider {
        "antigravity" => {
            if has_images || has_docs {
                out.push_str("Use your `read_file` tool on the exact `path` above to inspect attached images, PDFs, audio, video, or larger documents.\n");
            }
        }
        "codex" => {
            if has_images {
                out.push_str("Attached images are also provided directly to your vision input and are available on disk at the paths above.\n");
            }
            if has_docs {
                out.push_str("Inspect attached non-inlined documents/files directly from their exact paths above.\n");
            }
        }
        _ => {
            if has_images {
                out.push_str("Attached images are provided directly (or can be inspected via the Read tool at the exact paths above).\n");
            }
            if has_docs {
                out.push_str("Use the Read tool (or shell/python if binary) on the exact paths above for any document not inlined below.\n");
            }
        }
    }

    if attachments.iter().any(|a| a.kind == "audio") {
        out.push_str("The audio attachment is a voice message the user recorded and sent to you. Solas already transcribed it: the user message text is the transcript — treat it as what the user said and answer it directly (no need to open the audio file). Only if the message text is empty, transcribe the audio file yourself.\n");
    }

    for (name, text) in inlined_sections {
        out.push_str(&format!("\n<file_content name=\"{}\">\n{}\n</file_content>\n", name, text));
    }

    out.push_str("</attached_files>");
    out
}

/// Monta linha NDJSON para `claude -p --input-format stream-json` quando há imagens válidas para visão nativa.
/// Retorna `None` quando não há imagens inlineáveis (mantendo texto puro no stdin, zero risco de regressão).
pub fn build_claude_stream_json_input(prompt: &str, attachments: &[AiAttachment]) -> Option<String> {
    let mut blocks: Vec<Value> = Vec::new();
    let mut count = 0usize;

    for a in attachments {
        if count >= MAX_CLAUDE_INLINE_IMAGES {
            break;
        }
        if a.kind != "image" {
            continue;
        }
        let media_type = match a.ext.to_ascii_lowercase().as_str() {
            "png" => "image/png",
            "jpg" | "jpeg" | "jfif" => "image/jpeg",
            "webp" => "image/webp",
            "gif" => "image/gif",
            _ => continue,
        };
        let p = Path::new(&a.path);
        let Ok(meta) = std::fs::metadata(p) else {
            continue;
        };
        if meta.len() == 0 || meta.len() > MAX_CLAUDE_INLINE_IMAGE_BYTES {
            continue;
        }
        let Ok(bytes) = std::fs::read(p) else {
            continue;
        };
        let b64 = base64::engine::general_purpose::STANDARD.encode(bytes);
        blocks.push(json!({
            "type": "image",
            "source": {
                "type": "base64",
                "media_type": media_type,
                "data": b64,
            }
        }));
        count += 1;
    }

    if blocks.is_empty() {
        return None;
    }
    blocks.push(json!({
        "type": "text",
        "text": prompt,
    }));

    let payload = json!({
        "type": "user",
        "message": {
            "role": "user",
            "content": blocks,
        }
    });
    Some(format!("{}\n", payload))
}

// ───────────────────────────── detecção de ferramentas de imagem (skeleton ao vivo) ─────────────────────────────

fn normalize_aspect(raw: &str) -> String {
    let s = raw.trim().to_ascii_lowercase();
    match s.as_str() {
        "1:1" | "square" | "1024x1024" | "512x512" | "2048x2048" => "1:1".into(),
        "16:9" | "landscape" | "widescreen" | "1792x1024" | "1344x768" | "1920x1080" => "16:9".into(),
        "9:16" | "portrait" | "vertical" | "1024x1792" | "768x1344" | "1080x1920" => "9:16".into(),
        "4:3" | "1152x896" | "1024x768" => "4:3".into(),
        "3:4" | "896x1152" | "768x1024" => "3:4".into(),
        "3:2" | "1536x1024" | "1200x800" => "3:2".into(),
        "2:3" | "1024x1536" | "800x1200" => "2:3".into(),
        _ => {
            if let Some((a, b)) = s.split_once(':') {
                if a.trim().parse::<u32>().is_ok() && b.trim().parse::<u32>().is_ok() {
                    return format!("{}:{}", a.trim(), b.trim());
                }
            }
            "1:1".into()
        }
    }
}

fn unwrap_mcp_call(raw_name: &str, input: &Value) -> (String, String, Value) {
    // Antigravity call_mcp_tool -> pode envolver solas_call ou uma tool MCP direta
    if raw_name == "call_mcp_tool" {
        let inner_name = input["ToolName"]
            .as_str()
            .or_else(|| input["tool_name"].as_str())
            .or_else(|| input["Tool"].as_str())
            .or_else(|| input["name"].as_str())
            .unwrap_or("");
        let inner_args = ["Arguments", "arguments", "Args", "Input"]
            .iter()
            .map(|k| &input[*k])
            .find(|v| !v.is_null())
            .cloned()
            .unwrap_or(Value::Null);
        let inner_args = match inner_args {
            Value::String(ref s) => serde_json::from_str::<Value>(s).unwrap_or(inner_args),
            other => other,
        };
        if !inner_name.is_empty() {
            return unwrap_mcp_call(inner_name, &inner_args);
        }
    }

    if raw_name == "solas_call" || raw_name.ends_with("__solas_call") {
        let app = input["app"].as_str().unwrap_or("").trim().to_string();
        let tool = input["tool"].as_str().unwrap_or("").trim().to_string();
        let args = input
            .get("arguments")
            .cloned()
            .unwrap_or(Value::Null);
        return (app, tool, args);
    }

    // Claude MCP format: mcp__<server>__<tool>
    if let Some(rest) = raw_name.strip_prefix("mcp__") {
        if let Some((srv, tool)) = rest.split_once("__") {
            return (srv.to_string(), tool.to_string(), input.clone());
        }
    }

    (String::new(), raw_name.to_string(), input.clone())
}

fn extract_prompt_hint(args: &Value) -> String {
    for key in ["prompt", "Prompt", "description", "Description", "query", "Query", "text", "brief", "Role"] {
        if let Some(s) = args[key].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            return truncate_chars(s, 72);
        }
    }
    String::new()
}

fn extract_aspect_hint(args: &Value) -> String {
    for key in ["aspect", "aspect_ratio", "aspectRatio", "size", "Size", "dimensions", "ratio"] {
        if let Some(s) = args[key].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            return normalize_aspect(s);
        }
    }
    "1:1".into()
}

fn extract_count_hint(args: &Value) -> usize {
    for key in ["count", "n", "num_images", "numImages", "numberOfImages", "quantity"] {
        if let Some(n) = args[key].as_u64() {
            return (n as usize).clamp(1, 4);
        }
    }
    1
}

/// Detecta se uma chamada de ferramenta (nativa, subagente ou MCP/conector) está gerando ou buscando imagem.
/// Quando retorna `Some(ImageGenSpec)`, a UI exibe imediatamente o skeleton moderno animado!
pub fn detect_image_tool_start(raw_name: &str, input: &Value) -> Option<ImageGenSpec> {
    // 1. Subagente nativo de geração de imagem do Antigravity (invoke_subagent TypeName=image-generator)
    if raw_name == "invoke_subagent" {
        let ty = input["TypeName"]
            .as_str()
            .or_else(|| input["type_name"].as_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ty.contains("image") || ty.contains("imagen") || ty.contains("photo") {
            return Some(ImageGenSpec {
                count: 1,
                aspect: extract_aspect_hint(input),
                caption: extract_prompt_hint(input),
                origin: "Antigravity".into(),
                verb: "Gerando imagem".into(),
            });
        }
        return None;
    }

    // 2. Codex nativo image_generation / image_generation_call
    let raw_l = raw_name.to_ascii_lowercase();
    if raw_l == "image_generation" || raw_l == "image_generation_call" {
        return Some(ImageGenSpec {
            count: 1,
            aspect: extract_aspect_hint(input),
            caption: extract_prompt_hint(input),
            origin: "Codex".into(),
            verb: "Gerando imagem".into(),
        });
    }

    let (app, tool, args) = unwrap_mcp_call(raw_name, input);
    let app_l = app.to_ascii_lowercase();
    let tool_l = tool.to_ascii_lowercase();

    // 3. Google Flow (Nano Banana imagens vs Veo vídeos)
    if tool_l == "flow_generate" || (app_l.contains("flow") && tool_l.contains("generate")) {
        let mode = args["mode"].as_str().unwrap_or("image").to_ascii_lowercase();
        if mode == "video" {
            return None;
        }
        return Some(ImageGenSpec {
            count: extract_count_hint(&args),
            aspect: extract_aspect_hint(&args),
            caption: extract_prompt_hint(&args),
            origin: "Google Flow".into(),
            verb: "Gerando com Google Flow".into(),
        });
    }
    if tool_l == "flow_collect" || tool_l == "flow_download" {
        return Some(ImageGenSpec {
            count: 1,
            aspect: "1:1".into(),
            caption: String::new(),
            origin: "Google Flow".into(),
            verb: "Baixando do Google Flow".into(),
        });
    }

    // 4. Ferramentas genéricas de geração de imagem (MCPs, modelos, conectores)
    const GEN_PATTERNS: &[&str] = &[
        "generate_image",
        "image_generate",
        "image_generation",
        "image_gen",
        "create_image",
        "edit_image",
        "render_image",
        "draw_image",
        "make_image",
        "text_to_image",
        "txt2img",
        "img2img",
        "dalle",
        "dall_e",
        "imagen",
        "nano_banana",
        "stable_diffusion",
        "midjourney",
        "ideogram",
        "recraft",
        "flux_generate",
        "generate_art",
        "generate_photo",
    ];
    if GEN_PATTERNS.iter().any(|p| tool_l.contains(p)) {
        let origin = if !app.is_empty() {
            capitalize_first(&app)
        } else {
            "Gerador de imagem".into()
        };
        return Some(ImageGenSpec {
            count: extract_count_hint(&args),
            aspect: extract_aspect_hint(&args),
            caption: extract_prompt_hint(&args),
            origin,
            verb: "Gerando imagem".into(),
        });
    }

    // 5. Ferramentas/conectores de busca ou download de imagem/foto
    const FETCH_PATTERNS: &[&str] = &[
        "search_image",
        "search_images",
        "search_photo",
        "search_photos",
        "find_image",
        "fetch_image",
        "download_image",
        "get_image",
        "stock_photo",
        "unsplash",
        "pexels",
        "pixabay",
    ];
    if FETCH_PATTERNS.iter().any(|p| tool_l.contains(p))
        || (matches!(app_l.as_str(), "unsplash" | "pexels" | "pixabay" | "giphy")
            && (tool_l.contains("search") || tool_l.contains("get") || tool_l.contains("random") || tool_l.contains("fetch")))
    {
        let origin = if !app.is_empty() {
            capitalize_first(&app)
        } else {
            "Busca de imagem".into()
        };
        return Some(ImageGenSpec {
            count: 1,
            aspect: "4:3".into(),
            caption: extract_prompt_hint(&args),
            origin,
            verb: "Buscando imagem".into(),
        });
    }

    None
}

fn capitalize_first(s: &str) -> String {
    let mut ch = s.chars();
    match ch.next() {
        Some(f) => format!("{}{}", f.to_uppercase(), ch.as_str()),
        None => String::new(),
    }
}

pub fn make_generating_items(tool_id: &str, spec: &ImageGenSpec) -> Vec<AiMediaItem> {
    (0..spec.count.clamp(1, 4))
        .map(|i| AiMediaItem {
            id: format!("skel_{}_{}", tool_id, i),
            kind: "image".into(),
            source: "local".into(),
            src: String::new(),
            caption: spec.caption.clone(),
            mime: String::new(),
            status: "generating".into(),
            tool_id: tool_id.to_string(),
            aspect: spec.aspect.clone(),
            origin: if spec.origin.is_empty() {
                spec.verb.clone()
            } else {
                spec.origin.clone()
            },
            incidental: false,
        })
        .collect()
}

// ───────────────────────────── extração robusta de imagens produzidas/baixadas ─────────────────────────────

fn pct_decode_basic(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn normalize_path_key(p: &str) -> String {
    p.trim()
        .replace('/', "\\")
        .to_ascii_lowercase()
}

fn file_mtime_secs(p: &Path) -> Option<u64> {
    std::fs::metadata(p)
        .ok()?
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}

/// Extrai caminhos locais de arquivos de imagem reais mencionados em texto (saída de ferramenta,
/// JSON, markdown ou terminal). Suporta espaços no caminho, `\\` escapado em JSON e `file:///`.
/// Quando `min_mtime_secs` é `Some(t)`, só aceita arquivos recém-criados/modificados (`mtime >= t`)
/// OU dentro de `<base_dir>/files/` (evitando spam de imagens antigas ao listar diretórios).
pub fn extract_local_image_paths(
    text: &str,
    base_dir: &Path,
    cwd: &str,
    min_mtime_secs: Option<u64>,
) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    // Desescapa barras duplas típicas de JSON (C:\\Users\\...) sem corromper texto normal
    let normalized = text.replace("\\\\", "\\");
    let files_root = base_dir.join("files").to_string_lossy().to_ascii_lowercase();
    let attachments_root = base_dir.join("attachments").to_string_lossy().to_ascii_lowercase();
    let mut results = Vec::new();
    let mut seen = HashSet::new();

    let mut try_push = |raw_candidate: &str| {
        let mut s = raw_candidate.trim().trim_matches(|c: char| {
            matches!(c, '"' | '\'' | '`' | '<' | '>' | '[' | ']' | '{' | '}')
        });
        // Remove pontuação trailing comum fora de caminhos (ex.: "salvo em C:\a.png.")
        while let Some(last) = s.chars().last() {
            if matches!(last, '.' | ',' | ';' | ':' | '!' | '?' | ')') {
                // Só remove ')' se não houver '(' balanceado antes
                if last == ')' && s.contains('(') {
                    break;
                }
                s = &s[..s.len() - last.len_utf8()];
            } else {
                break;
            }
        }
        let s = s.strip_prefix("file:///").or_else(|| s.strip_prefix("file://")).unwrap_or(s);
        let s = if s.starts_with('/') && s.len() >= 3 && s.as_bytes()[2] == b':' {
            &s[1..]
        } else {
            s
        };
        let decoded = if s.contains('%') { pct_decode_basic(s) } else { s.to_string() };
        let path_buf = if decoded.len() >= 3
            && decoded.as_bytes()[0].is_ascii_alphabetic()
            && decoded.as_bytes()[1] == b':'
            && (decoded.as_bytes()[2] == b'\\' || decoded.as_bytes()[2] == b'/')
        {
            PathBuf::from(&decoded)
        } else if !cwd.is_empty() && (decoded.starts_with("./") || decoded.starts_with(".\\")) {
            Path::new(cwd).join(&decoded[2..])
        } else {
            return;
        };

        if !path_buf.is_file() {
            return;
        }
        let Some(ext) = path_buf.extension().and_then(|e| e.to_str()) else {
            return;
        };
        if !is_image_ext(ext) {
            return;
        }

        let canon_str = path_buf.to_string_lossy().to_string();
        let canon_lower = canon_str.to_ascii_lowercase();
        // Nunca re-exibe automaticamente um anexo enviado pelo próprio usuário como se fosse gerado pela IA
        if canon_lower.starts_with(&attachments_root) {
            return;
        }
        if let Some(min_t) = min_mtime_secs {
            let in_solas_files = canon_lower.starts_with(&files_root);
            if !in_solas_files {
                let mtime = file_mtime_secs(&path_buf).unwrap_or(0);
                if mtime < min_t {
                    return;
                }
            }
        }

        let key = normalize_path_key(&canon_str);
        if seen.insert(key) {
            results.push(canon_str);
        }
    };

    // 1. Procura todos os pontos onde aparece `X:\` ou `X:/` e captura até extensão de imagem conhecida
    const IMAGE_EXTS: &[&str] = &[
        ".png", ".jpg", ".jpeg", ".jfif", ".webp", ".gif", ".bmp", ".svg", ".avif",
    ];
    for line in normalized.lines() {
        let bytes = line.as_bytes();
        let line_l = line.to_ascii_lowercase();
        let mut i = 0;
        while i + 3 < bytes.len() {
            let is_drive = bytes[i].is_ascii_alphabetic()
                && bytes[i + 1] == b':'
                && (bytes[i + 2] == b'\\' || bytes[i + 2] == b'/')
                && (i == 0
                    || !bytes[i - 1].is_ascii_alphanumeric());
            if is_drive {
                // Encontra o fim mais próximo que termine em extensão de imagem nesta linha
                let rest_l = &line_l[i..];
                let mut best_end: Option<usize> = None;
                for ext in IMAGE_EXTS {
                    let mut search_from = 0;
                    while let Some(pos) = rest_l[search_from..].find(ext) {
                        let abs_end = search_from + pos + ext.len();
                        let next_ok = rest_l
                            .as_bytes()
                            .get(abs_end)
                            .map(|&b| !b.is_ascii_alphanumeric() && b != b'_' && b != b'-')
                            .unwrap_or(true);
                        if next_ok {
                            // Garante que não atravessou aspas, backtick, quebra de atributo JSON etc.
                            let seg = &line[i..i + abs_end];
                            if !seg.contains('"')
                                && !seg.contains('\'')
                                && !seg.contains('`')
                                && !seg.contains('\n')
                                && !seg.contains('\r')
                                && !seg.contains('<')
                                && !seg.contains('>')
                            {
                                best_end = Some(match best_end {
                                    Some(prev) => prev.min(abs_end),
                                    None => abs_end,
                                });
                                break;
                            }
                        }
                        search_from += pos + ext.len();
                    }
                }
                if let Some(end) = best_end {
                    let candidate = &line[i..i + end];
                    try_push(candidate);
                    i += end;
                    continue;
                }
            }
            i += 1;
        }
    }

    results
}

/// Extrai URLs diretas de imagem (`https://...png/jpg/webp/gif/avif`) de saídas de ferramentas de busca/geração.
pub fn extract_direct_image_urls(text: &str) -> Vec<String> {
    if text.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut i = 0;
    let bytes = text.as_bytes();
    while i + 8 < bytes.len() {
        let is_https = text[i..].starts_with("https://") || text[i..].starts_with("http://");
        if is_https {
            let mut end = i;
            while end < bytes.len() {
                let b = bytes[end];
                if b.is_ascii_whitespace()
                    || matches!(b, b'"' | b'\'' | b'`' | b'<' | b'>' | b')' | b']' | b'}' | b'\\')
                {
                    break;
                }
                end += 1;
            }
            let raw_url = text[i..end].trim_end_matches(|c| matches!(c, '.' | ',' | ';' | '!'));
            let path_part = raw_url.split(['?', '#']).next().unwrap_or(raw_url);
            let looks_image = Path::new(path_part)
                .extension()
                .and_then(|e| e.to_str())
                .map(is_image_ext)
                .unwrap_or(false)
                || raw_url.contains("images.unsplash.com/photo-")
                || raw_url.contains("images.pexels.com/photos/")
                || raw_url.contains("oaidalleapiprodscus.blob.core.windows.net/")
                || raw_url.contains("fal.media/files/")
                || raw_url.contains("replicate.delivery/");
            if looks_image && seen.insert(raw_url.to_string()) {
                out.push(raw_url.to_string());
                if out.len() >= 4 {
                    break;
                }
            }
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

/// Substitui skeletons de um `tool_id` pelas imagens prontas (ou limpa se a tool falhou/terminou sem imagem).
/// Retorna `true` se `media` foi alterado e precisa emitir `turnMedia`.
pub fn resolve_tool_media(
    media: &mut Vec<AiMediaItem>,
    tool_id: &str,
    was_image_tool: bool,
    is_error: bool,
    raw_output: &str,
    extra_saved_paths: &[String],
    base_dir: &Path,
    cwd: &str,
    turn_started_secs: u64,
    origin_hint: &str,
) -> bool {
    let had_skel = media
        .iter()
        .any(|m| m.tool_id == tool_id && m.status == "generating");

    // Se a tool de imagem falhou, remove skeletons pendentes dela
    if is_error {
        if had_skel {
            media.retain(|m| !(m.tool_id == tool_id && m.status == "generating"));
            return true;
        }
        return false;
    }

    // Se o Google Flow devolveu "Ainda gerando no Flow... Chame flow_collect", não mostra erro nem duplica
    let is_flow_pending = raw_output.contains("flow_collect") && raw_output.contains("Ainda gerando");
    if is_flow_pending {
        return false;
    }

    let min_mtime = if was_image_tool {
        None
    } else {
        Some(turn_started_secs.saturating_sub(5))
    };

    let mut paths = Vec::new();
    let mut seen_keys: HashSet<String> = media
        .iter()
        .filter(|m| m.status == "ready" && m.source == "local")
        .map(|m| normalize_path_key(&m.src))
        .collect();

    for p in extra_saved_paths {
        let key = normalize_path_key(p);
        if Path::new(p).is_file() && seen_keys.insert(key) {
            paths.push(p.clone());
        }
    }
    for p in extract_local_image_paths(raw_output, base_dir, cwd, min_mtime) {
        let key = normalize_path_key(&p);
        if seen_keys.insert(key) {
            paths.push(p);
        }
    }

    let mut urls = Vec::new();
    if paths.is_empty() && was_image_tool {
        let seen_urls: HashSet<String> = media
            .iter()
            .filter(|m| m.status == "ready" && m.source == "url")
            .map(|m| m.src.clone())
            .collect();
        for u in extract_direct_image_urls(raw_output) {
            if !seen_urls.contains(&u) {
                urls.push(u);
            }
        }
    }

    if paths.is_empty() && urls.is_empty() {
        if had_skel {
            media.retain(|m| !(m.tool_id == tool_id && m.status == "generating"));
            return true;
        }
        return false;
    }

    // Pega caption/aspect/origin do skeleton existente (se houver)
    let (prev_caption, prev_aspect, prev_origin) = media
        .iter()
        .find(|m| m.tool_id == tool_id)
        .map(|m| (m.caption.clone(), m.aspect.clone(), m.origin.clone()))
        .unwrap_or_else(|| (String::new(), String::new(), origin_hint.to_string()));

    let insert_pos = media
        .iter()
        .position(|m| m.tool_id == tool_id && m.status == "generating")
        .unwrap_or(media.len());
    media.retain(|m| !(m.tool_id == tool_id && m.status == "generating"));

    let mut created = Vec::new();
    for p in paths {
        let (_, mime, _) = classify_file(&p, "");
        created.push(AiMediaItem {
            id: new_media_id("img"),
            kind: "image".into(),
            source: "local".into(),
            src: p,
            caption: prev_caption.clone(),
            mime,
            status: "ready".into(),
            tool_id: tool_id.to_string(),
            aspect: prev_aspect.clone(),
            origin: prev_origin.clone(),
            incidental: !was_image_tool,
        });
    }
    for u in urls {
        created.push(AiMediaItem {
            id: new_media_id("img"),
            kind: "image".into(),
            source: "url".into(),
            src: u,
            caption: prev_caption.clone(),
            mime: "image/png".into(),
            status: "ready".into(),
            tool_id: tool_id.to_string(),
            aspect: prev_aspect.clone(),
            origin: prev_origin.clone(),
            incidental: !was_image_tool,
        });
    }

    let pos = insert_pos.min(media.len());
    for (offset, item) in created.into_iter().enumerate() {
        media.insert(pos + offset, item);
    }
    true
}

/// Limpa skeletons pendentes no fim do turno e materializa eventuais imagens `data:image/...;base64,...`
/// ou caminhos locais recém-gerados mencionados no texto final.
pub fn finalize_turn_media(
    media: &mut Vec<AiMediaItem>,
    final_text: &mut String,
    base_dir: &Path,
    cwd: &str,
    turn_started_secs: u64,
) {
    // 1. Remove qualquer skeleton ainda pendente (ex.: turno interrompido ou tool sem imagem)
    media.retain(|m| m.status != "generating");

    // 1b. Só fica no fim da resposta o que a resposta final mostra/cita. Imagens apenas vistas no
    //     percurso (Read, prints, contact sheets...) somem; se a resposta já embute imagens com ![..](..),
    //     o modelo escolheu o que mostrar e o resto (inclusive gerações intermediárias) também some.
    {
        let has_inline = final_text.contains("![");
        let referenced: HashSet<String> = extract_local_image_paths(final_text, base_dir, cwd, None)
            .iter()
            .map(|p| normalize_path_key(p))
            .collect();
        media.retain(|m| {
            let cited = if m.source == "local" {
                referenced.contains(&normalize_path_key(&m.src))
            } else {
                final_text.contains(m.src.as_str())
            };
            cited || (!m.incidental && !has_inline)
        });
    }

    // 2. Materializa eventuais data:image/...;base64,... no Markdown em arquivos locais (evita JSON gigante)
    if final_text.contains("data:image/") {
        let mut rebuilt = String::with_capacity(final_text.len());
        let mut rest = final_text.as_str();
        while let Some(pos) = rest.find("data:image/") {
            rebuilt.push_str(&rest[..pos]);
            let tail = &rest[pos..];
            let end = tail
                .find(|c: char| c.is_whitespace() || matches!(c, ')' | '"' | '\'' | '>' | ']'))
                .unwrap_or(tail.len());
            let uri = &tail[..end];
            if let Some((head, b64)) = uri.split_once(";base64,") {
                let mime = head.strip_prefix("data:").unwrap_or("image/png");
                if let Some(saved) = save_generated_base64_image(base_dir, mime, b64, "inline") {
                    rebuilt.push_str(&saved);
                } else {
                    rebuilt.push_str(uri);
                }
            } else {
                rebuilt.push_str(uri);
            }
            rest = &tail[end..];
        }
        rebuilt.push_str(rest);
        *final_text = rebuilt;
    }

    // 3. Se o texto final menciona caminhos locais de imagens recém-criadas (ou em <ai>/files/)
    //    que ainda não estão em `media`, adiciona para garantir exibição (a UI deduplica com ![...]).
    let mut seen: HashSet<String> = media
        .iter()
        .filter(|m| m.source == "local")
        .map(|m| normalize_path_key(&m.src))
        .collect();
    for p in extract_local_image_paths(final_text, base_dir, cwd, Some(turn_started_secs.saturating_sub(5))) {
        let key = normalize_path_key(&p);
        if seen.insert(key) {
            let (_, mime, _) = classify_file(&p, "");
            media.push(AiMediaItem {
                id: new_media_id("img"),
                kind: "image".into(),
                source: "local".into(),
                src: p,
                caption: String::new(),
                mime,
                status: "ready".into(),
                tool_id: String::new(),
                aspect: String::new(),
                origin: String::new(),
                incidental: false,
            });
        }
    }
}

// ───────────────────────────── Codex rollout watcher (geração nativa ao vivo) ─────────────────────────────

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodexRolloutImageEvent {
    Started {
        call_id: String,
        spec: ImageGenSpec,
    },
    Completed {
        item_id: String,
        revised_prompt: String,
        result_b64: Option<String>,
        is_error: bool,
    },
    CallFinished {
        call_id: String,
    },
}

/// Localiza o arquivo `rollout-*-<session_id>.jsonl` dentro de `<profile_dir>/sessions/`,
/// percorrendo anos/meses/dias do mais recente para o mais antigo para latência mínima.
pub fn find_codex_rollout_file(profile_dir: &Path, session_id: &str) -> Option<PathBuf> {
    if session_id.trim().is_empty() {
        return None;
    }
    let root = profile_dir.join("sessions");
    if !root.is_dir() {
        return None;
    }
    let needle = format!("{}.jsonl", session_id);
    fn walk_newest(dir: &Path, needle: &str, depth: usize) -> Option<PathBuf> {
        if depth > 4 {
            return None;
        }
        let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
            .ok()?
            .filter_map(|e| e.ok().map(|x| x.path()))
            .collect();
        // Ordem lexicográfica reversa coloca 2026 -> 12 -> 02 -> rollout mais novo primeiro
        entries.sort_by(|a, b| b.file_name().cmp(&a.file_name()));
        for p in &entries {
            if p.is_file() {
                if let Some(name) = p.file_name().and_then(|s| s.to_str()) {
                    if name.ends_with(needle) {
                        return Some(p.clone());
                    }
                }
            }
        }
        for p in entries {
            if p.is_dir() {
                if let Some(found) = walk_newest(&p, needle, depth + 1) {
                    return Some(found);
                }
            }
        }
        None
    }
    walk_newest(&root, &needle, 0)
}

/// Resolve o caminho em disco onde o Codex salva imagens nativas (`<profile_dir>/generated_images/<sid>/<id>.png`).
pub fn resolve_codex_generated_image_path(
    profile_dir: &Path,
    session_id: &str,
    item_id: &str,
) -> Option<String> {
    if session_id.is_empty() || item_id.is_empty() {
        return None;
    }
    let dir = profile_dir.join("generated_images").join(session_id);
    for ext in ["png", "jpg", "jpeg", "webp"] {
        let p = dir.join(format!("{}.{}", item_id, ext));
        if let Ok(meta) = std::fs::metadata(&p) {
            if meta.is_file() && meta.len() > 0 {
                return Some(p.to_string_lossy().to_string());
            }
        }
    }
    None
}

fn extract_js_string_field(code: &str, keys: &[&str]) -> Option<String> {
    let bytes = code.as_bytes();
    for key in keys {
        let mut search_from = 0;
        while let Some(pos) = code[search_from..].find(key) {
            let abs = search_from + pos;
            search_from = abs + key.len();
            // Verifica fronteira antes da chave
            if abs > 0 {
                let prev = bytes[abs - 1];
                if prev.is_ascii_alphanumeric() || prev == b'_' {
                    continue;
                }
            }
            let mut idx = abs + key.len();
            // Opcionalmente fecha aspas ao redor da chave JSON ("prompt":)
            if idx < bytes.len() && (bytes[idx] == b'"' || bytes[idx] == b'\'') {
                idx += 1;
            }
            while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
                idx += 1;
            }
            if idx >= bytes.len() || bytes[idx] != b':' {
                continue;
            }
            idx += 1;
            while idx < bytes.len() && bytes[idx].is_ascii_whitespace() {
                idx += 1;
            }
            if idx >= bytes.len() {
                continue;
            }
            let quote = bytes[idx];
            if quote != b'"' && quote != b'\'' && quote != b'`' {
                continue;
            }
            idx += 1;
            let mut out = String::new();
            let rest = &code[idx..];
            let mut chars = rest.chars();
            while let Some(ch) = chars.next() {
                if ch == '\\' {
                    if let Some(esc) = chars.next() {
                        match esc {
                            'n' => out.push(' '),
                            'r' => {}
                            't' => out.push(' '),
                            '\\' | '"' | '\'' | '`' => out.push(esc),
                            other => out.push(other),
                        }
                    }
                    continue;
                }
                if ch as u32 == quote as u32 {
                    let trimmed = out.trim();
                    if !trimmed.is_empty() {
                        return Some(trimmed.to_string());
                    }
                    break;
                }
                out.push(ch);
            }
        }
    }
    None
}

fn infer_aspect_from_prompt(prompt: &str) -> String {
    let low = prompt.to_ascii_lowercase();
    if low.contains("9:16") || low.contains("stories") || low.contains("reels") || low.contains("tiktok") {
        return "9:16".into();
    }
    if low.contains("16:9") || low.contains("widescreen") || low.contains("wallpaper") || low.contains("banner") {
        return "16:9".into();
    }
    if low.contains("2:3") {
        return "2:3".into();
    }
    if low.contains("3:4") {
        return "3:4".into();
    }
    if low.contains("3:2") {
        return "3:2".into();
    }
    if low.contains("4:3") {
        return "4:3".into();
    }
    if low.contains("vertical") || low.contains("retrato") || low.contains("portrait") {
        return "2:3".into();
    }
    if low.contains("horizontal") || low.contains("paisagem") || low.contains("landscape") {
        return "3:2".into();
    }
    "1:1".into()
}

/// Faz o parse de uma linha do arquivo de rollout `.jsonl` do Codex para detectar início e
/// conclusão de geração nativa de imagem (`tools.image_gen__imagegen` / `Extension` `image_gen.generation`),
/// eventos que `codex exec --json` não transmite no stdout.
pub fn parse_codex_rollout_line(line: &str) -> Option<CodexRolloutImageEvent> {
    let t = line.trim();
    if !t.starts_with('{') {
        return None;
    }
    // Fast-path: evita parsear linhas irrelevantes (token_count, user_message, etc.)
    let maybe_relevant = t.contains("custom_tool_call")
        || t.contains("image_gen")
        || t.contains("imagegen")
        || t.contains("image_generation")
        || t.contains("generatedImage");
    if !maybe_relevant {
        return None;
    }

    let ev: Value = serde_json::from_str(t).ok()?;
    let ev_type = ev["type"].as_str().unwrap_or("");
    let payload = &ev["payload"];
    let ptype = payload["type"].as_str().unwrap_or("");

    // 1. Início de chamada custom_tool_call (ex.: `exec` chamando `tools.image_gen__imagegen(...)`)
    if ev_type == "response_item" && ptype == "custom_tool_call" {
        let name = payload["name"].as_str().unwrap_or("");
        let input = payload["input"].as_str().unwrap_or("");
        let name_l = name.to_ascii_lowercase();
        let input_l = input.to_ascii_lowercase();
        let is_img_gen = name_l.contains("image_gen")
            || name_l.contains("imagegen")
            || name_l.contains("image_generation")
            || input_l.contains("image_gen__")
            || input_l.contains("imagegen(")
            || input_l.contains("generatedimage(")
            || input_l.contains("generate_image(")
            || input_l.contains("text_to_image(");
        if !is_img_gen {
            return None;
        }
        let call_id = payload["call_id"]
            .as_str()
            .or_else(|| payload["id"].as_str())
            .unwrap_or("")
            .to_string();
        if call_id.is_empty() {
            return None;
        }
        let prompt = extract_js_string_field(input, &["prompt", "description", "text"])
            .unwrap_or_default();
        let aspect = extract_js_string_field(
            input,
            &["aspect_ratio", "aspectRatio", "aspect", "size", "ratio"],
        )
        .map(|s| normalize_aspect(&s))
        .unwrap_or_else(|| infer_aspect_from_prompt(&prompt));
        let count_calls = input_l
            .matches("imagegen(")
            .count()
            .max(input_l.matches("generate_image(").count())
            .clamp(1, 4);
        return Some(CodexRolloutImageEvent::Started {
            call_id,
            spec: ImageGenSpec {
                count: count_calls,
                aspect,
                caption: truncate_chars(&prompt, 72),
                origin: "Codex".into(),
                verb: "Gerando imagem".into(),
            },
        });
    }

    // 2. Fim de custom_tool_call_output (limpa skeleton pendente se o script falhou sem gerar imagem)
    if ev_type == "response_item" && ptype == "custom_tool_call_output" {
        let call_id = payload["call_id"].as_str().unwrap_or("").to_string();
        if !call_id.is_empty() {
            return Some(CodexRolloutImageEvent::CallFinished { call_id });
        }
        return None;
    }

    // 3. Eventos event_msg de geração de imagem (Extension `image_gen.generation`, `image_generation_begin`, etc.)
    if ev_type == "event_msg" {
        if ptype == "image_generation_begin" {
            let call_id = payload["call_id"]
                .as_str()
                .or_else(|| payload["id"].as_str())
                .unwrap_or("codex_img")
                .to_string();
            let prompt = payload["prompt"].as_str().unwrap_or("");
            let aspect = payload["size"]
                .as_str()
                .or_else(|| payload["aspect"].as_str())
                .map(normalize_aspect)
                .unwrap_or_else(|| infer_aspect_from_prompt(prompt));
            return Some(CodexRolloutImageEvent::Started {
                call_id,
                spec: ImageGenSpec {
                    count: 1,
                    aspect,
                    caption: truncate_chars(prompt, 72),
                    origin: "Codex".into(),
                    verb: "Gerando imagem".into(),
                },
            });
        }

        if ptype == "item_started" || ptype == "item_completed" {
            let item = &payload["item"];
            let kind = item["kind"].as_str().unwrap_or("");
            let ity = item["type"].as_str().unwrap_or("");
            let is_img_item = kind == "image_gen.generation"
                || kind.contains("image_gen")
                || ity == "image_generation_call"
                || ity == "image_generation";
            if !is_img_item {
                return None;
            }
            let item_id = item["id"].as_str().unwrap_or("").to_string();
            let status = item["status"].as_str().unwrap_or("");
            if ptype == "item_started" || status == "in_progress" || status == "generating" {
                let prompt = item["revisedPrompt"]
                    .as_str()
                    .or_else(|| item["revised_prompt"].as_str())
                    .or_else(|| item["prompt"].as_str())
                    .unwrap_or("");
                return Some(CodexRolloutImageEvent::Started {
                    call_id: if item_id.is_empty() { "codex_ext".into() } else { item_id },
                    spec: ImageGenSpec {
                        count: 1,
                        aspect: infer_aspect_from_prompt(prompt),
                        caption: truncate_chars(prompt, 72),
                        origin: "Codex".into(),
                        verb: "Gerando imagem".into(),
                    },
                });
            }
            let is_error = matches!(status, "failed" | "error" | "cancelled" | "canceled");
            let revised_prompt = item["revisedPrompt"]
                .as_str()
                .or_else(|| item["revised_prompt"].as_str())
                .unwrap_or("")
                .to_string();
            let result_b64 = item["result"]
                .as_str()
                .filter(|s| s.len() > 64)
                .map(|s| s.to_string());
            return Some(CodexRolloutImageEvent::Completed {
                item_id,
                revised_prompt,
                result_b64,
                is_error,
            });
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_various_file_types() {
        assert_eq!(classify_file("foto.PNG", "").0, "image");
        assert_eq!(classify_file("relatorio.pdf", "").0, "document");
        assert_eq!(classify_file("main.rs", "").0, "code");
        assert_eq!(classify_file("musica.mp3", "").0, "audio");
        assert_eq!(classify_file("clip.mp4", "").0, "video");
        assert_eq!(classify_file("pack.zip", "").0, "archive");
        assert_eq!(classify_file("pasted", "image/webp"), ("image".into(), "image/webp".into(), "webp".into()));
    }

    #[test]
    fn detects_image_tools_across_providers_and_connectors() {
        // Google Flow image mode -> skeleton with count & aspect
        let flow_img = json!({
            "app": "googleflow",
            "tool": "flow_generate",
            "arguments": { "prompt": "gato cyberpunk", "mode": "image", "aspect": "16:9", "count": 2 }
        });
        let spec = detect_image_tool_start("mcp__solas__solas_call", &flow_img).expect("flow image");
        assert_eq!(spec.count, 2);
        assert_eq!(spec.aspect, "16:9");
        assert_eq!(spec.origin, "Google Flow");

        // Google Flow video mode -> should NOT trigger image skeleton
        let flow_vid = json!({
            "app": "googleflow",
            "tool": "flow_generate",
            "arguments": { "prompt": "ocean waves", "mode": "video" }
        });
        assert!(detect_image_tool_start("solas_call", &flow_vid).is_none());

        // Antigravity image-generator subagent
        let agy_sub = json!({ "TypeName": "image-generator", "Prompt": "minimalist mountain", "Role": "Artist" });
        let spec_agy = detect_image_tool_start("invoke_subagent", &agy_sub).expect("agy subagent");
        assert_eq!(spec_agy.origin, "Antigravity");
        assert_eq!(spec_agy.count, 1);

        // Antigravity call_mcp_tool wrapping solas_call
        let agy_mcp = json!({
            "ToolName": "solas_call",
            "Arguments": "{\"app\":\"googleflow\",\"tool\":\"flow_generate\",\"arguments\":{\"prompt\":\"sunset\",\"aspect\":\"9:16\"}}"
        });
        let spec_mcp = detect_image_tool_start("call_mcp_tool", &agy_mcp).expect("agy mcp flow");
        assert_eq!(spec_mcp.aspect, "9:16");
        assert_eq!(spec_mcp.origin, "Google Flow");

        // Codex native image_generation_call
        let codex_ig = json!({ "prompt": "retro poster", "size": "1536x1024" });
        let spec_cx = detect_image_tool_start("image_generation_call", &codex_ig).expect("codex ig");
        assert_eq!(spec_cx.aspect, "3:2");
        assert_eq!(spec_cx.origin, "Codex");

        // External image search connector
        let unsplash = json!({ "app": "unsplash", "tool": "search_photos", "arguments": { "query": "coffee" } });
        assert!(detect_image_tool_start("solas_call", &unsplash).is_some());

        // Regular non-image tools should NOT trigger
        assert!(detect_image_tool_start("Bash", &json!({"command": "ls"})).is_none());
        assert!(detect_image_tool_start("solas_call", &json!({"app": "gmail", "tool": "list_messages"})).is_none());
    }

    #[test]
    fn extracts_local_images_with_spaces_and_skips_user_attachments() {
        let tmp = std::env::temp_dir().join(format!("solas_media_test_{}", new_media_id("t")));
        let files_dir = tmp.join("files").join("google-flow");
        let att_dir = tmp.join("attachments");
        let space_dir = tmp.join("folder with spaces");
        std::fs::create_dir_all(&files_dir).unwrap();
        std::fs::create_dir_all(&att_dir).unwrap();
        std::fs::create_dir_all(&space_dir).unwrap();

        let flow_img = files_dir.join("2026-cat.png");
        let user_att = att_dir.join("att_1_upload.png");
        let space_img = space_dir.join("my photo 1.webp");
        std::fs::write(&flow_img, b"fake-png").unwrap();
        std::fs::write(&user_att, b"fake-att").unwrap();
        std::fs::write(&space_img, b"fake-webp").unwrap();

        let sample = format!(
            "Pronto. Arquivos salvos:\n- image: {} (120 KB)\nAnexo lido: {}\nJSON: {{\"path\":\"{}\"}}",
            flow_img.display(),
            user_att.display(),
            space_img.to_string_lossy().replace('\\', "\\\\"),
        );

        let found = extract_local_image_paths(&sample, &tmp, "", None);
        assert_eq!(found.len(), 2, "got {:?}", found);
        assert!(found.iter().any(|p| p.ends_with("2026-cat.png")));
        assert!(found.iter().any(|p| p.ends_with("my photo 1.webp")));
        assert!(!found.iter().any(|p| p.contains("att_1_upload.png")));

        // Resolve skeleton -> ready replacement
        let spec = ImageGenSpec {
            count: 1,
            aspect: "1:1".into(),
            caption: "cat".into(),
            origin: "Google Flow".into(),
            verb: "Gerando".into(),
        };
        let mut media = make_generating_items("tool_1", &spec);
        assert_eq!(media.len(), 1);
        assert_eq!(media[0].status, "generating");

        let changed = resolve_tool_media(&mut media, "tool_1", true, false, &sample, &[], &tmp, "", 0, "Google Flow");
        assert!(changed);
        assert_eq!(media.len(), 2);
        assert!(media.iter().all(|m| m.status == "ready"));

        // Data URI materialization on finalize
        let tiny_png_b64 = base64::engine::general_purpose::STANDARD.encode(b"\x89PNG\r\n\x1a\ntest");
        let mut final_md = format!("Veja: ![inline](data:image/png;base64,{})", tiny_png_b64);
        finalize_turn_media(&mut media, &mut final_md, &tmp, "", 0);
        assert!(!final_md.contains("data:image/png;base64,"));
        assert!(final_md.contains(".png)"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn extracts_direct_image_urls() {
        let raw = r#"{"results":[{"image_url":"https://images.unsplash.com/photo-12345?w=800"},{"url":"https://cdn.example.com/a/b/cat.webp?v=2"},{"url":"https://example.com/page.html"}]}"#;
        let urls = extract_direct_image_urls(raw);
        assert_eq!(urls.len(), 2);
        assert!(urls[0].contains("unsplash.com"));
        assert!(urls[1].contains("cat.webp"));
    }

    #[test]
    fn parses_codex_rollout_native_image_gen_events() {
        // 1. Início de geração quadrada (custom_tool_call -> tools.image_gen__imagegen)
        let start_sq = r#"{"timestamp":"2026-12-02T03:18:53.638Z","type":"response_item","payload":{"type":"custom_tool_call","call_id":"call_abc123","name":"exec","input":"const r = await tools.image_gen__imagegen({prompt:\"Uma maçã vermelha fresca e brilhante\",transparent_background:false}); generatedImage(r)"}}"#;
        match parse_codex_rollout_line(start_sq).expect("start square") {
            CodexRolloutImageEvent::Started { call_id, spec } => {
                assert_eq!(call_id, "call_abc123");
                assert_eq!(spec.origin, "Codex");
                assert_eq!(spec.aspect, "1:1");
                assert_eq!(spec.count, 1);
                assert!(spec.caption.contains("maçã vermelha"));
            }
            other => panic!("unexpected: {:?}", other),
        }

        // 2. Início de geração vertical inferida do prompt
        let start_vert = r#"{"type":"response_item","payload":{"type":"custom_tool_call","call_id":"call_vert","name":"exec","input":"const r = await tools.image_gen__imagegen({prompt:\"Natureza-morta de maçã verde, composição vertical.\"}); generatedImage(r)"}}"#;
        match parse_codex_rollout_line(start_vert).expect("start vertical") {
            CodexRolloutImageEvent::Started { spec, .. } => {
                assert_eq!(spec.aspect, "2:3");
            }
            other => panic!("unexpected: {:?}", other),
        }

        // 3. Conclusão Extension image_gen.generation
        let done_ev = r#"{"type":"event_msg","payload":{"type":"item_completed","item":{"type":"Extension","kind":"image_gen.generation","id":"exec-ea3ea2f6-491d-4367-b42e-85e9f11122fa","status":"completed","revisedPrompt":"Maçã verde na janela"}}}"#;
        match parse_codex_rollout_line(done_ev).expect("completed") {
            CodexRolloutImageEvent::Completed { item_id, revised_prompt, is_error, .. } => {
                assert_eq!(item_id, "exec-ea3ea2f6-491d-4367-b42e-85e9f11122fa");
                assert_eq!(revised_prompt, "Maçã verde na janela");
                assert!(!is_error);
            }
            other => panic!("unexpected: {:?}", other),
        }

        // 4. custom_tool_call que não é imagem deve retornar None
        let non_img = r#"{"type":"response_item","payload":{"type":"custom_tool_call","call_id":"call_js","name":"exec","input":"console.log(1+1)"}}"#;
        assert!(parse_codex_rollout_line(non_img).is_none());
    }
}

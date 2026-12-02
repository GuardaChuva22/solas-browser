//! Baixar vídeos de links copiados — a primeira peça do Peel dentro do Solas.
//!
//! Motor: yt-dlp (+ FFmpeg para juntar áudio e vídeo, + Deno para o YouTube).
//! O que deixa isto mais robusto que o Peel:
//!   • cookies da própria sessão do Solas (X, Instagram, Facebook… logados no Solas
//!     funcionam sem exportar nada, em arquivo temporário apagado no fim);
//!   • uma escada de tentativas por site (no X: API padrão → syndication → fxtwitter);
//!   • yt-dlp sempre atualizado (checagem diária e na hora em que um site muda);
//!   • links curtos e variações (youtu.be, vm.tiktok, fb.watch, pin.it, /share/…).

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

const NO_WINDOW: u32 = 0x0800_0000;
const UA: &str = concat!("Solas/", env!("CARGO_PKG_VERSION"));

// ───────────────────────────── links ─────────────────────────────

#[derive(Clone, Debug)]
pub struct Link {
    pub url: String,
    /// id do site ("x", "youtube"…) e o nome mostrado
    pub site: &'static str,
    pub name: &'static str,
    /// true = com certeza é vídeo (card já aparece); false = pode ser (só aparece se achar vídeo)
    pub sure: bool,
    /// endereços cujos cookies do Solas valem para este link
    pub origins: Vec<String>,
    /// X: (usuário, id do post) para o plano B
    pub tweet: Option<(String, String)>,
}

fn is(h: &str, dom: &str) -> bool {
    h == dom || (h.len() > dom.len() && h.ends_with(dom) && h.as_bytes()[h.len() - dom.len() - 1] == b'.')
}
fn num(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}
fn q_has(q: &str, key: &str) -> bool {
    q.split('&').any(|kv| {
        let mut it = kv.splitn(2, '=');
        it.next() == Some(key) && it.next().is_some_and(|v| !v.is_empty())
    })
}

/// Reconhece um link de vídeo de um site conhecido (ou um arquivo de vídeo direto).
pub fn detect(text: &str) -> Option<Link> {
    let t = text.trim().trim_matches(|c| matches!(c, '<' | '>' | '"' | '\'' | '(' | ')'));
    let low = t.to_ascii_lowercase();
    let full = if low.starts_with("https://") || low.starts_with("http://") {
        t.to_string()
    } else if !low.contains("://") && low.contains('/') {
        format!("https://{t}")
    } else {
        return None;
    };
    let rest = full.splitn(2, "://").nth(1)?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let mut host = rest[..end].to_ascii_lowercase();
    if let Some(i) = host.rfind('@') {
        host = host[i + 1..].to_string();
    }
    if let Some(i) = host.find(':') {
        host.truncate(i);
    }
    if !host.contains('.') {
        return None;
    }
    let tail = &rest[end..];
    let p_end = tail.find(['?', '#']).unwrap_or(tail.len());
    let path = &tail[..p_end];
    let query = if tail[p_end..].starts_with('?') { tail[p_end + 1..].split('#').next().unwrap_or("") } else { "" };
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let ls: Vec<String> = segs.iter().map(|s| s.to_ascii_lowercase()).collect();
    let s = |i: usize| ls.get(i).map(String::as_str).unwrap_or("");
    let mut h = host.as_str();
    for p in ["www.", "m.", "mobile.", "mbasic.", "web.", "touch.", "old.", "new.", "np."] {
        h = h.strip_prefix(p).unwrap_or(h);
    }
    let own = format!("https://{host}/");
    let mk = |site: &'static str, name: &'static str, sure: bool, origins: &[&str]| -> Option<Link> {
        let mut o: Vec<String> = origins.iter().map(|x| x.to_string()).collect();
        if !o.contains(&own) {
            o.push(own.clone());
        }
        Some(Link { url: full.clone(), site, name, sure, origins: o, tweet: None })
    };

    // ── YouTube ──
    if is(h, "youtube.com") || is(h, "youtube-nocookie.com") {
        let sure = (s(0) == "watch" && q_has(query, "v"))
            || (matches!(s(0), "shorts" | "live" | "embed" | "v" | "e") && !s(1).is_empty());
        return if sure { mk("youtube", "YouTube", true, &["https://www.youtube.com/"]) } else { None };
    }
    if h == "youtu.be" {
        return if !s(0).is_empty() { mk("youtube", "YouTube", true, &["https://www.youtube.com/"]) } else { None };
    }
    // ── X / Twitter (e os espelhos que as pessoas costumam colar) ──
    if ["x.com", "twitter.com", "fxtwitter.com", "vxtwitter.com", "fixupx.com", "fixvx.com", "twittpr.com", "nitter.net"]
        .iter()
        .any(|d| is(h, d))
    {
        let pos = ls.iter().position(|x| x == "status" || x == "statuses")?;
        let id = segs.get(pos + 1).copied().filter(|x| num(x))?;
        let user = if pos >= 1 && s(0) != "i" { segs[0] } else { "i" };
        let mut l = mk("x", "X", s(pos + 2) == "video", &["https://x.com/", "https://twitter.com/"])?;
        l.url = format!("https://x.com/{user}/status/{id}");
        l.origins.retain(|o| o == "https://x.com/" || o == "https://twitter.com/");
        l.tweet = Some((user.to_string(), id.to_string()));
        return Some(l);
    }
    // ── Instagram ──
    if is(h, "instagram.com") || h == "instagr.am" {
        let o = &["https://www.instagram.com/"];
        let at = ls.iter().position(|x| matches!(x.as_str(), "reel" | "reels" | "tv" | "p" | "stories" | "share"));
        let Some(i) = at else { return None };
        let next = s(i + 1);
        if next.is_empty() {
            return None;
        }
        return match s(i) {
            "reel" | "reels" | "tv" => mk("instagram", "Instagram", true, o),
            "stories" if !s(i + 2).is_empty() => mk("instagram", "Instagram", false, o),
            "p" | "share" => mk("instagram", "Instagram", false, o),
            _ => None,
        };
    }
    // ── TikTok ──
    if h == "vm.tiktok.com" || h == "vt.tiktok.com" {
        return mk("tiktok", "TikTok", true, &["https://www.tiktok.com/"]);
    }
    if is(h, "tiktok.com") {
        let sure = (s(0).starts_with('@') && s(1) == "video" && !s(2).is_empty())
            || (s(0) == "t" && !s(1).is_empty())
            || (s(0) == "v" && !s(1).is_empty())
            || (s(0) == "embed" && !s(1).is_empty());
        return if sure { mk("tiktok", "TikTok", true, &["https://www.tiktok.com/"]) } else { None };
    }
    // ── Facebook ──
    if h == "fb.watch" {
        return mk("facebook", "Facebook", true, &["https://www.facebook.com/"]);
    }
    if is(h, "facebook.com") || h == "fb.com" {
        let o = &["https://www.facebook.com/"];
        let sure = ls.iter().any(|x| x == "videos" || x == "reel")
            || (s(0) == "watch" && (q_has(query, "v") || !s(1).is_empty()))
            || (s(0) == "share" && matches!(s(1), "v" | "r"))
            || s(0) == "video.php";
        if sure {
            return mk("facebook", "Facebook", true, o);
        }
        let maybe = ls.iter().any(|x| x == "posts" || x == "permalink.php" || x == "story.php") || (s(0) == "share" && s(1) == "p");
        return if maybe { mk("facebook", "Facebook", false, o) } else { None };
    }
    // ── Pinterest ──
    if h == "pin.it" {
        return mk("pinterest", "Pinterest", false, &["https://www.pinterest.com/"]);
    }
    if h.split('.').any(|p| p == "pinterest") {
        return if s(0) == "pin" && !s(1).is_empty() { mk("pinterest", "Pinterest", false, &["https://www.pinterest.com/"]) } else { None };
    }
    // ── Reddit ──
    if h == "v.redd.it" {
        return mk("reddit", "Reddit", true, &["https://www.reddit.com/"]);
    }
    if h == "redd.it" {
        return mk("reddit", "Reddit", false, &["https://www.reddit.com/"]);
    }
    if is(h, "reddit.com") {
        let ok = (s(0) == "r" && (s(2) == "comments" || s(2) == "s")) || s(0) == "comments" || (s(0) == "user" && s(2) == "comments");
        return if ok { mk("reddit", "Reddit", false, &["https://www.reddit.com/"]) } else { None };
    }
    // ── Threads / Bluesky ──
    if is(h, "threads.net") || is(h, "threads.com") {
        return if s(1) == "post" { mk("threads", "Threads", false, &["https://www.threads.com/", "https://www.threads.net/"]) } else { None };
    }
    if h == "bsky.app" {
        return if s(0) == "profile" && s(2) == "post" { mk("bluesky", "Bluesky", false, &[]) } else { None };
    }
    // ── Vimeo ──
    if h == "player.vimeo.com" {
        return if s(0) == "video" { mk("vimeo", "Vimeo", true, &["https://vimeo.com/"]) } else { None };
    }
    if is(h, "vimeo.com") {
        let ok = num(s(0)) || ls.iter().skip(1).any(|x| num(x));
        return if ok { mk("vimeo", "Vimeo", true, &["https://vimeo.com/"]) } else { None };
    }
    // ── Twitch / Kick ──
    if h == "clips.twitch.tv" {
        return if !s(0).is_empty() { mk("twitch", "Twitch", true, &["https://www.twitch.tv/"]) } else { None };
    }
    if is(h, "twitch.tv") {
        let ok = s(1) == "clip" || (s(0) == "videos" && num(s(1)));
        return if ok { mk("twitch", "Twitch", true, &["https://www.twitch.tv/"]) } else { None };
    }
    if is(h, "kick.com") {
        let ok = ls.iter().any(|x| x == "clips" || x == "videos") || q_has(query, "clip");
        return if ok { mk("kick", "Kick", true, &[]) } else { None };
    }
    // ── outros ──
    if is(h, "dailymotion.com") {
        return if s(0) == "video" { mk("dailymotion", "Dailymotion", true, &[]) } else { None };
    }
    if h == "dai.ly" {
        return mk("dailymotion", "Dailymotion", true, &[]);
    }
    if is(h, "streamable.com") {
        return if segs.len() == 1 && s(0).len() >= 4 { mk("streamable", "Streamable", true, &[]) } else { None };
    }
    if is(h, "rumble.com") {
        return if (s(0).starts_with('v') && s(0).ends_with(".html")) || s(0) == "embed" { mk("rumble", "Rumble", true, &[]) } else { None };
    }
    if is(h, "bilibili.com") {
        return if s(0) == "video" { mk("bilibili", "Bilibili", true, &[]) } else { None };
    }
    if h == "b23.tv" {
        return mk("bilibili", "Bilibili", false, &[]);
    }
    if is(h, "linkedin.com") {
        return if s(0) == "posts" || (s(0) == "feed" && s(1) == "update") { mk("linkedin", "LinkedIn", false, &["https://www.linkedin.com/"]) } else { None };
    }
    if is(h, "9gag.com") {
        return if s(0) == "gag" { mk("9gag", "9GAG", false, &[]) } else { None };
    }
    if is(h, "snapchat.com") {
        return if s(0) == "spotlight" { mk("snapchat", "Snapchat", true, &[]) } else { None };
    }
    if is(h, "loom.com") {
        return if s(0) == "share" { mk("loom", "Loom", true, &[]) } else { None };
    }
    if is(h, "tumblr.com") {
        return if ls.iter().any(|x| x == "post") || segs.len() >= 2 && num(s(1)) { mk("tumblr", "Tumblr", false, &[]) } else { None };
    }
    // arquivo de vídeo direto
    let last = s(segs.len().saturating_sub(1));
    if [".mp4", ".webm", ".mov", ".m4v", ".mkv", ".m3u8", ".gifv"].iter().any(|e| last.ends_with(e)) {
        return mk("direct", "Vídeo", true, &[]);
    }
    None
}

// ───────────────────────────── ferramentas ─────────────────────────────

#[derive(Clone, Debug, Default)]
pub struct Tools {
    pub ytdlp: Option<PathBuf>,
    /// pasta do ffmpeg.exe
    pub ffmpeg: Option<PathBuf>,
    /// "deno:C:\…\deno.exe" ou "node:…" (o YouTube exige um motor de JS)
    pub js: Option<String>,
    /// o yt-dlp é a nossa cópia (pode se atualizar sozinho)
    pub own: bool,
    pub version: String,
}

impl Tools {
    /// O que falta para este link.
    pub fn missing(&self, link: &Link) -> Vec<&'static str> {
        let mut m = Vec::new();
        if self.ytdlp.is_none() {
            m.push("yt-dlp");
        }
        if self.ffmpeg.is_none() {
            m.push("ffmpeg");
        }
        if self.js.is_none() && link.site == "youtube" {
            m.push("deno");
        }
        m
    }
}

pub fn tools_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join("Solas").join("tools")
}

fn which(exe: &str) -> Option<PathBuf> {
    std::env::var_os("PATH")?.to_string_lossy().split(';').filter(|d| !d.trim().is_empty()).map(|d| PathBuf::from(d.trim()).join(exe)).find(|p| p.is_file())
}

/// Ferramentas que o Peel já baixou (mesmo PC): reaproveita em vez de baixar de novo.
fn peel_dir() -> Option<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
    [base.join("Programs").join("Peel").join("tools"), base.join("Peel").join("tools")].into_iter().find(|p| p.is_dir())
}

static VERSION: Mutex<Option<(PathBuf, SystemTime, String)>> = Mutex::new(None);

fn version_of(exe: &Path) -> String {
    let mtime = std::fs::metadata(exe).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH);
    if let Some((p, t, v)) = VERSION.lock().unwrap().as_ref() {
        if p == exe && *t == mtime {
            return v.clone();
        }
    }
    let v = Command::new(exe)
        .arg("--version")
        .creation_flags(NO_WINDOW)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();
    *VERSION.lock().unwrap() = Some((exe.to_path_buf(), mtime, v.clone()));
    v
}

/// Acha (ou adota do Peel) yt-dlp, FFmpeg e um motor de JS.
pub fn locate() -> Tools {
    let dir = tools_dir();
    let peel = peel_dir();
    let mut t = Tools::default();
    let own = dir.join("yt-dlp.exe");
    if !own.is_file() {
        // copia a do Peel: a nossa cópia pode se atualizar sem mexer no Peel
        if let Some(src) = peel.as_ref().map(|p| p.join("yt-dlp.exe")).filter(|p| p.is_file()) {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::copy(&src, &own);
        }
    }
    if own.is_file() {
        t.ytdlp = Some(own);
        t.own = true;
    } else {
        t.ytdlp = which("yt-dlp.exe");
    }
    t.ffmpeg = [Some(dir.clone()), peel.clone()]
        .into_iter()
        .flatten()
        .find(|d| d.join("ffmpeg.exe").is_file())
        .or_else(|| which("ffmpeg.exe").and_then(|p| p.parent().map(Path::to_path_buf)));
    t.js = Some(dir.join("deno.exe"))
        .filter(|p| p.is_file())
        .or_else(|| which("deno.exe"))
        .map(|p| format!("deno:{}", p.display()))
        .or_else(|| which("node.exe").map(|p| format!("node:{}", p.display())));
    if let Some(y) = &t.ytdlp {
        t.version = version_of(y);
    }
    t
}

// ── instalação (GitHub oficial, com SHA-256 publicado) ──

struct Asset {
    tool: &'static str,
    url: String,
    size: u64,
    sha: String,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(60)).user_agent(UA).build()
}

fn get_json(url: &str) -> Result<Value, String> {
    let r = agent().get(url).set("Accept", "application/vnd.github+json").call().map_err(|e| e.to_string())?;
    let s = r.into_string().map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

fn ver_key(name: &str) -> (u32, u32) {
    // "ffmpeg-n7.1-latest-win64-gpl-7.1.zip" → (7, 1)
    let v = name.trim_start_matches("ffmpeg-n");
    let v = v.split('-').next().unwrap_or("");
    let mut it = v.split('.').map(|x| x.parse::<u32>().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0))
}

fn resolve(tool: &'static str) -> Result<Asset, String> {
    let (repo, pick): (&str, fn(&str) -> bool) = match tool {
        "yt-dlp" => ("yt-dlp/yt-dlp", |n| n == "yt-dlp.exe"),
        "ffmpeg" => ("yt-dlp/FFmpeg-Builds", |n| {
            n.starts_with("ffmpeg-n") && n.contains("-latest-win64-gpl-") && n.ends_with(".zip") && !n.contains("shared")
        }),
        _ => ("denoland/deno", |n| n == "deno-x86_64-pc-windows-msvc.zip"),
    };
    let v = get_json(&format!("https://api.github.com/repos/{repo}/releases/latest"))?;
    let mut list: Vec<&Value> = v["assets"].as_array().map(|a| a.iter().filter(|x| pick(x["name"].as_str().unwrap_or(""))).collect()).unwrap_or_default();
    list.sort_by_key(|x| std::cmp::Reverse(ver_key(x["name"].as_str().unwrap_or(""))));
    let a = list.first().ok_or_else(|| format!("a versão mais nova do {tool} não tem arquivo para Windows"))?;
    let digest = a["digest"].as_str().unwrap_or("");
    let sha = digest.strip_prefix("sha256:").ok_or_else(|| format!("o {tool} não publicou o checksum; por segurança não foi baixado"))?;
    Ok(Asset {
        tool,
        url: a["browser_download_url"].as_str().unwrap_or("").to_string(),
        size: a["size"].as_u64().unwrap_or(0),
        sha: sha.to_ascii_lowercase(),
    })
}

fn fetch(url: &str, dest: &Path, mut on: impl FnMut(u64)) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let r = agent().get(url).call().map_err(|e| e.to_string())?;
    let mut rd = r.into_reader();
    let mut f = std::fs::File::create(dest).map_err(|e| e.to_string())?;
    let mut hs = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut got = 0u64;
    let mut tick = Instant::now();
    loop {
        let n = rd.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        f.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        hs.update(&buf[..n]);
        got += n as u64;
        if tick.elapsed() > Duration::from_millis(120) {
            tick = Instant::now();
            on(got);
        }
    }
    on(got);
    Ok(hs.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

fn find_file(dir: &Path, name: &str) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_dir() {
            if let Some(f) = find_file(&p, name) {
                return Some(f);
            }
        } else if p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name)) {
            return Some(p);
        }
    }
    None
}

fn unzip(zip: &Path, to: &Path) -> bool {
    let _ = std::fs::create_dir_all(to);
    let tar = Command::new("tar").arg("-xf").arg(zip).arg("-C").arg(to).creation_flags(NO_WINDOW).stdout(Stdio::null()).stderr(Stdio::null()).status();
    if tar.is_ok_and(|s| s.success()) {
        return true;
    }
    Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!("Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force", zip.display(), to.display()))
        .creation_flags(NO_WINDOW)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

/// Baixa e instala o que falta. `on(fração, texto)` relata o progresso.
pub fn install(need: &[&'static str], on: &dyn Fn(f64, String)) -> Result<(), String> {
    let dir = tools_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    on(0.0, "Consultando o GitHub…".into());
    let assets: Vec<Asset> = need.iter().map(|t| resolve(t)).collect::<Result<_, _>>()?;
    let total: u64 = assets.iter().map(|a| a.size.max(1)).sum();
    let mut done = 0u64;
    for a in &assets {
        let label = match a.tool {
            "yt-dlp" => "yt-dlp",
            "ffmpeg" => "FFmpeg",
            _ => "Deno",
        };
        let part = dir.join(format!(".{}-{}.part", a.tool, std::process::id()));
        let base = done;
        let sha = fetch(&a.url, &part, |n| {
            on((base + n) as f64 / total as f64, format!("Baixando {label}… {}", mb(base + n, total)));
        })
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&part);
        })?;
        if sha != a.sha {
            let _ = std::fs::remove_file(&part);
            return Err(format!("o arquivo do {label} não bate com o checksum publicado"));
        }
        done += a.size.max(1);
        on(done as f64 / total as f64, format!("Instalando {label}…"));
        if a.tool == "yt-dlp" {
            std::fs::rename(&part, dir.join("yt-dlp.exe")).map_err(|e| e.to_string())?;
            continue;
        }
        let tmp = dir.join(format!(".{}-x", a.tool));
        let _ = std::fs::remove_dir_all(&tmp);
        let ok = unzip(&part, &tmp);
        let _ = std::fs::remove_file(&part);
        if !ok {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err(format!("não deu para extrair o {label}"));
        }
        let files: &[&str] = if a.tool == "ffmpeg" { &["ffmpeg.exe", "ffprobe.exe"] } else { &["deno.exe"] };
        for f in files {
            let src = find_file(&tmp, f).ok_or_else(|| format!("{f} não veio no pacote"))?;
            let dst = dir.join(f);
            if std::fs::rename(&src, &dst).is_err() {
                std::fs::copy(&src, &dst).map_err(|e| e.to_string())?;
            }
        }
        let _ = std::fs::remove_dir_all(&tmp);
    }
    on(1.0, "Pronto".into());
    Ok(())
}

fn mb(a: u64, b: u64) -> String {
    format!("{:.0} de {:.0} MB", a as f64 / 1048576.0, b as f64 / 1048576.0)
}

/// `yt-dlp -U` na nossa cópia. true = mudou de versão.
pub fn self_update(t: &Tools) -> bool {
    let (Some(y), true) = (&t.ytdlp, t.own) else { return false };
    let out = Command::new(y).args(["-U", "--update-to", "stable"]).creation_flags(NO_WINDOW).stdin(Stdio::null()).output();
    let _ = std::fs::write(tools_dir().join(".checked"), now().to_string());
    out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("Updated yt-dlp to"))
}

fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Uma vez por dia: os sites mudam o tempo todo e o yt-dlp acompanha.
pub fn daily_update() {
    let t = locate();
    let last = std::fs::read_to_string(tools_dir().join(".checked")).ok().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0);
    if now().saturating_sub(last) > 20 * 3600 {
        self_update(&t);
    }
}

// ───────────────────────────── trabalho ─────────────────────────────

/// Um pedido em andamento: cancelável a qualquer momento.
pub struct Ctx {
    pub tools: Tools,
    /// cookies da sessão do Solas no formato Netscape
    pub cookies: Option<String>,
    pub fx: bool,
    pub temp: PathBuf,
    pub out: PathBuf,
    pub cancel: Arc<AtomicBool>,
    pub pid: Arc<AtomicU32>,
}

#[derive(Debug)]
pub struct Fail {
    pub code: &'static str,
    pub msg: String,
}

fn fail(code: &'static str, msg: impl Into<String>) -> Fail {
    Fail { code, msg: msg.into() }
}

impl Ctx {
    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn cookie_file(&self) -> Option<PathBuf> {
        let c = self.cookies.as_ref()?;
        let _ = std::fs::create_dir_all(&self.temp);
        let p = self.temp.join("cookies.txt");
        std::fs::write(&p, c).ok()?;
        Some(p)
    }

    fn base(&self, cookies: bool) -> Command {
        let mut c = Command::new(self.tools.ytdlp.as_ref().unwrap());
        c.creation_flags(NO_WINDOW)
            .env("PYTHONUTF8", "1")
            .env("PYTHONIOENCODING", "utf-8")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .args(["--ignore-config", "--encoding", "utf-8", "--socket-timeout", "20", "--extractor-retries", "3"]);
        if let Some(f) = &self.tools.ffmpeg {
            c.arg("--ffmpeg-location").arg(f);
        }
        // o motor de JS só existe nas versões novas do yt-dlp
        if let (Some(js), true) = (&self.tools.js, self.tools.version.as_str() >= "2025.11") {
            c.args(["--js-runtimes", js]);
        }
        if cookies {
            if let Some(f) = self.cookie_file() {
                c.arg("--cookies").arg(f);
            }
        }
        c
    }

    /// Roda o yt-dlp; cada linha da saída padrão passa por `line`. Devolve (ok, stderr).
    fn run(&self, mut cmd: Command, mut line: impl FnMut(&str)) -> (bool, String) {
        let Ok(mut ch) = cmd.spawn() else { return (false, "ERROR: não deu para iniciar o yt-dlp".into()) };
        self.pid.store(ch.id(), Ordering::Relaxed);
        let err = ch.stderr.take().map(|e| {
            std::thread::spawn(move || {
                let mut s = String::new();
                let _ = BufReader::new(e).read_to_string(&mut s);
                s
            })
        });
        if let Some(out) = ch.stdout.take() {
            let mut rd = BufReader::new(out);
            let mut buf = Vec::new();
            while rd.read_until(b'\n', &mut buf).is_ok_and(|n| n > 0) {
                let l = String::from_utf8_lossy(&buf);
                line(l.trim_end());
                buf.clear();
            }
        }
        let ok = ch.wait().is_ok_and(|s| s.success());
        self.pid.store(0, Ordering::Relaxed);
        (ok, err.and_then(|h| h.join().ok()).unwrap_or_default())
    }
}

impl Drop for Ctx {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.temp);
    }
}

/// Erro do yt-dlp → (código, mensagem curta).
fn classify(err: &str) -> Fail {
    let l = err.to_lowercase();
    let last = err
        .lines()
        .filter(|x| x.starts_with("ERROR:"))
        .last()
        .map(|x| {
            let x = x.trim_start_matches("ERROR:").trim();
            // tira o prefixo "[site] id: "
            let x = if x.starts_with('[') { x.split_once("] ").map(|(_, r)| r).unwrap_or(x) } else { x };
            x.split_once(": ").filter(|(a, _)| !a.contains(' ') && a.len() < 40).map(|(_, r)| r).unwrap_or(x).to_string()
        })
        .unwrap_or_else(|| err.lines().last().unwrap_or("").trim().to_string());
    let has = |ks: &[&str]| ks.iter().any(|k| l.contains(k));
    let code = if has(&["no video could be found", "there is no video", "no video formats found", "does not contain a video", "no media found", "no video in this", "this post does not contain"]) {
        "novideo"
    } else if has(&["unsupported url"]) {
        "unsupported"
    } else if has(&["getaddrinfo", "timed out", "network is unreachable", "connection reset", "connection refused", "urlopen error", "remote end closed", "ssl:"]) {
        "net"
    } else if has(&["login", "log in", "sign in", "logged-in", "authenticat", "cookies", "rate-limit", "rate limit", "private", "age-restricted", "age restricted", "confirm your age", "nsfw", "sensitive", "inappropriate", "requested content is not available", "members-only", "not a bot"]) {
        "login"
    } else if has(&["http error 404", "does not exist", "has been removed", "video unavailable", "this video is unavailable", "been deleted", "no longer available", "page not found"]) {
        "gone"
    } else if has(&["ffmpeg", "ffprobe"]) && has(&["not found", "not installed", "could not find"]) {
        "ffmpeg"
    } else if has(&["unable to extract", "please report this issue", "keyerror", "nsig", "signature", "unable to download json", "unexpected response", "challenge", "is not a valid url", "failed to parse", "jsondecodeerror"]) {
        "changed"
    } else if has(&["http error 403", "forbidden"]) {
        "blocked"
    } else {
        "other"
    };
    fail(code, last)
}

/// Tentativas do yt-dlp para o site: (usar cookies, argumentos extras).
fn ladder(link: &Link, have: bool) -> Vec<(bool, Vec<&'static str>)> {
    match link.site {
        // YouTube: sem cookies primeiro (com cookies às vezes piora); com cookies se pedir login
        "youtube" if have => vec![(false, vec![]), (true, vec![])],
        "x" => vec![(have, vec![]), (have, vec!["--extractor-args", "twitter:api=syndication"])],
        _ if have => vec![(true, vec![]), (false, vec![])],
        _ => vec![(false, vec![])],
    }
}

fn should_try_next(f: &Fail) -> bool {
    !matches!(f.code, "net" | "gone" | "cancel")
}

// ── sondagem ──

/// Descobre o vídeo (título, miniatura, qualidades) sem baixar.
pub fn probe(link: &Link, ctx: &Ctx) -> Result<Value, Fail> {
    let mut last = fail("other", "");
    let mut updated = false;
    let steps = ladder(link, ctx.cookies.is_some());
    let mut i = 0;
    while i < steps.len() {
        if ctx.cancelled() {
            return Err(fail("cancel", ""));
        }
        let (ck, extra) = &steps[i];
        let mut cmd = ctx.base(*ck);
        cmd.args(["--dump-single-json", "--skip-download", "--flat-playlist", "--playlist-items", "1:30"]);
        if link.site == "youtube" {
            cmd.arg("--no-playlist");
        }
        cmd.args(extra).arg("--").arg(&link.url);
        let mut out = String::new();
        let (ok, err) = ctx.run(cmd, |l| {
            out.push_str(l);
            out.push('\n');
        });
        if ok {
            if let Ok(v) = serde_json::from_str::<Value>(out.trim()) {
                let info = info_from(&v);
                if info["video"].as_bool() == Some(false) && info["audio"].as_bool() != Some(true) {
                    last = fail("novideo", "");
                } else {
                    return Ok(info);
                }
            } else {
                last = fail("other", "resposta inesperada do yt-dlp");
            }
        } else {
            last = classify(&err);
            // o site mudou: atualiza o yt-dlp e repete o mesmo passo uma vez
            if last.code == "changed" && !updated && self_update(&ctx.tools) {
                updated = true;
                continue;
            }
            // no X o "sem vídeo" do yt-dlp nem sempre é verdade: quem decide é o plano B
            if !should_try_next(&last) || (link.site == "x" && last.code == "novideo") {
                break;
            }
        }
        i += 1;
    }
    // X: plano B pelo fxtwitter (vê vídeos de posts sensíveis e de citações)
    if link.site == "x" && ctx.fx && last.code != "net" && !ctx.cancelled() {
        if let Some((u, id)) = &link.tweet {
            match fx(u, id) {
                Ok(v) => return Ok(v),
                Err(f) if f.code == "novideo" || f.code == "gone" => return Err(f),
                Err(_) => {}
            }
        }
    }
    Err(last)
}

/// Resumo do JSON do yt-dlp para o card.
fn info_from(v: &Value) -> Value {
    let entries = v["entries"].as_array();
    let e = match entries {
        Some(a) if v["_type"] == "playlist" && !a.is_empty() => &a[0],
        _ => v,
    };
    let count = entries.map(|a| a.len()).unwrap_or(1).max(1);
    let fmts = e["formats"].as_array();
    let mut heights: Vec<u64> = fmts
        .map(|a| {
            a.iter()
                .filter(|f| f["vcodec"].as_str() != Some("none"))
                .filter_map(|f| f["height"].as_u64())
                .filter(|h| *h >= 100)
                .collect()
        })
        .unwrap_or_default();
    if heights.is_empty() {
        if let Some(h) = e["height"].as_u64() {
            heights.push(h);
        }
    }
    heights.sort_unstable_by(|a, b| b.cmp(a));
    heights.dedup();
    let audio_only = fmts.is_some_and(|a| !a.is_empty() && a.iter().all(|f| f["vcodec"].as_str() == Some("none")));
    // playlist plana (ex.: carrossel): vale se algum item tiver cara de vídeo
    let video = !audio_only && (fmts.is_some() || count > 1 || e["url"].is_string() || e["duration"].is_number() || !heights.is_empty());
    let thumb = e["thumbnail"]
        .as_str()
        .or_else(|| e["thumbnails"].as_array().and_then(|a| a.last()).and_then(|t| t["url"].as_str()))
        .or_else(|| v["thumbnail"].as_str())
        .unwrap_or("");
    let title = e["title"].as_str().or_else(|| v["title"].as_str()).unwrap_or("Vídeo");
    let up = ["uploader", "channel", "creator", "uploader_id"].iter().find_map(|k| e[*k].as_str().or_else(|| v[*k].as_str())).unwrap_or("");
    json!({
        "title": clean_title(title),
        "uploader": up,
        "duration": e["duration"].as_f64().unwrap_or(0.0),
        "thumb": thumb,
        "heights": heights,
        "count": count,
        "video": video,
        "audio": audio_only,
        "direct": [],
    })
}

fn clean_title(t: &str) -> String {
    let t: String = t.chars().filter(|c| !c.is_control()).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() > 140 {
        t.chars().take(139).collect::<String>() + "…"
    } else {
        t
    }
}

/// fxtwitter: API pública que lê o post e devolve os MP4 diretos.
fn fx(user: &str, id: &str) -> Result<Value, Fail> {
    let r = agent().get(&format!("https://api.fxtwitter.com/{user}/status/{id}")).call();
    let v: Value = match r {
        Ok(r) => serde_json::from_str(&r.into_string().unwrap_or_default()).map_err(|_| fail("other", ""))?,
        Err(ureq::Error::Status(404, _)) => return Err(fail("gone", "")),
        Err(e) => return Err(fail("other", e.to_string())),
    };
    let t = &v["tweet"];
    let mut vids: Vec<&Value> = Vec::new();
    for m in [&t["media"]["videos"], &t["quote"]["media"]["videos"]] {
        if let Some(a) = m.as_array() {
            vids.extend(a.iter().filter(|x| x["url"].is_string()));
        }
    }
    if vids.is_empty() {
        return Err(fail("novideo", ""));
    }
    let name = t["author"]["name"].as_str().unwrap_or("X");
    let text: String = t["text"].as_str().unwrap_or("").split_whitespace().filter(|w| !w.starts_with("https://t.co/")).collect::<Vec<_>>().join(" ");
    let title = if text.is_empty() { format!("{name} - post {id}") } else { format!("{name} - {}", text.chars().take(90).collect::<String>()) };
    let mut heights: Vec<u64> = vids.iter().filter_map(|x| x["height"].as_u64()).collect();
    heights.sort_unstable_by(|a, b| b.cmp(a));
    heights.dedup();
    heights.truncate(1);
    Ok(json!({
        "title": clean_title(&title),
        "uploader": format!("@{}", t["author"]["screen_name"].as_str().unwrap_or(user)),
        "duration": vids[0]["duration"].as_f64().unwrap_or(0.0),
        "thumb": vids[0]["thumbnail_url"].as_str().unwrap_or(""),
        "heights": heights,
        "count": vids.len(),
        "video": true,
        "audio": false,
        "direct": vids.iter().map(|x| x["url"].as_str().unwrap_or("")).collect::<Vec<_>>(),
    }))
}

// ── download ──

/// Nome de arquivo seguro para o Windows (para os links diretos).
fn safe_name(t: &str) -> String {
    let s: String = t
        .chars()
        .map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() { ' ' } else { c })
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s: String = s.chars().take(120).collect();
    let s = s.trim_end_matches(['.', ' ']).replace('%', "%%");
    if s.is_empty() { "video".into() } else { s }
}

struct Prog {
    parts: usize,
    phase: usize,
    last: f64,
    item: usize,
    n: usize,
    best: f64,
    tick: Instant,
}

/// Baixa. mode = "video" | "audio"; q = altura máxima (0 = a melhor).
pub fn download(link: &Link, info: &Value, mode: &str, q: u64, ctx: &Ctx, emit: &dyn Fn(Value)) -> Result<Vec<String>, Fail> {
    let _ = std::fs::create_dir_all(&ctx.out);
    let direct: Vec<String> = info["direct"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let mut last = fail("other", "");
    let mut updated = false;
    let mut steps: Vec<(bool, Vec<&'static str>, bool)> = if direct.is_empty() {
        ladder(link, ctx.cookies.is_some()).into_iter().map(|(c, e)| (c, e, false)).collect()
    } else {
        vec![(false, vec![], true)]
    };
    // X: se o yt-dlp achou o vídeo mas não baixa, os MP4 do fxtwitter ainda servem
    if link.site == "x" && direct.is_empty() && ctx.fx {
        steps.push((false, vec![], true));
    }
    let mut direct = direct;
    let mut i = 0;
    while i < steps.len() {
        if ctx.cancelled() {
            return Err(fail("cancel", ""));
        }
        let (ck, extra, use_direct) = &steps[i];
        if *use_direct && direct.is_empty() {
            match link.tweet.as_ref().map(|(u, id)| fx(u, id)) {
                Some(Ok(v)) => direct = v["direct"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
                _ => break,
            }
            if direct.is_empty() {
                break;
            }
        }
        if i > 0 {
            emit(json!({"t":"progress","p":0,"stage":"Tentando outro caminho…"}));
        }
        let mut cmd = ctx.base(*ck);
        let _ = std::fs::create_dir_all(&ctx.temp);
        cmd.arg("-P").arg(&ctx.out).arg("-P").arg(format!("temp:{}", ctx.temp.display()));
        cmd.args([
            "--newline",
            "--progress",
            "--windows-filenames",
            "--no-mtime",
            "--no-overwrites",
            "-N",
            "4",
            "--progress-template",
            "download:SOLAS|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s|%(progress.eta)s",
            "--print",
            "before_dl:SOLASFMT %(format_id)s|%(playlist_index|1)s|%(n_entries|1)s",
            "--print",
            "after_move:SOLASFILE %(filepath)s",
        ]);
        if *use_direct {
            let base = safe_name(info["title"].as_str().unwrap_or("video"));
            let tpl = if direct.len() > 1 { format!("{base} (%(autonumber)d).%(ext)s") } else { format!("{base}.%(ext)s") };
            cmd.arg("-o").arg(tpl);
        } else {
            cmd.args(["-o", "%(title).150B%(playlist_index& - {}|)s.%(ext)s", "--playlist-items", "1:30"]);
            if link.site == "youtube" {
                cmd.arg("--no-playlist");
            }
        }
        let has_ff = ctx.tools.ffmpeg.is_some();
        if mode == "audio" {
            cmd.args(["-f", "ba/b"]);
            if has_ff {
                cmd.args(["-x", "--audio-format", "mp3", "--audio-quality", "0", "--embed-metadata"]);
            }
        } else if has_ff {
            let sort = if q > 0 { format!("res:{q},vcodec:h264,acodec:aac") } else { "res,vcodec:h264,acodec:aac".into() };
            cmd.args(["-f", "bv*+ba/b", "-S", &sort, "--merge-output-format", "mp4"]);
        } else {
            cmd.args(["-f", "b"]);
        }
        cmd.args(extra).arg("--");
        if *use_direct {
            cmd.args(&direct);
        } else {
            cmd.arg(&link.url);
        }
        let mut files: Vec<String> = Vec::new();
        let mut pg = Prog { parts: 1, phase: 0, last: 0.0, item: 1, n: 1, best: 0.0, tick: Instant::now() - Duration::from_secs(1) };
        let (ok, err) = ctx.run(cmd, |l| on_line(l, &mut pg, &mut files, emit));
        if ok {
            return Ok(files);
        }
        if ctx.cancelled() {
            return Err(fail("cancel", ""));
        }
        last = classify(&err);
        if last.code == "changed" && !updated && !*use_direct && self_update(&ctx.tools) {
            updated = true;
            continue;
        }
        if !should_try_next(&last) {
            break;
        }
        i += 1;
    }
    Err(last)
}

fn on_line(l: &str, pg: &mut Prog, files: &mut Vec<String>, emit: &dyn Fn(Value)) {
    let f = |s: &str| s.trim().parse::<f64>().ok().filter(|x| x.is_finite());
    if let Some(r) = l.strip_prefix("SOLASFMT ") {
        let mut it = r.split('|');
        pg.parts = it.next().unwrap_or("").split('+').count().max(1);
        pg.item = it.next().and_then(|x| x.trim().parse().ok()).unwrap_or(1).max(1);
        pg.n = it.next().and_then(|x| x.trim().parse().ok()).unwrap_or(1).max(1);
        pg.phase = 0;
        pg.last = 0.0;
    } else if let Some(r) = l.strip_prefix("SOLAS|") {
        let v: Vec<&str> = r.split('|').collect();
        let dl = v.first().and_then(|x| f(x)).unwrap_or(0.0);
        let total = v.get(1).and_then(|x| f(x)).or_else(|| v.get(2).and_then(|x| f(x))).unwrap_or(0.0);
        // a contagem voltou: começou a próxima parte (áudio depois do vídeo)
        if dl + 65536.0 < pg.last * 0.5 && pg.phase + 1 < pg.parts {
            pg.phase += 1;
        }
        pg.last = dl;
        let frac = if total > 0.0 { (dl / total).min(1.0) } else { 0.0 };
        let all = ((pg.item - 1) as f64 + (pg.phase as f64 + frac) / pg.parts as f64) / pg.n as f64;
        pg.best = pg.best.max(all.min(0.995));
        if pg.tick.elapsed() > Duration::from_millis(140) {
            pg.tick = Instant::now();
            emit(json!({"t":"progress","p":pg.best,"done":dl,"total":total,
                "speed": v.get(3).and_then(|x| f(x)).unwrap_or(0.0),
                "eta": v.get(4).and_then(|x| f(x)).unwrap_or(-1.0),
                "item": pg.item, "n": pg.n}));
        }
    } else if let Some(p) = l.strip_prefix("SOLASFILE ") {
        if !files.iter().any(|x| x == p) {
            files.push(p.trim().to_string());
        }
    } else if l.starts_with("[Merger]") || l.starts_with("[ExtractAudio]") || l.starts_with("[FixupM3u8]") || l.starts_with("[VideoRemuxer]") || l.starts_with("[VideoConvertor]") {
        emit(json!({"t":"progress","p":pg.best,"stage": if l.starts_with("[ExtractAudio]") { "Convertendo para MP3…" } else { "Finalizando…" }}));
    } else if let Some(r) = l.strip_prefix("[download] ") {
        if let Some(p) = r.strip_suffix(" has already been downloaded") {
            files.push(p.trim().to_string());
        }
    }
}

// ───────────────────────────── cookies ─────────────────────────────

/// Linha de cookie no formato Netscape (o que o yt-dlp lê em --cookies).
pub fn cookie_line(domain: &str, path: &str, secure: bool, http_only: bool, expires: i64, name: &str, value: &str) -> String {
    let sub = if domain.starts_with('.') { "TRUE" } else { "FALSE" };
    let d = if http_only { format!("#HttpOnly_{domain}") } else { domain.to_string() };
    format!("{d}\t{sub}\t{path}\t{}\t{}\t{name}\t{value}\n", if secure { "TRUE" } else { "FALSE" }, expires.max(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(u: &str) -> Option<(&'static str, bool, String)> {
        detect(u).map(|l| (l.site, l.sure, l.url))
    }

    #[test]
    fn links() {
        assert_eq!(d("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=3").map(|x| x.1), Some(true));
        assert_eq!(d("https://youtu.be/dQw4w9WgXcQ").map(|x| x.0), Some("youtube"));
        assert_eq!(d("https://youtube.com/shorts/abc123").map(|x| x.1), Some(true));
        assert!(d("https://www.youtube.com/@canal").is_none());
        let x = d("https://x.com/fulano/status/1790000000000000000?s=20").unwrap();
        assert_eq!((x.0, x.1, x.2.as_str()), ("x", false, "https://x.com/fulano/status/1790000000000000000"));
        assert_eq!(d("https://twitter.com/i/web/status/123456").unwrap().2, "https://x.com/i/status/123456");
        assert_eq!(d("https://fxtwitter.com/a/status/99/video/1").map(|x| x.1), Some(true));
        assert!(d("https://x.com/fulano").is_none());
        assert_eq!(d("https://www.instagram.com/reel/C1abc/?igsh=x").map(|x| x.1), Some(true));
        assert_eq!(d("https://www.instagram.com/p/C1abc/").map(|x| x.1), Some(false));
        assert!(d("https://www.instagram.com/fulano/").is_none());
        assert_eq!(d("https://vm.tiktok.com/ZMabc/").map(|x| x.0), Some("tiktok"));
        assert_eq!(d("https://www.tiktok.com/@a/video/7300000000").map(|x| x.1), Some(true));
        assert_eq!(d("https://www.facebook.com/share/r/abc/").map(|x| x.1), Some(true));
        assert_eq!(d("https://fb.watch/abc/").map(|x| x.0), Some("facebook"));
        assert_eq!(d("https://br.pinterest.com/pin/123456/").map(|x| x.0), Some("pinterest"));
        assert_eq!(d("https://pin.it/abc").map(|x| x.0), Some("pinterest"));
        assert_eq!(d("https://www.reddit.com/r/videos/comments/abc/title/").map(|x| x.0), Some("reddit"));
        assert_eq!(d("https://vimeo.com/123456").map(|x| x.1), Some(true));
        assert_eq!(d("https://clips.twitch.tv/Abc").map(|x| x.0), Some("twitch"));
        assert_eq!(d("https://www.threads.com/@a/post/abc").map(|x| x.0), Some("threads"));
        assert_eq!(d("https://bsky.app/profile/a.bsky.social/post/3k").map(|x| x.0), Some("bluesky"));
        assert_eq!(d("youtu.be/dQw4w9WgXcQ").map(|x| x.0), Some("youtube"));
        assert_eq!(d("https://example.com/a/b/clip.mp4").map(|x| x.0), Some("direct"));
        assert!(d("https://google.com/search?q=x").is_none());
        assert!(d("texto qualquer").is_none());
        assert!(d("https://notyoutube.com/watch?v=x").is_none());
    }

    #[test]
    fn errors() {
        assert_eq!(classify("ERROR: [twitter] 123: No video could be found in this tweet").code, "novideo");
        assert_eq!(classify("ERROR: [Instagram] abc: Requested content is not available, rate-limit reached or login required. Use --cookies").code, "login");
        assert_eq!(classify("ERROR: [youtube] x: Sign in to confirm you're not a bot").code, "login");
        assert_eq!(classify("ERROR: [youtube] x: Video unavailable").code, "gone");
        assert_eq!(classify("ERROR: Unsupported URL: https://a.com").code, "unsupported");
        assert_eq!(classify("ERROR: [generic] Unable to download webpage: <urlopen error [Errno 11001] getaddrinfo failed>").code, "net");
        let f = classify("ERROR: [twitter] 123: Something odd happened here");
        assert_eq!(f.msg, "Something odd happened here");
    }

    #[test]
    fn names() {
        assert_eq!(safe_name("a/b: c?* 100%"), "a b c 100%%");
        assert_eq!(ver_key("ffmpeg-n7.1-latest-win64-gpl-7.1.zip"), (7, 1));
        assert!(cookie_line(".x.com", "/", true, true, 0, "auth", "v").starts_with("#HttpOnly_.x.com\tTRUE\t/\tTRUE\t0\tauth\tv"));
    }
}

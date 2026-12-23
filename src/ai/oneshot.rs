//! Uma pergunta, uma resposta: chama um modelo leve da assinatura, sem ferramentas, sem MCP e sem
//! sessão. É o que o radar e a memória automática usam para gastar quase nada.
use super::{account_has_quota, build_cli_cmd, find_cli, kill_process_tree, resolve_effort_for_model, AiAccount, AiClient, CREATE_NO_WINDOW};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

/// Do mais barato para o mais caro entre os que servem para triagem.
const CHEAP: &[(&str, &str)] = &[
    ("antigravity", "gemini-helium"),
    ("codex", "gpt-6-luna"),
    ("codex", "gpt-5.6-luna"),
    ("claude", "claude-haiku-5-5"),
];
const TIMEOUT: Duration = Duration::from_secs(150);

pub(super) fn pick(accounts: &[AiAccount], want_acc: &str, want_model: &str) -> Option<(AiAccount, String)> {
    let has = |a: &AiAccount, m: &str| a.models.iter().any(|x| x.id == m);
    if let Some(a) = accounts.iter().find(|a| a.id == want_acc && account_has_quota(a) && has(a, want_model)) {
        return Some((a.clone(), want_model.to_string()));
    }
    CHEAP.iter().find_map(|(prov, model)| {
        accounts.iter().find(|a| a.provider == *prov && account_has_quota(a) && has(a, model))
            .map(|a| (a.clone(), model.to_string()))
    })
}

pub(super) fn ask(base: &Path, acc: &AiAccount, model: &str, prompt: &str) -> Result<String, String> {
    let bin = find_cli(&acc.provider).ok_or("CLI do modelo leve não encontrada.")?;
    let dir = base.join("radar_work");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let out_file = dir.join("last.txt");
    let mut cmd = build_cli_cmd(&bin);
    let mut via_stdin = true;
    match acc.provider.as_str() {
        "claude" => {
            cmd.args(["-p", "--model", model, "--tools", "", "--strict-mcp-config", "--no-session-persistence", "--output-format", "text"])
                .env("CLAUDE_CONFIG_DIR", AiClient::profile_dir_for(base, acc));
        }
        "codex" => {
            let _ = std::fs::remove_file(&out_file);
            cmd.args(["exec", "--ignore-user-config", "--ephemeral", "--skip-git-repo-check", "--sandbox", "read-only",
                "-c", "approval_policy=\"never\"", "-c", "model_reasoning_effort=\"low\"", "--model", model, "-o"])
                .arg(&out_file).arg("-")
                .env("CODEX_HOME", AiClient::profile_dir_for(base, acc));
        }
        "antigravity" => {
            let home = base.join("agy_home_radar");
            std::fs::create_dir_all(&home).map_err(|e| e.to_string())?;
            let id = match resolve_effort_for_model(acc, model, "low") {
                Some(e) if !model.ends_with(&format!("-{e}")) => format!("{model}-{e}"),
                _ => model.to_string(),
            };
            // O agy só aceita o pedido por argumento (limite de ~32k do Windows)
            let short: String = prompt.chars().take(24_000).collect();
            cmd.args(["--model", &id, "--mode", "plan", "-p"]).arg(short).env("USERPROFILE", &home).env("HOME", &home);
            via_stdin = false;
        }
        _ => return Err("Esse provedor não serve para triagem.".into()),
    }
    let mut child = cmd.current_dir(&dir)
        .stdin(if via_stdin { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped()).stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn().map_err(|e| e.to_string())?;
    if let Some(mut i) = child.stdin.take() {
        let _ = i.write_all(prompt.as_bytes());
    }
    let pump = |r: Option<Box<dyn Read + Send>>| std::thread::spawn(move || {
        let mut s = Vec::new();
        if let Some(mut r) = r { let _ = r.read_to_end(&mut s); }
        String::from_utf8_lossy(&s).into_owned()
    });
    let so = pump(child.stdout.take().map(|x| Box::new(x) as _));
    let se = pump(child.stderr.take().map(|x| Box::new(x) as _));
    let t0 = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? { break s; }
        if t0.elapsed() > TIMEOUT {
            kill_process_tree(child.id());
            let _ = child.wait();
            return Err("O modelo leve demorou demais.".into());
        }
        std::thread::sleep(Duration::from_millis(150));
    };
    let (so, se) = (so.join().unwrap_or_default(), se.join().unwrap_or_default());
    let text = if acc.provider == "codex" { std::fs::read_to_string(&out_file).unwrap_or_default() } else { so };
    if status.success() && !text.trim().is_empty() {
        return Ok(text.trim().to_string());
    }
    let err = if se.trim().is_empty() { text } else { se };
    Err(super::truncate_str(err.trim(), 240))
}

/// Primeiro valor JSON da resposta, mesmo com cercas ```json ou texto em volta.
pub(super) fn json(text: &str) -> Option<serde_json::Value> {
    text.char_indices().filter(|(_, c)| matches!(c, '{' | '[')).find_map(|(i, _)| {
        serde_json::Deserializer::from_str(&text[i..]).into_iter::<serde_json::Value>().next()?.ok()
            .filter(|v| v.is_object() || v.as_array().is_some_and(|a| a.first().is_none_or(|x| x.is_object())))
    })
}

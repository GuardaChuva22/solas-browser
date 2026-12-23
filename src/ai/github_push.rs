use super::{uuid_v4, McpCatalogEntry, McpToolInfo, CREATE_NO_WINDOW};
use base64::Engine as _;
use serde_json::{json, Value};
use std::{
    fs,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub(super) const NAME: &str = "push_local_commit";

pub(super) fn available(entry: &McpCatalogEntry) -> bool {
    entry.kind == "github" && entry.transport == "http" && !entry.custom
}

pub(super) fn advertise(entry: &McpCatalogEntry, tools: &mut Vec<McpToolInfo>) {
    if !available(entry) || tools.iter().any(|t| t.name == NAME) {
        return;
    }
    tools.push(McpToolInfo {
        name: NAME.into(), title: "Enviar commit local".into(),
        description: "Push the selected local branch tip and its ancestors to the same branch on GitHub origin, preserving commits and binary files. Requires explicit user authorization, Git and Contents write. No force, no LFS upload, no uncommitted changes included.".into(),
        read_only:false, destructive:false,
        input_schema:json!({"type":"object","additionalProperties":false,
            "required":["directory","branch","sha"],
            "properties":{
                "directory":{"type":"string","description":"Absolute path to local Git worktree root"},
                "branch":{"type":"string","description":"Local and destination branch, e.g. main"},
                "sha":{"type":"string","pattern":"^[0-9a-f]{40}$","description":"Full expected local branch tip SHA"},
                "dry_run":{"type":"boolean","description":"Check push without changing the remote"}
            }
        }),
    });
}

// Only local Git plumbing touches the original worktree. The authenticated
// transport runs in a fresh bare repo, without local hooks, helpers or URL rewrites.
fn git(dir: &Path) -> Command {
    let mut cmd = Command::new("git.exe");
    for (k, _) in std::env::vars_os() {
        if k.to_string_lossy().to_ascii_uppercase().starts_with("GIT_") {
            cmd.env_remove(k);
        }
    }
    cmd.current_dir(dir)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "NUL")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_ALLOW_PROTOCOL", "https")
        .args([
            "-c",
            "core.hooksPath=NUL",
            "-c",
            "credential.helper=",
            "-c",
            "http.followRedirects=false",
        ]);
    cmd
}

fn read(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = git(dir)
        .args(args)
        .output()
        .map_err(|_| "Não consegui iniciar o Git. Confira a instalação e a pasta.")?;
    if !out.status.success() {
        return Err(format!(
            "Git falhou em {}. Confira a pasta, origin e a branch.",
            args[0]
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

fn destination(raw: &str) -> Result<String, String> {
    let invalid =
        "O origin precisa apontar para um único repositório em github.com, sem credenciais na URL.";
    let path = [
        "https://github.com/",
        "git@github.com:",
        "ssh://git@github.com/",
    ]
    .iter()
    .find_map(|prefix| raw.strip_prefix(prefix))
    .ok_or(invalid)?;
    let path = path.strip_suffix('/').unwrap_or(path);
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, repo) = path.split_once('/').ok_or(invalid)?;
    if [owner, repo].iter().any(|v| {
        v.is_empty()
            || *v == "."
            || *v == ".."
            || !v
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    }) {
        return Err(invalid.into());
    }
    Ok(format!("https://github.com/{owner}/{repo}"))
}

struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Result<Self, String> {
        let dir = std::env::temp_dir().join(format!("solas-push-{}", uuid_v4()));
        fs::create_dir(&dir).map_err(|e| e.to_string())?;
        Ok(Self(dir))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn prepare(path: &Path, branch: &str, sha: &str) -> Result<(Scratch, String), String> {
    if !path.is_absolute()
        || !path.join(".git").exists()
        || sha.len() != 40
        || !sha.bytes().all(|b| b.is_ascii_hexdigit())
        || branch.starts_with('-')
    {
        return Err("Informe a raiz absoluta do projeto, a branch e o SHA completo.".into());
    }
    let reference = format!("refs/heads/{branch}");
    read(path, &["check-ref-format", &reference])?;
    if read(path, &["rev-parse", "--verify", &reference])? != sha {
        return Err(
            "O commit informado não é a ponta atual da branch. Confira o SHA antes de publicar."
                .into(),
        );
    }
    let remote = destination(&read(
        path,
        &["remote", "get-url", "--push", "--all", "origin"],
    )?)?;
    let objects = read(
        path,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "objects",
        ],
    )?;
    if !Path::new(&objects).is_absolute() || objects.contains(['\r', '\n']) {
        return Err("Pasta de objetos Git inválida.".into());
    }
    let scratch = Scratch::new()?;
    read(&scratch.0, &["init", "--bare", "--template="])?;
    fs::create_dir_all(scratch.0.join("objects/info")).map_err(|e| e.to_string())?;
    fs::write(
        scratch.0.join("objects/info/alternates"),
        format!("{}\n", objects.replace('\\', "/")),
    )
    .map_err(|e| e.to_string())?;
    read(&scratch.0, &["update-ref", &reference, sha])?;
    Ok((scratch, remote))
}

fn transfer(
    dir: &Path,
    remote: &str,
    sha: &str,
    branch: &str,
    dry: bool,
    token: &str,
) -> Result<(), String> {
    let mut cmd = git(dir);
    #[cfg(test)]
    if remote.starts_with("file://") && token.is_empty() {
        cmd.env("GIT_ALLOW_PROTOCOL", "file");
    }
    if !token.is_empty() {
        let basic =
            base64::engine::general_purpose::STANDARD.encode(format!("x-access-token:{token}"));
        cmd.env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "http.https://github.com/.extraHeader")
            .env(
                "GIT_CONFIG_VALUE_0",
                format!("Authorization: Basic {basic}"),
            );
    }
    cmd.args(["push", "--porcelain", "--no-verify", "--no-follow-tags"]);
    if dry {
        cmd.arg("--dry-run");
    }
    let out = cmd
        .arg(remote)
        .arg(format!("{sha}:refs/heads/{branch}"))
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        return Ok(());
    }
    let detail = format!(
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
    .to_lowercase();
    // Never return raw Git diagnostics, which can include authentication data.
    Err(
        if detail.contains("non-fast-forward") || detail.contains("fetch first") {
            "O remoto divergiu. Integre as mudanças antes de enviar. Nenhum push forçado foi feito."
        } else if detail.contains("gh001") || detail.contains("large files") {
            "O GitHub recusou um arquivo grande. Este envio não faz upload por Git LFS."
        } else if detail.contains("gh013") || detail.contains("protected branch") {
            "As regras do repositório bloquearam o push. Confira as proteções da branch."
        } else if detail.contains("403")
            || detail.contains("authentication")
            || detail.contains("not found")
            || detail.contains("401")
        {
            "Confira o origin e a permissão Contents de escrita do token do GitHub no Solas."
        } else {
            "Push recusado ou conexão interrompida. Confira a branch, as regras do GitHub e a rede."
        }
        .into(),
    )
}

pub(super) fn push(args: &Value, token: &str) -> Result<String, String> {
    if token.is_empty() {
        return Err("Reconecte o GitHub no Solas com permissão de escrita.".into());
    }
    let field = |key: &str| args[key].as_str().ok_or_else(|| format!("Informe {key}."));
    let path = Path::new(field("directory")?);
    let branch = field("branch")?;
    let sha = field("sha")?;
    let dry = match args.get("dry_run") {
        None => false,
        Some(v) => v.as_bool().ok_or("dry_run deve ser booleano.")?,
    };
    let (scratch, url) = prepare(path, branch, sha)?;
    transfer(&scratch.0, &format!("{url}.git"), sha, branch, dry, token)?;
    Ok(
        json!({"repository":url,"branch":branch,"sha":sha,"dry_run":dry,
        "status":if dry {"dry_run_ok"} else {"pushed_or_up_to_date"}})
        .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn github_only() {
        assert_eq!(
            destination("git@github.com:owner/repo.git").unwrap(),
            "https://github.com/owner/repo"
        );
        for raw in [
            "https://github.com.evil/a/b",
            "https://github.com/a/..",
            "https://github.com/a/b\nhttps://github.com/a/c",
            "file:///tmp",
            "https://github.com/a/b?x",
        ] {
            assert!(destination(raw).is_err());
        }
        let mut tools = Vec::new();
        let entry = super::super::builtin_catalog()
            .into_iter()
            .find(|e| e.kind == "github")
            .unwrap();
        advertise(&entry, &mut tools);
        advertise(&entry, &mut tools);
        assert_eq!(tools.len(), 1);
    }
    #[test]
    fn binary_push() -> Result<(), String> {
        let source = Scratch::new()?;
        let remote = Scratch::new()?;
        let path = source.0.join("teste com espaços");
        fs::create_dir(&path).unwrap();
        read(&path, &["init", "-b", "main", "--template="])?;
        read(
            &path,
            &[
                "remote",
                "add",
                "origin",
                "https://github.com/example/test.git",
            ],
        )?;
        read(&remote.0, &["init", "--bare", "--template="])?;
        let target = format!(
            "file:///{}",
            remote.0.display().to_string().replace('\\', "/")
        );
        let commit = |value: u8| -> Result<String, String> {
            fs::write(path.join("asset.blend"), [0, 255, 128, value]).unwrap();
            read(&path, &["add", "asset.blend"])?;
            read(
                &path,
                &[
                    "-c",
                    "user.email=test@example.org",
                    "-c",
                    "user.name=Test",
                    "commit",
                    "-m",
                    "binary",
                ],
            )?;
            read(&path, &["rev-parse", "HEAD"])
        };
        let first = commit(1)?;
        let (one, _) = prepare(&path, "main", &first)?;
        transfer(&one.0, &target, &first, "main", true, "")?;
        assert!(read(&remote.0, &["rev-parse", "--verify", "refs/heads/main"]).is_err());
        transfer(&one.0, &target, &first, "main", false, "")?;
        let second = commit(2)?;
        assert!(prepare(&path, "main", &first).is_err());
        let (two, _) = prepare(&path, "main", &second)?;
        transfer(&two.0, &target, &second, "main", false, "")?;
        assert!(transfer(&one.0, &target, &first, "main", false, "").is_err());
        assert_eq!(read(&remote.0, &["rev-parse", "refs/heads/main"])?, second);
        let blob = git(&remote.0)
            .args(["cat-file", "blob", "main:asset.blend"])
            .output()
            .unwrap();
        assert_eq!(blob.stdout, [0, 255, 128, 2]);
        Ok(())
    }
}

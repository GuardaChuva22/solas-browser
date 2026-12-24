//! Servidor próprio / VPS para o Solas AI Hub.
//! Conexão via OpenSSH do Windows (chave ed25519 gerada pelo Solas ou chave do usuário),
//! instalação do runtime (Node + Claude Code + Codex) e envio das credenciais
//! (assinaturas + conexões) para `~/.solas-hub` com permissões 700/600.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
static BUSY: AtomicBool = AtomicBool::new(false);

pub type Emit = Arc<dyn Fn(Value) + Send + Sync>;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServerCfg {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub user: String,
    /// "solas" (chave gerada pelo Solas) | "custom"
    pub key_mode: String,
    pub key_path: String,
    pub connected: bool,
    pub info: Value,
    pub hub: Value,
    pub installed_at: u64,
    pub synced_at: u64,
    pub sync_accounts: bool,
    pub sync_connections: bool,
    pub last_error: String,
    /// Agendados rodam no Hub (24/7) em vez de no PC
    pub run_schedules: bool,
    pub hub_status: Value,
    pub runs_since: u64,
    pub cred_sync_at: u64,
}

static SCHED_DIRTY: AtomicBool = AtomicBool::new(true);
/// Já buscamos no servidor o que ele fez com o PC desligado.
static SYNCED: AtomicBool = AtomicBool::new(false);
static SINCE: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
const HUB_JS: &str = include_str!("../../tools/solas-hub/hub.js");

/// Agendados devem rodar no servidor (o agendador local só avança os horários).
pub fn schedules_on_hub(base: &Path) -> bool {
    let c = load(base);
    c.connected && c.run_schedules
}

/// Radar e missões esperam a primeira coleta do servidor, para não refazer o que ele fez. Sem resposta, seguem.
pub fn ready(base: &Path) -> bool {
    SYNCED.load(Ordering::SeqCst) || !load(base).connected || SINCE.get_or_init(std::time::Instant::now).elapsed().as_secs() > 180
}

fn hub_version() -> &'static str {
    HUB_JS.split("const VERSION = '").nth(1).and_then(|s| s.split('\'').next()).unwrap_or("")
}

/// Chamado sempre que schedules.json muda no PC → reenvio ao Hub no próximo ciclo.
pub fn mark_schedules_dirty() {
    SCHED_DIRTY.store(true, Ordering::SeqCst);
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}
fn dir(base: &Path) -> PathBuf {
    base.join("server")
}
fn solas_key(base: &Path) -> PathBuf {
    dir(base).join("id_ed25519")
}

pub fn load(base: &Path) -> ServerCfg {
    let mut c: ServerCfg = std::fs::read_to_string(dir(base).join("server.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| ServerCfg { sync_accounts: true, sync_connections: true, ..Default::default() });
    if c.port == 0 {
        c.port = 22;
    }
    if c.key_mode.is_empty() {
        c.key_mode = "solas".into();
    }
    c
}
fn save(base: &Path, c: &ServerCfg) {
    let _ = std::fs::create_dir_all(dir(base));
    if let Ok(s) = serde_json::to_string_pretty(c) {
        let _ = std::fs::write(dir(base).join("server.json"), s);
    }
}

fn key_path(base: &Path, c: &ServerCfg) -> PathBuf {
    if c.key_mode == "custom" && !c.key_path.trim().is_empty() {
        PathBuf::from(c.key_path.trim())
    } else {
        solas_key(base)
    }
}

fn pub_key(base: &Path) -> String {
    std::fs::read_to_string(solas_key(base).with_extension("pub")).unwrap_or_default().trim().to_string()
}

fn view(base: &Path) -> Value {
    let c = load(base);
    let busy = BUSY.load(Ordering::SeqCst) || dir(base).join("busy.lock").is_file();
    json!({ "cfg": c, "pubKey": pub_key(base), "busy": busy })
}

fn emit_state(emit: &Emit, base: &Path) {
    emit(json!({ "t": "ai", "ev": "server", "d": view(base) }));
}
fn emit_log(emit: &Emit, step: &str, msg: &str) {
    emit(json!({ "t": "ai", "ev": "serverLog", "d": { "step": step, "msg": msg } }));
    // também em disco: agentes (processo --mcp-hub) acompanham operações longas por `solas_server status`
    let Some(base) = LOG_BASE.lock().ok().and_then(|g| g.clone()) else { return };
    let f = dir(&base).join("oplog.json");
    let mut v: Vec<Value> = std::fs::read_to_string(&f).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    v.push(json!({ "ts": now(), "step": step, "msg": msg }));
    let n = v.len().saturating_sub(30);
    let _ = std::fs::write(&f, serde_json::to_string(&v[n..]).unwrap_or_default());
}

static LOG_BASE: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// Bloco para as instruções dos agentes (só quando o servidor está conectado).
pub fn instructions_snippet(base: &Path) -> Option<String> {
    let c = load(base);
    if !c.connected || c.host.is_empty() {
        return Some("## Solas AI Hub server
No server connected yet. If the user wants a VPS/own server (to run agents and schedules 24/7 with the PC off), set it up end-to-end with the `solas_server` tool (start with action=status; a VPS can be bought/managed via a provider connector like Hostinger, after the user confirms the cost).".into());
    }
    let key = key_path(base, &c);
    Some(format!(
        "## Solas AI Hub server ({name})\nManage it with the `solas_server` tool. The user has their own always-on server connected to Solas. Run commands on it with:\n`ssh -i \"{key}\" -p {port} -o BatchMode=yes {user}@{host} '<command>'`\nSolas data lives in `~/.solas-hub` (accounts/, connections.json — secrets, never print them). Use it for long-running jobs, servers, cron, or work that must keep running with the PC off. The Solas Hub daemon (systemd `solas-hub`) runs agents 24/7 with the user's subscriptions: queue an autonomous task with `echo '{{\"name\":\"…\",\"prompt\":\"…\",\"accountId\":\"<id>\"}}' | ssh … 'node ~/.solas-hub/hub.js submit'` (account ids: `cat ~/.solas-hub/accounts.json`); results come back to Solas as conversations. Ask before destructive or costly actions there.",
        name = if c.name.is_empty() { &c.host } else { &c.name },
        key = key.display(),
        port = c.port,
        user = c.user,
        host = c.host
    ))
}

fn ssh_cmd(base: &Path, c: &ServerCfg) -> Command {
    let mut cmd = Command::new("ssh");
    cmd.arg("-i").arg(key_path(base, c))
        .args(["-p", &c.port.to_string()])
        .args(["-o", "BatchMode=yes", "-o", "StrictHostKeyChecking=accept-new", "-o", "ConnectTimeout=12", "-o", "ServerAliveInterval=20"])
        .arg("-o").arg(format!("UserKnownHostsFile={}", dir(base).join("known_hosts").display()))
        .arg(format!("{}@{}", c.user, c.host))
        .creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Executa `bash -s` remoto com o script via stdin (e opcionalmente um payload binário antes).
fn ssh_run(base: &Path, c: &ServerCfg, remote: &str, stdin_data: &[u8]) -> Result<String, String> {
    let mut child = ssh_cmd(base, c)
        .arg(remote)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("OpenSSH não encontrado ({e}). Ative “Cliente OpenSSH” nos Recursos opcionais do Windows."))?;
    if let Some(mut si) = child.stdin.take() {
        let _ = si.write_all(stdin_data);
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let so = String::from_utf8_lossy(&out.stdout).to_string();
    if out.status.success() {
        Ok(so)
    } else {
        let se = String::from_utf8_lossy(&out.stderr);
        let tail: Vec<&str> = se.lines().chain(so.lines()).filter(|l| !l.trim().is_empty()).collect();
        let msg = tail.iter().rev().take(3).rev().cloned().collect::<Vec<_>>().join(" · ");
        Err(if msg.contains("Permission denied") {
            "Permissão negada: adicione a chave pública do Solas em ~/.ssh/authorized_keys do servidor.".into()
        } else if msg.is_empty() {
            format!("falha (código {:?})", out.status.code())
        } else {
            msg
        })
    }
}

fn parse_kv(out: &str) -> Value {
    let mut m = serde_json::Map::new();
    for l in out.lines() {
        if let Some((k, v)) = l.split_once('=') {
            m.insert(k.trim().to_string(), Value::String(v.trim().to_string()));
        }
    }
    Value::Object(m)
}

const PROBE: &str = r#"echo os=$( (. /etc/os-release 2>/dev/null && echo "$PRETTY_NAME") || uname -s)
echo kernel=$(uname -r); echo arch=$(uname -m); echo cpus=$(nproc 2>/dev/null)
echo ram=$(free -m 2>/dev/null | awk '/^Mem:/{print $2}')
echo disk=$(df -h ~ 2>/dev/null | awk 'NR==2{print $4" livres de "$2}')
echo agy=$(~/.local/bin/agy --version 2>/dev/null | head -1); echo node=$(node -v 2>/dev/null); echo claude=$(claude --version 2>/dev/null | head -1); echo codex=$(codex --version 2>/dev/null | head -1)
echo hub=$( [ -d ~/.solas-hub ] && echo yes || echo no)"#;

const INSTALL: &str = r#"set -e
umask 077; mkdir -p ~/.solas-hub/bin ~/.solas-hub/accounts; chmod 700 ~/.solas-hub
SUDO=""; if [ "$(id -u)" != "0" ]; then if sudo -n true 2>/dev/null; then SUDO="sudo -n"; fi; fi
NODEV=$(node -p 'process.versions.node.split(".")[0]' 2>/dev/null || echo 0)
if [ "$NODEV" -lt 20 ]; then
  echo "step=Instalando Node.js 22"
  [ -z "$SUDO" ] && [ "$(id -u)" != "0" ] && { echo "SOLAS_ERR=Sem root/sudo sem senha para instalar o Node.js 20+. Instale manualmente e tente de novo."; exit 3; }
  if command -v apt-get >/dev/null; then curl -fsSL https://deb.nodesource.com/setup_22.x | $SUDO bash - >/dev/null && $SUDO apt-get install -y nodejs >/dev/null
  elif command -v dnf >/dev/null; then curl -fsSL https://rpm.nodesource.com/setup_22.x | $SUDO bash - >/dev/null && $SUDO dnf install -y nodejs >/dev/null
  elif command -v yum >/dev/null; then curl -fsSL https://rpm.nodesource.com/setup_22.x | $SUDO bash - >/dev/null && $SUDO yum install -y nodejs >/dev/null
  else echo "SOLAS_ERR=Distribuição sem apt/dnf/yum: instale o Node.js 20+ manualmente."; exit 3; fi
fi
echo "step=Instalando Claude Code e Codex"
if [ -n "$SUDO" ] || [ "$(id -u)" = "0" ]; then $SUDO npm i -g @anthropic-ai/claude-code @openai/codex >/dev/null 2>&1
else npm config set prefix ~/.solas-hub/npm >/dev/null; npm i -g @anthropic-ai/claude-code @openai/codex >/dev/null 2>&1
  grep -q solas-hub/npm ~/.bashrc 2>/dev/null || echo 'export PATH="$HOME/.solas-hub/npm/bin:$PATH"' >> ~/.bashrc; export PATH="$HOME/.solas-hub/npm/bin:$PATH"; fi
cat > ~/.solas-hub/bin/solas-agent <<'SH'
#!/usr/bin/env bash
# Uso: solas-agent <accountId> [args do CLI...]  — roda Claude Code/Codex com a assinatura sincronizada pelo Solas
set -e; H="$HOME/.solas-hub"; export PATH="$H/npm/bin:$PATH"; ID="$1"; shift || true
D="$H/accounts/$ID"; [ -d "$D" ] || { echo "conta '$ID' não sincronizada"; ls "$H/accounts"; exit 1; }
case "$(cat "$D/.provider" 2>/dev/null)" in
  claude) CLAUDE_CONFIG_DIR="$D" exec claude "$@" ;;
  codex)  CODEX_HOME="$D" exec codex "$@" ;;
  *) echo "provedor desconhecido"; exit 1 ;;
esac
SH
chmod 700 ~/.solas-hub/bin/solas-agent
echo "step=Instalando Antigravity (agy) e keyring"
if [ -n "$SUDO" ] || [ "$(id -u)" = "0" ]; then
  if command -v apt-get >/dev/null; then $SUDO apt-get install -y dbus gnome-keyring libsecret-tools >/dev/null 2>&1 || true
  elif command -v dnf >/dev/null; then $SUDO dnf install -y dbus-daemon gnome-keyring libsecret >/dev/null 2>&1 || true
  elif command -v yum >/dev/null; then $SUDO yum install -y dbus gnome-keyring libsecret >/dev/null 2>&1 || true; fi
fi
[ -x ~/.local/bin/agy ] || curl -fsSL https://antigravity.google/cli/install.sh | bash >/dev/null 2>&1 || echo "warn=Antigravity CLI não instalou"
echo "step=ok"
"#;

const SERVICE: &str = r#"
NODE=$(command -v node); H="$HOME/.solas-hub"
UNIT="[Unit]
Description=Solas AI Hub
After=network-online.target
[Service]
ExecStart=$NODE $H/hub.js daemon
Restart=always
RestartSec=5
Environment=HOME=$HOME
Environment=PATH=$H/npm/bin:$HOME/.local/bin:/usr/local/bin:/usr/bin:/bin"
pkill -f "solas-hub/hub.js daemon" 2>/dev/null || true
if [ "$(id -u)" = "0" ] || sudo -n true 2>/dev/null; then
  S=""; [ "$(id -u)" != "0" ] && S="sudo -n"
  printf '%s\nUser=%s\n[Install]\nWantedBy=multi-user.target\n' "$UNIT" "$(id -un)" | $S tee /etc/systemd/system/solas-hub.service >/dev/null
  $S systemctl daemon-reload && $S systemctl enable solas-hub >/dev/null 2>&1 && $S systemctl restart solas-hub && echo "svc=systemd"
elif systemctl --user show-environment >/dev/null 2>&1; then
  mkdir -p ~/.config/systemd/user
  printf '%s\n[Install]\nWantedBy=default.target\n' "$UNIT" > ~/.config/systemd/user/solas-hub.service
  loginctl enable-linger "$(id -un)" >/dev/null 2>&1 || true
  systemctl --user daemon-reload && systemctl --user enable solas-hub >/dev/null 2>&1 && systemctl --user restart solas-hub && echo "svc=systemd-user"
else
  nohup "$NODE" "$H/hub.js" daemon >/dev/null 2>&1 &
  (crontab -l 2>/dev/null | grep -v 'solas-hub/hub.js'; echo "@reboot $NODE $H/hub.js daemon") | crontab - && echo "svc=cron"
fi
sleep 2; node "$H/hub.js" status
"#;

fn install_script() -> String {
    format!("{INSTALL}\nset +e\nmkdir -p ~/.solas-hub && cat > ~/.solas-hub/hub.js <<'SOLAS_HUB_EOF'\n{HUB_JS}\nSOLAS_HUB_EOF\nchmod 600 ~/.solas-hub/hub.js\n{SERVICE}")
}

pub fn handle(op: &str, v: &Value, base: &Path, emit: &Emit) -> bool {
    if let Ok(mut g) = LOG_BASE.lock() {
        if g.is_none() {
            *g = Some(base.to_path_buf());
        }
    }
    match op {
        "serverGet" => emit_state(emit, base),
        "serverSave" => {
            let mut c = load(base);
            let s = |k: &str| v[k].as_str().unwrap_or("").trim().to_string();
            let changed = c.host != s("host") || c.user != s("user");
            c.name = s("name");
            c.host = s("host");
            c.user = if s("user").is_empty() { "root".into() } else { s("user") };
            c.port = v["port"].as_u64().map(|p| p as u16).filter(|p| *p > 0).unwrap_or(22);
            c.key_mode = if s("keyMode") == "custom" { "custom".into() } else { "solas".into() };
            c.key_path = s("keyPath");
            if let Some(b) = v["syncAccounts"].as_bool() { c.sync_accounts = b; }
            if let Some(b) = v["syncConnections"].as_bool() { c.sync_connections = b; }
            if changed { c.connected = false; c.info = Value::Null; c.hub = Value::Null; }
            save(base, &c);
            emit_state(emit, base);
        }
        "serverGenKey" => {
            let k = solas_key(base);
            let _ = std::fs::create_dir_all(dir(base));
            if !k.is_file() {
                let r = Command::new("ssh-keygen")
                    .args(["-t", "ed25519", "-q", "-N", "", "-C", "solas-hub", "-f"])
                    .arg(&k)
                    .creation_flags(CREATE_NO_WINDOW)
                    .stdin(Stdio::null())
                    .output();
                if !matches!(r, Ok(ref o) if o.status.success()) {
                    emit_log(emit, "error", "ssh-keygen indisponível: ative “Cliente OpenSSH” nos Recursos opcionais do Windows.");
                }
            }
            emit_state(emit, base);
        }
        "serverConnect" | "serverTest" | "serverSync" | "serverRemove" => {
            if BUSY.swap(true, Ordering::SeqCst) {
                return true;
            }
            let (op, v, base, emit) = (op.to_string(), v.clone(), base.to_path_buf(), emit.clone());
            emit_state(&emit, &base);
            std::thread::spawn(move || {
                let r = match op.as_str() {
                    "serverTest" => probe(&base, &emit).map(|_| ()),
                    "serverSync" => sync(&base, &emit),
                    "serverRemove" => remove(&base, &emit, v["wipe"].as_bool().unwrap_or(false)),
                    _ => connect(&base, &emit),
                };
                let mut c = load(&base);
                match r {
                    Ok(()) => c.last_error.clear(),
                    Err(e) => {
                        emit_log(&emit, "error", &e);
                        c.last_error = e;
                    }
                }
                if op != "serverRemove" {
                    save(&base, &c);
                }
                BUSY.store(false, Ordering::SeqCst);
                emit_state(&emit, &base);
            });
        }
        _ => return false,
    }
    true
}

fn probe(base: &Path, emit: &Emit) -> Result<ServerCfg, String> {
    let mut c = load(base);
    if c.host.is_empty() {
        return Err("Informe o endereço do servidor.".into());
    }
    if !key_path(base, &c).is_file() {
        return Err("Chave SSH não encontrada.".into());
    }
    emit_log(emit, "probe", "Conectando via SSH…");
    let out = ssh_run(base, &c, "bash -s", PROBE.as_bytes())?;
    c.info = parse_kv(&out);
    save(base, &c);
    emit_log(emit, "probe", "Conexão SSH ok");
    Ok(c)
}

fn connect(base: &Path, emit: &Emit) -> Result<(), String> {
    let mut c = probe(base, emit)?;
    emit_log(emit, "install", "Instalando o Solas AI Hub (Node.js, Claude Code, Codex)…");
    let out = ssh_run(base, &c, "bash -s", install_script().as_bytes()).map_err(|e| {
        e.lines().find_map(|l| l.split_once("SOLAS_ERR=").map(|x| x.1.to_string())).unwrap_or(e)
    })?;
    if let Some(e) = out.lines().find_map(|l| l.strip_prefix("SOLAS_ERR=")) {
        return Err(e.to_string());
    }
    if let Some(w) = out.lines().find_map(|l| l.strip_prefix("warn=")) {
        emit_log(emit, "install", w);
    }
    let svc = out.lines().find_map(|l| l.strip_prefix("svc=")).unwrap_or("?").to_string();
    emit_log(emit, "install", &format!("Serviço 24/7 ativo ({svc})"));
    c = probe(base, emit)?;
    if c.installed_at == 0 {
        c.run_schedules = true;
    }
    c.connected = true;
    c.installed_at = now();
    c.runs_since = c.runs_since.max(now());
    c.hub = json!({ "node": c.info["node"], "claude": c.info["claude"], "codex": c.info["codex"] });
    save(base, &c);
    emit_log(emit, "install", "Hub instalado");
    sync(base, emit)
}

/// Copia o conteúdo de credenciais de um perfil de assinatura (sem caches/sessões).
fn stage_account(src: &Path, dst: &Path, provider: &str) -> bool {
    // credenciais (.credentials.json / auth.json) vão pela reconciliação "mais nova vence"
    let files: &[&str] = match provider {
        "claude" => &[".claude.json"],
        "codex" => &["config.toml"],
        _ => &[],
    };
    let mut any = false;
    for f in files {
        if std::fs::copy(src.join(f), dst.join(f)).is_ok() {
            any = true;
        }
    }
    any
}

fn sync(base: &Path, emit: &Emit) -> Result<(), String> {
    let mut c = load(base);
    if !c.connected {
        return Err("Conecte o servidor antes de enviar credenciais.".into());
    }
    let stage = dir(base).join(format!("stage_{}", now()));
    let tarball = dir(base).join(format!("stage_{}.tgz", now()));
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(stage.join("accounts")).map_err(|e| e.to_string())?;
    let cleanup = || {
        let _ = std::fs::remove_dir_all(&stage);
        let _ = std::fs::remove_file(&tarball);
    };

    let mut summary = Vec::new();
    if c.sync_accounts {
        emit_log(emit, "sync", "Preparando assinaturas…");
        let accs: Vec<Value> = std::fs::read_to_string(base.join("accounts.json"))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let home = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default());
        let mut meta = Vec::new();
        for a in &accs {
            let (id, prov, mode) = (a["id"].as_str().unwrap_or(""), a["provider"].as_str().unwrap_or(""), a["mode"].as_str().unwrap_or(""));
            if id.is_empty() || !matches!(prov, "claude" | "codex" | "antigravity") {
                continue;
            }
            if prov == "antigravity" {
                let dst = stage.join("accounts").join(id);
                let _ = std::fs::create_dir_all(&dst);
                let _ = std::fs::write(dst.join(".provider"), prov);
                meta.push(json!({ "id": id, "provider": prov, "label": a["label"], "email": a["email"], "plan": a["plan"] }));
                continue;
            }
            let src = match (mode, prov) {
                ("system", "claude") => home.join(".claude"),
                ("system", "codex") => home.join(".codex"),
                _ => base.join("profiles").join(id),
            };
            let dst = stage.join("accounts").join(id);
            let _ = std::fs::create_dir_all(&dst);
            // conta "system" do Claude guarda .claude.json na home, não dentro de .claude
            if mode == "system" && prov == "claude" {
                let _ = std::fs::copy(home.join(".claude.json"), dst.join(".claude.json"));
            }
            if stage_account(&src, &dst, prov) || local_cred_files(base, a).is_some() {
                let _ = std::fs::write(dst.join(".provider"), prov);
                meta.push(json!({ "id": id, "provider": prov, "label": a["label"], "email": a["email"], "plan": a["plan"] }));
            } else {
                let _ = std::fs::remove_dir_all(&dst);
            }
        }
        let _ = std::fs::write(stage.join("accounts.json"), serde_json::to_string_pretty(&meta).unwrap_or_default());
        summary.push(format!("{} assinatura(s)", meta.len()));
    }
    if c.sync_connections {
        emit_log(emit, "sync", "Preparando conexões…");
        let (conns, env) = super::mcp::export_plain_connections(base);
        let n = conns.as_object().map(|o| o.len()).unwrap_or(0);
        let _ = std::fs::write(stage.join("connections.json"), serde_json::to_string_pretty(&conns).unwrap_or_default());
        let _ = std::fs::write(stage.join("avora_env.json"), serde_json::to_string_pretty(&env).unwrap_or_default());
        summary.push(format!("{n} conexão(ões)"));
    }
    let location = super::instructions::load(base).location;
    let _ = std::fs::write(stage.join("hub.json"), json!({ "syncedAt": now(), "from": "solas-desktop", "location": location }).to_string());

    let st = Command::new("tar")
        .arg("-czf").arg(&tarball).arg("-C").arg(&stage).arg(".")
        .creation_flags(CREATE_NO_WINDOW)
        .status();
    if !matches!(st, Ok(s) if s.success()) {
        cleanup();
        return Err("falha ao empacotar credenciais".into());
    }
    let data = std::fs::read(&tarball).map_err(|e| e.to_string());
    cleanup(); // segredos em texto puro nunca ficam no disco local
    let data = data?;
    emit_log(emit, "sync", "Enviando credenciais (criptografado via SSH)…");
    let remote = format!(
        "umask 077; mkdir -p ~/.solas-hub && chmod 700 ~/.solas-hub && {}tar -xzf - -C ~/.solas-hub && chmod -R go-rwx ~/.solas-hub && echo ok",
        ""
    );
    ssh_run(base, &c, &remote, &data)?;
    if c.sync_accounts {
        let _ = ssh_run(base, &c, "node ~/.solas-hub/hub.js prune", b"");
        emit_log(emit, "sync", "Reconciliando logins das assinaturas…");
        reconcile_creds(base)?;
    }
    SCHED_DIRTY.store(true, Ordering::SeqCst);
    let _ = push_schedules(base);
    c = load(base);
    c.synced_at = now();
    save(base, &c);
    emit_log(emit, "sync", &format!("Credenciais enviadas: {}", summary.join(" · ")));
    Ok(())
}

fn remove(base: &Path, emit: &Emit, wipe: bool) -> Result<(), String> {
    let c = load(base);
    if wipe && c.connected {
        emit_log(emit, "remove", "Apagando credenciais do servidor…");
        ssh_run(base, &c, "rm -rf ~/.solas-hub/accounts ~/.solas-hub/connections.json ~/.solas-hub/avora_env.json && echo ok", b"")?;
    }
    let fresh = ServerCfg { key_mode: c.key_mode, key_path: c.key_path, sync_accounts: true, sync_connections: true, port: 22, ..Default::default() };
    save(base, &fresh);
    emit_log(emit, "remove", "Servidor removido do Solas");
    Ok(())
}


/* ───────────────────────── credenciais: reconciliação "mais nova vence" ───────────────────────── */

#[repr(C)]
struct CredW {
    flags: u32,
    cred_type: u32,
    target_name: *mut u16,
    comment: *mut u16,
    last_written: [u32; 2],
    blob_size: u32,
    blob: *mut u8,
    persist: u32,
    attribute_count: u32,
    attributes: *mut std::ffi::c_void,
    target_alias: *mut u16,
    user_name: *mut u16,
}

#[link(name = "advapi32")]
extern "system" {
    fn CredReadW(target: *const u16, cred_type: u32, flags: u32, out: *mut *mut CredW) -> i32;
    fn CredWriteW(cred: *const CredW, flags: u32) -> i32;
    fn CredFree(buf: *mut std::ffi::c_void);
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Blob JSON do token OAuth do `agy` no Cofre de Credenciais do Windows (`gemini:antigravity`).
fn agy_blob_read() -> Option<Vec<u8>> {
    let t = wide("gemini:antigravity");
    let mut p: *mut CredW = std::ptr::null_mut();
    // SAFETY: CredReadW aloca `p`, liberado com CredFree.
    unsafe {
        if CredReadW(t.as_ptr(), 1, 0, &mut p) == 0 || p.is_null() {
            return None;
        }
        let c = &*p;
        let v = if c.blob.is_null() { Vec::new() } else { std::slice::from_raw_parts(c.blob, c.blob_size as usize).to_vec() };
        CredFree(p as *mut std::ffi::c_void);
        Some(v).filter(|v| !v.is_empty())
    }
}

fn agy_blob_write(data: &[u8]) -> bool {
    let mut t = wide("gemini:antigravity");
    let mut u = wide("antigravity");
    let mut blob = data.to_vec();
    let c = CredW {
        flags: 0,
        cred_type: 1,
        target_name: t.as_mut_ptr(),
        comment: std::ptr::null_mut(),
        last_written: [0, 0],
        blob_size: blob.len() as u32,
        blob: blob.as_mut_ptr(),
        persist: 2, // CRED_PERSIST_LOCAL_MACHINE
        attribute_count: 0,
        attributes: std::ptr::null_mut(),
        target_alias: std::ptr::null_mut(),
        user_name: u.as_mut_ptr(),
    };
    // SAFETY: todos os ponteiros vivem até o fim da chamada.
    unsafe { CredWriteW(&c, 0) != 0 }
}

fn profile_dir(base: &Path, a: &Value) -> PathBuf {
    let home = PathBuf::from(std::env::var("USERPROFILE").unwrap_or_default());
    match (a["mode"].as_str().unwrap_or(""), a["provider"].as_str().unwrap_or("")) {
        ("system", "claude") => home.join(".claude"),
        ("system", "codex") => home.join(".codex"),
        _ => base.join("profiles").join(a["id"].as_str().unwrap_or("_")),
    }
}

/// Arquivos de credencial locais de uma conta: nome → bytes.
fn local_cred_files(base: &Path, a: &Value) -> Option<Vec<(String, Vec<u8>)>> {
    let prov = a["provider"].as_str().unwrap_or("");
    let files: Vec<(String, Vec<u8>)> = match prov {
        "claude" => std::fs::read(profile_dir(base, a).join(".credentials.json")).ok().map(|b| vec![(".credentials.json".into(), b)])?,
        "codex" => std::fs::read(profile_dir(base, a).join("auth.json")).ok().map(|b| vec![("auth.json".into(), b)])?,
        "antigravity" => agy_blob_read().map(|b| vec![("token.json".into(), b)])?,
        _ => return None,
    };
    Some(files)
}

fn accounts(base: &Path) -> Vec<Value> {
    std::fs::read_to_string(base.join("accounts.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

/// Envia ao Hub as credenciais locais; o Hub grava as que forem mais novas e devolve as dele que forem
/// mais novas, que gravamos aqui. Assim os dois lados convergem para o mesmo refresh token.
pub fn reconcile_creds(base: &Path) -> Result<usize, String> {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD;
    let c = load(base);
    if !c.connected || !c.sync_accounts {
        return Ok(0);
    }
    let accs = accounts(base);
    let mut payload = serde_json::Map::new();
    for a in &accs {
        let (Some(id), Some(prov)) = (a["id"].as_str(), a["provider"].as_str()) else { continue };
        let files = local_cred_files(base, a).unwrap_or_default();
        let fm: serde_json::Map<String, Value> = files.into_iter().map(|(n, b)| (n, Value::String(b64.encode(b)))).collect();
        payload.insert(id.to_string(), json!({ "provider": prov, "files": fm }));
    }
    let out = ssh_run(base, &c, "node ~/.solas-hub/hub.js creds-sync", json!({ "accounts": payload }).to_string().as_bytes())?;
    let reply: Value = serde_json::from_str(out.trim()).map_err(|_| "resposta inválida do Hub (creds-sync)".to_string())?;
    let mut pulled = 0;
    if let Some(m) = reply["accounts"].as_object() {
        for (id, r) in m {
            let Some(a) = accs.iter().find(|a| a["id"].as_str() == Some(id)) else { continue };
            for (name, v) in r["files"].as_object().into_iter().flatten() {
                let Ok(bytes) = b64.decode(v.as_str().unwrap_or("")) else { continue };
                let ok = if name == "token.json" {
                    agy_blob_write(&bytes)
                } else {
                    let dst = profile_dir(base, a).join(name);
                    let tmp = dst.with_extension("solas-tmp");
                    std::fs::write(&tmp, &bytes).is_ok() && std::fs::rename(&tmp, &dst).is_ok()
                };
                if ok {
                    pulled += 1;
                }
            }
        }
    }
    let mut c = load(base);
    c.cred_sync_at = now();
    save(base, &c);
    Ok(pulled)
}

/* ───────────────────────── agendados, tarefas e execuções ───────────────────────── */

/// Rotina de agente roda no PC enquanto ele está ligado (tem arquivos e navegador); sem ele, o Hub assume.
pub fn runs_on_pc(t: &super::scheduler::ScheduledTask) -> bool {
    !t.agent_id.is_empty()
}

fn push_schedules(base: &Path) -> Result<(), String> {
    let c = load(base);
    if !c.connected {
        return Ok(());
    }
    // As instruções daqui contam com o porteiro de aprovações do Hub desta versão: espera ele se atualizar.
    if c.hub_status["version"].as_str() != Some(hub_version()) {
        return Ok(());
    }
    let accs = accounts(base);
    let default_acc = accs.iter().find(|a| matches!(a["provider"].as_str(), Some("claude" | "codex" | "antigravity")))
        .and_then(|a| a["id"].as_str()).unwrap_or("").to_string();
    let team = super::agents::load_agents(base);
    let projects: Vec<super::AiProject> = std::fs::read_to_string(base.join("projects.json")).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    SCHED_DIRTY.store(false, Ordering::SeqCst);
    let list: Vec<Value> = if c.run_schedules {
        let missions = super::missions::for_hub(base);
        super::scheduler::load_schedules(base).iter().filter(|t| t.schedule.kind != "event").map(|t| (t.clone(), None)).chain(missions.into_iter().map(|(t, at)| (t, Some(at)))).filter_map(|(t, mission)| {
            let mut t = t;
            t.runs.clear();
            let mut extra = None;
            if !t.agent_id.is_empty() {
                let ag = team.iter().find(|a| a.id == t.agent_id)?;
                super::autonomy::adopt(&mut t, ag, &[]);
                t.prompt = format!("{}{}", super::autonomy::RUN_RULES, t.prompt);
                // O servidor não tem o cérebro: leva daqui o que a tarefa precisa lembrar.
                let known = super::brain::for_task(base, &ag.id, &t.prompt);
                extra = Some((json!({ "id": ag.id, "name": ag.name }), format!("{}\n\n{known}", hub_prompt(base, ag, &team, &projects)).trim_end().to_string()));
            }
            if t.account_id.is_empty() { t.account_id = default_acc.clone(); }
            let mut v = serde_json::to_value(&t).ok()?;
            if let Some((agent, sys)) = extra { v["agent"] = agent; v["sys"] = json!(sys); }
            if let Some(at) = mission { v["missionAt"] = json!(at); }
            Some(v)
        }).collect()
    } else {
        Vec::new()
    };
    let pools: serde_json::Map<String, Value> = accs.iter().filter_map(|a| Some((a["id"].as_str()?.to_string(), a["poolId"].clone()))).collect();
    let payload = json!({ "tzOffset": super::scheduler::local_utc_offset_secs(), "schedules": list, "pushedAt": now(), "trust": super::guard::export(base), "pools": pools });
    if let Err(e) = ssh_run(base, &c, "node ~/.solas-hub/hub.js put-schedules", payload.to_string().as_bytes()) {
        SCHED_DIRTY.store(true, Ordering::SeqCst);
        return Err(e);
    }
    Ok(())
}

fn hub_prompt(base: &Path, ag: &super::agents::AiAgent, team: &[super::agents::AiAgent], projects: &[super::AiProject]) -> String {
    let mut sys = super::agents::build_agent_system_prompt(base, ag, team, projects);
    sys.push_str(HUB_AGENT);
    sys
}

/// Entrega o Radar ao servidor: vigias, o que já foi visto e quem acordar. Só envia o que mudou.
fn push_radar(base: &Path) -> Result<(), String> {
    static LAST: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
    let c = load(base);
    if !c.connected || !c.sync_connections || c.hub_status["version"].as_str() != Some(hub_version()) {
        return Ok(());
    }
    let mut v = if c.run_schedules { super::radar::export(base) } else { json!({ "watches": [] }) };
    let team = super::agents::load_agents(base);
    let projects: Vec<super::AiProject> = std::fs::read_to_string(base.join("projects.json")).ok()
        .and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let agents: serde_json::Map<String, Value> = super::radar::watchers(base).iter().filter_map(|id| team.iter().find(|a| a.id == *id)).map(|ag| (ag.id.clone(), json!({
        "name": ag.name, "role": ag.role, "accountId": ag.account_id, "model": ag.model, "effort": ag.effort, "permMode": ag.perm_mode,
        "sys": hub_prompt(base, ag, &team, &projects),
    }))).collect();
    v["agents"] = json!(agents);
    v["runRules"] = json!(super::autonomy::RUN_RULES);
    v["light"] = super::oneshot::ranked(&super::AiClient::load_accounts(base)).iter().map(|(a, m)| json!({
        "accountId": a.id, "provider": a.provider, "model": if a.provider == "antigravity" { super::oneshot::agy_id(a, m) } else { m.clone() } })).collect();
    let body = v.to_string();
    let Ok(mut last) = LAST.lock() else { return Ok(()) };
    if *last == body { return Ok(()); }
    ssh_run(base, &c, "umask 077; node ~/.solas-hub/hub.js put-radar", body.as_bytes())?;
    *last = body;
    Ok(())
}

/// O PC desligou e o agente está rodando no servidor: o que muda para ele.
const HUB_AGENT: &str = "\n\n## Agora: rodando no servidor do usuário\nO PC dele pode estar desligado. Você não tem os arquivos, pastas nem o navegador do PC, e os caminhos do Windows acima não existem aqui. Ferramentas do Solas que funcionam: `solas_tools`, `solas_call` (os mesmos apps conectados, com a mesma aprovação por cartão), `agent_memory_save` e, numa sessão de missão, `agent_mission_manage` (plan, progress, finish, block). As demais citadas acima, não. Se a tarefa depender do PC, diga isso em uma frase.\n";

/// Reserva um horário de rotina de agente, para PC e servidor nunca rodarem o mesmo. Sem resposta, roda aqui.
pub fn claim(base: &Path, id: &str, due: u64) -> bool {
    let c = load(base);
    if !c.connected || !id.chars().all(|x| x.is_ascii_alphanumeric() || x == '_') {
        return true;
    }
    ssh_run(base, &c, &format!("node ~/.solas-hub/hub.js claim {id} {due}"), b"").ok()
        .and_then(|o| serde_json::from_str::<Value>(o.trim()).ok())
        .and_then(|v| v["ok"].as_bool()).unwrap_or(true)
}

/// Reenvia as conexões quando mudam no PC: ninguém precisa reconectar nada no servidor.
fn push_connections(base: &Path) -> Result<(), String> {
    let c = load(base);
    if !c.connected || !c.sync_connections {
        return Ok(());
    }
    let (conns, env) = super::mcp::export_plain_connections(base);
    ssh_run(base, &c, "umask 077; node ~/.solas-hub/hub.js put-conns", json!({ "connections": conns, "env": env }).to_string().as_bytes()).map(|_| ())
}

fn linux_bridge(c: &ServerCfg) -> Option<PathBuf> {
    let arch = match c.info["arch"].as_str()? { "aarch64" | "arm64" => "arm64", "x86_64" => "amd64", _ => return None };
    let p = std::env::current_exe().ok()?.with_file_name(format!("avora-bridge-linux-{arch}"));
    p.is_file().then_some(p)
}

/// Mantém o Hub na versão deste Solas (daemon e conectores nativos). Espera terminar o que estiver rodando.
fn upgrade(base: &Path) -> Result<bool, String> {
    let c = load(base);
    let want = hub_version();
    let st = &c.hub_status;
    if !c.connected || st["alive"].as_bool() != Some(true) || st["running"].as_array().is_some_and(|r| !r.is_empty()) || st["queued"].as_u64().unwrap_or(0) > 0 {
        return Ok(false);
    }
    let bin = linux_bridge(&c);
    let stamp = bin.as_ref().and_then(|p| std::fs::metadata(p).ok()).map(|m| format!("{}-{}", want, m.len())).unwrap_or_else(|| want.to_string());
    if c.hub["stamp"] == stamp.as_str() && st["version"] == want {
        return Ok(false);
    }
    if let Some(p) = bin {
        let data = std::fs::read(p).map_err(|e| e.to_string())?;
        ssh_run(base, &c, "umask 077; mkdir -p ~/.solas-hub/bin && cat > ~/.solas-hub/bin/avora-bridge.new && chmod 700 ~/.solas-hub/bin/avora-bridge.new && mv ~/.solas-hub/bin/avora-bridge.new ~/.solas-hub/bin/avora-bridge", &data)?;
    }
    ssh_run(base, &c, "umask 077; cat > ~/.solas-hub/hub.js.new && mv ~/.solas-hub/hub.js.new ~/.solas-hub/hub.js", HUB_JS.as_bytes())?;
    ssh_run(base, &c, "bash -s", SERVICE.as_bytes())?;
    let mut c = load(base);
    if !c.hub.is_object() { c.hub = json!({}); }
    c.hub["stamp"] = json!(stamp);
    save(base, &c);
    push_connections(base)?;
    SCHED_DIRTY.store(true, Ordering::SeqCst);
    Ok(true)
}

/// Status do daemon + execuções novas (desde a última coleta).
fn pull(base: &Path) -> Result<Vec<Value>, String> {
    let c = load(base);
    if !c.connected {
        return Ok(Vec::new());
    }
    let cmd = format!("node ~/.solas-hub/hub.js status pc; echo; node ~/.solas-hub/hub.js runs {}; echo; node ~/.solas-hub/hub.js out", c.runs_since);
    let out = ssh_run(base, &c, &cmd, b"")?;
    let mut lines = out.lines().filter(|l| !l.trim().is_empty());
    let status: Value = lines.next().and_then(|l| serde_json::from_str(l).ok()).unwrap_or(Value::Null);
    let runs: Vec<Value> = lines.next().and_then(|l| serde_json::from_str(l).ok()).unwrap_or_default();
    // Cartões e novidades primeiro: as conversas das execuções, logo abaixo, apontam para eles.
    let extra: Value = lines.next().and_then(|l| serde_json::from_str(l).ok()).unwrap_or(Value::Null);
    let cards = extra["approvals"].as_array().cloned().unwrap_or_default();
    super::guard::import(base, &cards);
    super::radar::merge(base, &extra["radar"]);
    if !cards.is_empty() || extra["radar"].is_object() {
        // Só depois de gravar aqui o servidor pode esquecer.
        let ids: Vec<&Value> = cards.iter().map(|a| &a["id"]).collect();
        let _ = ssh_run(base, &c, "node ~/.solas-hub/hub.js ack", json!({ "approvals": ids, "radar": extra["radar"]["stamp"] }).to_string().as_bytes());
    }
    let mut c = load(base);
    c.hub_status = status;
    if let Some(mx) = runs.iter().filter_map(|r| r["finishedAt"].as_u64()).max() {
        c.runs_since = c.runs_since.max(mx);
    }
    save(base, &c);
    Ok(runs)
}

pub type OnRuns = Arc<dyn Fn(Vec<Value>) + Send + Sync>;

/// Ciclo em segundo plano: reenvia agendados alterados, coleta execuções e reconcilia logins.
pub fn start_background(base: PathBuf, emit: Emit, on_runs: OnRuns) {
    std::thread::Builder::new().name("solas-hub-sync".into()).spawn(move || {
        let mut n: u64 = 0;
        let mut conns_seen = None;
        SINCE.get_or_init(std::time::Instant::now);
        loop {
            std::thread::sleep(std::time::Duration::from_secs(20));
            n += 1;
            let c = load(&base);
            if !c.connected || BUSY.load(Ordering::SeqCst) {
                continue;
            }
            if SCHED_DIRTY.load(Ordering::SeqCst) {
                let _ = push_schedules(&base);
            }
            if n % 3 == 0 {
                if let Ok(runs) = pull(&base) {
                    if !runs.is_empty() {
                        on_runs(runs);
                    }
                    if !BUSY.load(Ordering::SeqCst) { let _ = upgrade(&base); }
                    emit_state(&emit, &base);
                    // Só depois de receber o que o servidor viu, para não apagar a memória dele.
                    let _ = push_radar(&base);
                }
                SYNCED.store(true, Ordering::SeqCst);
            }
            if n % 9 == 0 {
                let _ = reconcile_creds(&base);
            }
            // Conexões e memória dos agentes: a cada 15 min, e só o que mudou nas conexões.
            if n % 45 == 0 {
                let m = std::fs::metadata(base.join("connections.json")).and_then(|m| m.modified()).ok();
                if m != conns_seen && push_connections(&base).is_ok() { conns_seen = m; }
                SCHED_DIRTY.store(true, Ordering::SeqCst);
            }
        }
    }).ok();
}

/// Ops da página Servidor ligadas ao Hub em execução (agendados, tarefas, atualizar).
pub fn handle_hub(op: &str, v: &Value, base: &Path, emit: &Emit, on_runs: OnRuns) -> bool {
    match op {
        "serverRunSchedules" => {
            let mut c = load(base);
            c.run_schedules = v["on"].as_bool().unwrap_or(false);
            save(base, &c);
            SCHED_DIRTY.store(true, Ordering::SeqCst);
            emit_state(emit, base);
            let base = base.to_path_buf();
            std::thread::spawn(move || { let _ = push_schedules(&base); });
        }
        "serverRefresh" => {
            let (base, emit) = (base.to_path_buf(), emit.clone());
            std::thread::spawn(move || {
                match pull(&base) {
                    Ok(runs) => { if !runs.is_empty() { on_runs(runs); } }
                    Err(e) => emit_log(&emit, "error", &e),
                }
                emit_state(&emit, &base);
            });
        }
        "serverSubmit" => {
            let c = load(base);
            let job = json!({
                "kind": "job",
                "name": v["name"].as_str().filter(|s| !s.trim().is_empty()).unwrap_or("Tarefa no servidor"),
                "prompt": v["prompt"].as_str().unwrap_or(""),
                "accountId": v["accountId"].as_str().unwrap_or(""),
                "model": v["model"].as_str().unwrap_or(""),
                "effort": v["effort"].as_str().unwrap_or(""),
                "permMode": "agent",
            });
            let (base, emit) = (base.to_path_buf(), emit.clone());
            std::thread::spawn(move || {
                // garante que o Hub tenha o login mais novo antes de rodar
                let _ = reconcile_creds(&base);
                match ssh_run(&base, &c, "node ~/.solas-hub/hub.js submit", job.to_string().as_bytes()) {
                    Ok(_) => emit_log(&emit, "job", "Tarefa enviada ao servidor — o resultado aparece nas conversas quando terminar"),
                    Err(e) => emit_log(&emit, "error", &e),
                }
                if let Ok(runs) = pull(&base) { if !runs.is_empty() { on_runs(runs); } }
                emit_state(&emit, &base);
            });
        }
        _ => return false,
    }
    true
}


/* ───────────────────────── ferramenta MCP `solas_server` (agentes e conversas) ───────────────────────── */

pub fn mcp_tools() -> Vec<Value> {
    vec![json!({
        "name": "solas_server",
        "title": "Solas AI Hub server (VPS)",
        "description": "Configure and operate the user's own server/VPS that runs the Solas AI Hub 24/7 (agents and schedules keep running with the PC off). Actions: `status` (config, connection, hub status, Solas SSH public key, recent operation log — generates the key if missing); `configure` (host, port, user, name, key_mode 'solas'|'custom', key_path); `test` (SSH probe); `connect` (probe + install Node/Claude Code/Codex/Antigravity + systemd service + send subscriptions/connections; runs in background, poll `status`); `sync` (resend credentials, background); `submit` (queue an autonomous task on the hub: prompt, account_id, name); `run_schedules` (on: run Solas schedules on the hub instead of the PC); `remove` (wipe: also delete credentials on the server). Setup flow for a new VPS: `status` to get `pubKey` → install it in the server's ~/.ssh/authorized_keys (e.g. via the VPS provider's connector/API, like Hostinger's attach-public-key, or ask the user to run `authorizeCommand` once in the provider console) → `configure` → `test` → `connect` → poll `status` until done. Confirm with the user before paid actions (buying a VPS) and before `remove`.",
        "annotations": { "readOnlyHint": false, "destructiveHint": false },
        "inputSchema": {
            "type": "object",
            "properties": {
                "action": { "type": "string", "enum": ["status", "configure", "test", "connect", "sync", "submit", "run_schedules", "remove"] },
                "host": { "type": "string", "description": "IP or domain (configure)" },
                "port": { "type": "integer", "description": "SSH port, default 22 (configure)" },
                "user": { "type": "string", "description": "SSH user, default root (configure)" },
                "name": { "type": "string", "description": "Friendly name (configure) or task name (submit)" },
                "key_mode": { "type": "string", "enum": ["solas", "custom"] },
                "key_path": { "type": "string", "description": "Private key path when key_mode=custom" },
                "prompt": { "type": "string", "description": "Task for the agent on the hub (submit)" },
                "account_id": { "type": "string", "description": "Subscription account id (submit); omit for the first available" },
                "on": { "type": "boolean", "description": "run_schedules toggle" },
                "wipe": { "type": "boolean", "description": "remove: also delete credentials on the server" }
            },
            "required": ["action"]
        }
    })]
}

fn file_emit() -> Emit {
    Arc::new(|_v: Value| {})
}

fn status_json(base: &Path) -> Value {
    let k = solas_key(base);
    if !k.is_file() {
        let _ = std::fs::create_dir_all(dir(base));
        let _ = Command::new("ssh-keygen").args(["-t", "ed25519", "-q", "-N", "", "-C", "solas-hub", "-f"]).arg(&k)
            .creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null()).output();
    }
    let c = load(base);
    let pk = pub_key(base);
    let log: Value = std::fs::read_to_string(dir(base).join("oplog.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(json!([]));
    let busy = BUSY.load(Ordering::SeqCst) || dir(base).join("busy.lock").is_file();
    json!({
        "configured": !c.host.is_empty(), "connected": c.connected, "busy": busy,
        "name": c.name, "host": c.host, "port": c.port, "user": c.user, "keyMode": c.key_mode,
        "pubKey": pk,
        "authorizeCommand": if pk.is_empty() { String::new() } else { format!("mkdir -p ~/.ssh && echo '{pk}' >> ~/.ssh/authorized_keys && chmod 700 ~/.ssh && chmod 600 ~/.ssh/authorized_keys") },
        "server": c.info, "hub": c.hub_status, "runSchedules": c.run_schedules,
        "installedAt": c.installed_at, "syncedAt": c.synced_at, "credSyncAt": c.cred_sync_at,
        "lastError": c.last_error, "recentLog": log,
        "accounts": accounts(base).iter().map(|a| json!({ "id": a["id"], "provider": a["provider"], "label": a["label"] })).collect::<Vec<_>>(),
    })
}

/// Ops longas no processo do agente: marca busy em disco para a UI e o próprio agente verem.
fn spawn_tracked(base: &Path, f: impl FnOnce(&Path, &Emit) -> Result<(), String> + Send + 'static) -> Result<(), String> {
    let lock = dir(base).join("busy.lock");
    if BUSY.swap(true, Ordering::SeqCst) || lock.is_file() && std::fs::metadata(&lock).ok().and_then(|m| m.modified().ok()).and_then(|t| t.elapsed().ok()).map(|e| e.as_secs() < 1800).unwrap_or(false) {
        BUSY.store(false, Ordering::SeqCst);
        return Err("Já existe uma operação do servidor em andamento — acompanhe com action=status.".into());
    }
    let _ = std::fs::write(&lock, now().to_string());
    let base = base.to_path_buf();
    std::thread::spawn(move || {
        let emit = file_emit();
        let r = f(&base, &emit);
        let mut c = load(&base);
        match r {
            Ok(()) => { c.last_error.clear(); emit_log(&emit, "done", "Operação concluída"); }
            Err(e) => { emit_log(&emit, "error", &e); c.last_error = e; }
        }
        save(&base, &c);
        let _ = std::fs::remove_file(dir(&base).join("busy.lock"));
        BUSY.store(false, Ordering::SeqCst);
    });
    Ok(())
}

pub fn handle_mcp_tool(base: &Path, tool: &str, a: &Value) -> Option<(String, bool)> {
    if tool != "solas_server" && !tool.ends_with("__solas_server") {
        return None;
    }
    if let Ok(mut g) = LOG_BASE.lock() {
        *g = Some(base.to_path_buf());
    }
    let pretty = |v: Value| serde_json::to_string_pretty(&v).unwrap_or_default();
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
    let res: Result<String, String> = match a["action"].as_str().unwrap_or("status") {
        "status" => Ok(pretty(status_json(base))),
        "configure" => {
            let mut c = load(base);
            let host = s("host");
            if !host.is_empty() && host != c.host { c.connected = false; c.info = Value::Null; c.hub = Value::Null; c.host = host; }
            if !s("user").is_empty() { c.user = s("user"); }
            if c.user.is_empty() { c.user = "root".into(); }
            if let Some(p) = a["port"].as_u64().filter(|p| *p > 0 && *p < 65536) { c.port = p as u16; }
            if !s("name").is_empty() { c.name = s("name"); }
            match s("key_mode").as_str() { "custom" => c.key_mode = "custom".into(), "solas" => c.key_mode = "solas".into(), _ => {} }
            if !s("key_path").is_empty() { c.key_path = s("key_path"); }
            save(base, &c);
            Ok(pretty(status_json(base)))
        }
        "test" => probe(base, &file_emit()).map(|c| pretty(json!({ "ok": true, "server": c.info }))),
        "connect" => spawn_tracked(base, |b, e| connect(b, e)).map(|_| "Instalação do Solas AI Hub iniciada em segundo plano (pode levar alguns minutos). Acompanhe com action=status (busy/recentLog/connected).".into()),
        "sync" => spawn_tracked(base, |b, e| sync(b, e)).map(|_| "Envio de credenciais iniciado. Acompanhe com action=status.".into()),
        "run_schedules" => {
            let mut c = load(base);
            c.run_schedules = a["on"].as_bool().unwrap_or(true);
            save(base, &c);
            SCHED_DIRTY.store(true, Ordering::SeqCst);
            push_schedules(base).map(|_| format!("Agendados {} no servidor.", if c.run_schedules { "passam a rodar" } else { "deixam de rodar" }))
        }
        "submit" => {
            let c = load(base);
            if !c.connected {
                Err("Servidor não conectado — use action=connect primeiro.".into())
            } else if s("prompt").is_empty() {
                Err("Informe `prompt`.".into())
            } else {
                let acc = if s("account_id").is_empty() {
                    accounts(base).iter().find(|x| matches!(x["provider"].as_str(), Some("claude" | "codex" | "antigravity"))).and_then(|x| x["id"].as_str()).unwrap_or("").to_string()
                } else { s("account_id") };
                let name = if s("name").is_empty() { s("prompt").chars().take(48).collect() } else { s("name") };
                let job = json!({ "kind": "job", "name": name, "prompt": s("prompt"), "accountId": acc, "permMode": "agent" });
                let _ = reconcile_creds(base);
                ssh_run(base, &c, "node ~/.solas-hub/hub.js submit", job.to_string().as_bytes())
                    .map(|o| format!("Tarefa enfileirada no Hub: {} — o resultado chega ao Solas como conversa 🖥.", o.trim()))
            }
        }
        "remove" => remove(base, &file_emit(), a["wipe"].as_bool().unwrap_or(false)).map(|_| "Servidor removido do Solas.".into()),
        other => Err(format!("Ação desconhecida: {other}")),
    };
    Some(match res { Ok(t) => (t, false), Err(e) => (e, true) })
}

//! Adaptador stdio para turn/steer. Inicializa sem enviar o prompt. Até o
//! thread/start ou resume podemos voltar ao exec, nunca após enviar turn/start.
use super::*;
use std::process::ChildStdin;
use std::sync::mpsc;

pub(super) struct Session {
    input: Arc<Mutex<ChildStdin>>,
    events: mpsc::Receiver<Value>,
    thread: String,
    turn: String,
    text: HashMap<String, String>,
    phases: HashMap<String, Value>,
    usage: Value,
}

fn rpc(input: &mut ChildStdin, request: Value) -> Option<()> {
    writeln!(input, "{request}").ok()
}

fn response(rx: &mpsc::Receiver<Value>, id: i32) -> Option<Value> {
    let until = std::time::Instant::now() + Duration::from_secs(18);
    loop {
        let mut v = rx
            .recv_timeout(until.saturating_duration_since(std::time::Instant::now()))
            .ok()?;
        if v["id"] == id {
            return v.get_mut("result").map(Value::take);
        }
        if v["method"].is_string() && !v["id"].is_null() {
            return None;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn start(
    bin: &Path,
    profile: &Path,
    cwd: &str,
    perm: &str,
    model: &str,
    resume: Option<&str>,
    dev: &str,
    mcp: &mcp::McpManager,
    agent: Option<&str>,
    cid: &str,
    channel: &str,
    effort: Option<&str>,
    compact: Option<&str>,
) -> Option<(Child, Session)> {
    let mut cmd = build_cli_cmd(bin);
    cmd.args([
        "app-server",
        "--stdio",
        "-c",
        "mcp_servers={}",
        "-c",
        "project_doc_fallback_filenames=[\"CLAUDE.md\"]",
    ]);
    for cfg in [effort, compact].into_iter().flatten() {
        cmd.args(["-c", cfg]);
    }
    mcp.apply_codex_mcp_args_for(&mut cmd, agent, Some(cid), Some(channel));
    if Path::new(cwd).is_dir() {
        cmd.current_dir(cwd);
    }
    let mut child = cmd
        .env("CODEX_HOME", profile)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut init = || -> Option<Session> {
        let output = child.stdout.take()?;
        let mut stdin = child.stdin.take()?;
        let (tx, rx) = mpsc::sync_channel(128);
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if let Ok(v) = serde_json::from_str::<Value>(&line) {
                    if tx.send(v).is_err() {
                        break;
                    }
                }
            }
        });
        rpc(
            &mut stdin,
            json!({"id":1,"method":"initialize","params":{"clientInfo":{"name":"solas","title":"Solas","version":env!("CARGO_PKG_VERSION")}}}),
        )?;
        response(&rx, 1)?;
        rpc(&mut stdin, json!({"method":"initialized","params":{}}))?;
        let mut params = json!({"model":model,"approvalPolicy":"never","developerInstructions":dev,
            "sandbox":if perm=="readonly" {"read-only"} else {"danger-full-access"}});
        if Path::new(cwd).is_dir() {
            params["cwd"] = json!(cwd);
        }
        let method = if let Some(sid) = resume.filter(|s| !s.is_empty()) {
            params["threadId"] = json!(sid);
            "thread/resume"
        } else {
            "thread/start"
        };
        rpc(&mut stdin, json!({"id":2,"method":method,"params":params}))?;
        let res = response(&rx, 2)?;
        let thread = res["thread"]["id"].as_str()?.to_string();
        Some(Session {
            input: Arc::new(Mutex::new(stdin)),
            events: rx,
            thread,
            turn: String::new(),
            text: HashMap::new(),
            phases: HashMap::new(),
            usage: Value::Null,
        })
    };
    match init() {
        Some(session) => Some((child, session)),
        None => {
            let _ = child.kill();
            let _ = child.wait();
            None
        }
    }
}

impl Session {
    pub fn send(&self, prompt: &str, images: &[String]) -> bool {
        let mut input = vec![json!({"type":"text","text":prompt,"text_elements":[]})];
        input.extend(images.iter().map(|p| json!({"type":"localImage","path":p})));
        self.input.lock().is_ok_and(|mut stdin| {
            rpc(
                &mut stdin,
                json!({"id":3,"method":"turn/start",
            "params":{"threadId":self.thread,"input":input}}),
            )
            .is_some()
        })
    }

    pub fn next(
        &mut self,
        state: &Arc<Mutex<InnerState>>,
        base: &Path,
        emit: &EventCallback,
        cid: &str,
        mid: &str,
    ) -> Value {
        while let Ok(mut v) = self.events.recv() {
            if let Some(id) = v["id"].as_str().filter(|s| s.starts_with("queued_")) {
                let ok = v["result"]["turnId"] == self.turn && v["error"].is_null();
                turns::ack(state, base, emit, cid, mid, id, ok);
                continue;
            }
            let method = v["method"].as_str().unwrap_or("").to_owned();
            if !method.is_empty() && !v["id"].is_null() {
                // Sem aprovações implícitas para solicitações inesperadas do servidor.
                if let Ok(mut stdin) = self.input.lock() {
                    let _ = rpc(
                        &mut stdin,
                        json!({"id":v["id"],"error":{"code":-32601,"message":"Use solas_ask for user decisions."}}),
                    );
                }
                continue;
            }
            let p = v["params"].take();
            if p["threadId"].is_string() && p["threadId"] != self.thread {
                continue;
            }
            if v["id"] == 3 && !v["error"].is_null() {
                return json!({"type":"turn.failed","error":v["error"]});
            }
            if v["id"] == 3 || method == "turn/started" {
                if self.turn.is_empty() {
                    if let Some(tid) = v["result"]["turn"]["id"]
                        .as_str()
                        .or_else(|| p["turn"]["id"].as_str())
                    {
                        self.turn = tid.into();
                        turns::register(
                            state,
                            base,
                            emit,
                            cid,
                            turns::Live {
                                msg: mid.into(),
                                input: self.input.clone(),
                                codex: Some((self.thread.clone(), self.turn.clone())),
                            },
                        );
                        return json!({"type":"thread.started","thread_id":self.thread});
                    }
                }
                continue;
            }
            match method.as_str() {
                "item/started" | "item/completed" => {
                    let mut item = p["item"].clone();
                    let id = item["id"].as_str().unwrap_or_default().to_owned();
                    if method == "item/started" && item["type"] == "agentMessage" {
                        self.phases.insert(id, item["phase"].clone());
                        continue;
                    }
                    if method == "item/completed" {
                        self.text.remove(&id);
                        self.phases.remove(&id);
                    }
                    if normalize(&mut item) {
                        return json!({"type":if method=="item/started"{"item.started"}else{"item.completed"},"item":item});
                    }
                }
                "item/agentMessage/delta" | "item/reasoning/summaryTextDelta" => {
                    let id = p["itemId"].as_str().unwrap_or_default();
                    let txt = self.text.entry(id.to_owned()).or_default();
                    txt.push_str(p["delta"].as_str().unwrap_or_default());
                    return json!({"type":"item.updated","item":{"id":id,"text":txt,"phase":self.phases.get(id),
                        "type":if method=="item/agentMessage/delta" {"agent_message"}else{"reasoning"}}});
                }
                "thread/tokenUsage/updated" => {
                    self.usage = p["tokenUsage"].clone();
                    return json!({"type":"turn.usage","usage":self.usage});
                }
                "turn/completed" => {
                    if p["turn"]["status"] != "completed" {
                        return json!({"type":"turn.failed","error":p["turn"]["error"]});
                    }
                    return json!({"type":"turn.completed","usage":{"input_tokens":self.usage["total"]["inputTokens"],
                        "output_tokens":self.usage["total"]["outputTokens"]}});
                }
                _ => {}
            }
        }
        json!({"type":"turn.failed","disconnected":true,"message":"O canal da conversa principal com o Codex foi encerrado antes da resposta final."})
    }
}

fn normalize(item: &mut Value) -> bool {
    let name = match item["type"].as_str().unwrap_or_default() {
        "agentMessage" => "agent_message",
        "reasoning" => {
            item["text"] = json!(item["summary"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n"));
            "reasoning"
        }
        "commandExecution" => {
            item["aggregated_output"] = item["aggregatedOutput"].take();
            item["exit_code"] = item["exitCode"].take();
            "command_execution"
        }
        "fileChange" => "file_change",
        "mcpToolCall" => "mcp_tool_call",
        "webSearch" => "web_search",
        "imageGeneration" => {
            item["revised_prompt"] = item["revisedPrompt"].take();
            "image_generation"
        }
        _ => return false,
    };
    item["type"] = json!(name);
    true
}

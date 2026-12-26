//! A chamada MCP fica aberta no processo do hub. Só a janela do Solas responde.
//! Uma chave aleatória por turno evita associar a pergunta a outro chat ou a uma
//! nova execução do mesmo chat. Nenhuma chave nem espera sobrevive ao processo.
use super::{new_id, truncate_str, AiClient, EventCallback, InnerState};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use crate::browser;

pub(super) const INSTRUCTIONS: &str = r#"

## Interactive questions
When a decision, missing detail or approval requires the user, you MUST call solas_ask alone and wait for its result. Use it instead of a question in prose, AskUserQuestion or request_user_input. The question supports chat Markdown, including ![caption](<absolute local path>) for images, audio, video and 3D files, plus solas-table, solas-3d and solas-date blocks. Include relevant previews directly in the question. Ask one specific question in the user's language, with 2–6 short, distinct options when useful. Omit options for free text. Solas adds Other automatically. Never assume approval on error, cancellation or silence. Do not start dependent work in parallel. Skip questions you can resolve yourself.
"#;

pub(super) const ENV: &str = "SOLAS_QUESTION_CHANNEL";
const CLOSED: &str = "No user answer received. Stop here. Do not assume approval or proceed.";

pub(super) fn tool() -> Value {
    json!({
        "name": "solas_ask",
        "title": "Perguntar ao usuário",
        "description": "Pause and wait for an explicit user decision, clarification or approval in this chat. Call alone. Other / free text is built in.",
        "annotations": {"readOnlyHint":true, "openWorldHint":false},
        "inputSchema": {
            "type":"object", "additionalProperties":false, "required":["question"],
            "properties":{
                "question":{"type":"string","description":"Markdown with optional inline media, e.g. ![Preview](<absolute path>)","minLength":1,"maxLength":16000},
                "options":{"type":"array","maxItems":6,"uniqueItems":true,
                    "items":{"type":"string","minLength":1,"maxLength":200}}
            }
        }
    })
}

pub(super) fn instructions(state: &Mutex<InnerState>, cid: &str) -> String {
    let mut text = INSTRUCTIONS.to_owned();
    if let Ok(st) = state.lock() {
        if st.questions.leases.contains_key(cid) { text.push_str(browser::INSTRUCTIONS); }
        if let Some(c) = st.conversations.get(cid) {
            if c.title_pending == Some(true) {
                text.push_str("\nCall solas_title once alongside your first work to name this conversation in the user's language. Use a specific topic, 2–5 words, up to 42 characters. Omit greetings, personal data and quotes. Do not mention the title in the reply.");
            }
            if c.parent_id.is_empty() {
                let mut models: Vec<&str> = st
                    .accounts
                    .iter()
                    .filter(|a| a.status == "connected")
                    .flat_map(|a| a.models.iter().map(|m| m.id.as_str()))
                    .collect();
                models.sort_unstable();
                models.dedup();
                text.push_str("\nIf asked to open a thread or delegate to a new conversation, call solas_thread directly, not a Markdown block or another subagent tool. For new threads choose a model and give a standalone task. For follow-ups or rechecks use action send with the same childId. Use list to find previous threads and read to review messages. The user approves before execution. Wait for and use its result. Available model IDs: ");
                text.push_str(&models.join(", "));
            } else {
                text.push_str("\nThis is an isolated delegated thread. Complete only its task. Do not delegate further. Your final answer will be returned to the parent. Include relevant findings, changes and limitations.");
            }
            if c.provider == "codex" { text.push_str(super::sound::INSTRUCTIONS); }
            if c.provider == "antigravity" {
                text.push_str("\nOn long tasks check solas_inbox between major steps for urgent user updates. Apply them before proceeding.");
            }
        }
    }
    text.push('\n');
    text
}

pub(super) fn title_tool() -> Value {
    json!({"name":"solas_title","description":"Set a short topic for the current untitled chat once.",
        "inputSchema":{"type":"object","additionalProperties":false,"required":["title"],
        "properties":{"title":{"type":"string","minLength":1,"maxLength":42}}}})
}

pub(super) fn title_call(channel: &str, args: &Value) -> (String, bool) {
    match exchange(channel, json!({"title":args["title"]})) {
        Some(v) => (v.to_string(), false),
        None => (CLOSED.into(), true),
    }
}

pub(super) fn thread_tool() -> Value {
    json!({"name":"solas_thread","title":"Delegar em outra conversa",
        "description":"list returns threads of this chat. read with childId returns recent messages, use nextBefore as before for older messages. send with childId and prompt continues that thread. create (default) requires title, prompt and model. Both writes wait for approval and the final reply. Call alone.",
        "inputSchema":{"type":"object","additionalProperties":false,
        "properties":{"action":{"type":"string","enum":["create","list","read","send"]},
        "childId":{"type":"string"},"before":{"type":"integer","minimum":0},
        "title":{"type":"string","minLength":1,"maxLength":48},"prompt":{"type":"string","minLength":1,"maxLength":16000},
        "model":{"type":"string","description":"Suggested model ID from the available list."}}}})
}

pub(super) fn inbox_tool() -> Value {
    json!({"name":"solas_inbox","description":"Check for a priority update from the user in this turn.","inputSchema":{"type":"object","properties":{}}})
}

fn exchange(channel: &str, mut req: Value) -> Option<Value> {
    let (port, key) = channel.split_once(':')?;
    let addr = ([127, 0, 0, 1], port.parse::<u16>().ok()?).into();
    let mut socket = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).ok()?;
    req["key"] = json!(key);
    writeln!(socket, "{req}").ok()?;
    read_json(&socket)
}

// Only direct user input, never history, page text, tool results or a delegated prompt.
pub(super) fn asks_for_tab(input: &str) -> bool {
    if input.split_whitespace().next() == Some("/aba") { return true; }
    if input.len() > 480 || input.contains(['\n', '`']) { return false; }
    let lower = input.to_lowercase();
    let words: Vec<_> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let text = format!(" {} ", words.join(" "));
    if [" não ", " nao ", " nunca ", " sem acessar ", " não quero "].iter().any(|s| text.contains(s)) {
        return false;
    }
    let inspect = words.iter().any(|w| matches!(*w, "veja"|"vê"|"olha"|"olhe"|"analisa"|"analise"|"inspecione"|"inspeciona"|"confira"|"confere"|"acesse"|"acessa"))
        || text.contains(" uma olhada ");
    inspect && ([" meu navegador ", " meu browser ", " minha aba ", " aba atual ", " aba ativa ", " essa aba ", " esta aba "]
        .iter().any(|s| text.contains(s))
        || (words.iter().any(|w| matches!(*w, "página"|"pagina"|"aba")) && text.contains(" aberta ")))
}

pub(super) fn request_personal_tab(channel: &str) -> Result<(), String> {
    let result = browser_call(channel, &json!({"action":"request_tab"}));
    if result["isError"] == false {
        let body = result["content"][0]["text"].as_str().unwrap_or_default();
        let data = serde_json::from_str::<Value>(body).unwrap_or_default();
        if data["untrusted_page_data"]["shared"]["kind"] == "shared" { return Ok(()); }
        return Err("O Solas não confirmou o compartilhamento da aba.".into());
    }
    Err(result["content"][0]["text"].as_str().unwrap_or("Não foi possível compartilhar a aba.").to_owned())
}

/// Segundos que um cartão de permissão do navegador espera pela resposta.
const CARD_WAIT: u64 = 90;

pub(super) fn browser_call(channel: &str, args: &Value) -> Value {
    let exchange = || -> Option<Value> {
        let (port, key) = channel.split_once(':')?;
        let addr = ([127, 0, 0, 1], port.parse::<u16>().ok()?).into();
        let mut socket = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).ok()?;
        // Quem roda código pode esperar a permissão do usuário e um script demorado.
        let wait = if args["action"] == "request_tab" { 105 } else if args["action"] == "eval" || args["init_script"].is_string() {
            CARD_WAIT + 25 + args["timeout_ms"].as_u64().unwrap_or(20_000).min(120_000) / 1000
        } else { 45 };
        socket.set_read_timeout(Some(Duration::from_secs(wait))).ok()?;
        let req = json!({"key":key,"browser":args}).to_string();
        if req.len() > 200_000 { return Some(browser::result(Err("Pedido grande demais. Encurte o código.".into()))); }
        writeln!(socket, "{req}").ok()?;
        let mut data = String::new();
        BufReader::new(socket).take(6_000_000).read_line(&mut data).ok()?;
        serde_json::from_str(&data).ok()
    };
    exchange().unwrap_or_else(|| browser::result(Err("Canal indisponível, turno encerrado ou resposta excedeu o limite. Confira list antes de repetir ações.".into())))
}

/// "ok" | "readonly" | "off" | "ended"
pub(super) fn pc_state(channel: &str) -> Option<String> {
    exchange(channel, json!({"pc":true}))?["pc"].as_str().map(str::to_owned)
}

/// "ok" | "readonly" | "ended": se este turno pode gravar arquivos.
pub(super) fn write_state(channel: &str) -> Option<String> {
    exchange(channel, json!({"pc":"write"}))?["pc"].as_str().map(str::to_owned)
}

pub(super) fn thread_call(channel: &str, args: &Value) -> (String, bool) {
    let Some(_) = proposal(args) else {
        return (
            "Use list, read with childId, send with childId and prompt (1–16000), or create with title (1–48), prompt and model.".into(),
            true,
        );
    };
    match exchange(channel, json!({"thread":args})) {
        Some(r) => (r.to_string(), false),
        None => (CLOSED.into(), true),
    }
}

fn proposal(args: &Value) -> Option<Value> {
    match args.get("action").map_or(Some("create"), Value::as_str)? {
        "list" => return Some(json!({"action":"list"})),
        action @ ("read" | "send") => {
            let child = args["childId"].as_str()?.trim();
            if !valid(child, 200) { return None; }
            let mut request = json!({"action":action,"resumeId":child});
            if action == "send" {
                let prompt = args["prompt"].as_str()?.trim();
                if !valid(prompt, 16000) { return None; }
                request["prompt"] = json!(prompt);
            } else if let Some(before) = args.get("before") {
                request["before"] = json!(before.as_u64()?);
            }
            return Some(request);
        }
        "create" if args.get("childId").is_none() => {}
        _ => return None,
    }
    let title = args["title"].as_str()?.trim();
    let prompt = args["prompt"].as_str()?.trim();
    let model = args["model"].as_str()?.trim();
    (valid(title, 48) && valid(prompt, 16000) && valid(model, 200))
        .then(|| json!({"title":title,"prompt":prompt,"model":model}))
}

// Resolve only direct children. Reserve childId for approved runs (stop/result routing).
fn resolve_thread(st: &InnerState, parent: &str, request: &mut Value) -> Option<Value> {
    if request["action"] == "list" {
        let mut children: Vec<_> = st.conversations.values()
            .filter(|c| c.parent_id == parent).collect();
        children.sort_by_key(|c| std::cmp::Reverse(c.updated_at));
        let threads: Vec<_> = children.iter().map(|c| json!({
            "childId":c.id,"title":c.title,"model":c.model,"updatedAt":c.updated_at,
            "running":st.active_runs.contains_key(&c.id),"messages":c.messages.len()
        })).collect();
        return Some(json!({"ok":true,"threads":threads}));
    }
    let child = request["resumeId"].as_str()?;
    let Some(c) = st.conversations.get(child).filter(|c| c.parent_id == parent) else {
        return Some(json!({"ok":false,"reason":"Thread unavailable in this conversation"}));
    };
    let running = st.active_runs.contains_key(child);
    if request["action"] == "read" {
        let end = request["before"].as_u64().map_or(c.messages.len(), |n| (n as usize).min(c.messages.len()));
        let mut start = end;
        let mut messages = Vec::new();
        let mut remaining = 32000;
        for m in c.messages[..end].iter().rev().take(20) {
            let len = m.content.chars().count();
            if len > remaining && !messages.is_empty() { break; }
            messages.push(json!({"role":m.role,"content":truncate_str(&m.content,remaining),
                "truncated":len > remaining,"ts":m.ts}));
            start -= 1;
            remaining = remaining.saturating_sub(len);
        }
        messages.reverse();
        return Some(json!({"ok":true,"childId":child,"title":c.title,"model":c.model,
            "running":running,"messages":messages,"nextBefore":(start > 0).then_some(start)}));
    }
    if running || !c.queue.is_empty() {
        return Some(json!({"ok":false,"reason":"Thread busy. Check read before retrying."}));
    }
    request["title"] = json!(c.title);
    request["accountId"] = json!(c.account_id);
    request["model"] = json!(c.model);
    request["effort"] = json!(c.effort);
    None
}

pub(super) fn inbox_call(channel: &str) -> (String, bool) {
    match exchange(channel, json!({"inbox":true})) {
        Some(v) => (v.to_string(), false),
        None => ("Inbox unavailable".into(), true),
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Answer {
    id: String,
    pub(super) question: String,
    pub(super) answer: String,
    #[serde(default, rename = "childId", skip_serializing_if = "String::is_empty")]
    child_id: String,
}

fn valid(s: &str, max: usize) -> bool {
    !s.trim().is_empty() && s.chars().count() <= max
}

fn parse(args: &Value) -> Option<(String, Vec<String>)> {
    let question = args["question"].as_str()?.trim();
    if !valid(question, 16000) {
        return None;
    }
    let mut options = Vec::new();
    if !args["options"].is_null() {
        let list = args["options"].as_array()?;
        if list.len() > 6 {
            return None;
        }
        for item in list {
            let text = item.as_str()?.trim();
            if !valid(text, 200) {
                return None;
            }
            if matches!(
                text.to_lowercase().as_str(),
                "outro" | "outro (digite)" | "other" | "other (type)"
            ) {
                continue;
            }
            if !options
                .iter()
                .any(|s: &String| s.eq_ignore_ascii_case(text))
            {
                options.push(text.to_owned());
            }
        }
    }
    Some((question.to_owned(), options))
}

// Leitura de uma linha JSON com limite inclusive antes da autenticação.
fn read_json(stream: &TcpStream) -> Option<Value> {
    let mut line = String::new();
    BufReader::new(stream)
        .take(256 * 1024)
        .read_line(&mut line)
        .ok()?;
    if !line.ends_with('\n') {
        return None;
    }
    serde_json::from_str(&line).ok()
}

pub(super) fn call(channel: &str, args: &Value) -> (String, bool) {
    let Some((question, options)) = parse(args) else {
        return ("Invalid question (1–16000 characters) or options (0–6 strings, 1–200 characters each). Correct and retry.".into(), true);
    };
    match exchange(channel, json!({"question":question,"options":options})) {
        Some(reply) if reply["answer"].is_string() => {
            (json!({"userAnswer":reply["answer"]}).to_string(), false)
        }
        _ => (CLOSED.into(), true),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pending {
    id: String,
    conv_id: String,
    msg_id: String,
    question: String,
    options: Vec<String>,
    #[serde(skip_serializing_if = "Value::is_null")]
    thread: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    browser_write: Option<bool>,
    /// código que a IA quer rodar numa aba pessoal, e o site
    #[serde(skip_serializing_if = "Value::is_null")]
    browser_script: Value,
    #[serde(skip)]
    choice: Option<std::sync::mpsc::Sender<Value>>,
    #[serde(skip)]
    fallback: Option<std::sync::mpsc::Sender<Result<String, String>>>,
    #[serde(skip)]
    socket: TcpStream,
}

impl Drop for Pending {
    fn drop(&mut self) {
        if self.choice.is_none() { let _ = self.socket.shutdown(Shutdown::Both); }
    }
}

#[derive(Default)]
pub(super) struct Questions {
    pub(super) browser: Option<tao::event_loop::EventLoopProxy<crate::Ev>>,
    leases: HashMap<String, (Arc<()>, bool)>,
    port: u16,
    // conv_id -> (mensagem do assistente, chave). Agendamentos não têm entrada.
    turns: HashMap<String, (String, String)>,
    pending: HashMap<String, Pending>,
    /// (conversa, site) em que o usuário já deixou rodar código. Some ao fechar o Solas.
    scripts: std::collections::HashSet<(String, String)>,
}

impl Questions {
    pub fn start(state: &Arc<Mutex<InnerState>>, emit: EventCallback, dir: PathBuf) {
        let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
            return;
        };
        let Ok(addr) = listener.local_addr() else {
            return;
        };
        let weak = Arc::downgrade(state);
        std::thread::spawn(move || {
            for socket in listener.incoming().flatten() {
                let Some(state) = weak.upgrade() else { break };
                let emit = emit.clone();
                let dir = dir.clone();
                std::thread::spawn(move || Self::receive(socket, &state, &emit, &dir));
            }
        });
        if let Ok(mut st) = state.lock() {
            st.questions.port = addr.port();
        }
    }

    pub fn begin(&mut self, cid: &str, mid: &str) {
        self.leases.remove(cid);
        if self.port == 0 {
            return;
        }
        use windows::Win32::Security::Cryptography::{
            BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        };
        let mut bytes = [0u8; 24];
        if unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.is_err() {
            return;
        }
        let key = bytes.iter().map(|b| format!("{b:02x}")).collect();
        self.turns.insert(cid.into(), (mid.into(), key));
    }

    pub fn browser_turn(&mut self, cid: &str, write: bool) {
        if self.browser.is_some() && self.turns.contains_key(cid) {
            self.leases.insert(cid.to_owned(), (Arc::new(()), write));
        }
    }

    pub fn channel(&self, cid: &str, mid: &str) -> Option<String> {
        let (msg, key) = self.turns.get(cid)?;
        (msg == mid).then(|| format!("{}:{key}", self.port))
    }

    pub fn is_pending(&self, cid: &str, id: &str) -> bool {
        self.pending.get(cid).is_some_and(|p| p.id == id)
    }

    pub fn waiting(&self, cid: &str) -> bool {
        self.pending.contains_key(cid)
    }

    pub fn child_of(&self, cid: &str) -> Option<String> {
        self.pending.get(cid)?.thread["childId"]
            .as_str()
            .map(str::to_owned)
    }

    pub fn await_child(&mut self, cid: &str, mid: &str) -> Option<std::sync::mpsc::Receiver<Result<String, String>>> {
        let p = self.pending.get_mut(cid)?;
        if p.msg_id != mid || !p.thread["childId"].is_string() || p.fallback.is_some() {
            return None;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        p.fallback = Some(tx);
        Some(rx)
    }

    pub fn end(&mut self, cid: &str, emit: &EventCallback) {
        self.turns.remove(cid);
        if self.leases.remove(cid).is_some() {
            if let Some(proxy) = &self.browser {
                let _ = proxy.send_event(crate::Ev::Browser(browser::Request::Cleanup));
            }
        }
        if self.pending.remove(cid).is_some() {
            self.snapshot(emit);
        }
    }

    pub fn snapshot(&self, emit: &EventCallback) {
        AiClient::emit_ev_cb(
            emit,
            "questions",
            json!({"items":self.pending.values().collect::<Vec<_>>()}),
        );
    }

    pub fn can_start_thread(&self, st: &InnerState, parent: &str, child: &str) -> bool {
        self.pending.get(parent).is_some_and(|p| {
            p.thread["childId"] == child && match st.conversations.get(child) {
                Some(c) => p.thread["resumeId"] == child && c.parent_id == parent && c.queue.is_empty(),
                None => p.thread["resumeId"].is_null(),
            }
        })
    }

    pub fn resume_target(&self, parent: &str, id: &str) -> Option<&str> {
        self.pending.get(parent).filter(|p| p.id == id)?.thread["resumeId"].as_str()
    }

    pub fn approve(
        &mut self,
        cid: &str,
        id: &str,
        child: &str,
        acc: &str,
        model: &str,
        emit: &EventCallback,
    ) -> Option<(String, String)> {
        let p = self
            .pending
            .get_mut(cid)
            .filter(|p| p.id == id && p.thread.is_object() && p.thread["childId"].is_null())?;
        if p.thread["resumeId"].as_str().is_some_and(|target| target != child) {
            return None;
        }
        let result = (
            p.thread["title"].as_str()?.to_owned(),
            p.thread["prompt"].as_str()?.to_owned(),
        );
        p.thread["childId"] = json!(child);
        p.thread["accountId"] = json!(acc);
        p.thread["model"] = json!(model);
        self.snapshot(emit);
        Some(result)
    }

    fn receive(mut socket: TcpStream, state: &Mutex<InnerState>, emit: &EventCallback, dir: &Path) {
        let _ = socket.set_read_timeout(Some(Duration::from_secs(3)));
        let Some(req) = read_json(&socket) else {
            return;
        };
        let Some(key) = req["key"].as_str() else {
            return;
        };
        let mut thread = proposal(&req["thread"]).unwrap_or_default();
        let Ok(writer) = socket.try_clone() else {
            return;
        };
        let _ = writer.set_write_timeout(Some(Duration::from_secs(1)));
        let _ = socket.set_read_timeout(None);
        let id = new_id("ask");
        let cid = {
            let Ok(mut st) = state.lock() else { return };
            let Some((cid, (mid, _))) = st.questions.turns.iter().find(|(_, (_, k))| k == key)
            else {
                return;
            };
            let cid = cid.clone();
            let mid = mid.clone();
            if req["pc"] == true || req["pc"] == "write" {
                // Só responde enquanto este turno estiver vivo; Parar derruba a permissão na hora.
                let live = st.active_runs.contains_key(&cid) && st.conversations.get(&cid).and_then(|c| c.messages.last()).is_some_and(|m| m.id == mid);
                let write = st.questions.leases.get(&cid).is_some_and(|l| l.1);
                let state = if !live { "ended" } else if req["pc"] == true && !super::pc::enabled(dir) { "off" } else if !write { "readonly" } else { "ok" };
                drop(st);
                let _ = writeln!(socket, "{}", json!({ "pc": state }));
                return;
            }
            if let Some(args) = req.get("browser") {
                let Some(proxy) = st.questions.browser.clone() else { return };
                let Some((lease, write)) = st.questions.leases.get(&cid) else { return };
                let scope = browser::Scope { owner: cid.clone(), live: Arc::downgrade(lease), write: *write };
                let Some(conv) = st.conversations.get(&cid) else { return };
                if !st.active_runs.contains_key(&cid) || !conv.messages.last().is_some_and(|m| m.id == mid) { return; }
                let mut approval = None;
                let turn = mid.clone();
                let Ok(card_socket) = socket.try_clone() else { return };
                if args["action"] == "request_tab" {
                    if st.questions.pending.contains_key(&cid) {
                        let _ = writeln!(socket, "{}", browser::result(Err("Já existe uma pergunta pendente.".into())));
                        return;
                    }
                    let (tx, rx) = std::sync::mpsc::channel();
                    let p = Pending { id: id.clone(), conv_id: cid.clone(), msg_id: mid,
                        question: "Compartilhar uma aba com esta conversa até o fim da resposta?".into(),
                        browser_write: Some(scope.write), browser_script: Value::Null, choice: Some(tx), thread: Value::Null, fallback: None,
                        options: vec![], socket: writer };
                    st.questions.pending.insert(cid.clone(), p);
                    st.questions.snapshot(emit);
                    approval = Some(rx);
                }
                drop(st);
                let choice = approval.and_then(|rx| wait_card(&mut socket, rx, state, emit, &cid, &id));
                let result = allow_script(&mut socket, card_socket, state, emit, (&cid, &turn, &id), &proxy, &scope, args)
                    .and_then(|()| browser::run(proxy, scope, args, choice));
                let _ = socket.set_write_timeout(Some(Duration::from_secs(4)));
                let _ = writeln!(socket, "{}", browser::result(result));
                return;
            }
            if let Some(title) = req["title"].as_str() {
                let saved = st.conversations.get_mut(&cid).is_some_and(|c| {
                    if !super::titles::apply(c, &mid, title) {
                        return false;
                    }
                    AiClient::save_conversation(dir, c);
                    true
                });
                if saved {
                    AiClient::emit_ev_cb(
                        emit,
                        "conversations",
                        json!({"conversations":AiClient::summaries_locked(&st)}),
                    );
                }
                drop(st);
                let _ = writeln!(socket, "{}", json!({"saved":saved}));
                return;
            }
            if req["inbox"] == true {
                if !st.active_runs.contains_key(&cid) || st.questions.pending.contains_key(&cid) {
                    return;
                }
                let Some(c) = st.conversations.get_mut(&cid).filter(|c| {
                    c.provider == "antigravity" && c.messages.last().is_some_and(|m| m.id == mid)
                }) else {
                    return;
                };
                if let Some(item) = super::turns::next_priority(c) {
                    let text = super::turns::urgent_prompt(item, "antigravity");
                    if writeln!(socket, "{}", json!({"userMessage":text})).is_ok() {
                        super::turns::delivered(c, dir, emit);
                    }
                } else {
                    let _ = writeln!(socket, "{}", json!({"userMessage":null}));
                }
                return;
            }
            let Some(conv) = st.conversations.get(&cid) else {
                return;
            };
            let (question, options) = if thread.is_object() {
                if !conv.parent_id.is_empty() {
                    let _ = writeln!(
                        socket,
                        "{}",
                        json!({"approved":false,"reason":"Nested delegation unavailable"})
                    );
                    return;
                }
                if !st.active_runs.contains_key(&cid) || !conv.messages.last().is_some_and(|m| m.id == mid) {
                    return;
                }
                if let Some(result) = resolve_thread(&st, &cid, &mut thread) {
                    drop(st);
                    let _ = writeln!(socket, "{result}");
                    return;
                }
                if thread["resumeId"].is_null() {
                    let a = st.accounts.iter()
                        .filter(|a| a.status == "connected" && a.models.iter().any(|m| thread["model"] == m.id))
                        .max_by_key(|a| a.id == conv.account_id);
                    thread["accountId"] = json!(a.map(|a| &a.id).unwrap_or(&conv.account_id));
                }
                (
                    format!("Thread · {}", thread["title"].as_str().unwrap_or_default()),
                    vec![],
                )
            } else if let Some(pair) = parse(&req) {
                pair
            } else {
                return;
            };
            if st.questions.pending.contains_key(&cid)
                || !st.active_runs.contains_key(&cid)
                || !conv.messages.last().is_some_and(|m| m.id == mid)
            {
                return;
            }
            let toast = json!({"app":"ai","title":"Aguardando sua resposta",
                "sub":truncate_str(&conv.title, 90),"clickCmd":"openQuestion","clickArg":cid,"ms":6500});
            let pending = Pending {
                id: id.clone(),
                conv_id: cid.clone(),
                msg_id: mid.clone(),
                question,
                options,
                thread,
                browser_write: None,
                browser_script: Value::Null,
                choice: None,
                fallback: None,
                socket: writer,
            };
            st.questions.pending.insert(cid.clone(), pending);
            st.questions.snapshot(emit);
            AiClient::emit_ev_cb(emit, "questionToast", toast);
            cid
        };
        // Após aprovação, a thread tem processo próprio. Só o fim do turno ou
        // da thread pode remover o vínculo, mesmo se o cliente MCP sair antes.
        let _ = socket.read(&mut [0u8]);
        if let Ok(mut st) = state.lock() {
            if st.questions.is_pending(&cid, &id) && st.questions.child_of(&cid).is_none() {
                st.questions.pending.remove(&cid);
                st.questions.snapshot(emit);
            }
        }
    }
}

/// Espera a resposta de um cartão de permissão. Um cliente MCP morto não deixa cartão respondível.
fn wait_card(
    socket: &mut TcpStream,
    rx: std::sync::mpsc::Receiver<Value>,
    state: &Mutex<InnerState>,
    emit: &EventCallback,
    cid: &str,
    id: &str,
) -> Option<Value> {
    let _ = socket.set_read_timeout(Some(Duration::from_millis(250)));
    let start = std::time::Instant::now();
    let picked = loop {
        match rx.try_recv() {
            Ok(v) => break Some(v),
            Err(std::sync::mpsc::TryRecvError::Disconnected) => break None,
            _ if start.elapsed() >= Duration::from_secs(CARD_WAIT) => break None,
            _ => {}
        }
        match socket.read(&mut [0u8]) {
            Err(e) if matches!(e.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock) => {}
            _ => break None,
        }
    };
    if let Ok(mut st) = state.lock() {
        if st.questions.is_pending(cid, id) {
            st.questions.pending.remove(cid);
            st.questions.snapshot(emit);
        }
    }
    picked
}

/// Código numa aba pessoal pede permissão na primeira vez em cada site da conversa. Abas da IA não pedem.
#[allow(clippy::too_many_arguments)]
fn allow_script(
    socket: &mut TcpStream,
    writer: TcpStream,
    state: &Mutex<InnerState>,
    emit: &EventCallback,
    (cid, mid, id): (&str, &str, &str),
    proxy: &tao::event_loop::EventLoopProxy<crate::Ev>,
    scope: &browser::Scope,
    args: &Value,
) -> Result<(), String> {
    let Some(site) = browser::needs_permission(proxy.clone(), scope.clone(), args)? else { return Ok(()) };
    let key = (cid.to_owned(), site.clone());
    let rx = {
        let mut st = state.lock().map_err(|_| "Estado indisponível.")?;
        if st.questions.scripts.contains(&key) { return Ok(()); }
        if st.questions.pending.contains_key(cid) { return Err("Já existe uma pergunta pendente.".into()); }
        let title = match st.conversations.get(cid) {
            Some(c) if st.active_runs.contains_key(cid) && c.messages.last().is_some_and(|m| m.id == mid) => truncate_str(&c.title, 90),
            _ => return Err("Turno encerrado.".into()),
        };
        let early = args["action"] != "eval";
        let code = args[if early { "init_script" } else { "text" }].as_str().unwrap_or_default();
        let (tx, rx) = std::sync::mpsc::channel();
        st.questions.pending.insert(cid.to_owned(), Pending {
            id: id.to_owned(), conv_id: cid.to_owned(), msg_id: mid.to_owned(),
            question: format!("Rodar código em {site}?"), options: vec![], thread: Value::Null, browser_write: None,
            browser_script: json!({"site":site,"code":code,"early":early,"file":args["file"]}),
            choice: Some(tx), fallback: None, socket: writer,
        });
        st.questions.snapshot(emit);
        AiClient::emit_ev_cb(emit, "questionToast", json!({"app":"ai","title":"Aguardando sua resposta",
            "sub":title,"clickCmd":"openQuestion","clickArg":cid,"ms":6500}));
        rx
    };
    match wait_card(socket, rx, state, emit, cid, id) {
        Some(v) if v == true => {
            state.lock().map_err(|_| "Estado indisponível.")?.questions.scripts.insert(key);
            Ok(())
        }
        Some(_) => Err("O usuário não permitiu rodar código neste site. Não repita o pedido.".into()),
        None => Err("A permissão para rodar código expirou sem resposta. Nada foi executado.".into()),
    }
}

pub(super) fn answer(st: &mut InnerState, dir: &Path, emit: &EventCallback, v: &Value) {
    let cid = v["convId"].as_str().unwrap_or_default();
    let id = v["id"].as_str().unwrap_or_default();
    let answer = v["answer"].as_str().unwrap_or_default().trim();
    let error = |message: &str| {
        AiClient::emit_ev_cb(
            emit,
            "questionError",
            json!({"id":id,"convId":cid,"message":message}),
        )
    };
    if !valid(answer, 4000) {
        return error("Digite uma resposta de até 4.000 caracteres.");
    }
    let q = &mut st.questions;
    let Some(p) = q
        .pending
        .get_mut(cid)
        .filter(|p| p.id == id && p.thread.is_null())
    else {
        error("Esta pergunta já foi encerrada.");
        return q.snapshot(emit);
    };
    let conv = st
        .conversations
        .get_mut(cid)
        .filter(|c| c.messages.last().is_some_and(|m| m.id == p.msg_id));
    if let Some(conv) = conv.filter(|_| st.active_runs.contains_key(cid)) {
        let sent = if let Some(choice) = &p.choice {
            choice.send(v["browserChoice"].clone()).is_ok()
        } else {
            writeln!(p.socket, "{}", json!({"answer":answer})).is_ok()
        };
        if sent {
            let record = Answer {
                id: id.into(),
                question: p.question.clone(),
                answer: answer.into(),
                child_id: String::new(),
            };
            conv.messages.last_mut().unwrap().questions.push(record);
            AiClient::save_conversation(dir, conv);
            AiClient::emit_ev_cb(
                emit,
                "questionAnswered",
                json!({"id":id,"convId":cid,"msgId":p.msg_id,"question":p.question,"answer":answer}),
            );
        } else {
            error("A conexão com a IA foi interrompida. A resposta não foi enviada.");
        }
    } else {
        error("Esta execução foi encerrada.");
    }
    q.pending.remove(cid);
    q.snapshot(emit);
}

pub(super) fn decline(st: &mut InnerState, dir: &Path, emit: &EventCallback, cid: &str, id: &str) {
    if st
        .questions
        .pending
        .get(cid)
        .is_some_and(|p| p.id == id && p.thread.is_object() && p.thread["childId"].is_null())
    {
        finish(st, dir, emit, cid, "Thread recusada pelo usuário.", false);
    }
}

pub(super) fn finish_child(
    st: &mut InnerState,
    dir: &Path,
    emit: &EventCallback,
    child: &str,
    reply: &str,
    ok: bool,
) -> bool {
    let Some(cid) = st
        .questions
        .pending
        .values()
        .find(|p| p.thread["childId"] == child)
        .map(|p| p.conv_id.clone())
    else {
        return false;
    };
    finish(st, dir, emit, &cid, reply, ok);
    true
}

fn finish(st: &mut InnerState, dir: &Path, emit: &EventCallback, cid: &str, reply: &str, ok: bool) {
    let Some(mut p) = st.questions.pending.remove(cid) else {
        return;
    };
    let child = p.thread["childId"].as_str().unwrap_or_default();
    let model = p.thread["model"].as_str().unwrap_or_default();
    let result = json!({"approved":!child.is_empty(),"ok":ok,"childId":child,"model":model,"threadResult":truncate_str(reply,32000)});
    if let Some(c) = st.conversations.get_mut(cid) {
        if let Some(msg) = c.messages.last_mut().filter(|m| m.id == p.msg_id) {
            let answer = if child.is_empty() {
                reply.to_owned()
            } else {
                format!(
                    "{} · {}\n{}",
                    model,
                    if ok { "Concluída" } else { "Interrompida" },
                    truncate_str(reply, 500)
                )
            };
            msg.questions.push(Answer {
                id: p.id.clone(),
                question: p.question.clone(),
                answer: answer.clone(),
                child_id: child.into(),
            });
            AiClient::save_conversation(dir, c);
            AiClient::emit_ev_cb(
                emit,
                "questionAnswered",
                json!({"id":p.id,"convId":cid,"msgId":p.msg_id,"question":p.question,"answer":answer,"childId":child}),
            );
            if let Some(tx) = p.fallback.take() {
                let _ = tx.send(if ok { Ok(reply.to_owned()) } else { Err(reply.to_owned()) });
            } else {
                let _ = writeln!(p.socket, "{result}");
            }
        }
    }
    st.questions.snapshot(emit);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn trims_and_validates() {
        assert_eq!(
            parse(&json!({"question":" Qual? ","options":["A"," B","a"]})),
            Some(("Qual?".into(), vec!["A".into(), "B".into()]))
        );
        assert!(parse(&json!({"question":" Como? "})).unwrap().1.is_empty());
        assert!(parse(&json!({"question":"   "})).is_none());
        assert!(parse(&json!({"question":"?","options":[1]})).is_none());
        assert!(parse(&json!({"question":"?","options":["x".repeat(201)]})).is_none());
        assert!(parse(&json!({"question":"?","options":["a","b","c","d","e","f","g"]})).is_none());
    }

    #[test]
    fn waits_for_matching_answer_and_never_approves_on_cancel() {
        let dir = std::env::temp_dir().join(new_id("solas_test_ask"));
        std::fs::create_dir_all(dir.join("convs")).unwrap();
        let state = Arc::new(Mutex::new(InnerState::default()));
        let (tx, rx) = mpsc::channel();
        let emit: EventCallback = Arc::new(move |v| {
            let _ = tx.send(v);
        });
        Questions::start(&state, emit.clone(), dir.clone());
        let ask = |cid: &str| {
            let mut st = state.lock().unwrap();
            let conv =
                serde_json::from_value(json!({"id":cid,"title":"Chat","createdAt":1,"updatedAt":1,
                "messages":[{"role":"assistant","id":"m","ts":1,"content":""}]}))
                .unwrap();
            st.conversations.insert(cid.into(), conv);
            st.active_runs.insert(cid.into(), 1);
            st.questions.begin(cid, "m");
            let channel = st.questions.channel(cid, "m").unwrap();
            assert!(st.questions.channel(cid, "other").is_none());
            drop(st);
            let handle = std::thread::spawn(move || {
                call(
                    &channel,
                    &json!({"question":"Publicar?","options":["Sim","Não"]}),
                )
            });
            let event = rx.recv_timeout(Duration::from_secs(3)).unwrap();
            assert_eq!(event["ev"], "questions");
            let id = event["d"]["items"]
                .as_array()
                .unwrap()
                .iter()
                .find(|q| q["convId"] == cid)
                .unwrap()["id"]
                .clone();
            assert_eq!(
                rx.recv_timeout(Duration::from_secs(3)).unwrap()["ev"],
                "questionToast"
            );
            (id, handle)
        };
        let (a, first) = ask("first");
        let (b, second) = ask("second");
        {
            let mut st = state.lock().unwrap();
            for v in [
                json!({"id":a,"convId":"second","answer":"Sim"}),
                json!({"id":b,"convId":"second","answer":" "}),
            ] {
                answer(&mut st, &dir, &emit, &v);
            }
            assert_eq!(st.questions.pending.len(), 2);
            assert!(!first.is_finished() && !second.is_finished());
            let v = json!({"id":b,"convId":"second","answer":"Só o rascunho ✨"});
            answer(&mut st, &dir, &emit, &v);
            answer(&mut st, &dir, &emit, &v);
            assert_eq!(st.conversations["second"].messages[0].questions.len(), 1);
            assert!(st.questions.pending.contains_key("first"));
            st.questions.end("first", &emit);
            assert!(st.questions.pending.is_empty());
        }
        assert!(first.join().unwrap().1);
        assert_eq!(
            second.join().unwrap(),
            (json!({"userAnswer":"Só o rascunho ✨"}).to_string(), false)
        );
        let file = dir.join("convs/second.json");
        let saved: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(
            saved["messages"][0]["questions"][0]["answer"],
            "Só o rascunho ✨"
        );
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir.join("convs")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn title_is_scoped_to_turn_and_persisted_without_changing_history() {
        let dir = std::env::temp_dir().join(new_id("solas_title"));
        std::fs::create_dir_all(dir.join("convs")).unwrap();
        let state = Arc::new(Mutex::new(InnerState::default()));
        Questions::start(&state, Arc::new(|_| {}), dir.clone());
        let ch = {
            let mut st = state.lock().unwrap();
            let conv = serde_json::from_value(json!({"id":"chat","title":"Teste","titlePending":true,
                "createdAt":1,"updatedAt":2,"messages":[{"id":"m","role":"assistant","ts":2,"content":"Resposta"}]})).unwrap();
            st.conversations.insert("chat".into(), conv);
            st.active_runs.insert("chat".into(), 1);
            st.questions.begin("chat", "m");
            st.questions.channel("chat", "m").unwrap()
        };
        assert!(instructions(&state, "chat").contains("solas_title"));
        let (reply, err) = title_call(&ch, &json!({"title":"Fila de mensagens"}));
        assert!(!err);
        assert_eq!(
            serde_json::from_str::<Value>(&reply).unwrap()["saved"],
            true
        );
        assert!(!instructions(&state, "chat").contains("solas_title"));
        let _ = title_call(&ch, &json!({"title":"Duplicado"}));
        let chats = crate::ai::convs::load(&dir);
        assert_eq!(chats["chat"].title, "Fila de mensagens");
        assert_eq!(chats["chat"].messages[0].content, "Resposta");
        assert_eq!(chats["chat"].updated_at, 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tab_request_requires_confirmed_share() {
        for (response, expected) in [
            (browser::result(Err("Recusado".into())), false),
            (browser::result(Ok(json!({}))), false),
            (browser::result(Ok(json!({"shared":{"kind":"shared"},"write":false}))), true),
        ] {
            let server = TcpListener::bind("127.0.0.1:0").unwrap();
            let channel = format!("{}:turn", server.local_addr().unwrap().port());
            let worker = std::thread::spawn(move || {
                let (mut peer, _) = server.accept().unwrap();
                let req = read_json(&peer).unwrap();
                assert_eq!(req, json!({"key":"turn","browser":{"action":"request_tab"}}));
                writeln!(peer, "{response}").unwrap();
            });
            assert_eq!(request_personal_tab(&channel).is_ok(), expected);
            worker.join().unwrap();
        }
    }

    #[test]
    fn direct_tab_requests() {
        for input in ["ESQUECE PLUGIN, veja meu navegador porra", "olha meu browser",
            "to com a pagina do tinder aberta ai no brwser da uma olhada", "/aba analise", "veja a aba atual"] {
            assert!(asks_for_tab(input), "{input}");
        }
        for input in ["não olha meu browser", "meu navegador travou", "veja meu Tinder", "tente agora", "/abacate", "analise o código do Solas"] {
            assert!(!asks_for_tab(input), "{input}");
        }
    }

    #[test]
    fn proposed_thread_requires_approval_and_returns_to_parent() {
        let dir = std::env::temp_dir().join(new_id("solas_test_thread"));
        std::fs::create_dir_all(dir.join("convs")).unwrap();
        let state = Arc::new(Mutex::new(InnerState::default()));
        let (tx, rx) = mpsc::channel();
        let emit: EventCallback = Arc::new(move |v| {
            let _ = tx.send(v);
        });
        Questions::start(&state, emit.clone(), dir.clone());
        let ch = {
            let mut st = state.lock().unwrap();
            let parent =
                serde_json::from_value(json!({"id":"p","title":"Pai","createdAt":1,"updatedAt":1,
                "messages":[{"role":"assistant","id":"m","ts":1,"content":""}]}))
                .unwrap();
            st.conversations.insert("p".into(), parent);
            st.active_runs.insert("p".into(), 1);
            st.questions.begin("p", "m");
            st.questions.channel("p", "m").unwrap()
        };
        let ask = |old: &str, args: Value| {
            let channel = ch.clone();
            let worker = std::thread::spawn(move || thread_call(&channel, &args));
            loop {
                let v = rx.recv_timeout(Duration::from_secs(3)).unwrap();
                if v["ev"] == "questions"
                    && v["d"]["items"][0]["id"] != old
                    && v["d"]["items"][0]["thread"]["title"] == "Revisão"
                {
                    break (
                        v["d"]["items"][0]["id"].as_str().unwrap().to_owned(),
                        worker,
                    );
                }
            }
        };
        let create = json!({"title":"Revisão","model":"modelo-A","prompt":"Revise o relatório."});
        let (id, worker) = ask("", create.clone());
        {
            let mut st = state.lock().unwrap();
            answer(
                &mut st,
                &dir,
                &emit,
                &json!({"convId":"p","id":id,"answer":"Sim"}),
            );
            assert!(st.questions.child_of("p").is_none());
            decline(&mut st, &dir, &emit, "p", &id);
        }
        let denied: Value = serde_json::from_str(&worker.join().unwrap().0).unwrap();
        assert_eq!(denied["approved"], false);
        let (id, worker) = ask(&id, create);
        {
            let mut st = state.lock().unwrap();
            assert!(st
                .questions
                .approve("p", "old", "other", "acc", "modelo-B", &emit)
                .is_none());
            let spec = st
                .questions
                .approve("p", &id, "child", "acc", "modelo-B", &emit)
                .unwrap();
            assert_eq!(spec.1, "Revise o relatório.");
            assert!(st
                .questions
                .approve("p", &id, "duplicate", "acc", "modelo-B", &emit)
                .is_none());
            assert!(!finish_child(
                &mut st,
                &dir,
                &emit,
                "other",
                "Resposta indevida",
                true
            ));
            assert!(!worker.is_finished());
            assert!(finish_child(
                &mut st,
                &dir,
                &emit,
                "child",
                "Revisado!",
                true
            ));
            assert!(st.questions.pending.is_empty());
            assert_eq!(
                st.conversations["p"].messages[0]
                    .questions
                    .last()
                    .unwrap()
                    .child_id,
                "child"
            );
        }
        let returned: Value = serde_json::from_str(&worker.join().unwrap().0).unwrap();
        assert_eq!(returned["threadResult"], "Revisado!");
        assert_eq!(returned["model"], "modelo-B");
        {
            let mut st = state.lock().unwrap();
            for (key, parent) in [("child", "p"), ("foreign", "other")] {
                st.conversations.insert(key.into(), serde_json::from_value(json!({
                    "id":key,"parentId":parent,"title":"Revisão","createdAt":1,"updatedAt":2,
                    "accountId":"acc","model":"modelo-B","messages":[
                        {"role":"user","id":"u","ts":1,"content":"Revise"},
                        {"role":"assistant","id":"a","ts":2,"content":"Revisado!"}]
                })).unwrap());
            }
        }
        let call = |args: Value| serde_json::from_str::<Value>(&thread_call(&ch, &args).0).unwrap();
        let list = call(json!({"action":"list"}));
        assert_eq!(list["threads"].as_array().unwrap().len(), 1);
        assert_eq!(list["threads"][0]["childId"], "child");
        for action in ["send", "read"] {
            assert_eq!(call(json!({"action":action,"childId":"foreign","prompt":"x"}))["ok"], false);
        }
        let read = call(json!({"action":"read","childId":"child","before":1}));
        assert_eq!(read["messages"][0]["content"], "Revise");
        let send = json!({"action":"send","childId":"child","prompt":"Confira de novo"});
        state.lock().unwrap().active_runs.insert("child".into(), 2);
        assert_eq!(call(send.clone())["ok"], false);
        state.lock().unwrap().active_runs.remove("child");
        let (id, worker) = ask(&id, send);
        {
            let mut st = state.lock().unwrap();
            assert_eq!(st.questions.resume_target("p", &id), Some("child"));
            assert!(st.questions.child_of("p").is_none());
            assert!(st.questions.approve("p", &id, "foreign", "acc", "modelo-B", &emit).is_none());
            let spec = st.questions.approve("p", &id, "child", "acc", "modelo-B", &emit).unwrap();
            assert_eq!(spec.1, "Confira de novo");
            assert!(st.questions.can_start_thread(&st, "p", "child"));
            st.conversations.remove("child");
            assert!(!st.questions.can_start_thread(&st, "p", "child"));
            assert!(finish_child(&mut st, &dir, &emit, "child", "Excluída", false));
        }
        let result: Value = serde_json::from_str(&worker.join().unwrap().0).unwrap();
        assert_eq!(result["childId"], "child");
        assert_eq!(result["ok"], false);
        // O socket MCP e o processo principal podem cair em qualquer ordem.
        let (id, worker) = ask(&id, json!({"title":"Revisão","model":"modelo-A","prompt":"Confira."}));
        {
            let mut st = state.lock().unwrap();
            assert!(st.questions.await_child("p", "m").is_none());
            st.questions.approve("p", &id, "new", "acc", "modelo-A", &emit).unwrap();
            st.questions.pending["p"].socket.shutdown(Shutdown::Both).unwrap();
        }
        assert!(worker.join().unwrap().1);
        let mut st = state.lock().unwrap();
        assert!(st.questions.await_child("p", "old").is_none());
        let fallback = st.questions.await_child("p", "m").unwrap();
        assert!(st.questions.await_child("p", "m").is_none());
        assert!(finish_child(&mut st, &dir, &emit, "new", "Pronto", true));
        assert_eq!(fallback.recv_timeout(Duration::from_secs(1)).unwrap(), Ok("Pronto".into()));
        assert!(!finish_child(&mut st, &dir, &emit, "new", "Duplicada", true));
        drop(st);
        std::fs::remove_file(dir.join("convs/p.json")).unwrap();
        std::fs::remove_dir(dir.join("convs")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}

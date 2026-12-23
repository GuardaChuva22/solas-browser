//! Missões: um objetivo com plano, prazo e critério de pronto que o agente toca aos poucos.
//!
//! O estado vive em `missions.json`. Cada sessão começa do zero e lê esse estado, em vez de arrastar uma
//! conversa cada vez maior. Quem anota o avanço é o agente (`agent_mission_manage`); quem decide a hora
//! de acordar, percebe que travou e fecha a missão é o código.
use super::guard::{self, load, locked, save};
use super::{account_has_quota, new_id, now_secs, pick_best_account_for_pool, scheduler, server, truncate_str, AiClient};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::atomic::Ordering;
use std::time::Duration;

pub(super) const FILE: &str = "missions.json";
const MAX_LOG: usize = 60;
/// Sessões seguidas sem avanço: na 2ª o agente replaneja, na 4ª a missão para e avisa.
const REPLAN: u32 = 2;
const STUCK: u32 = 4;
const MIN_EVERY: u64 = 60;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Step {
    id: u32,
    text: String,
    /// todo | doing | done | skipped
    status: String,
    note: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Entry { ts: u64, text: String }

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Mission {
    pub(super) id: String,
    pub(super) agent_id: String,
    title: String,
    goal: String,
    /// Como saber que acabou
    done_when: String,
    deadline: u64,
    /// active | checking | paused | blocked | done
    status: String,
    steps: Vec<Step>,
    log: Vec<Entry>,
    every_min: u64,
    next_run_at: u64,
    last_run_at: u64,
    last_conv: String,
    runs: u32,
    stuck: u32,
    /// Último avanço anotado pelo agente
    touched: u64,
    proof: String,
    created_at: u64,
    updated_at: u64,
}

pub(super) fn all(base: &Path) -> Vec<Mission> { load(&base.join(FILE)) }
fn edit<R>(base: &Path, f: impl FnOnce(&mut Vec<Mission>) -> R) -> R {
    locked(base, "missions", || {
        let mut l = all(base);
        let r = f(&mut l);
        save(&base.join(FILE), &l);
        r
    })
}
fn edit_one<R>(base: &Path, id: &str, f: impl FnOnce(&mut Mission) -> R) -> Option<R> {
    edit(base, |l| l.iter_mut().find(|m| m.id == id).map(|m| { m.updated_at = now_secs(); f(m) }))
}

impl Mission {
    fn note(&mut self, text: &str) {
        if text.trim().is_empty() { return; }
        self.log.push(Entry { ts: now_secs(), text: truncate_str(text.trim(), 600) });
        let over = self.log.len().saturating_sub(MAX_LOG);
        self.log.drain(..over);
    }
    fn plan(&mut self, v: &Value) {
        let Some(list) = v.as_array() else { return };
        let old = std::mem::take(&mut self.steps);
        self.steps = list.iter().take(30).filter_map(|x| {
            let text = x.as_str().or_else(|| x["text"].as_str())?.trim();
            (!text.is_empty()).then(|| truncate_str(text, 240))
        }).enumerate().map(|(i, text)| {
            // Replanejar não apaga o que já foi feito.
            let was = old.iter().find(|s| s.text == text);
            Step { id: i as u32 + 1, status: was.map_or("todo".into(), |s| s.status.clone()), note: was.map(|s| s.note.clone()).unwrap_or_default(), text }
        }).collect();
    }
    fn later(&mut self, min: u64) { self.next_run_at = now_secs() + min.clamp(MIN_EVERY, 10_080) * 60; }

    /// Uma anotação do agente, feita aqui ou no servidor (`ts` = quando aconteceu).
    fn apply(&mut self, a: &Value, ts: u64) -> Result<String, String> {
        let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
        match a["action"].as_str().unwrap_or("") {
            "plan" => {
                if a["steps"].as_array().is_none_or(|l| l.is_empty()) { return Err("Informe `steps` com as etapas.".into()); }
                self.plan(&a["steps"]);
                self.stuck = 0;
                self.note(&format!("Plano: {} etapas. {}", self.steps.len(), s("note")));
            }
            "progress" => {
                let st = s("stepStatus");
                if let Some(id) = a["stepId"].as_u64() {
                    let Some(x) = self.steps.iter_mut().find(|x| x.id as u64 == id) else { return Err(format!("Etapa {id} não existe. Use action=list.")) };
                    x.status = if matches!(st.as_str(), "todo" | "doing" | "done" | "skipped") { st } else { "done".into() };
                    x.note = truncate_str(&s("note"), 300);
                } else if s("note").is_empty() { return Err("Diga em `note` o que avançou.".into()); }
                self.note(&s("note"));
                if let Some(n) = a["nextInMinutes"].as_u64() { self.later(n); }
            }
            "finish" => {
                if s("proof").is_empty() { return Err("Informe `proof`: a evidência de que o critério de pronto foi cumprido.".into()); }
                self.proof = truncate_str(&s("proof"), 1500);
                self.status = "checking".into();
                self.note("Agente diz que terminou. Conferindo.");
            }
            "block" => {
                self.status = "blocked".into();
                self.note(&format!("Travou: {}", s("note")));
            }
            _ => return Err("Ação inválida.".into()),
        }
        self.touched = self.touched.max(ts);
        Ok(self.view())
    }

    fn view(&self) -> String {
        let mut o = format!("## {} (`{}`) · {}\nObjetivo: {}\nPronto quando: {}\n", self.title, self.id, match self.status.as_str() {
            "active" => "em andamento", "checking" => "em conferência", "paused" => "pausada", "blocked" => "travada", _ => "concluída" }, self.goal, self.done_when);
        if self.deadline > 0 { o.push_str(&format!("Prazo: {}{}\n", scheduler::format_local_short(self.deadline), if self.deadline < now_secs() { " (VENCIDO)" } else { "" })); }
        if self.steps.is_empty() { o.push_str("Plano: ainda não existe.\n"); } else {
            o.push_str("Plano:\n");
            for s in &self.steps {
                o.push_str(&format!("{}. [{}] {}{}\n", s.id, match s.status.as_str() { "done" => "feito", "doing" => "fazendo", "skipped" => "pulado", _ => "a fazer" }, s.text,
                    if s.note.is_empty() { String::new() } else { format!(" — {}", s.note) }));
            }
        }
        if !self.log.is_empty() {
            o.push_str("Diário (mais novo por último):\n");
            for e in self.log.iter().rev().take(12).rev() { o.push_str(&format!("- {}: {}\n", scheduler::format_local_short(e.ts), e.text)); }
        }
        o
    }

    fn prompt(&self) -> String {
        let mut p = format!("Sessão de trabalho numa missão sua. O estado abaixo é tudo que você tem das sessões anteriores.\n\n{}\n", self.view());
        if self.steps.is_empty() {
            p.push_str("Comece montando o plano com `agent_mission_manage` (action=plan): etapas pequenas, cada uma verificável. Depois já faça a primeira.\n");
        } else if self.stuck >= REPLAN {
            p.push_str(&format!("As últimas {} sessões não avançaram. Não repita a mesma tentativa: descubra por que travou e refaça o plano (action=plan). Se só o usuário destrava, use action=block e diga exatamente o que precisa dele.\n", self.stuck));
        } else {
            p.push_str("Faça a próxima etapa que dá para fazer agora. Uma ou duas etapas bem feitas valem mais que muitas pela metade.\n");
        }
        p.push_str("Antes de encerrar, registre com action=progress o que fez, o que descobriu e o que vem depois: a próxima sessão só vê isso. \
Se depende de alguém ou de uma data, diga em `nextInMinutes` quando vale voltar. Só use action=finish com a prova de que o critério de pronto foi cumprido; outro modelo vai conferir.\n\
Mensagem final: só o que interessa ao usuário (avanço real, decisão, bloqueio ou conclusão). Avanço pequeno de rotina: responda só [[silencio]].");
        p
    }
}

/// Missões do agente, para ele saber delas em qualquer conversa.
pub(super) fn brief(base: &Path, agent: &str) -> String {
    let l: Vec<String> = all(base).iter().filter(|m| m.agent_id == agent && m.status != "done").take(8).map(|m| {
        let done = m.steps.iter().filter(|s| matches!(s.status.as_str(), "done" | "skipped")).count();
        format!("- `{}` {} · {} · {done}/{} etapas", m.id, m.title, m.status, m.steps.len())
    }).collect();
    if l.is_empty() { String::new() } else { format!("\n## Suas missões\n{}\n", l.join("\n")) }
}

/// Uma ação do cartão foi decidida: a missão que esperava por ela volta logo.
pub(super) fn nudge(base: &Path, conv: &str) {
    if conv.is_empty() || !all(base).iter().any(|m| m.last_conv == conv && m.status == "active") { return; }
    edit(base, |l| for m in l.iter_mut().filter(|m| m.last_conv == conv && m.status == "active") { m.next_run_at = m.next_run_at.min(now_secs() + 60); });
}

// ───────────────────────────── motor ─────────────────────────────

pub(super) fn start(client: AiClient) {
    let _ = std::thread::Builder::new().name("solas-ai-missions".into()).spawn(move || {
        while !client.shutdown_flag.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_secs(15));
            // O servidor pode ter avançado a missão com o PC desligado: primeiro recebe, depois age.
            if server::ready(&client.base_dir) { close_loose(&client); tick(&client); }
        }
    });
}

fn tick(client: &AiClient) {
    let base = &client.base_dir;
    let now = now_secs();
    let Some(m) = all(base).into_iter().filter(|m| m.status == "active" && m.next_run_at <= now).min_by_key(|m| m.next_run_at) else { return };
    let state = {
        let Ok(st) = client.state.lock() else { return };
        // Uma missão por vez: elas não competem com a conversa nem entre si.
        if st.active_schedule_runs.keys().any(|k| k.starts_with("mission_")) { return; }
        st.agents.iter().find(|a| a.id == m.agent_id).map(|ag| st.accounts.iter().find(|a| a.id == ag.account_id)
            .is_none_or(|a| account_has_quota(a) || pick_best_account_for_pool(&st.accounts, &a.provider, &a.pool_id, now).is_some_and(|b| account_has_quota(&b))))
    };
    match state {
        None => { edit_one(base, &m.id, |m| { m.status = "paused".into(); m.note("O agente dono foi removido."); }); return; }
        Some(false) => { edit_one(base, &m.id, |m| m.next_run_at = now + 1800); return; }
        Some(true) => {}
    }
    if server::schedules_on_hub(base) && !server::claim(base, &m.id, m.next_run_at) {
        edit_one(base, &m.id, |m| m.later(m.every_min));
        return;
    }
    run(client, &m);
}

fn task(m: &Mission) -> Option<scheduler::ScheduledTask> {
    let now = now_secs();
    serde_json::from_value(json!({ "id": m.id, "name": m.title, "prompt": m.prompt(), "enabled": true, "agentId": m.agent_id,
        "schedule": { "kind": "interval", "intervalValue": m.every_min, "intervalUnit": "minutes" },
        "nextRunAt": m.next_run_at, "notifyOnDone": true, "createdAt": now, "updatedAt": now })).ok()
}

fn run(client: &AiClient, m: &Mission) {
    let base = &client.base_dir;
    let Some(t) = task(m) else { return };
    edit_one(base, &m.id, |m| { m.last_run_at = now_secs(); m.runs += 1; m.later(m.every_min); });
    AiClient::execute_task(client.clone(), t, "mission", Value::Null);
    if let Some(conv) = client.state.lock().ok().and_then(|s| s.active_schedule_runs.get(&m.id).cloned()) {
        edit_one(base, &m.id, |m| m.last_conv = conv);
    }
}

/// O que conferir quando o agente diz que a missão acabou.
pub(super) fn claim_text(base: &Path, id: &str) -> Option<String> {
    all(base).into_iter().find(|m| m.id == id && m.status == "checking")
        .map(|m| format!("Encerrar a missão. O critério de pronto foi cumprido?\n\n{}\nProva apresentada: {}", m.view(), m.proof))
}

/// Fim de uma sessão. Devolve o que o usuário precisa saber além da mensagem do agente (`quiet` = não houve).
pub(super) fn run_done(base: &Path, id: &str, failed: bool, quiet: bool, review: Option<&guard::Review>) -> Option<String> {
    edit_one(base, id, |m| {
        if m.status == "checking" {
            match review {
                Some(r) if !r.ok => {
                    m.status = "active".into();
                    m.note(&format!("Revisor não aceitou: {}", r.note));
                    m.next_run_at = now_secs() + 300;
                    return Some(format!("Achei que **{}** tinha terminado, mas a conferência apontou: {} Vou continuar.", m.title, r.note));
                }
                r => {
                    m.status = "done".into();
                    m.note(if r.is_some() { "Concluída e conferida." } else { "Concluída, sem conferência de outro modelo." });
                    return Some(if quiet { format!("Missão concluída: **{}**.\n\n{}", m.title, m.proof) } else { format!("Missão concluída: **{}**.", m.title) });
                }
            }
        }
        // Falha de conta ou de rede não é falta de avanço.
        if failed || m.status != "active" { return None; }
        if m.touched >= m.last_run_at { m.stuck = 0; return None; }
        m.stuck += 1;
        if m.stuck < STUCK { return None; }
        m.status = "blocked".into();
        m.note("Parou: várias sessões sem avançar.");
        Some(format!("A missão **{}** travou: {} sessões seguidas sem avançar. Parei para não gastar sua cota à toa. Me diga como seguir ou retome quando quiser.", m.title, m.stuck))
    }).flatten()
}

// ───────────────────────────── servidor ─────────────────────────────

pub(super) fn for_hub(base: &Path) -> Vec<(scheduler::ScheduledTask, u64)> {
    all(base).iter().filter(|m| m.status == "active").filter_map(|m| task(m).map(|t| (t, m.touched))).collect()
}

/// Sessão que rodou no servidor: refaz aqui o que o agente anotou lá.
pub(super) fn from_hub(base: &Path, id: &str, run: &Value, conv: &str, quiet: bool) -> Option<String> {
    let started = run["startedAt"].as_u64().unwrap_or(0);
    edit_one(base, id, |m| {
        if matches!(m.status.as_str(), "done" | "paused") { return; }
        m.last_run_at = m.last_run_at.max(started);
        m.runs += 1;
        m.last_conv = conv.into();
        m.later(m.every_min);
        for op in run["missionOps"].as_array().into_iter().flatten() {
            let ts = op["ts"].as_u64().unwrap_or(started);
            let _ = m.apply(op, ts);
            // Mesmo recusada, a anotação já foi vista: o servidor não deve repeti-la à próxima sessão.
            m.touched = m.touched.max(ts);
        }
    })?;
    let review = run["check"]["ok"].as_bool().map(|ok| guard::Review { ok, note: run["check"]["note"].as_str().unwrap_or("").into(), model: String::new() });
    run_done(base, id, !run["error"].is_null(), quiet, review.as_ref())
}

// ───────────────────────────── ferramenta e tela ─────────────────────────────

fn fill(m: &mut Mission, v: &Value) -> Result<(), String> {
    let set = |k: &str, f: &mut String, n: usize| if let Some(s) = v[k].as_str() { *f = truncate_str(s.trim(), n); };
    set("title", &mut m.title, 80);
    set("goal", &mut m.goal, 1500);
    set("doneWhen", &mut m.done_when, 600);
    if m.goal.is_empty() { return Err("Diga o objetivo em `goal`.".into()); }
    if m.done_when.is_empty() { return Err("Diga em `doneWhen` como saber que acabou.".into()); }
    if m.title.is_empty() { m.title = truncate_str(&m.goal, 48); }
    if let Some(d) = v["deadlineInDays"].as_f64() { m.deadline = if d > 0.0 { now_secs() + (d * 86400.0) as u64 } else { 0 }; }
    if let Some(e) = v["everyMin"].as_u64() { m.every_min = e.clamp(MIN_EVERY, 10_080); }
    if m.every_min == 0 { m.every_min = 720; }
    Ok(())
}

fn create(base: &Path, agent: &str, v: &Value) -> Result<Mission, String> {
    let now = now_secs();
    let mut m = Mission { id: new_id("mission"), agent_id: agent.into(), status: "active".into(), created_at: now, updated_at: now, next_run_at: now + 30, ..Default::default() };
    fill(&mut m, v)?;
    m.plan(&v["steps"]);
    let out = m.clone();
    edit(base, |l| {
        if l.iter().filter(|x| x.agent_id == agent && x.status == "active").count() >= 5 { return Err("Este agente já tem 5 missões ativas. Conclua ou pause uma.".to_string()); }
        l.push(m);
        Ok(())
    })?;
    Ok(out)
}

fn resume(m: &mut Mission) {
    m.status = "active".into();
    m.stuck = 0;
    m.next_run_at = now_secs() + 15;
}

pub(super) fn handle(client: &AiClient, op: &str, v: &Value) {
    let base = &client.base_dir;
    let id = v["id"].as_str().unwrap_or("");
    let res = match op {
        "guardMissionSave" if id.is_empty() => create(base, v["agentId"].as_str().unwrap_or(""), v).map(|_| ()),
        "guardMissionSave" => edit_one(base, id, |m| fill(m, v)).unwrap_or(Ok(())),
        "guardMissionPause" => { edit_one(base, id, |m| m.status = "paused".into()); Ok(()) }
        "guardMissionResume" => { edit_one(base, id, resume); Ok(()) }
        "guardMissionDelete" => { edit(base, |l| l.retain(|m| m.id != id)); Ok(()) }
        _ => return,
    };
    match res {
        Ok(()) if op == "guardMissionSave" => client.emit_ev("guardMissionSaved", json!({})),
        Err(e) => client.emit_ev("guardError", json!({ "msg": e })),
        _ => {}
    }
}

pub(super) fn tool_def() -> Value {
    json!({
        "name": "agent_mission_manage",
        "title": "Manage Missions (long-running goals)",
        "description": "Your missions: goals that take days, worked on a little at a time in automatic sessions until the done criterion is met. Use when the user gives you an outcome to reach rather than a one-off task ('me ajuda a fechar 3 clientes este mês', 'cuida disso até sair'). Agree on goal and done criterion with the user before create. plan replaces the steps; progress records what happened (always do it before ending a session); finish needs proof and is checked by another model; block when only the user can unblock it.",
        "inputSchema": { "type": "object", "required": ["action"], "properties": {
            "action": { "type": "string", "enum": ["list", "create", "update", "plan", "progress", "finish", "block", "pause", "resume", "delete"] },
            "id": { "type": "string", "description": "Mission id (all except list/create)" },
            "title": { "type": "string" },
            "goal": { "type": "string", "description": "The outcome, in the user's language" },
            "doneWhen": { "type": "string", "description": "Verifiable criterion that proves it is done" },
            "deadlineInDays": { "type": "number", "description": "0 removes the deadline" },
            "everyMin": { "type": "integer", "minimum": 60, "maximum": 10080, "description": "Minutes between sessions (default 720)" },
            "steps": { "type": "array", "items": { "type": "string" }, "description": "Small verifiable steps, in order (create/plan)" },
            "stepId": { "type": "integer" }, "stepStatus": { "type": "string", "enum": ["todo", "doing", "done", "skipped"] },
            "note": { "type": "string", "description": "What was done, found or is missing (progress/block)" },
            "nextInMinutes": { "type": "integer", "minimum": 60, "description": "When it is worth coming back (progress)" },
            "proof": { "type": "string", "description": "Evidence for the done criterion: links, ids, numbers (finish)" }
        } }
    })
}

pub(super) fn tool(base: &Path, agent: &str, a: &Value) -> (String, bool) {
    let id = a["id"].as_str().unwrap_or("");
    let action = a["action"].as_str().unwrap_or("list");
    if action == "list" {
        let l: Vec<String> = all(base).iter().filter(|m| m.agent_id == agent && (id.is_empty() || m.id == id)).map(Mission::view).collect();
        return (if l.is_empty() { "Nenhuma missão ainda.".into() } else { l.join("\n") }, false);
    }
    let out = if action == "create" { create(base, agent, a).map(|m| format!("Missão criada. A primeira sessão começa em instantes.\n\n{}", m.view())) } else {
        if !all(base).iter().any(|m| m.id == id && m.agent_id == agent) { return ("Missão não encontrada. Use action=list.".into(), true); }
        match action {
            "update" => edit_one(base, id, |m| fill(m, a).map(|_| m.view())),
            "pause" => edit_one(base, id, |m| { m.status = "paused".into(); Ok(m.view()) }),
            "resume" => edit_one(base, id, |m| { resume(m); Ok(m.view()) }),
            "delete" => { edit(base, |l| l.retain(|m| m.id != id)); Some(Ok("Missão removida.".into())) }
            _ => edit_one(base, id, |m| m.apply(a, now_secs())),
        }.unwrap_or_else(|| Err("Missão não encontrada.".into()))
    };
    match out { Ok(t) => (t, false), Err(e) => (e, true) }
}

/// Missão encerrada pelo agente numa conversa comum: ninguém conferiu ainda.
fn close_loose(client: &AiClient) {
    let base = &client.base_dir;
    let Some(m) = all(base).into_iter().find(|m| m.status == "checking" && m.updated_at + 20 < now_secs()
        && client.state.lock().is_ok_and(|s| !s.active_schedule_runs.contains_key(&m.id))) else { return };
    let r = guard::config(base).verify.then(|| claim_text(base, &m.id))
        .flatten().and_then(|t| guard::review(client, "", &t, &m.proof, &[], &m.last_conv));
    if let Some(text) = run_done(base, &m.id, false, true, r.as_ref()) {
        client.deliver(&m.agent_id, text, json!({ "kind": "mission", "name": m.title }), None, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(n: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("solas_missions_{n}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn new(b: &Path) -> String {
        create(b, "ag1", &json!({ "goal": "Fechar 3 clientes", "doneWhen": "3 contratos assinados", "steps": ["listar", "contatar"] })).unwrap().id
    }
    fn get(b: &Path, id: &str) -> Mission { all(b).into_iter().find(|m| m.id == id).unwrap() }
    fn session(b: &Path, id: &str) { edit_one(b, id, |m| { m.last_run_at = now_secs() + 5; }); }

    #[test]
    fn plano_guarda_o_feito_e_so_o_dono_mexe() {
        let b = dir("plan");
        let id = new(&b);
        assert!(tool(&b, "ag2", &json!({ "action": "progress", "id": id, "note": "x" })).1);
        assert!(!tool(&b, "ag1", &json!({ "action": "progress", "id": id, "stepId": 1, "note": "12 nomes" })).1);
        tool(&b, "ag1", &json!({ "action": "plan", "id": id, "steps": ["listar", "ligar", "propor"] }));
        let m = get(&b, &id);
        assert_eq!((m.steps.len(), m.steps[0].status.as_str(), m.steps[1].status.as_str()), (3, "done", "todo"));
        assert!(tool(&b, "ag1", &json!({ "action": "create", "goal": "sem critério" })).1);
    }

    #[test]
    fn sem_avanco_replaneja_e_depois_para() {
        let b = dir("stuck");
        let id = new(&b);
        for i in 1..=STUCK {
            session(&b, &id);
            let msg = run_done(&b, &id, false, true, None);
            assert_eq!(msg.is_some(), i == STUCK);
            if i == REPLAN { assert!(get(&b, &id).prompt().contains("refaça o plano")); }
        }
        assert_eq!(get(&b, &id).status, "blocked");
        edit_one(&b, &id, resume);
        session(&b, &id);
        run_done(&b, &id, true, true, None);
        assert_eq!(get(&b, &id).stuck, 0, "falha de rede não conta como travada");
    }

    #[test]
    fn so_fecha_depois_de_conferir() {
        let b = dir("done");
        let id = new(&b);
        assert!(tool(&b, "ag1", &json!({ "action": "finish", "id": id })).1, "sem prova não termina");
        tool(&b, "ag1", &json!({ "action": "finish", "id": id, "proof": "2 contratos" }));
        assert!(claim_text(&b, &id).unwrap().contains("2 contratos"));
        run_done(&b, &id, false, true, Some(&guard::Review { ok: false, note: "falta 1".into(), model: String::new() }));
        assert_eq!(get(&b, &id).status, "active");
        tool(&b, "ag1", &json!({ "action": "finish", "id": id, "proof": "3 contratos" }));
        run_done(&b, &id, false, true, Some(&guard::Review { ok: true, note: String::new(), model: String::new() }));
        assert_eq!(get(&b, &id).status, "done");
    }

    #[test]
    fn servidor_devolve_o_que_anotou() {
        let b = dir("hub");
        let id = new(&b);
        let run = json!({ "startedAt": now_secs(), "error": null, "missionOps": [{ "action": "progress", "stepId": 1, "note": "feito no servidor", "ts": now_secs() }] });
        assert!(from_hub(&b, &id, &run, "run_3", true).is_none());
        let m = get(&b, &id);
        assert_eq!((m.steps[0].status.as_str(), m.stuck, m.last_conv.as_str()), ("done", 0, "run_3"));
        nudge(&b, "run_3");
        assert!(get(&b, &id).next_run_at <= now_secs() + 60);
    }
}

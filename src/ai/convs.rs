//! Vida das conversas: lixeira, resgate de arquivo cortado, busca no conteúdo, ramificar, tentar de novo com
//! outro modelo, favoritas, comparar modelos, uso e a biblioteca de prompts.
use super::*;

const TRASH_DAYS: u64 = 30;
const HITS: usize = 40;

fn dir(base: &Path) -> PathBuf { base.join("convs") }
fn trash(base: &Path) -> PathBuf { dir(base).join("lixeira") }
fn file(base: &Path, id: &str) -> PathBuf { dir(base).join(format!("{id}.json")) }
/// O id vira nome de arquivo.
fn safe(id: &str) -> bool { !id.is_empty() && id.len() < 120 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') }

// ───────────────────────────── abrir e resgatar ─────────────────────────────

/// Um arquivo cortado no meio ainda tem as primeiras mensagens inteiras.
fn rescue(raw: &str) -> Option<AiConversation> {
    let at = raw.find("\"messages\"")?;
    let mut c: AiConversation = serde_json::from_str(&format!("{}\"messages\": []}}", &raw[..at])).ok()?;
    let mut rest = raw[at..].split_once('[')?.1;
    loop {
        rest = rest.trim_start_matches(|x: char| x.is_whitespace() || x == ',');
        let mut it = serde_json::Deserializer::from_str(rest).into_iter::<AiMessage>();
        let Some(Ok(m)) = it.next() else { break };
        let n = it.byte_offset();
        c.messages.push(m);
        rest = &rest[n..];
    }
    (!c.messages.is_empty()).then_some(c)
}

static RESCUED: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub(super) fn load(base: &Path) -> HashMap<String, AiConversation> {
    let mut map = HashMap::new();
    for ent in std::fs::read_dir(dir(base)).into_iter().flatten().flatten() {
        let p = ent.path();
        if p.extension().and_then(|e| e.to_str()) != Some("json") { continue; }
        // Comparação de modelos é passageira: o que sobrou de uma sessão interrompida não volta.
        if ent.file_name().to_string_lossy().starts_with("cmp_") { let _ = std::fs::remove_file(&p); continue; }
        // Arquivo que não abriu agora (antivírus, disco) não é arquivo estragado.
        let Ok(b) = std::fs::read(&p) else { continue };
        let raw = String::from_utf8_lossy(&b);
        if let Ok(c) = serde_json::from_str::<AiConversation>(&raw) {
            map.insert(c.id.clone(), c);
            continue;
        }
        let found = rescue(&raw);
        crate::store::set_aside(&p);
        if let Some(c) = found {
            AiClient::save_conversation(base, &c);
            if let Ok(mut l) = RESCUED.lock() { l.push(c.title.clone()); }
            map.insert(c.id.clone(), c);
        }
    }
    clean(base);
    map
}

pub(super) fn ready(client: &AiClient) {
    let titles = RESCUED.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or_default();
    if !titles.is_empty() { client.emit_ev("convRescued", json!({ "titles": titles })); }
}

// ───────────────────────────── lixeira ─────────────────────────────

fn age(p: &Path) -> u64 {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs())
}

fn clean(base: &Path) {
    let old = now_secs().saturating_sub(TRASH_DAYS * 86400);
    for f in std::fs::read_dir(trash(base)).into_iter().flatten().flatten() {
        if age(&f.path()) < old { let _ = std::fs::remove_file(f.path()); }
    }
}

/// Tira da lista e guarda por 30 dias. Conversa vazia some de vez.
pub(super) fn bin(st: &mut InnerState, base: &Path, id: &str) -> bool {
    let Some(c) = st.conversations.remove(id) else { return false };
    if c.messages.is_empty() || !safe(id) { AiClient::delete_conversation_file(base, id); return false; }
    let _ = std::fs::create_dir_all(trash(base));
    // Regrava em vez de mover: a data do arquivo é a da exclusão, e a versão é a da memória.
    let kept = serde_json::to_string_pretty(&c).is_ok_and(|s| crate::store::write(&trash(base).join(format!("{id}.json")), s).is_ok());
    if kept { AiClient::delete_conversation_file(base, id); } else { st.conversations.insert(id.into(), c); }
    kept
}

fn binned(base: &Path) -> Vec<Value> {
    let mut l: Vec<(u64, Value)> = std::fs::read_dir(trash(base)).into_iter().flatten().flatten().filter_map(|f| {
        let c: AiConversation = serde_json::from_str(&std::fs::read_to_string(f.path()).ok()?).ok()?;
        let at = age(&f.path());
        Some((at, json!({ "id": c.id, "title": c.title, "provider": c.provider, "count": c.messages.len(), "goneAt": at,
            "days": TRASH_DAYS.saturating_sub(now_secs().saturating_sub(at) / 86400) })))
    }).collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.0));
    l.into_iter().map(|x| x.1).collect()
}

fn restore(client: &AiClient, id: &str) -> Result<(), String> {
    if !safe(id) { return Err("Conversa inválida.".into()); }
    let p = trash(&client.base_dir).join(format!("{id}.json"));
    let raw = std::fs::read_to_string(&p).map_err(|_| "Esta conversa não está mais na lixeira.")?;
    let mut c: AiConversation = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let mut st = client.state.lock().map_err(|_| "Tente de novo.")?;
    // O projeto, a conversa-mãe ou o agente podem ter sido excluídos nesse meio-tempo.
    if !st.projects.iter().any(|x| x.id == c.project_id) { c.project_id.clear(); }
    if !st.conversations.contains_key(&c.parent_id) { c.parent_id.clear(); }
    if !st.agents.iter().any(|a| a.id == c.agent_id) { c.agent_id.clear(); }
    AiClient::save_conversation(&client.base_dir, &c);
    if !file(&client.base_dir, id).exists() { return Err("Não consegui gravar a conversa. Confira o espaço em disco.".into()); }
    let _ = std::fs::remove_file(p);
    st.conversations.insert(id.into(), c);
    Ok(())
}

// ───────────────────────────── busca no conteúdo ─────────────────────────────

/// Uma letra vira exatamente uma letra: a posição achada vale no texto original.
fn flat(s: &str) -> String {
    s.chars().map(|c| {
        let l = c.to_lowercase().next().unwrap_or(c);
        autonomy::fold(l.encode_utf8(&mut [0; 4])).chars().next().unwrap_or(l)
    }).collect()
}

/// Texto já sem acento por mensagem, para a segunda busca não refazer o trabalho.
static FLAT: std::sync::LazyLock<Mutex<HashMap<String, (usize, Arc<str>)>>> = std::sync::LazyLock::new(Default::default);

fn flat_of(m: &AiMessage) -> Arc<str> {
    let mut g = FLAT.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((n, t)) = g.get(&m.id) { if *n == m.content.len() { return t.clone(); } }
    let t: Arc<str> = flat(&m.content).into();
    g.insert(m.id.clone(), (m.content.len(), t.clone()));
    t
}

/// Trecho em volta do primeiro termo: antes, achado e depois.
fn snippet(text: &str, flat: &str, term: &str) -> Option<[String; 3]> {
    let at = flat[..flat.find(term)?].chars().count();
    let len = term.chars().count();
    let line = |s: String| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let pre: String = text.chars().skip(at.saturating_sub(44)).take(at.min(44)).collect();
    let hit: String = text.chars().skip(at).take(len).collect();
    let post: String = text.chars().skip(at + len).take(130).collect();
    let (sp, ep) = (pre.ends_with(char::is_whitespace), post.starts_with(char::is_whitespace));
    Some([format!("{}{}{}", if at > 44 { "…" } else { "" }, line(pre), if sp { " " } else { "" }), hit, format!("{}{}", if ep { " " } else { "" }, line(post))])
}

fn find(client: &AiClient, q: &str) -> Vec<Value> {
    let q = flat(q);
    let mut terms: Vec<&str> = q.split_whitespace().collect();
    // O termo mais longo é o mais raro: descarta rápido e rende o melhor trecho.
    terms.sort_by_key(|t| std::cmp::Reverse(t.len()));
    let Some(main) = terms.first().copied() else { return Vec::new() };
    let mut ids: Vec<(u64, String)> = client.state.lock().map(|st| st.conversations.values()
        .filter(|c| !c.id.starts_with("cmp_")).map(|c| (c.updated_at, c.id.clone())).collect()).unwrap_or_default();
    ids.sort_by(|a, b| b.cmp(a));
    let mut out = Vec::new();
    for (_, id) in ids {
        if out.len() >= HITS { break; }
        // Trava curta, uma conversa por vez: a resposta em andamento não espera a busca.
        let Ok(st) = client.state.lock() else { break };
        let Some(c) = st.conversations.get(&id) else { continue };
        let mut n = 0;
        let mut best = None;
        for m in c.messages.iter().rev().filter(|m| !m.content.is_empty()) {
            let f = flat_of(m);
            if !terms.iter().all(|t| f.contains(t)) { continue; }
            n += 1;
            if best.is_none() {
                best = snippet(&m.content, &f, main).map(|s| json!({ "convId": c.id, "title": c.title, "agentId": c.agent_id, "provider": c.provider,
                    "msgId": m.id, "role": m.role, "ts": m.ts, "text": s }));
            }
        }
        if let Some(mut b) = best { b["count"] = json!(n); out.push(b); }
    }
    // O texto preparado acelera a próxima letra digitada, mas não pode morar na memória para sempre.
    if let Ok(mut g) = FLAT.lock() { if g.values().map(|x| x.1.len()).sum::<usize>() > 24 << 20 { *g = HashMap::new(); } }
    out
}

// ───────────────────────────── ramificar, tentar de novo e versões ─────────────────────────────

/// A sessão da CLI lembra de outro caminho: a próxima mensagem recomeça com o histórico que ficou.
pub(super) fn fresh(c: &mut AiConversation) {
    c.cli_session_id.clear();
    c.cli_session_account_id.clear();
    c.cli_session_cwd.clear();
    c.ctx_used = 0;
}

fn fork(client: &AiClient, id: &str, msg: &str, title: &str) -> Result<String, String> {
    let mut st = client.state.lock().map_err(|_| "Tente de novo.")?;
    let src = st.conversations.get(id).ok_or("Conversa não encontrada.")?;
    let at = if msg.is_empty() { src.messages.len() } else { src.messages.iter().position(|m| m.id == msg).ok_or("Mensagem não encontrada.")? + 1 };
    let mut c = src.clone();
    fresh(&mut c);
    c.messages.truncate(at);
    // Ids novos: o cérebro e os pontos de volta são por mensagem.
    for m in &mut c.messages { m.id = new_id("msg"); m.alts.clear(); m.starred = false; }
    if c.messages.is_empty() { return Err("Ainda não há o que ramificar.".into()); }
    c.id = new_id("conv");
    let compared = src.id.starts_with("cmp_");
    if compared { c.perm_mode = default_perm_mode(); }
    c.title = if compared { src.title.clone() } else if title.is_empty() { format!("{} · ramo", truncate_str(src.title.trim_end_matches(" · ramo"), 60)) } else { title.into() };
    c.title_pending = Some(false);
    c.agent_id.clear();
    c.parent_id.clear();
    c.queue.clear();
    c.pinned = false;
    c.created_at = now_secs();
    c.updated_at = c.created_at;
    let new = c.id.clone();
    AiClient::save_conversation(&client.base_dir, &c);
    st.conversations.insert(new.clone(), c);
    Ok(new)
}

/// Versões anteriores à espera da resposta nova (por conversa).
static VERSIONS: Mutex<Vec<(String, Vec<AiMessage>)>> = Mutex::new(Vec::new());

pub(super) fn take_versions(conv: &str) -> Vec<AiMessage> {
    let Ok(mut v) = VERSIONS.lock() else { return Vec::new() };
    v.iter().position(|x| x.0 == conv).map(|i| v.remove(i).1).unwrap_or_default()
}

/// Separa a resposta das versões que ela carrega.
fn unpack(mut m: AiMessage) -> Vec<AiMessage> {
    let mut l = std::mem::take(&mut m.alts);
    l.push(m);
    l.sort_by(|a, b| (a.ts, &a.id).cmp(&(b.ts, &b.id)));
    l
}

fn retry(client: &AiClient, v: &Value) -> Result<(), String> {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let id = s("convId");
    let (ask, tail, project, agent, cwd, perm) = {
        let mut st = client.state.lock().map_err(|_| "Tente de novo.")?;
        if st.active_runs.contains_key(&id) { return Err("Espere a resposta terminar.".into()); }
        let c = st.conversations.get_mut(&id).ok_or("Conversa não encontrada.")?;
        if !c.queue.is_empty() { return Err("Há mensagens na fila. Envie ou apague antes de tentar de novo.".into()); }
        let at = c.messages.iter().rposition(|m| m.role == "user").ok_or("Não há pergunta para refazer.")?;
        if !c.messages.iter().skip(at).any(|m| m.id == s("msgId")) { return Err("Só dá para refazer a última resposta. Para voltar mais, ramifique a conversa.".into()); }
        let tail = c.messages.split_off(at);
        fresh(c);
        (tail[0].clone(), tail, c.project_id.clone(), c.agent_id.clone(), c.cwd.clone(), c.perm_mode.clone())
    };
    // Resposta que só deu erro não vira versão.
    let old: Vec<AiMessage> = tail.iter().skip(1).filter(|m| m.role == "assistant").cloned().flat_map(unpack)
        .filter(|m| m.error.is_none() && !m.content.trim().is_empty()).collect();
    if let Ok(mut l) = VERSIONS.lock() { l.retain(|x| x.0 != id); l.push((id.clone(), old)); }
    let sent = client.op_send_message(id.clone(), String::new(), String::new(), project, agent, ask.content.clone(), s("accountId"), s("model"),
        cwd, perm, s("effort"), ask.attachments.clone(), "", false);
    if sent { return Ok(()); }
    take_versions(&id);
    if let Ok(mut st) = client.state.lock() {
        if let Some(c) = st.conversations.get_mut(&id) {
            c.messages.extend(tail);
            AiClient::save_conversation(&client.base_dir, c);
        }
    }
    Err("Não consegui reenviar. Confira a assinatura escolhida.".into())
}

fn show_version(client: &AiClient, id: &str, msg: &str, to: usize) -> Result<Value, String> {
    let mut st = client.state.lock().map_err(|_| "Tente de novo.")?;
    if st.active_runs.contains_key(id) { return Err("Espere a resposta terminar.".into()); }
    let c = st.conversations.get_mut(id).ok_or("Conversa não encontrada.")?;
    if c.messages.last().is_none_or(|m| m.id != msg) { return Err("A conversa já continuou desta resposta. Ramifique para seguir por outra versão.".into()); }
    let mut all = unpack(c.messages.pop().unwrap());
    let mut now = all.remove(to.min(all.len() - 1));
    now.alts = all;
    c.messages.push(now.clone());
    fresh(c);
    AiClient::save_conversation(&client.base_dir, c);
    Ok(json!({ "convId": id, "old": msg, "msg": now }))
}

// ───────────────────────────── favoritas ─────────────────────────────

fn starred(st: &InnerState) -> Vec<Value> {
    let mut l: Vec<(u64, Value)> = st.conversations.values().flat_map(|c| c.messages.iter().filter(|m| m.starred).map(move |m| (m.ts, json!({
        "convId": c.id, "title": c.title, "agentId": c.agent_id, "msgId": m.id, "role": m.role, "ts": m.ts,
        "provider": m.provider, "model": m.model, "text": truncate_str(m.content.trim(), 420) })))).collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.0));
    l.into_iter().map(|x| x.1).collect()
}

// ───────────────────────────── uso ─────────────────────────────

/// Soma por dia, conta e modelo. A tela agrupa como quiser.
fn usage(st: &InnerState, days: u64) -> Value {
    let off = scheduler::local_utc_offset_secs();
    let day = |ts: u64| (ts as i64 + off).div_euclid(86400);
    let first = day(now_secs()) - days as i64 + 1;
    let mut rows: HashMap<(i64, &str, &str), (u64, u64, u64, u64, &str, &str)> = HashMap::new();
    let mut top: Vec<(u64, &str, &str)> = Vec::new();
    for c in st.conversations.values() {
        let mut sum = 0;
        for m in c.messages.iter().flat_map(|m| std::iter::once(m).chain(m.alts.iter())).filter(|m| m.role == "assistant" && day(m.ts) >= first) {
            let r = rows.entry((day(m.ts), &m.account_id, &m.model)).or_insert((0, 0, 0, 0, &m.account_label, &m.provider));
            r.0 += m.tokens_in; r.1 += m.tokens_out; r.2 += 1; r.3 += m.duration_ms;
            sum += m.tokens_out;
        }
        if sum > 0 { top.push((sum, &c.id, &c.title)); }
    }
    top.sort_by(|a, b| b.cmp(a));
    json!({ "days": days, "first": first,
        "rows": rows.into_iter().map(|((d, a, m), (i, o, n, ms, l, p))| json!({ "day": d, "accountId": a, "label": l, "provider": p, "model": m, "in": i, "out": o, "turns": n, "ms": ms })).collect::<Vec<_>>(),
        "top": top.into_iter().take(6).map(|(n, id, t)| json!({ "convId": id, "title": t, "out": n })).collect::<Vec<_>>() })
}

// ───────────────────────────── biblioteca de prompts ─────────────────────────────

fn prompts(base: &Path) -> Vec<Value> {
    crate::store::read(&base.join("prompt_library.json")).and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn edit_prompts(client: &AiClient, f: impl FnOnce(&mut Vec<Value>)) {
    static ONE: Mutex<()> = Mutex::new(());
    let _g = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let mut l = prompts(&client.base_dir);
    f(&mut l);
    let ok = serde_json::to_string_pretty(&l).is_ok_and(|s| crate::store::save(&client.base_dir.join("prompt_library.json"), s));
    if !ok { client.emit_ev("convError", json!({ "msg": "Não consegui salvar o prompt. Confira o espaço em disco." })); }
    client.emit_ev("prompts", json!({ "items": l }));
}

// ───────────────────────────── operações ─────────────────────────────

pub(super) fn handle(client: &AiClient, op: &str, v: &Value) {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let base = client.base_dir.clone();
    let fail = |e: String| client.emit_ev("convError", json!({ "msg": e }));
    match op {
        "convTrash" => client.emit_ev("convTrash", json!({ "items": binned(&base) })),
        "convRestore" => match restore(client, &s("convId")) {
            Ok(()) => {
                client.emit_conversations();
                client.emit_ev("convRestored", json!({ "convId": s("convId"), "open": v["open"] == true }));
                client.emit_ev("convTrash", json!({ "items": binned(&base) }));
            }
            Err(e) => fail(e),
        },
        "convPurge" => {
            if v["all"] == true { let _ = std::fs::remove_dir_all(trash(&base)); }
            else if safe(&s("convId")) { let _ = std::fs::remove_file(trash(&base).join(format!("{}.json", s("convId")))); }
            client.emit_ev("convTrash", json!({ "items": binned(&base) }));
        }
        "convSearch" => {
            let (client, q) = (client.clone(), s("q"));
            std::thread::spawn(move || {
                let hits = find(&client, &q);
                client.emit_ev("convHits", json!({ "q": q, "hits": hits }));
            });
        }
        "convFork" => match fork(client, &s("convId"), &s("msgId"), &s("title")) {
            Ok(id) => { client.emit_conversations(); client.emit_ev("convForked", json!({ "convId": id })); }
            Err(e) => fail(e),
        },
        "convRetry" => {
            let (client, v) = (client.clone(), v.clone());
            std::thread::spawn(move || if let Err(e) = retry(&client, &v) {
                let id = v["convId"].as_str().unwrap_or("");
                client.emit_ev("convError", json!({ "msg": e, "convId": id }));
            });
        }
        "convVersion" => match show_version(client, &s("convId"), &s("msgId"), v["to"].as_u64().unwrap_or(0) as usize) {
            Ok(x) => client.emit_ev("convVersion", x),
            Err(e) => fail(e),
        },
        "convStar" => if let Ok(mut st) = client.state.lock() {
            if let Some(c) = st.conversations.get_mut(&s("convId")) {
                if let Some(m) = c.messages.iter_mut().find(|m| m.id == s("msgId")) { m.starred = v["on"] == true; }
                AiClient::save_conversation(&base, c);
            }
        },
        "convStars" => if let Ok(st) = client.state.lock() { client.emit_ev("convStars", json!({ "items": starred(&st) })); },
        "convUsage" => if let Ok(st) = client.state.lock() { client.emit_ev("convUsage", usage(&st, v["days"].as_u64().unwrap_or(30).clamp(1, 366))); },
        // A conversa inteira, sem trocar a que está aberta: exportar.
        "convFull" => if let Ok(st) = client.state.lock() {
            if let Some(c) = st.conversations.get(&s("convId")) { client.emit_ev("convFull", json!({ "conv": c, "use": s("use") })); }
        },
        "convCompare" => compare(client, v),
        "convCompareEnd" => if let Ok(mut st) = client.state.lock() {
            for id in v["ids"].as_array().into_iter().flatten().filter_map(Value::as_str).filter(|i| i.starts_with("cmp_")) {
                if let Some(pid) = st.active_runs.remove(id) { kill_process_tree(pid); }
                st.live.remove(id);
                st.questions.end(id, &client.emit);
                st.conversations.remove(id);
                AiClient::delete_conversation_file(&base, id);
            }
        },
        "convPrompts" => client.emit_ev("prompts", json!({ "items": prompts(&base) })),
        "convPromptSave" => edit_prompts(client, |l| {
            let id = if s("id").is_empty() { new_id("prompt") } else { s("id") };
            let old = l.iter().position(|x| x["id"] == id.as_str());
            let item = json!({ "id": id, "title": s("title"), "text": s("text"), "uses": old.map_or(json!(0), |i| l[i]["uses"].clone()), "at": now_secs() });
            match old { Some(i) => l[i] = item, None => l.insert(0, item) }
        }),
        "convPromptUsed" => edit_prompts(client, |l| if let Some(x) = l.iter_mut().find(|x| x["id"] == s("id").as_str()) {
            x["uses"] = json!(x["uses"].as_u64().unwrap_or(0) + 1);
            x["at"] = json!(now_secs());
        }),
        "convPromptDelete" => edit_prompts(client, |l| l.retain(|x| x["id"] != s("id").as_str())),
        _ => {}
    }
}

/// A mesma pergunta para vários modelos, cada um numa conversa própria e só de leitura.
fn compare(client: &AiClient, v: &Value) {
    let (client, v) = (client.clone(), v.clone());
    std::thread::spawn(move || {
        let s = |x: &Value, k: &str| x[k].as_str().unwrap_or("").to_string();
        let files: Vec<AiAttachment> = serde_json::from_value(v["attachments"].clone()).unwrap_or_default();
        for x in v["sides"].as_array().into_iter().flatten().take(4) {
            let id = s(x, "convId");
            if !id.starts_with("cmp_") || !safe(&id) { continue; }
            let ok = client.op_send_message(id.clone(), String::new(), String::new(), String::new(), String::new(), s(&v, "text"), s(x, "accountId"), s(x, "model"),
                s(&v, "cwd"), "readonly".into(), s(x, "effort"), files.clone(), "", false);
            if !ok { client.emit_ev("convError", json!({ "msg": "Não consegui enviar para um dos modelos.", "convId": id })); }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(id: &str, role: &str, text: &str, ts: u64) -> Value { json!({ "id": id, "role": role, "content": text, "ts": ts, "provider": "claude", "model": "m", "accountId": "a", "tokensOut": 10 }) }
    fn setup(n: &str) -> (PathBuf, AiClient, Arc<Mutex<Vec<Value>>>) {
        let d = std::env::temp_dir().join(format!("solas-convs-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("ai/convs")).unwrap();
        let c = json!({ "id": "conv_1", "title": "Viagem", "createdAt": 1, "updatedAt": 1, "cliSessionId": "s1", "messages": [
            msg("m1", "user", "Qual a CAPITAL do Japão?", 10), msg("m2", "assistant", "É Tóquio, claro. Uma cidade enorme.", 11),
            msg("m3", "user", "E da Austrália?", 12), msg("m4", "assistant", "Camberra.", 13)] });
        std::fs::write(d.join("ai/convs/conv_1.json"), serde_json::to_string_pretty(&c).unwrap()).unwrap();
        let log = Arc::new(Mutex::new(Vec::new()));
        let l = log.clone();
        let client = AiClient::new(&d, move |v| l.lock().unwrap().push(v));
        (d, client, log)
    }

    #[test]
    fn excluir_vai_para_a_lixeira_e_volta() {
        let (d, client, _) = setup("lixeira");
        { let mut st = client.state.lock().unwrap(); assert!(bin(&mut st, &client.base_dir, "conv_1")); assert!(st.conversations.is_empty()); }
        assert!(!file(&client.base_dir, "conv_1").exists());
        assert_eq!(binned(&client.base_dir)[0]["days"], 30);
        restore(&client, "conv_1").unwrap();
        assert_eq!(client.state.lock().unwrap().conversations["conv_1"].messages.len(), 4);
        assert!(binned(&client.base_dir).is_empty() && restore(&client, "../x").is_err());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn arquivo_cortado_devolve_as_mensagens_inteiras() {
        let (d, client, _) = setup("resgate");
        let p = file(&client.base_dir, "conv_1");
        AiClient::save_conversation(&client.base_dir, &client.state.lock().unwrap().conversations["conv_1"]);
        let raw = std::fs::read_to_string(&p).unwrap();
        std::fs::write(&p, &raw[..raw.find("Austr").unwrap()]).unwrap();
        let map = load(&client.base_dir);
        assert_eq!(map["conv_1"].messages.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(), ["m1", "m2"]);
        assert!(serde_json::from_str::<AiConversation>(&std::fs::read_to_string(&p).unwrap()).is_ok());
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn busca_ignora_acento_e_aponta_a_mensagem() {
        let (d, client, _) = setup("busca");
        let h = find(&client, "cidade toquio");
        assert_eq!((h.len(), h[0]["msgId"].as_str(), h[0]["count"].as_u64()), (1, Some("m2"), Some(1)));
        assert_eq!(h[0]["text"], json!(["É Tóquio, claro. Uma ", "cidade", " enorme."]));
        assert!(find(&client, "toquio camberra").is_empty() && find(&client, "  ").is_empty());
        assert_eq!(find(&client, "capital")[0]["text"][1], "CAPITAL");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn ramo_e_versoes_nao_mexem_na_sessao_errada() {
        let (d, client, _) = setup("ramo");
        let id = fork(&client, "conv_1", "m2", "").unwrap();
        {
            let mut st = client.state.lock().unwrap();
            let c = &st.conversations[&id];
            assert_eq!((c.messages.len(), c.title.as_str(), c.cli_session_id.as_str()), (2, "Viagem · ramo", ""));
            assert!(c.messages.iter().all(|m| m.id != "m1" && m.id != "m2"));
            let c = st.conversations.get_mut("conv_1").unwrap();
            assert_eq!(c.cli_session_id, "s1");
            let old: AiMessage = serde_json::from_value(msg("m0", "assistant", "Sydney", 12)).unwrap();
            c.messages.last_mut().unwrap().alts.push(old);
        }
        let v = show_version(&client, "conv_1", "m4", 0).unwrap();
        assert_eq!((v["msg"]["id"].as_str(), v["msg"]["alts"][0]["id"].as_str()), (Some("m0"), Some("m4")));
        assert!(client.state.lock().unwrap().conversations["conv_1"].cli_session_id.is_empty());
        assert_eq!(show_version(&client, "conv_1", "m0", 1).unwrap()["msg"]["id"], "m4");
        assert!(show_version(&client, "conv_1", "m2", 0).is_err());
        // Sem assinatura conectada o reenvio falha e a conversa volta inteira.
        assert!(retry(&client, &json!({ "convId": "conv_1", "msgId": "m4", "accountId": "x", "model": "m" })).is_err());
        let st = client.state.lock().unwrap();
        assert_eq!(st.conversations["conv_1"].messages.len(), 4);
        assert_eq!(st.conversations["conv_1"].messages[3].alts.len(), 1);
        drop(st);
        let _ = std::fs::remove_dir_all(d);
    }
}

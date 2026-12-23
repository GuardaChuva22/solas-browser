//! Retomada de um turno real. Só um erro da CLI pode acionar a troca.
use super::*;

pub(super) fn exhausted(error: &str) -> bool {
    let s = error.to_lowercase().replace('’', "'");
    [
        "usage_limit_reached",
        "usage_limit_exceeded",
        "usagelimitexceeded",
        "hit your usage limit",
        "reached your usage limit",
        "usage limit reached",
        "usage limit exceeded",
        "you've hit your limit",
        "you've hit your weekly limit",
        "you've hit your session limit",
        "claude ai usage limit",
        "claude usage limit",
        "quota exhausted",
        "quota_exhausted",
        "quota has been exhausted",
        "exhausted your quota",
        "exhausted your capacity",
        "model quota exceeded",
        "limite de uso atingido",
        "atingiu seu limite de uso",
        "cota esgotada",
    ]
    .iter()
    .any(|needle| s.contains(needle))
}

pub(super) fn codex_error(error: &Value, message: &str) -> String {
    if [&error["codexErrorInfo"], &error["code"], &error["type"]]
        .iter()
        .any(|v| v.as_str().is_some_and(exhausted))
        && !exhausted(message)
    {
        return format!("Limite de uso atingido. {message}");
    }
    message.into()
}

#[derive(Default)]
pub(super) struct Progress {
    text: String,
    tools: Vec<AiToolEvent>,
    media: Vec<AiMediaItem>,
}

pub(super) fn capture(
    emit: &EventCallback,
    mid: &str,
    progress: Option<Arc<Mutex<Progress>>>,
) -> EventCallback {
    let Some(progress) = progress else {
        return emit.clone();
    };
    let (inner, mid) = (emit.clone(), mid.to_owned());
    Arc::new(move |v| {
        let d = &v["d"];
        if d["msgId"] == mid {
            if let Ok(mut p) = progress.lock() {
                match v["ev"].as_str().unwrap_or_default() {
                    "turnDelta" => p.text.push_str(d["text"].as_str().unwrap_or_default()),
                    "turnPromoteThinking" => p.text.clear(),
                    "turnTool" => {
                        if let Ok(t) = serde_json::from_value(d["tool"].clone()) {
                            upsert_tool(&mut p.tools, t);
                        }
                    }
                    "turnMedia" => {
                        if let Ok(media) = serde_json::from_value(d["media"].clone()) {
                            p.media = media;
                        }
                    }
                    _ => {}
                }
            }
        }
        inner(v);
    })
}

pub(super) struct Pool {
    id: String,
    remaining: HashSet<String>,
}

impl Pool {
    pub fn new(accounts: &[AiAccount], start: &AiAccount) -> Self {
        Self {
            id: start.pool_id.clone(),
            remaining: accounts
                .iter()
                .filter(|a| {
                    a.provider == start.provider
                        && a.pool_id == start.pool_id
                        && a.status == "connected"
                        && a.id != start.id
                })
                .map(|a| a.id.clone())
                .collect(),
        }
    }

    fn next(&self, st: &InnerState, old: &AiAccount, model: &str) -> Option<AiAccount> {
        if self.id.is_empty()
            || st.rotation_disabled.contains(&self.id)
            || !st.accounts.iter().any(|a| {
                a.id == old.id
                    && a.provider == old.provider
                    && a.pool_id == self.id
                    && a.status == "connected"
            })
        {
            return None;
        }
        let candidates: Vec<_> = st
            .accounts
            .iter()
            .filter(|a| {
                self.remaining.contains(&a.id)
                    && a.pool_id == self.id
                    && a.provider == old.provider
                    && a.status == "connected"
                    && (a.models.is_empty() || a.models.iter().any(|m| m.id == model))
                    && a.quota.as_ref().is_none_or(|q| {
                        q.source == "unavailable"
                            || (q.primary_remaining > 0.0
                                && q.secondary_remaining.unwrap_or(q.remaining_pct) > 0.0)
                    })
            })
            .cloned()
            .collect();
        pick_best_account_for_pool(&candidates, &old.provider, &self.id, now_secs())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn advance(
        &mut self,
        client: &AiClient,
        cid: &str,
        mid: &str,
        old: &AiAccount,
        placeholder: &AiMessage,
        progress: Progress,
        request: &str,
    ) -> Option<(AiAccount, String, String)> {
        let mut st = client.state.lock().ok()?;
        if client.shutdown_flag.load(Ordering::SeqCst)
            || !st.active_runs.contains_key(cid)
            || st.questions.waiting(cid)
        {
            return None;
        }
        let next = self.next(&st, old, &placeholder.model)?;
        let c = st.conversations.get_mut(cid)?;
        if c.account_id != old.id || c.model != placeholder.model || c.messages.last()?.id != mid {
            return None;
        }
        let (new_mid, prompt) = resume(c, placeholder, progress, &next, request);
        self.remaining.remove(&next.id);
        AiClient::save_conversation(&client.base_dir, c);
        turns::snapshot(c, &client.emit);
        let event = json!({"convId":cid,"conv":c,"background":true,"rotated":true});
        st.active_runs.insert(cid.to_owned(), 0);
        st.live.remove(cid);
        st.questions.end(cid, &client.emit);
        st.questions.begin(cid, &new_mid);
        if let Some(a) = st.accounts.iter_mut().find(|a| a.id == next.id) {
            a.last_used_at = now_secs();
        }
        AiClient::save_accounts_locked(&client.base_dir, &st.accounts);
        client.emit_ev("turnStart", event);
        drop(st);
        client.emit_accounts();
        client.emit_conversations();
        Some((next, new_mid, prompt))
    }
}

fn resume(
    c: &mut AiConversation,
    template: &AiMessage,
    progress: Progress,
    next: &AiAccount,
    request: &str,
) -> (String, String) {
    // Mantém os resultados já conhecidos e não cria outra mensagem do usuário.
    let previous = c.messages.last_mut().expect("turno validado");
    previous.tools = progress.tools;
    for tool in &mut previous.tools {
        if tool.status == "running" {
            tool.status = "interrupted".into();
        }
    }
    previous.media = progress
        .media
        .into_iter()
        .filter(|m| m.status == "ready")
        .collect();
    previous.content = if exhausted(&progress.text) {
        String::new()
    } else {
        progress.text
    };
    if previous.content.trim().is_empty()
        && previous.thinking.trim().is_empty()
        && previous.media.is_empty()
        && previous.tools.is_empty()
        && previous.questions.is_empty()
        && previous.interjections.is_empty()
    {
        c.messages.pop();
    }
    let prompt = context::continuation(&c.messages, request);
    for item in &mut c.queue {
        if item["accountId"] == c.account_id && item["model"] == c.model {
            item["accountId"] = json!(next.id);
            item["sending"] = json!(false);
        }
    }
    c.cli_session_id.clear();
    c.cli_session_account_id.clear();
    c.ctx_used = 0;
    c.ctx_window = 0;
    c.account_id.clone_from(&next.id);
    let mut assistant = template.clone();
    let mid = new_id("msg");
    assistant.id.clone_from(&mid);
    assistant.account_id.clone_from(&next.id);
    assistant.account_label.clone_from(&next.label);
    assistant.ts = now_secs();
    c.messages.push(assistant);
    (mid, prompt)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: &str, pool: &str) -> AiAccount {
        serde_json::from_value(json!({"id":id,"poolId":pool,"provider":"codex","label":id,
            "mode":"isolated","status":"connected","createdAt":1,
            "models":[{"id":"m","name":"Modelo","description":""}]}))
        .unwrap()
    }

    #[test]
    fn recognizes_explicit_quota_errors_only() {
        for err in [
            "You’ve hit your usage limit. Upgrade to Pro or try again at 10:37 PM.",
            "You've hit your limit · resets 8pm",
            "MODEL_QUOTA_EXHAUSTED",
            &codex_error(&json!({"codexErrorInfo":"usageLimitExceeded"}), "Try later"),
        ] {
            assert!(exhausted(err), "{err}");
        }
        for err in [
            "HTTP 429 Too Many Requests",
            "context window exceeded",
            "invalid credentials",
            "timeout",
            "rate limit exceeded",
            "Turno interrompido",
            "disk quota exceeded",
        ] {
            assert!(!exhausted(err), "{err}");
        }
    }

    #[test]
    fn separate_disabled_removed_and_incompatible_accounts_are_ineligible() {
        let mut st = InnerState::default();
        st.accounts = vec![account("A", ""), account("B", "")];
        let original = &st.accounts[0];
        assert!(Pool::new(&st.accounts, original)
            .next(&st, original, "m")
            .is_none());
        st.accounts = vec![
            account("A", "p"),
            account("B", "p"),
            account("C", "other"),
            account("D", ""),
        ];
        let original = st.accounts[0].clone();
        let pool = Pool::new(&st.accounts, &original);
        st.rotation_disabled.insert("p".into());
        assert!(pool.next(&st, &original, "m").is_none());
        st.rotation_disabled.clear();
        assert!(pool.next(&st, &original, "other-model").is_none());
        st.accounts[1].status = "needs_auth".into();
        assert!(pool.next(&st, &original, "m").is_none());
        st.accounts[1].status = "connected".into();
        st.accounts[1].provider = "claude".into();
        assert!(pool.next(&st, &original, "m").is_none());
        st.accounts[1].provider = "codex".into();
        st.accounts[1].pool_id.clear();
        assert!(pool.next(&st, &original, "m").is_none());
    }

    #[test]
    fn six_accounts_continue_once_each_and_stop_is_final() {
        let dir = std::env::temp_dir().join(new_id("rotation_test"));
        std::fs::create_dir_all(dir.join("convs")).unwrap();
        let mut st = InnerState::default();
        st.accounts = (1..=6).map(|n| account(&n.to_string(), "six")).collect();
        st.accounts.push(account("separate", ""));
        let mut old = st.accounts[0].clone();
        let mut pool = Pool::new(&st.accounts, &old);
        let c: AiConversation =
            serde_json::from_value(json!({"id":"chat","title":"Tarefa","createdAt":1,
            "updatedAt":1,"accountId":"1","model":"m","provider":"codex","cliSessionId":"old",
            "cliSessionAccountId":"1","ctxUsed":42000,"ctxWindow":80000,
            "queue":[{"id":"q","accountId":"1","model":"m","text":"Depois","sending":true},
                {"id":"z","accountId":"separate","model":"m"}],
            "messages":[{"id":"u","role":"user","ts":1,"content":"Pedido original"},
                {"id":"mid","role":"assistant","ts":1,"content":"","model":"m","accountId":"1",
                "interjections":[{"text":"Orientação extra"}]}]}))
            .unwrap();
        let mut template = c.messages[1].clone();
        template.interjections.clear();
        st.conversations.insert("chat".into(), c);
        let (tx, rx) = std::sync::mpsc::channel();
        let emit: EventCallback = Arc::new(move |v| {
            let _ = tx.send(v);
        });
        let client = AiClient {
            state: Arc::new(Mutex::new(st)),
            mcp: Arc::new(mcp::McpManager::new(dir.clone(), emit.clone())),
            emit,
            base_dir: dir.clone(),
            shutdown_flag: Arc::new(AtomicBool::new(false)),
        };
        let mut mid = "mid".to_owned();
        assert!(pool
            .advance(
                &client,
                "chat",
                &mid,
                &old,
                &template,
                Progress::default(),
                "Pedido original"
            )
            .is_none());
        client
            .state
            .lock()
            .unwrap()
            .active_runs
            .insert("chat".into(), 1);
        let mut ids = HashSet::from([old.id.clone()]);
        for i in 1..6 {
            let progress = Arc::new(Mutex::new(Progress::default()));
            if i == 1 {
                let capture = capture(&client.emit, &mid, Some(progress.clone()));
                AiClient::emit_ev_cb(
                    &capture,
                    "turnTool",
                    json!({"msgId":mid,"tool":{
                    "id":"tool","name":"Editor","summary":"ajustou arquivo.rs","status":"done","output":"SAIDA_BRUTA"}}),
                );
            }
            let snapshot = std::mem::take(&mut *progress.lock().unwrap());
            let (next, new_mid, prompt) = pool
                .advance(
                    &client,
                    "chat",
                    &mid,
                    &old,
                    &template,
                    snapshot,
                    "Pedido original",
                )
                .unwrap();
            assert_eq!(prompt.matches("Pedido original").count(), 1);
            assert!(prompt.contains("Orientação extra") && prompt.contains("ajustou arquivo.rs"));
            assert!(!prompt.contains("SAIDA_BRUTA"));
            assert!(ids.insert(next.id.clone()));
            assert_eq!(next.pool_id, "six");
            mid = new_mid;
            old = next;
        }
        assert!(pool
            .advance(
                &client,
                "chat",
                &mid,
                &old,
                &template,
                Progress::default(),
                "Pedido original"
            )
            .is_none());
        let stored = AiClient::load_conversations(&dir);
        let c = &stored["chat"];
        assert_eq!(c.messages.len(), 3);
        assert_eq!(c.messages.last().unwrap().account_id, old.id);
        assert_eq!(c.queue[0]["accountId"], old.id);
        assert_eq!(c.queue[0]["sending"], false);
        assert_eq!(c.queue[1]["accountId"], "separate");
        assert!(c.cli_session_id.is_empty() && c.ctx_used == 0);
        let events: Vec<_> = rx.try_iter().collect();
        assert_eq!(
            events
                .iter()
                .filter(|v| v["ev"] == "turnStart" && v["d"]["rotated"] == true)
                .count(),
            5
        );
        assert!(!events.iter().any(|v| v["ev"] == "turnDone"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

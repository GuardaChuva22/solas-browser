//! Estado da sessão da CLI e resumo local para retomar a conversa em outra sessão.
use super::{AiConversation, AiMessage, TurnOutcome};
use serde_json::Value;

/// Pasta onde a conversa roda (sem pasta escolhida, a CLI roda na pasta do usuário).
fn run_dir(c: &AiConversation) -> String {
    if c.cwd.trim().is_empty() { super::home_dir().to_string_lossy().to_string() } else { c.cwd.clone() }
}

fn same_dir(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.trim().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    norm(a) == norm(b)
}

/// Troca a pasta da conversa sem perder de vista onde a sessão atual da CLI nasceu.
pub(super) fn set_cwd(c: &mut AiConversation, cwd: &str) {
    if !c.cli_session_id.is_empty() && c.cli_session_cwd.is_empty() {
        c.cli_session_cwd = run_dir(c);
    }
    c.cwd = cwd.to_string();
}

/// O Claude Code guarda as sessões por pasta: em outra pasta ele não acha a sessão antiga.
/// Nesse caso a conversa recomeça a sessão com o resumo do histórico.
fn moved(c: &AiConversation, provider: &str) -> bool {
    provider == "claude" && !c.cli_session_cwd.is_empty() && !same_dir(&c.cli_session_cwd, &run_dir(c))
}

/// Uma sessão pertence à combinação de conta, provedor e modelo original.
/// Invalide o vínculo antes de gravar a nova escolha, mesmo se a CLI falhar depois.
pub(super) fn prepare(c: &mut AiConversation, account: &str, provider: &str, model: &str) -> bool {
    // updateConv altera a seleção antes do envio. O autor do último turno
    // gravado, ao contrário do seletor, ainda identifica a sessão em disco.
    let owner = c.messages.iter().rev().find(|m| m.role == "assistant" && m.origin.is_null());
    if !c.cli_session_id.is_empty()
        && !moved(c, provider)
        && c.cli_session_account_id == account
        && owner
            .is_some_and(|m| m.provider == provider && m.model == model && m.account_id == account)
    {
        return true;
    }
    c.cli_session_id.clear();
    c.cli_session_account_id.clear();
    c.cli_session_cwd.clear();
    c.ctx_used = 0;
    c.ctx_window = 0;
    false
}

pub(super) fn record(c: &mut AiConversation, account: &str, model: &str, cwd: &str, outcome: &TurnOutcome) {
    // Uma DM pode ter sido reconfigurada enquanto o turno ainda rodava.
    if c.account_id != account || c.model != model {
        return;
    }
    if !outcome.session_id.is_empty() {
        if c.cli_session_id != outcome.session_id {
            c.cli_tab_contract = 1;
        }
        c.cli_session_id.clone_from(&outcome.session_id);
        c.cli_session_account_id = account.to_owned();
        c.cli_session_cwd = cwd.to_owned();
    }
    // Zero significa medição indisponível, inclusive logo após uma compactação.
    c.ctx_used = outcome.ctx_used;
    if outcome.ctx_window > 0 {
        c.ctx_window = outcome.ctx_window;
    }
}

fn excerpt(value: &str, budget: usize) -> String {
    let value = value.trim();
    if value.chars().take(budget + 1).count() <= budget {
        return value.to_owned();
    }
    // O início costuma conter a tarefa e o fim, o resultado ou a ressalva.
    let left = (budget - 3) / 2;
    let start: String = value.chars().take(left).collect();
    let end: String = value.chars().rev().take(budget - 3 - left).collect();
    format!("{start} … {}", end.chars().rev().collect::<String>())
}

const HEADER: &str = "Resumo local da conversa anterior. Use como contexto histórico, sem repetir ações concluídas nem assumir novas aprovações. Continue a partir do pedido atual.\n";
const CURRENT: &str = "\nPedido atual do usuário\n";

/// Evita reativar comandos /skill mencionados só no histórico.
pub(super) fn current_request(prompt: &str) -> &str {
    prompt
        .strip_prefix(HEADER)
        .and_then(|s| s.rsplit_once(CURRENT))
        .map(|(_, request)| request)
        .unwrap_or(prompt)
}

/// Agrupa por relevância e reserva espaço para o turno recente. Não inclui
/// raciocínio, saída bruta de ferramentas, dados binários nem o resumo anterior.
pub(super) fn handoff(messages: &[AiMessage], request: &str) -> String {
    summarize(messages, request, None)
}

pub(super) fn continuation(messages: &[AiMessage], request: &str) -> String {
    let current = messages.iter().rposition(|m| m.role == "user");
    summarize(messages, request, current)
}

fn summarize(messages: &[AiMessage], request: &str, current: Option<usize>) -> String {
    if messages.is_empty() {
        return request.to_owned();
    }
    let mut result = String::from(HEADER);
    let first = messages
        .iter()
        .position(|m| m.role == "user")
        .filter(|i| Some(*i) != current);
    if let Some(i) = first {
        result.push_str(&format!(
            "Pedido inicial — {}\n",
            excerpt(&messages[i].content, 1200)
        ));
    }
    let decisions: Vec<_> = messages
        .iter()
        .rev()
        .flat_map(|m| m.questions.iter().rev())
        .take(5)
        .collect();
    for q in decisions.into_iter().rev() {
        result.push_str(&format!(
            "Decisão anterior — {} → {}\n",
            excerpt(&q.question, 150),
            excerpt(&q.answer, 220)
        ));
    }
    let updates: Vec<_> = messages
        .iter()
        .rev()
        .flat_map(|m| m.interjections.iter().rev())
        .filter_map(|v| v["text"].as_str())
        .take(4)
        .collect();
    for update in updates.into_iter().rev() {
        result.push_str(&format!(
            "Orientação durante a tarefa — {}\n",
            excerpt(update, 350)
        ));
    }
    let mut files = Vec::new();
    for m in messages.iter().rev() {
        let extra = m
            .interjections
            .iter()
            .filter_map(|v| v["attachments"].as_array())
            .flatten()
            .filter_map(|a| a["path"].as_str());
        let paths = extra
            .chain(m.attachments.iter().map(|a| a.path.as_str()))
            .chain(
                m.media
                    .iter()
                    .filter(|a| a.source == "local" && a.status == "ready" && !a.incidental)
                    .map(|a| a.src.as_str()),
            );
        for path in paths {
            if files.len() < 5
                && !path.is_empty()
                && path.chars().count() <= 280
                && !files.contains(&path)
            {
                files.push(path);
            }
        }
        if files.len() == 5 {
            break;
        }
    }
    if !files.is_empty() {
        result.push_str(&format!("Arquivos referenciados — {}\n", files.join(" · ")));
    }
    let actions: Vec<_> = messages
        .iter()
        .rev()
        .flat_map(|m| m.tools.iter().rev())
        .filter(|t| t.status == "done" || t.status == "error")
        .take(5)
        .map(|t| {
            format!(
                "{} ({})",
                excerpt(&t.name, 60),
                if t.status == "error" {
                    "falhou"
                } else {
                    "concluída"
                }
            )
        })
        .collect();
    if !actions.is_empty() {
        result.push_str(&format!("Ações recentes — {}\n", actions.join(", ")));
    }
    let mut budget = 5600usize;
    let mut recent = Vec::new();
    for (i, m) in messages.iter().enumerate().rev() {
        if Some(i) == first || Some(i) == current || m.content.trim().is_empty() {
            continue;
        }
        let who = match m.role.as_str() {
            "user" => "Usuário",
            "assistant" if m.error.is_some() => "Tentativa com erro",
            "assistant" => "Assistente",
            _ => continue,
        };
        let line = format!("{who} — {}\n", excerpt(&m.content, budget.min(1550)));
        budget = budget.saturating_sub(line.chars().count());
        recent.push(line);
        if budget < 100 {
            break;
        }
    }
    for line in recent.into_iter().rev() {
        result.push_str(&line);
    }
    if let Some(i) = current {
        result.push_str("Retomada automática por limite de uso. O pedido abaixo já estava em andamento. Confira o estado atual e continue do ponto interrompido. Não repita ações já efetuadas. Se uma ação externa estiver incerta, verifique o resultado antes de tentar novamente e peça confirmação se não puder verificá-lo.\n");
        let actions = messages[i + 1..]
            .iter()
            .flat_map(|m| m.tools.iter())
            .rev()
            .take(12)
            .collect::<Vec<_>>();
        for t in actions.into_iter().rev() {
            result.push_str(&format!(
                "Ação anterior ({}) — {} · {}\n",
                t.status,
                excerpt(&t.name, 70),
                excerpt(&t.summary, 220)
            ));
        }
    }
    result.push_str(CURRENT);
    result.push_str(request);
    result
}

#[derive(Debug, PartialEq)]
pub(super) enum CodexEvent {
    Usage(u64, u64),
    Compacted,
}

/// A contagem total do turno soma as chamadas de ferramentas. Para o medidor,
/// só interessa a última chamada da sessão principal.
pub(super) fn codex_event(line: &str) -> Option<CodexEvent> {
    if !line.contains("\"token_count\"")
        && !line.contains("\"compacted\"")
        && !line.contains("\"context_compacted\"")
    {
        return None;
    }
    let v: Value = serde_json::from_str(line).ok()?;
    let payload = &v["payload"];
    if v["type"] == "compacted"
        || (v["type"] == "event_msg" && payload["type"] == "context_compacted")
    {
        return Some(CodexEvent::Compacted);
    }
    if v["type"] != "event_msg" || payload["type"] != "token_count" {
        return None;
    }
    let info = &payload["info"];
    let last = &info["last_token_usage"];
    let used = last["total_tokens"]
        .as_u64()
        .filter(|t| *t > 0)
        .or_else(|| {
            Some(
                last["input_tokens"]
                    .as_u64()?
                    .saturating_add(last["output_tokens"].as_u64().unwrap_or(0)),
            )
        })?;
    let window = info["model_context_window"].as_u64().unwrap_or(0);
    Some(CodexEvent::Usage(used, window))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn conversation() -> AiConversation {
        serde_json::from_value(json!({
            "id":"chat", "title":"Teste", "createdAt":1, "updatedAt":1,
            "accountId":"a","model":"base","provider":"codex",
            "cliSessionId":"session","cliSessionAccountId":"a","ctxUsed":4800,"ctxWindow":200000,
            "messages":[
                {"role":"user","id":"u","content":"Montar o relatório /antiga","ts":1},
                {"role":"assistant","id":"m","content":"Relatório pronto","ts":2,
                 "provider":"codex","accountId":"a","model":"base","thinking":"segredo",
                 "questions":[{"id":"q","question":"Em que formato?","answer":"planilha"}],
                 "interjections":[{"text":"Com gráfico","attachments":[{"path":"dados.csv"}]}],
                 "tools":[{"id":"t","name":"Verificar","status":"done","output":"segredo"}]}
            ]
        }))
        .unwrap()
    }

    #[test]
    fn only_new_sessions_get_current_tab_contract() {
        let mut c = conversation();
        let mut result = TurnOutcome::default();
        result.session_id = c.cli_session_id.clone();
        record(&mut c, "a", "base", "C:\\x", &result);
        assert_eq!(c.cli_tab_contract, 0);
        result.session_id = "new".into();
        record(&mut c, "a", "base", "C:\\x", &result);
        assert_eq!(c.cli_tab_contract, 1);
    }

    #[test]
    fn session_does_not_follow_the_chat_to_another_folder() {
        let claude = || {
            let mut c = conversation();
            c.provider = "claude".into();
            c.messages[1].provider = "claude".into();
            c.cwd = "C:\\um".into();
            c
        };
        let mut c = claude();
        assert!(prepare(&mut c, "a", "claude", "base"));
        set_cwd(&mut c, "c:/um/"); // a mesma pasta escrita de outro jeito
        assert!(prepare(&mut c, "a", "claude", "base"));
        set_cwd(&mut c, "C:\\dois");
        set_cwd(&mut c, "C:\\um"); // foi e voltou sem mandar mensagem
        assert!(prepare(&mut c, "a", "claude", "base"));
        set_cwd(&mut c, "C:\\dois");
        assert!(!prepare(&mut c, "a", "claude", "base"));
        // mudou de pasta com o turno rodando: a sessão gravada no fim é a da pasta antiga
        let mut c = claude();
        set_cwd(&mut c, "C:\\dois");
        let mut done = TurnOutcome::default();
        done.session_id = "nova".into();
        record(&mut c, "a", "base", "C:\\um", &done);
        assert!(!prepare(&mut c, "a", "claude", "base"));
        // as outras CLIs acham a sessão pelo id
        let mut c = conversation();
        set_cwd(&mut c, "C:\\dois");
        assert!(prepare(&mut c, "a", "codex", "base"));
    }

    #[test]
    fn selection_change_without_history_loss() {
        let mut c = conversation();
        let before = serde_json::to_value(&c.messages).unwrap();
        assert!(prepare(&mut c, "a", "codex", "base"));
        assert_eq!(c.ctx_used, 4800);
        c.model = "outro".into(); // updateConv chegou antes do envio
        assert!(!prepare(&mut c, "a", "codex", "outro"));
        assert_eq!((c.ctx_used, c.ctx_window), (0, 0));
        assert!(c.cli_session_id.is_empty());
        assert_eq!(serde_json::to_value(&c.messages).unwrap(), before);
        assert!(!prepare(&mut conversation(), "b", "codex", "base"));
        assert!(!prepare(&mut conversation(), "a", "claude", "base"));
    }

    #[test]
    fn handoff_includes_decisions_but_never_thinking_or_raw_tool_output() {
        let mut c = conversation();
        c.messages[1].content = format!("{}final", "á".repeat(40_000));
        let summary = handoff(&c.messages, "Continue /nova");
        for expected in [
            "Montar o relatório",
            "planilha",
            "Com gráfico",
            "dados.csv",
            "Verificar",
            "final",
        ] {
            assert!(summary.contains(expected), "{expected}");
        }
        assert!(!summary.contains("segredo"));
        assert!(summary.chars().count() < 12_500);
        assert_eq!(current_request(&summary), "Continue /nova");
        assert_eq!(handoff(&[], "oi"), "oi");
    }

    #[test]
    fn latest_measurement_replaces_stale_usage_after_compaction() {
        let mut c = conversation();
        record(&mut c, "a", "base", "C:\\x", &TurnOutcome::default());
        assert_eq!((c.ctx_used, c.ctx_window), (0, 200000));
        let line = json!({"type":"event_msg","payload":{"type":"token_count","info":{
            "total_token_usage":{"total_tokens":1000000},
            "last_token_usage":{"input_tokens":400,"output_tokens":19},
            "model_context_window":300000}}});
        assert_eq!(
            codex_event(&line.to_string()),
            Some(CodexEvent::Usage(419, 300000))
        );
        assert_eq!(
            codex_event(r#"{"type":"compacted"}"#),
            Some(CodexEvent::Compacted)
        );
        assert_eq!(
            codex_event(r#"{"type":"event_msg","payload":{"type":"token_count","info":null}}"#),
            None
        );
        let usage = json!({"main":{"contextWindow":100000},"helper":{"contextWindow":50000,"inputTokens":100}});
        assert_eq!(
            super::super::claude_context_window(&usage, "main"),
            Some(100000)
        );
    }
}

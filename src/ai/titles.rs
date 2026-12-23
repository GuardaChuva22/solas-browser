//! Títulos provisórios são substituíveis. Um título manual ou já escolhido pela
//! IA nunca é recalculado ao trocar de conta ou reabrir a conversa.
use super::{truncate_str, AiConversation};

pub(super) fn provisional(text: &str) -> String {
    let mut words = Vec::new();
    let mut connector = None;
    for word in text.split_whitespace().take(100) {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric() && c != '+' && c != '#');
        if word.is_empty() || word.contains("://") || word.contains('\\') || word.contains('@') {
            continue;
        }
        let lower = word.to_lowercase();
        if matches!(
            lower.as_str(),
            "do" | "da" | "de" | "dos" | "das" | "no" | "na" | "em" | "para" | "com" | "e"
        ) {
            if !words.is_empty() {
                connector = Some(word);
            }
            continue;
        }
        match lower.as_str() {
            "oi" | "olá" | "ei" | "mano" | "cara" | "meu" | "minha" | "seu" | "seguinte"
            | "bom" | "dia" | "boa" | "tarde" | "noite" | "você" | "voce" | "vc" | "eu" | "me"
            | "te" | "aí" | "ai" | "aqui" | "agora" | "então" | "ta" | "tá" | "vamos"
            | "preciso" | "precisamos" | "quero" | "queria" | "pode" | "consegue" | "tenho"
            | "tem" | "mais" | "alguns" | "fazer" | "faça" | "faz" | "por" | "favor" | "um"
            | "uma" | "o" | "a" | "as" | "os" | "pra" | "que" | "isso" | "essa" | "esse" => {
                continue
            }
            _ => {}
        }
        if !words.iter().any(|w: &&str| w.eq_ignore_ascii_case(word)) {
            if let Some(link) = connector.take() {
                if words.len() >= 4 {
                    break;
                }
                words.push(link);
            }
            words.push(word);
        }
        if words.len() == 5 {
            break;
        }
    }
    let label = words.join(" ");
    let mut chars = label.chars();
    match chars.next() {
        Some(first) => truncate_str(&format!("{}{}", first.to_uppercase(), chars.as_str()), 36),
        None => truncate_str(text.lines().next().unwrap_or("Nova conversa"), 36),
    }
}

pub(super) fn migrate(c: &mut AiConversation) {
    if c.title_pending.is_some() {
        return;
    }
    c.title_pending = Some(false);
    if !c.agent_id.is_empty() || !c.parent_id.is_empty() {
        return;
    }
    let Some(m) = c.messages.first().filter(|m| m.role == "user") else {
        return;
    };
    let source = m
        .content
        .trim()
        .lines()
        .next()
        .map(str::to_owned)
        .unwrap_or_else(|| {
            if m.attachments.len() == 1 {
                m.attachments[0].name.clone()
            } else {
                format!("{} anexos", m.attachments.len())
            }
        });
    if c.title == truncate_str(&source, 48) {
        c.title_pending = Some(true);
        c.title = provisional(&m.content);
        if m.content.trim().is_empty() {
            c.title = source;
        }
    }
}

pub(super) fn apply(c: &mut AiConversation, mid: &str, title: &str) -> bool {
    let title = title.trim();
    if c.title_pending != Some(true)
        || !c.agent_id.is_empty()
        || !c.parent_id.is_empty()
        || !c
            .messages
            .last()
            .is_some_and(|m| m.id == mid && m.role == "assistant")
        || title.chars().count() > 42
        || !title.chars().any(char::is_alphanumeric)
        || title.chars().any(char::is_control)
        || title.contains("://")
    {
        return false;
    }
    c.title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    c.title_pending = Some(false);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn chat() -> AiConversation {
        let text = "meu mano, tenho alguns ajustes no Solas";
        serde_json::from_value(json!({"id":"c","title":text,"createdAt":1,"updatedAt":1,
            "messages":[{"role":"user","id":"u","ts":1,"content":text},
            {"role":"assistant","id":"m","ts":1,"content":""}]}))
        .unwrap()
    }
    #[test]
    fn migrates_only_legacy_prefixes_and_accepts_one_title_from_this_turn() {
        let mut c = chat();
        migrate(&mut c);
        assert_eq!(c.title, "Ajustes no Solas");
        assert!(!apply(&mut c, "old", "Outro chat"));
        assert!(!apply(&mut c, "m", "A\nB"));
        assert!(apply(&mut c, "m", "Ajustes no Solas"));
        assert!(!apply(&mut c, "m", "Outra vez"));
        let mut c = chat();
        c.title = "Manual".into();
        migrate(&mut c);
        assert!(!apply(&mut c, "m", "Mudança"));
        assert_eq!(c.title, "Manual");
    }
}

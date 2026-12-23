//! Ordem manual da barra lateral da Área de IA (seções, projetos, agentes e chats).
//! `<data>/ai/sidebar.json`: `{ "<lista>": { "ids": [...], "at": <segundos> } }`. Lista ausente = ordem automática.
use super::now_secs;
use serde_json::{json, Map, Value};
use std::path::Path;
use std::sync::Mutex;

static LOCK: Mutex<()> = Mutex::new(());

pub(super) fn load(base: &Path) -> Map<String, Value> {
    std::fs::read_to_string(base.join("sidebar.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn change(base: &Path, f: impl FnOnce(&mut Map<String, Value>)) {
    let _guard = LOCK.lock();
    let mut all = load(base);
    f(&mut all);
    if let Ok(s) = serde_json::to_string_pretty(&all) {
        let _ = std::fs::write(base.join("sidebar.json"), s);
    }
}

/// Guarda a ordem de uma lista. Sem ids, ela volta à ordem automática.
pub(super) fn set(base: &Path, key: &str, ids: Vec<String>) {
    if key.is_empty() || key.len() > 120 {
        return;
    }
    change(base, |all| {
        if ids.is_empty() {
            all.remove(key);
        } else {
            all.insert(key.into(), json!({ "ids": ids, "at": now_secs() }));
        }
    });
}

/// O projeto saiu: a ordem dos chats e agentes dele não serve mais.
pub(super) fn forget_project(base: &Path, id: &str) {
    change(base, |all| {
        all.remove(&format!("chats:{id}"));
        all.remove(&format!("agents:{id}"));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_each_list_and_forgets_deleted_projects() {
        let dir = std::env::temp_dir().join(format!("solas-sidebar-{}", super::super::new_id("t")));
        std::fs::create_dir_all(&dir).unwrap();
        set(&dir, "projects", vec!["b".into(), "a".into()]);
        set(&dir, "chats:a", vec!["1".into()]);
        set(&dir, "agents:a", vec!["2".into()]);
        assert_eq!(load(&dir)["projects"]["ids"], json!(["b", "a"]));
        forget_project(&dir, "a");
        assert_eq!(load(&dir).len(), 1);
        set(&dir, "projects", vec![]);
        assert!(load(&dir).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}

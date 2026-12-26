//! Gerenciador nativo de downloads do navegador (WebView2 `DownloadOperation`).
//!
//! Resolve de forma estrutural os problemas comuns de downloads no WebView2:
//! - Suprime completamente o popup nativo de downloads do Edge/Chromium (`DefaultDownloadDialog`)
//!   em TODAS as WebViews via `ICoreWebView2_9::IsDefaultDownloadDialogOpenChanged`.
//! - Mantém um registro central (`DownloadRegistry`) com polling leve (400 ms apenas enquanto há
//!   downloads ativos) como rede de segurança para `BytesReceivedChanged` / `StateChanged`.
//! - Atualiza `ResultFilePath` (nome/caminho final após deduplicação ou "Salvar como") e lê o
//!   tamanho real em disco na conclusão quando o servidor não informou `Content-Length`.
//! - Impede suspensão de abas com download ativo e mantém pop-ups que fecharam logo após iniciar
//!   um download em drenagem oculta até o download terminar.
//! - Reconcilia itens órfãos / salvos como `in_progress` com o disco na inicialização.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{Interface, PWSTR};

fn pw(f: impl FnOnce(&mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut p = PWSTR::null();
    if f(&mut p).is_err() || p.is_null() {
        return String::new();
    }
    let s = unsafe { p.to_string().unwrap_or_default() };
    unsafe { windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _)) };
    s
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Decodifica sequências simples `%XX` em nomes de arquivo vindos de URLs (fallback).
fn percent_decode_name(raw: &str) -> String {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h1 = (bytes[i + 1] as char).to_digit(16);
            let h2 = (bytes[i + 2] as char).to_digit(16);
            if let (Some(a), Some(b)) = (h1, h2) {
                out.push(((a << 4) | b) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| raw.to_string())
}

pub fn filename_from(path: &str, url: &str) -> String {
    if !path.is_empty() {
        if let Some(n) = Path::new(path).file_name().and_then(|s| s.to_str()) {
            if !n.is_empty() {
                return n.to_string();
            }
        }
    }
    let clean = url.split(['?', '#']).next().unwrap_or(url);
    if let Some(last) = clean.rsplit('/').next().filter(|s| !s.is_empty()) {
        let dec = percent_decode_name(last);
        if !dec.trim().is_empty() {
            return dec;
        }
    }
    "arquivo".to_string()
}

pub fn has_temp_sibling(path: &str) -> bool {
    if path.is_empty() {
        return false;
    }
    let crd = format!("{path}.crdownload");
    let tmp = format!("{path}.tmp");
    Path::new(&crd).exists() || Path::new(&tmp).exists()
}

pub fn file_size_if_ready(path: &str) -> Option<u64> {
    if path.is_empty() || has_temp_sibling(path) {
        return None;
    }
    let md = std::fs::metadata(path).ok()?;
    // Torrent com vários arquivos é uma pasta: basta ela estar lá.
    if md.is_dir() {
        Some(0)
    } else if md.is_file() {
        Some(md.len())
    } else {
        None
    }
}

pub fn map_interrupt_reason(reason: COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON) -> (&'static str, &'static str) {
    if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED {
        ("paused", "Pausado")
    } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED
        || reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_SHUTDOWN
    {
        ("cancelled", "Cancelado")
    } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_NO_SPACE {
        ("interrupted", "Sem espaço em disco")
    } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_ACCESS_DENIED
        || reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_BLOCKED_BY_POLICY
    {
        ("interrupted", "Acesso negado")
    } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_MALICIOUS
        || reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_SECURITY_CHECK_FAILED
        || reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_TRANSIENT_ERROR
    {
        ("interrupted", "Bloqueado ou erro no arquivo")
    } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_FAILED
        || reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_TIMEOUT
        || reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_DISCONNECTED
        || reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_SERVER_DOWN
    {
        ("interrupted", "Falha de rede")
    } else if reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_SERVER_FAILED
        || reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_SERVER_FORBIDDEN
        || reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_SERVER_UNAUTHORIZED
        || reason == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_SERVER_BAD_CONTENT
    {
        ("interrupted", "Erro no servidor")
    } else {
        ("interrupted", "Interrompido")
    }
}

/// Garante que o popup nativo de downloads do WebView2/Chromium nunca apareça sobre o Solas.
pub unsafe fn suppress_default_dialog(wv: &ICoreWebView2) {
    let Ok(w9) = wv.cast::<ICoreWebView2_9>() else {
        return;
    };
    let mut open = windows::core::BOOL::default();
    if w9.IsDefaultDownloadDialogOpen(&mut open).is_ok() && open.as_bool() {
        let _ = w9.CloseDefaultDownloadDialog();
    }
    let mut tok = 0i64;
    let _ = w9.add_IsDefaultDownloadDialogOpenChanged(
        &IsDefaultDownloadDialogOpenChangedEventHandler::create(Box::new(|sender, _| {
            if let Some(wv) = sender {
                if let Ok(w9) = wv.cast::<ICoreWebView2_9>() {
                    let mut open = windows::core::BOOL::default();
                    if w9.IsDefaultDownloadDialogOpen(&mut open).is_ok() && open.as_bool() {
                        let _ = w9.CloseDefaultDownloadDialog();
                    }
                }
            }
            Ok(())
        })),
        &mut tok,
    );
}

pub struct ActiveDownload {
    pub op: ICoreWebView2DownloadOperation,
    pub tab_id: String,
    pub path: String,
    pub name: String,
    pub url: String,
    pub mime: String,
    pub ts: u64,
    pub last_state: String,
    pub last_recv: i64,
    pub last_total: i64,
    pub last_reason: String,
    pub last_can_resume: bool,
    /// o acelerador assumiu: este fica pausado, calado, até ele confirmar ou devolver
    pub taken: bool,
}

#[derive(Debug, Clone)]
pub struct OpSnapshot {
    pub state: &'static str,
    pub reason: &'static str,
    pub received: i64,
    pub total: i64,
    pub can_resume: bool,
    pub path: String,
    pub name: String,
}

pub unsafe fn inspect_op(
    op: &ICoreWebView2DownloadOperation,
    fallback_path: &str,
    fallback_url: &str,
) -> Option<OpSnapshot> {
    let mut state = COREWEBVIEW2_DOWNLOAD_STATE::default();
    if op.State(&mut state).is_err() {
        return None;
    }
    let mut recv: i64 = 0;
    let mut tot: i64 = 0;
    let _ = op.BytesReceived(&mut recv);
    let _ = op.TotalBytesToReceive(&mut tot);
    let mut can_resume = windows::core::BOOL::default();
    let _ = op.CanResume(&mut can_resume);
    let mut reason = COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON::default();
    let _ = op.InterruptReason(&mut reason);

    let mut path = pw(|p| op.ResultFilePath(p));
    if path.is_empty() {
        path = fallback_path.to_string();
    }
    let name = filename_from(&path, fallback_url);

    let (st, reason_str) = if state == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED {
        ("completed", "")
    } else if state == COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS {
        ("in_progress", "")
    } else {
        map_interrupt_reason(reason)
    };

    let mut received = recv.max(0);
    let mut total = tot.max(0);
    if st == "completed" {
        if let Some(disk_sz) = file_size_if_ready(&path) {
            let disk_i64 = disk_sz as i64;
            if received == 0 || (total == 0 && disk_i64 > 0) {
                received = disk_i64;
            }
            if total == 0 {
                total = disk_i64;
            }
        } else if total == 0 && received > 0 {
            total = received;
        }
    }

    Some(OpSnapshot {
        state: st,
        reason: reason_str,
        received,
        total,
        can_resume: can_resume.as_bool(),
        path,
        name,
    })
}

pub fn is_terminal(state: &str, can_resume: bool) -> bool {
    state == "completed" || state == "cancelled" || (state == "interrupted" && !can_resume)
}

#[derive(Default)]
pub struct DownloadRegistry {
    pub active: HashMap<String, ActiveDownload>,
    pub seq: u64,
    pub poll_run: Arc<AtomicBool>,
}

impl DownloadRegistry {
    pub fn next_id(&mut self, prefix: &str) -> (String, u64) {
        let ts = now_ms();
        self.seq += 1;
        (format!("{prefix}_{ts}_{}", self.seq), ts)
    }

    pub fn has_tab_active(&self, tab_id: &str) -> bool {
        self.active
            .values()
            .any(|d| d.tab_id == tab_id && (d.last_state == "in_progress" || d.last_state == "paused"))
    }

    pub fn active_ids(&self) -> HashSet<String> {
        self.active.keys().cloned().collect()
    }

    /// Reconcilia todos os downloads ativos consultando diretamente cada `DownloadOperation`.
    /// Retorna `(eventos_para_ui, abas_sem_downloads_restantes)`.
    pub unsafe fn poll_all(&mut self) -> (Vec<Value>, Vec<String>) {
        let ids: Vec<String> = self.active.keys().cloned().collect();
        let mut events = Vec::new();
        let mut finished_ids = Vec::new();
        let mut touched_tabs = Vec::new();

        for id in ids {
            let Some(entry) = self.active.get_mut(&id) else { continue };
            if entry.taken {
                continue;
            }
            let snap = match inspect_op(&entry.op, &entry.path, &entry.url) {
                Some(s) => s,
                None => {
                    // Operação COM destacada/inválida: reconcilia pelo arquivo em disco.
                    if let Some(sz) = file_size_if_ready(&entry.path).filter(|&s| s > 0) {
                        OpSnapshot {
                            state: "completed",
                            reason: "",
                            received: sz as i64,
                            total: sz as i64,
                            can_resume: false,
                            path: entry.path.clone(),
                            name: entry.name.clone(),
                        }
                    } else {
                        OpSnapshot {
                            state: "interrupted",
                            reason: "Interrompido",
                            received: entry.last_recv,
                            total: entry.last_total,
                            can_resume: false,
                            path: entry.path.clone(),
                            name: entry.name.clone(),
                        }
                    }
                }
            };

            let state_changed = snap.state != entry.last_state
                || snap.reason != entry.last_reason
                || snap.can_resume != entry.last_can_resume;
            let meta_changed = snap.path != entry.path || snap.name != entry.name;
            let prog_changed = snap.received != entry.last_recv || snap.total != entry.last_total;

            if state_changed {
                entry.last_state = snap.state.to_string();
                entry.last_reason = snap.reason.to_string();
                entry.last_can_resume = snap.can_resume;
                entry.last_recv = snap.received;
                entry.last_total = snap.total;
                entry.path = snap.path.clone();
                entry.name = snap.name.clone();
                events.push(json!({
                    "t": "bdl",
                    "ev": "state",
                    "id": id,
                    "state": snap.state,
                    "received": snap.received,
                    "total": snap.total,
                    "reason": snap.reason,
                    "canResume": snap.can_resume,
                    "path": snap.path,
                    "name": snap.name,
                }));
            } else if prog_changed || meta_changed {
                entry.last_recv = snap.received;
                entry.last_total = snap.total;
                entry.path = snap.path.clone();
                entry.name = snap.name.clone();
                events.push(json!({
                    "t": "bdl",
                    "ev": "progress",
                    "id": id,
                    "received": snap.received,
                    "total": snap.total,
                    "path": snap.path,
                    "name": snap.name,
                }));
            }

            if is_terminal(snap.state, snap.can_resume) {
                touched_tabs.push(entry.tab_id.clone());
                finished_ids.push(id);
            }
        }

        for id in finished_ids {
            self.active.remove(&id);
        }

        let free_tabs: Vec<String> = touched_tabs
            .into_iter()
            .filter(|tid| !self.has_tab_active(tid))
            .collect();

        (events, free_tabs)
    }

    pub unsafe fn apply_state_event(&mut self, id: &str) -> (Option<Value>, Option<String>) {
        let Some(entry) = self.active.get_mut(id).filter(|e| !e.taken) else {
            return (None, None);
        };
        let Some(snap) = inspect_op(&entry.op, &entry.path, &entry.url) else {
            return (None, None);
        };

        let same_terminal = entry.last_state == snap.state && is_terminal(snap.state, snap.can_resume);
        entry.last_state = snap.state.to_string();
        entry.last_reason = snap.reason.to_string();
        entry.last_can_resume = snap.can_resume;
        entry.last_recv = snap.received;
        entry.last_total = snap.total;
        entry.path = snap.path.clone();
        entry.name = snap.name.clone();

        let tab_id = entry.tab_id.clone();
        let terminal = is_terminal(snap.state, snap.can_resume);
        if terminal {
            self.active.remove(id);
        }
        let freed_tab = if terminal && !self.has_tab_active(&tab_id) {
            Some(tab_id)
        } else {
            None
        };

        if same_terminal {
            return (None, freed_tab);
        }

        let ev = json!({
            "t": "bdl",
            "ev": "state",
            "id": id,
            "state": snap.state,
            "received": snap.received,
            "total": snap.total,
            "reason": snap.reason,
            "canResume": snap.can_resume,
            "path": snap.path,
            "name": snap.name,
        });
        (Some(ev), freed_tab)
    }

    /// Snapshot de todos os downloads realmente ativos agora (para sincronizar UI no boot/reload).
    pub unsafe fn live_snapshots(&mut self) -> Vec<Value> {
        let mut out = Vec::new();
        for (id, entry) in self.active.iter_mut().filter(|(_, e)| !e.taken) {
            if let Some(snap) = inspect_op(&entry.op, &entry.path, &entry.url) {
                entry.last_state = snap.state.to_string();
                entry.last_recv = snap.received;
                entry.last_total = snap.total;
                entry.path = snap.path.clone();
                entry.name = snap.name.clone();
                out.push(json!({
                    "id": id,
                    "name": snap.name,
                    "path": snap.path,
                    "url": entry.url,
                    "mime": entry.mime,
                    "received": snap.received,
                    "total": snap.total,
                    "state": snap.state,
                    "reason": snap.reason,
                    "canResume": snap.can_resume,
                    "ts": entry.ts,
                    "source": "browser",
                }));
            }
        }
        out
    }

    pub unsafe fn pause(&mut self, id: &str) -> Option<Value> {
        if let Some(entry) = self.active.get(id) {
            if entry.op.Pause().is_ok() {
                return None; // StateChanged ou poll emitirá o novo estado
            }
        }
        // Item não existe mais ou falhou COM: força reconciliação imediata na UI.
        self.active.remove(id);
        Some(json!({
            "t": "bdl",
            "ev": "state",
            "id": id,
            "state": "interrupted",
            "reason": "Interrompido",
            "canResume": false,
        }))
    }

    pub unsafe fn resume(&mut self, id: &str) -> Option<Value> {
        if let Some(entry) = self.active.get(id) {
            if entry.op.Resume().is_ok() {
                return None;
            }
        }
        self.active.remove(id);
        Some(json!({
            "t": "bdl",
            "ev": "state",
            "id": id,
            "state": "interrupted",
            "reason": "Não foi possível retomar",
            "canResume": false,
        }))
    }

    pub unsafe fn cancel(&mut self, id: &str) -> (Option<Value>, Option<String>) {
        if let Some(entry) = self.active.get(id) {
            let tab_id = entry.tab_id.clone();
            let cancel_ok = entry.op.Cancel().is_ok();
            // Verifica se já concluiu antes de cancelar
            if let Some(snap) = inspect_op(&entry.op, &entry.path, &entry.url) {
                if snap.state == "completed" {
                    let (ev, freed) = self.apply_state_event(id);
                    return (ev, freed);
                }
            }
            if cancel_ok {
                // Remove e emite cancelado imediatamente para resposta instantânea na UI
                let recv = entry.last_recv;
                let tot = entry.last_total;
                let path = entry.path.clone();
                let name = entry.name.clone();
                self.active.remove(id);
                let freed = (!self.has_tab_active(&tab_id)).then_some(tab_id);
                return (
                    Some(json!({
                        "t": "bdl",
                        "ev": "state",
                        "id": id,
                        "state": "cancelled",
                        "received": recv,
                        "total": tot,
                        "reason": "Cancelado",
                        "canResume": false,
                        "path": path,
                        "name": name,
                    })),
                    freed,
                );
            }
        }
        // Item órfão (não está mais no mapa do motor): cancela na UI sem travar.
        let removed = self.active.remove(id);
        let freed = removed
            .map(|e| e.tab_id)
            .filter(|tid| !self.has_tab_active(tid));
        (
            Some(json!({
                "t": "bdl",
                "ev": "state",
                "id": id,
                "state": "cancelled",
                "reason": "Cancelado",
                "canResume": false,
            })),
            freed,
        )
    }
}

/// Garante que existe uma thread de polling de 400 ms rodando enquanto houver downloads ativos.
pub fn ensure_poller(reg: &mut DownloadRegistry, send_poll: impl Fn() -> bool + Send + 'static) {
    if reg.active.is_empty() {
        reg.poll_run.store(false, Ordering::Relaxed);
        return;
    }
    if reg.poll_run.swap(true, Ordering::SeqCst) {
        return;
    }
    let flag = reg.poll_run.clone();
    std::thread::spawn(move || {
        while flag.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(400));
            if !flag.load(Ordering::Relaxed) || !send_poll() {
                break;
            }
        }
        flag.store(false, Ordering::SeqCst);
    });
}

#[derive(Debug, Clone)]
pub struct ReconcileInput {
    pub id: String,
    pub path: String,
    pub state: String,
    pub received: i64,
    pub total: i64,
}

/// Roda fora da thread da UI para checar existência em disco e curar itens travados em `in_progress`/`paused`.
pub fn reconcile_disk(items: Vec<ReconcileInput>, active_ids: HashSet<String>) -> Value {
    let mut exists_map = serde_json::Map::new();
    let mut updates = Vec::new();

    for it in items {
        if active_ids.contains(&it.id) {
            continue;
        }
        if it.state == "in_progress" || it.state == "paused" {
            if let Some(sz) = file_size_if_ready(&it.path).filter(|&s| s > 0) {
                exists_map.insert(it.id.clone(), Value::Bool(true));
                updates.push(json!({
                    "id": it.id,
                    "state": "completed",
                    "received": sz as i64,
                    "total": sz as i64,
                    "reason": "",
                    "canResume": false,
                }));
            } else {
                exists_map.insert(it.id.clone(), Value::Bool(false));
                updates.push(json!({
                    "id": it.id,
                    "state": "interrupted",
                    "received": it.received,
                    "total": it.total,
                    "reason": "Interrompido",
                    "canResume": false,
                }));
            }
        } else if it.state == "completed" {
            let ok = !it.path.is_empty() && Path::new(&it.path).exists();
            exists_map.insert(it.id.clone(), Value::Bool(ok));
            if ok && (it.total <= 0 || it.received <= 0) {
                if let Some(md) = std::fs::metadata(&it.path).ok().filter(|m| m.is_file()) {
                    let sz = md.len() as i64;
                    if sz > 0 {
                        updates.push(json!({
                            "id": it.id,
                            "state": "completed",
                            "received": sz,
                            "total": sz,
                            "reason": "",
                            "canResume": false,
                        }));
                    }
                }
            }
        }
    }

    json!({
        "t": "bdl",
        "ev": "reconcile",
        "exists": exists_map,
        "updates": updates,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_filename_from_path_or_encoded_url() {
        assert_eq!(filename_from(r"C:\Users\Admin\Downloads\musica_1.mp3", "https://x.test/a"), "musica_1.mp3");
        assert_eq!(
            filename_from("", "https://cdn.example.com/files/meu%20arquivo%20(1).pdf?token=abc"),
            "meu arquivo (1).pdf"
        );
        assert_eq!(filename_from("", ""), "arquivo");
    }

    #[test]
    fn reconciles_stuck_in_progress_against_disk() {
        let dir = std::env::temp_dir().join(format!("solas_dl_test_{}", now_ms()));
        let _ = std::fs::create_dir_all(&dir);
        let done_file = dir.join("finished.mp3");
        std::fs::write(&done_file, vec![1u8; 4096]).unwrap();
        let partial_file = dir.join("partial.mp3");
        std::fs::write(&partial_file, vec![1u8; 1024]).unwrap();
        std::fs::write(format!("{}.crdownload", partial_file.display()), vec![1u8; 1024]).unwrap();
        let missing_file = dir.join("gone.mp3");

        let res = reconcile_disk(
            vec![
                ReconcileInput {
                    id: "a".into(),
                    path: done_file.to_string_lossy().into(),
                    state: "in_progress".into(),
                    received: 0,
                    total: 0,
                },
                ReconcileInput {
                    id: "b".into(),
                    path: partial_file.to_string_lossy().into(),
                    state: "in_progress".into(),
                    received: 1024,
                    total: 4096,
                },
                ReconcileInput {
                    id: "c".into(),
                    path: missing_file.to_string_lossy().into(),
                    state: "in_progress".into(),
                    received: 0,
                    total: 0,
                },
            ],
            HashSet::new(),
        );

        let updates = res["updates"].as_array().unwrap();
        assert_eq!(updates.len(), 3);
        let find = |id: &str| updates.iter().find(|u| u["id"] == id).unwrap();
        assert_eq!(find("a")["state"], "completed");
        assert_eq!(find("a")["total"], 4096);
        assert_eq!(find("b")["state"], "interrupted");
        assert_eq!(find("c")["state"], "interrupted");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

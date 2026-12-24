//! Gravação que não perde dados: escreve num arquivo temporário, confirma no disco e só então troca.
//!
//! Queda de energia ou disco cheio no meio da gravação deixa o arquivo anterior inteiro. Listas pequenas
//! e importantes guardam também uma cópia `.bak` da última abertura; um arquivo ilegível é posto de lado
//! (nunca apagado) e a cópia assume.
use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Troca o conteúdo do arquivo de uma vez só. Em caso de erro, o anterior continua como estava.
pub fn write(path: &Path, data: impl AsRef<[u8]>) -> std::io::Result<()> {
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let tmp = path.with_file_name(format!("{name}.{}-{}.tmp", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
    let r = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data.as_ref())?;
        f.sync_data()?;
        drop(f);
        // Antivírus e indexador seguram o arquivo por instantes.
        let mut last = Ok(());
        for wait in [0, 5, 20, 60, 150] {
            std::thread::sleep(Duration::from_millis(wait));
            last = std::fs::rename(&tmp, path);
            if last.is_ok() { break; }
        }
        last
    })();
    if r.is_err() { let _ = std::fs::remove_file(&tmp); }
    r
}

fn bak(path: &Path) -> PathBuf {
    path.with_file_name(format!("{}.bak", path.file_name().unwrap_or_default().to_string_lossy()))
}

/// `write` + cópia do que estava salvo quando o Solas abriu. Para listas e configurações.
pub fn save(path: &Path, json: impl AsRef<[u8]>) -> bool {
    static KEPT: OnceLock<Mutex<HashSet<PathBuf>>> = OnceLock::new();
    if KEPT.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner()).insert(path.into())
        && std::fs::read(path).is_ok_and(|b| serde_json::from_slice::<serde::de::IgnoredAny>(&b).is_ok()) {
        let _ = std::fs::copy(path, bak(path));
    }
    write(path, json).is_ok()
}

/// Lê um JSON salvo. Ilegível: vai para o lado e a cópia assume.
pub fn read(path: &Path) -> Option<String> {
    let ok = |s: &String| serde_json::from_str::<serde::de::IgnoredAny>(s).is_ok();
    match std::fs::read(path) {
        Ok(b) => {
            if let Some(s) = String::from_utf8(b).ok().filter(ok) { return Some(s); }
            set_aside(path);
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return None,
    }
    std::fs::read_to_string(bak(path)).ok().filter(ok)
}

/// Guarda um arquivo ilegível com outro nome, para dar para resgatar à mão.
pub fn set_aside(path: &Path) {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let _ = std::fs::rename(path, path.with_file_name(format!("{name}.danificado-{t}")));
}

// ── gravações da interface: fora da thread dela, em ordem, e a mais nova vence ──

#[derive(Default)]
struct Queue { jobs: Mutex<(HashMap<PathBuf, String>, bool)>, bell: Condvar }

fn queue() -> &'static Queue {
    static Q: OnceLock<&'static Queue> = OnceLock::new();
    Q.get_or_init(|| {
        let q: &'static Queue = Box::leak(Box::default());
        std::thread::spawn(move || loop {
            let mut g = q.jobs.lock().unwrap_or_else(|e| e.into_inner());
            while g.0.is_empty() { g = q.bell.wait(g).unwrap_or_else(|e| e.into_inner()); }
            let batch = std::mem::take(&mut g.0);
            g.1 = true;
            drop(g);
            for (p, d) in batch { save(&p, d); }
            q.jobs.lock().unwrap_or_else(|e| e.into_inner()).1 = false;
            q.bell.notify_all();
        });
        q
    })
}

pub fn later(path: PathBuf, json: String) {
    let q = queue();
    q.jobs.lock().unwrap_or_else(|e| e.into_inner()).0.insert(path, json);
    q.bell.notify_all();
}

/// Espera o que falta gravar, antes de sair.
pub fn flush() {
    let (q, end) = (queue(), Instant::now() + Duration::from_secs(4));
    let mut g = q.jobs.lock().unwrap_or_else(|e| e.into_inner());
    while !g.0.is_empty() || g.1 {
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() { return; }
        g = q.bell.wait_timeout(g, left).unwrap_or_else(|e| e.into_inner()).0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("solas-store-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn arquivo_ilegivel_volta_da_copia_e_fica_guardado() {
        let d = dir("bak");
        let p = d.join("lista.json");
        std::fs::write(&p, "[1]").unwrap();
        assert!(save(&p, "[1,2]"));
        assert!(save(&p, "[1,2,3]"));
        assert_eq!(read(&p).unwrap(), "[1,2,3]");
        std::fs::write(&p, "[1,2,").unwrap();
        assert_eq!(read(&p).unwrap(), "[1]");
        let names: Vec<String> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert!(names.iter().any(|n| n.contains("danificado")) && !names.iter().any(|n| n.ends_with(".tmp")), "{names:?}");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn fila_grava_so_o_mais_novo_e_o_flush_espera() {
        let d = dir("fila");
        let p = d.join("session.json");
        for i in 0..200 { later(p.clone(), format!("[{i}]")); }
        flush();
        assert_eq!(std::fs::read_to_string(&p).unwrap(), "[199]");
        let _ = std::fs::remove_dir_all(d);
    }
}

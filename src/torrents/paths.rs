//! Nomes de arquivo de torrent, seguros para o Windows.
//!
//! O nome vem de quem criou o torrent. O motor barra `..`, mas não `C:`, `NUL`, `a:b` nem dois
//! nomes que só diferem em maiúsculas: aqui tudo isso vira nome comum, dentro da pasta.

use librqbit::storage::filesystem::{FilesystemStorage, FilesystemStorageFactory};
use librqbit::storage::{BoxStorageFactory, StorageFactory, StorageFactoryExt, TorrentStorage};
use librqbit::{ManagedTorrentShared, TorrentMetadata};
use std::any::TypeId;
use std::collections::HashSet;
use std::io::IoSlice;
use std::path::{Path, PathBuf};

const RESERVED: [&str; 4] = ["con", "prn", "aux", "nul"];

/// Um pedaço do caminho (pasta ou arquivo) que o Windows aceita.
pub fn component(raw: &str) -> String {
    let mut s: String = raw
        .chars()
        .map(|c| if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') { '_' } else { c })
        .collect();
    s = s.trim().trim_end_matches(['.', ' ']).to_string();
    // 200 deixa folga para o sufixo de nome repetido e mantém a extensão.
    if s.chars().count() > 200 {
        let ext = Path::new(&s).extension().and_then(|e| e.to_str()).filter(|e| e.chars().count() <= 12).map(|e| format!(".{e}")).unwrap_or_default();
        let keep = 200 - ext.chars().count();
        s = s.chars().take(keep).collect::<String>().trim_end().to_string() + &ext;
    }
    let stem = s.split('.').next().unwrap_or("").trim().to_ascii_lowercase();
    let port = |p: &str| stem.strip_prefix(p).is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit());
    if s.is_empty() || RESERVED.contains(&stem.as_str()) || port("com") || port("lpt") {
        s.insert(0, '_');
    }
    s
}

/// Caminhos relativos de todos os arquivos, sem dois que caiam no mesmo lugar no Windows.
pub fn relative<'a>(files: impl Iterator<Item = (Vec<String>, bool)> + 'a) -> Vec<PathBuf> {
    let mut seen: HashSet<String> = HashSet::new();
    files
        .map(|(parts, padding)| {
            let mut parts: Vec<String> = parts.iter().map(|p| component(p)).collect();
            if padding {
                return parts.iter().collect();
            }
            let last = parts.pop().unwrap_or_else(|| "_".into());
            let dir: PathBuf = parts.iter().collect();
            let mut name = last.clone();
            let mut n = 2;
            while !seen.insert(dir.join(&name).to_string_lossy().to_lowercase()) {
                let p = Path::new(&last);
                let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(&last);
                let ext = p.extension().and_then(|s| s.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
                name = format!("{stem} ({n}){ext}");
                n += 1;
            }
            dir.join(name)
        })
        .collect()
}

pub fn of(info: &librqbit::ValidatedTorrentMetaV1Info<librqbit::ByteBufOwned>) -> Vec<PathBuf> {
    relative(info.iter_file_details_ext().map(|f| (f.details.filename.to_vec(), f.details.attrs().padding)))
}

/// O armazenamento do motor, só que com os nomes daqui.
#[derive(Default, Clone, Copy)]
pub struct SafeFs;

pub struct SafeStorage {
    inner: Box<dyn TorrentStorage>,
}

impl StorageFactory for SafeFs {
    type Storage = SafeStorage;
    fn create(&self, shared: &ManagedTorrentShared, meta: &TorrentMetadata) -> anyhow::Result<SafeStorage> {
        let fs: FilesystemStorage = FilesystemStorageFactory::default().create(shared, meta)?;
        Ok(SafeStorage { inner: Box::new(fs) })
    }
    // A retomada rápida pergunta se é o armazenamento em disco: é, com outro nome por cima.
    fn is_type_id(&self, id: TypeId) -> bool {
        id == TypeId::of::<Self>() || id == TypeId::of::<FilesystemStorageFactory>()
    }
    fn clone_box(&self) -> BoxStorageFactory {
        self.boxed()
    }
}

impl TorrentStorage for SafeStorage {
    fn init(&mut self, shared: &ManagedTorrentShared, meta: &TorrentMetadata) -> anyhow::Result<()> {
        let mut file_infos = meta.file_infos.clone();
        for (f, safe) in file_infos.iter_mut().zip(of(&meta.info)) {
            f.relative_filename = safe;
        }
        let safe = TorrentMetadata {
            info: meta.info.clone(),
            torrent_bytes: meta.torrent_bytes.clone(),
            info_bytes: meta.info_bytes.clone(),
            file_infos,
        };
        self.inner.init(shared, &safe)
    }
    fn pread_exact(&self, file: usize, offset: u64, buf: &mut [u8]) -> anyhow::Result<()> {
        self.inner.pread_exact(file, offset, buf)
    }
    fn pwrite_all(&self, file: usize, offset: u64, buf: &[u8]) -> anyhow::Result<()> {
        self.inner.pwrite_all(file, offset, buf)
    }
    fn pwrite_all_vectored(&self, file: usize, offset: u64, bufs: [IoSlice<'_>; 2]) -> anyhow::Result<usize> {
        self.inner.pwrite_all_vectored(file, offset, bufs)
    }
    // O Solas nunca pede ao motor para apagar: quem apaga é a Lixeira do Windows.
    fn remove_file(&self, _: usize, _: &Path) -> anyhow::Result<()> {
        anyhow::bail!("apagar pelo motor está desligado")
    }
    fn remove_directory_if_empty(&self, _: &Path) -> anyhow::Result<()> {
        Ok(())
    }
    fn ensure_file_length(&self, file: usize, len: u64) -> anyhow::Result<()> {
        self.inner.ensure_file_length(file, len)
    }
    fn take(&self) -> anyhow::Result<Box<dyn TorrentStorage>> {
        Ok(Box::new(SafeStorage { inner: self.inner.take()? }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nome_perigoso_vira_nome_comum() {
        for (raw, ok) in [
            ("filme.mkv", "filme.mkv"),
            ("C:", "C_"),
            ("a:b.txt", "a_b.txt"),
            ("..", "_"),
            ("NUL", "_NUL"),
            ("nul.txt", "_nul.txt"),
            ("COM1.log", "_COM1.log"),
            ("comando.log", "comando.log"),
            ("fim. . ", "fim"),
            ("o quê?*", "o quê__"),
            ("..\\..\\Windows", ".._.._Windows"),
            ("", "_"),
        ] {
            assert_eq!(component(raw), ok, "{raw:?}");
        }
        let long = component(&("x".repeat(400) + ".mkv"));
        assert_eq!(long.chars().count(), 200);
        assert!(long.ends_with(".mkv"));
    }

    #[test]
    fn caminhos_nunca_saem_da_pasta_nem_se_repetem() {
        let files = [
            (vec!["a".to_string(), "Leia.txt".into()], false),
            (vec!["A".to_string(), "leia.TXT".into()], false),
            (vec!["C:".to_string(), "Windows".into(), "x.dll".into()], false),
            (vec!["a".to_string(), "b?.txt".into()], false),
            (vec!["a".to_string(), "b*.txt".into()], false),
        ];
        let out = relative(files.into_iter());
        let base = Path::new("C:\\dl");
        let mut all = HashSet::new();
        for p in &out {
            assert!(p.is_relative(), "{p:?}");
            assert!(base.join(p).starts_with(base), "{p:?}");
            assert!(all.insert(p.to_string_lossy().to_lowercase()), "repetido: {p:?}");
        }
        assert_eq!(out[1], Path::new("A").join("leia (2).TXT"));
        assert_eq!(out[4], Path::new("a").join("b_ (2).txt"));
    }
}

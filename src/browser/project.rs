//! The MCP schema has no filesystem fields. Only trusted shell IPC can consume a preview.
use super::*;
use std::fs;
use std::io::Write;

#[derive(Debug)]
pub struct Plan {
    path: PathBuf,
    url: String,
    nav: u64,
    key: u64,
    expires: Instant,
    before: String,
    after: String,
    removed: String,
    added: String,
    undo: bool,
}
const STALE: &str = "Prévia expirada ou arquivo alterado. Gere outro diff.";
fn read(path: &std::path::Path) -> Result<String, String> {
    use std::os::windows::fs::MetadataExt;
    let meta = fs::symlink_metadata(path).map_err(|_| STALE)?;
    if !meta.is_file()
        || meta.file_attributes() & 0x400 != 0
        || meta.len() > 2_000_000
        || meta.permissions().readonly()
    {
        return Err("Use um arquivo local editável de até 2 MB, sem links.".into());
    }
    fs::read_to_string(path).map_err(|_| "O arquivo precisa estar em UTF-8.".into())
}
impl Plan {
    pub(super) fn preview(
        path: &str,
        changes: Value,
        url: String,
        nav: u64,
        key: u64,
    ) -> Result<Self, String> {
        if !path.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
            || path.as_bytes().get(1..3) != Some(b":\\")
            || path[3..].contains(':')
        {
            return Err("Selecione um arquivo local.".into());
        }
        let path = PathBuf::from(path);
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !matches!(ext.as_str(), "css" | "html" | "htm") {
            return Err("Escolha CSS ou HTML.".into());
        }
        let before = read(&path)?;
        let (after, removed, added) = if ext == "css" {
            let css = changes["css"]
                .as_str()
                .filter(|s| !s.is_empty() && s.len() < 64000)
                .ok_or("Sem CSS exportável. Use seletores simples.")?;
            if changes["skipped"].as_array().is_some_and(|v| !v.is_empty()) {
                return Err("Há seletores não exportáveis ou remoções. Revise o histórico.".into());
            }
            let nl = if before.contains("\r\n") {
                "\r\n"
            } else {
                "\n"
            };
            let added = format!(
                "{nl}/* Solas DevTools IA */{nl}{}{nl}",
                css.replace('\n', nl)
            );
            (format!("{before}{added}"), String::new(), added)
        } else {
            let old = changes["old"]
                .as_str()
                .filter(|s| !s.is_empty())
                .ok_or("Última edição incompatível com HTML estático.")?;
            let new = changes["updated"].as_str().ok_or(STALE)?;
            if before.matches(old).count() != 1 || old == new {
                return Err("O trecho anterior deve ocorrer exatamente uma vez no HTML.".into());
            }
            let prefix = before.split_once(old).unwrap().0.to_ascii_lowercase();
            for (start, end) in [
                ("<script", "</script>"),
                ("<style", "</style>"),
                ("<!--", "-->"),
            ] {
                if prefix.rfind(start) > prefix.rfind(end) {
                    return Err("Trecho em contexto protegido.".into());
                }
            }
            (before.replacen(old, new, 1), old.into(), new.into())
        };
        Ok(Self {
            path,
            url,
            nav,
            key,
            expires: Instant::now() + Duration::from_secs(300),
            before,
            after,
            removed,
            added,
            undo: false,
        })
    }
    pub(super) fn matches(&self, url: &str, nav: u64) -> bool {
        self.url == url && (self.undo || self.nav == nav) && self.expires > Instant::now()
    }
    pub(super) fn diff(&self) -> Value {
        json!({"file":self.path,"removed":self.removed,"added":self.added,"key":self.key,"undo":self.undo})
    }
    pub(super) fn confirm(&mut self, key: u64, url: &str, nav: u64, write: bool) -> Reply {
        if !write || key != self.key || !self.matches(url, nav) || read(&self.path)? != self.before
        {
            return Err(STALE.into());
        }
        let tmp = self
            .path
            .with_file_name(format!(".solas-{}-{key}.tmp", std::process::id()));
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|_| "Não foi possível criar o arquivo temporário.")?;
        let written = file
            .write_all(self.after.as_bytes())
            .and_then(|_| file.sync_all());
        drop(file);
        if written.is_err()
            || read(&self.path).as_ref() != Ok(&self.before)
            || fs::rename(&tmp, &self.path).is_err()
        {
            let _ = fs::remove_file(&tmp);
            return Err(STALE.into());
        }
        if self.undo {
            self.expires = Instant::now();
            return Ok(json!({"restored":true}));
        }
        self.undo = true;
        self.key = devtools::serial();
        self.expires = Instant::now() + Duration::from_secs(3600);
        std::mem::swap(&mut self.before, &mut self.after);
        std::mem::swap(&mut self.removed, &mut self.added);
        Ok(self.diff())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn confirmation_and_conflict() {
        let path = std::env::temp_dir().join(format!("solas-test-{}.html", std::process::id()));
        let html = "<p>old</p>";
        fs::write(&path, html).unwrap();
        let mut plan = Plan::preview(
            path.to_str().unwrap(),
            json!({"old":html,"updated":"<p>new</p>"}),
            "u".into(),
            1,
            50,
        )
        .unwrap();
        assert!(plan.confirm(50, "u", 1, false).is_err());
        assert!(plan.confirm(49, "u", 1, true).is_err());
        assert!(plan.confirm(50, "u", 2, true).is_err());
        assert_eq!(read(&path).unwrap(), html);
        let undo = plan.confirm(50, "u", 1, true).unwrap();
        assert_eq!(read(&path).unwrap(), "<p>new</p>");
        fs::write(&path, "external").unwrap();
        assert!(plan
            .confirm(undo["key"].as_u64().unwrap(), "u", 1, true)
            .is_err());
        assert_eq!(read(&path).unwrap(), "external");
        fs::write(&path, "<p>new</p>").unwrap();
        plan.confirm(undo["key"].as_u64().unwrap(), "u", 2, true)
            .unwrap();
        assert_eq!(read(&path).unwrap(), html);
        fs::remove_file(path).unwrap();
    }
    #[test]
    fn css_preview_is_local_and_reversible() {
        let path = std::env::temp_dir().join(format!("solas-test-{}.css", std::process::id()));
        let s = path.to_str().unwrap();
        let css = "body {}\r\n";
        fs::write(&path, css).unwrap();
        let changes = json!({"css":"h1 { color: red !important; }","skipped":[]});
        let mut plan = Plan::preview(s, changes.clone(), "u".into(), 1, 70).unwrap();
        assert_eq!(read(&path).unwrap(), css);
        assert!(plan.diff()["added"].as_str().unwrap().contains("\r\nh1"));
        assert!(plan.confirm(70, "other", 1, true).is_err());
        let key = plan.confirm(70, "u", 1, true).unwrap()["key"]
            .as_u64()
            .unwrap();
        assert!(read(&path).unwrap().contains("color: red"));
        plan.confirm(key, "u", 1, true).unwrap();
        assert_eq!(read(&path).unwrap(), css);
        assert!(plan.confirm(key, "u", 1, true).is_err());
        assert!(Plan::preview("file.js", changes, "u".into(), 1, 1).is_err());
        fs::remove_file(path).unwrap();
    }
}

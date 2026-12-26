//! Central de downloads: costura navegador, acelerador, torrent e Windows para a tela.

use super::*;
use std::path::Path;

#[derive(Clone, Default)]
struct Prefs {
    dir: Option<PathBuf>,
    by_type: bool,
    awake: bool,
}

static PREFS: Mutex<Option<Prefs>> = Mutex::new(None);

fn prefs() -> Prefs {
    PREFS.lock().unwrap().clone().unwrap_or(Prefs { dir: None, by_type: false, awake: true })
}

/// Lê `settings.dl`. Pasta que não existe mais (pendrive, disco fora) volta para a do Windows.
pub fn set_prefs(v: &Value) {
    *PREFS.lock().unwrap() = Some(Prefs {
        dir: v["dir"].as_str().filter(|d| !d.is_empty()).map(PathBuf::from).filter(|d| d.is_absolute()),
        by_type: v["byType"].as_bool().unwrap_or(false),
        awake: v["awake"].as_bool().unwrap_or(true),
    });
}

pub fn base_dir() -> PathBuf {
    prefs().dir.filter(|d| d.is_dir()).unwrap_or_else(system::downloads_dir)
}

/// Pasta de um arquivo, com as subpastas por tipo quando ligadas.
pub fn dir_for(name: &str) -> PathBuf {
    let base = base_dir();
    match (prefs().by_type, kind(name)) {
        (true, Some(k)) => base.join(k),
        _ => base,
    }
}

fn kind(name: &str) -> Option<&'static str> {
    let ext = Path::new(name).extension()?.to_str()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "wmv" | "ts" | "flv" | "mpg" | "mpeg" => "Vídeos",
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "avif" | "svg" | "bmp" | "heic" | "tif" | "tiff" | "ico" | "psd" => "Imagens",
        "mp3" | "wav" | "flac" | "m4a" | "aac" | "ogg" | "opus" | "wma" => "Músicas",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "odt" | "ods" | "txt" | "csv" | "epub" | "rtf" | "md" => "Documentos",
        "zip" | "rar" | "7z" | "tar" | "gz" | "xz" | "zst" | "bz2" | "iso" | "img" => "Compactados",
        "exe" | "msi" | "msix" | "appx" | "apk" | "bat" | "cmd" | "ps1" | "jar" => "Programas",
        "torrent" => "Torrents",
        _ => return None,
    })
}

/// Caminho novo para um download do navegador, se as preferências mandarem para outro lugar.
pub fn reroute(path: &str, name: &str) -> Option<PathBuf> {
    let dir = dir_for(name);
    if Path::new(path).parent() == Some(dir.as_path()) {
        return None;
    }
    std::fs::create_dir_all(&dir).ok()?;
    Some(fastdl::free_path(&dir, name))
}

fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").to_string()
}

fn list(v: &Value, k: &str) -> Vec<PathBuf> {
    v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).filter(|s| !s.is_empty()).map(PathBuf::from).collect()).unwrap_or_default()
}

fn sha256(path: &Path, mut step: impl FnMut(u64, u64)) -> std::io::Result<String> {
    use sha2::Digest;
    use std::io::Read;
    let mut f = std::fs::File::open(path)?;
    let total = f.metadata()?.len();
    let (mut h, mut buf, mut done, mut told) = (sha2::Sha256::new(), vec![0u8; 1 << 20], 0u64, Instant::now());
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
        done += n as u64;
        if told.elapsed() > Duration::from_millis(200) {
            told = Instant::now();
            step(done, total);
        }
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Novo nome na mesma pasta. Nunca passa por cima de outro arquivo.
fn rename(path: &Path, name: &str) -> std::result::Result<PathBuf, String> {
    let name = torrents::paths::component(name);
    let to = path.with_file_name(&name);
    if to == path {
        return Ok(to);
    }
    let only_case = to.to_string_lossy().to_lowercase() == path.to_string_lossy().to_lowercase();
    if to.exists() && !only_case {
        return Err("Já existe um arquivo com este nome na pasta.".into());
    }
    std::fs::rename(path, &to).map_err(|e| match e.raw_os_error() {
        Some(32) => "Outro programa está usando o arquivo.".to_string(),
        Some(2) => "O arquivo não está mais nesta pasta.".to_string(),
        _ => format!("Não deu para renomear: {e}"),
    })?;
    Ok(to)
}

impl App {
    fn cookies_line(&self, url: &str) -> String {
        self.web.cookies_for_url(url).iter().map(|c| format!("{}={}", c.name, c.value)).collect::<Vec<_>>().join("; ")
    }

    fn agent_text(&self) -> String {
        let v = self.chromium();
        let major = v.split('.').next().unwrap_or("140");
        format!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{major}.0.0.0 Safari/537.36 Edg/{major}.0.0.0")
    }

    /// Alguma extensão ou o Windows mandam o tráfego por um proxy? O acelerador sairia por fora.
    fn behind_proxy(&self) -> bool {
        fastdl::system_proxy() || self.exts.borrow().iter().any(|e| e.enabled && extensions::permissions(&e.dir).iter().any(|p| p == "proxy"))
    }

    /// Depois que a tela abre: retoma o que ficou pela metade.
    pub(super) fn dl_boot(&mut self) {
        if incognito() || std::mem::replace(&mut self.dl_booted, true) {
            return;
        }
        let cookies = self.fast.saved().into_iter().map(|(id, url)| (id, self.cookies_line(&url))).collect();
        self.fast.boot(cookies);
        if let Some(t) = &self.tor {
            t.boot();
        }
    }

    pub(super) fn dl_settings(&mut self, v: &Value) {
        if !v.is_object() {
            return;
        }
        set_prefs(v);
        self.fast.configure(fastdl::Cfg::from(v));
        if let Some(t) = &self.tor {
            t.set_downloads(base_dir());
        }
    }

    /// Um download grande começou no navegador: pergunta ao servidor se dá para acelerar.
    pub(super) fn fast_try(&self, id: String, mut origin: fastdl::Origin, total: u64) {
        if incognito() || !self.fast.cfg().on || total < fastdl::MIN_SIZE || self.behind_proxy() {
            return;
        }
        origin.cookies = self.cookies_line(&origin.url);
        let p = self.proxy.clone();
        std::thread::spawn(move || {
            if let Ok(r) = fastdl::probe(&origin) {
                // Tamanho diferente = não é o mesmo arquivo (POST, link de uso único, página de login).
                if r.ranges && r.total == total {
                    let _ = p.send_event(Ev::FastGo(id, origin, r));
                }
            }
        });
    }

    pub(super) fn fast_go(&self, id: String, origin: fastdl::Origin, p: fastdl::Probe) {
        let (path, ts) = {
            let mut reg = self.bdl.borrow_mut();
            let Some(d) = reg.active.get_mut(&id) else { return };
            let Some(now) = (unsafe { downloads::inspect_op(&d.op, &d.path, &d.url) }) else { return };
            // Quase no fim, pausado ou já com problema: deixa como está.
            if now.state != "in_progress" || p.total.saturating_sub(now.received.max(0) as u64) < fastdl::MIN_SIZE / 2 {
                return;
            }
            if unsafe { d.op.Pause() }.is_err() {
                return;
            }
            d.taken = true;
            (PathBuf::from(&now.path), d.ts)
        };
        self.fast.start(id, origin, p, path, ts, true);
    }

    pub(super) fn fast_out(&mut self, out: fastdl::Out) {
        match out {
            fastdl::Out::Ui(v) => self.emit(v),
            fastdl::Out::Commit(id) => {
                let gone = self.bdl.borrow_mut().active.remove(&id);
                if let Some(d) = gone {
                    unsafe {
                        let _ = d.op.Cancel();
                    }
                    if !self.bdl.borrow().has_tab_active(&d.tab_id) {
                        self.draining_tabs.remove(&d.tab_id);
                    }
                }
            }
            fastdl::Out::Back(id, paused) => {
                if let Some(d) = self.bdl.borrow_mut().active.get_mut(&id) {
                    d.taken = false;
                }
                if !paused {
                    let ev = unsafe { self.bdl.borrow_mut().resume(&id) };
                    if let Some(ev) = ev {
                        self.emit(ev);
                    }
                }
                self.poll_downloads();
            }
        }
    }

    /// Não deixa o PC dormir no meio de um download.
    pub(super) fn dl_awake(&mut self) {
        let busy = self.fast.busy()
            || self.tor.as_ref().is_some_and(|t| t.busy.load(Ordering::Relaxed))
            || self.bdl.borrow().active.values().any(|d| d.last_state == "in_progress");
        let on = busy && prefs().awake;
        if std::mem::replace(&mut self.dl_holds, on) != on {
            shellfx::keep_awake(on);
        }
    }

    fn dl_add(&self, v: &Value) {
        let (p, key) = (self.proxy.clone(), text(v, "key"));
        let url = text(v, "url").trim().to_string();
        let say = move |v: Value| {
            let _ = p.send_event(Ev::BrowserDl(v));
        };
        if !url::Url::parse(&url).is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.has_host()) {
            return say(json!({"t":"dlAdd","key":key,"error":"Este endereço não é um link de arquivo."}));
        }
        if incognito() || self.behind_proxy() {
            // Sem acelerador, quem baixa é o navegador, numa aba.
            return say(json!({"t":"dlAdd","key":key,"tab":url}));
        }
        let origin = fastdl::Origin { cookies: self.cookies_line(&url), ua: self.agent_text(), referrer: text(v, "referrer"), url };
        let (fast, tor) = (self.fast.clone(), self.tor.clone());
        std::thread::spawn(move || match fastdl::probe(&origin) {
            Err(e) if e == fastdl::NO_HOST => say(json!({"t":"dlAdd","key":key,"error":e})),
            // Tem servidor que só atende navegador: a aba baixa pelo caminho normal.
            Err(_) => say(json!({"t":"dlAdd","key":key,"tab":origin.url,"page":true,"refused":true})),
            Ok(p) if p.mime.contains("bittorrent") || p.name.to_lowercase().ends_with(".torrent") => {
                if let Some(t) = tor {
                    t.handle(json!({"op":"add","src":p.url}));
                }
                say(json!({"t":"dlAdd","key":key,"ok":true,"torrent":true}));
            }
            Ok(p) if p.mime.starts_with("text/html") => say(json!({"t":"dlAdd","key":key,"tab":origin.url,"page":true})),
            Ok(p) => {
                let dir = dir_for(&p.name);
                let path = fastdl::free_path(&dir, &p.name);
                let ts = downloads::now_ms();
                say(json!({"t":"dlAdd","key":key,"ok":true,"name":p.name}));
                fast.start(format!("fx_{ts}"), origin, p, path, ts, false);
            }
        });
    }

    /// Ordens da área de downloads. `false` = não é daqui.
    pub(super) fn dl_op(&mut self, t: &str, v: &Value) -> bool {
        let id = text(v, "id");
        let p = self.proxy.clone();
        let say = move |v: Value| {
            let _ = p.send_event(Ev::BrowserDl(v));
        };
        match t {
            "bdlPause" if self.fast.has(&id) => self.fast.pause(&id),
            "bdlCancel" if self.fast.has(&id) => self.fast.cancel(&id),
            "bdlResume" if self.fast.has(&id) => {
                let c = self.fast.url_of(&id).map(|u| self.cookies_line(&u));
                self.fast.resume(&id, c);
            }
            "tor" => match &self.tor {
                Some(tor) => tor.handle(v.clone()),
                None => say(json!({"t":"tor","ev":"error","message":"Torrents não funcionam na janela anônima."})),
            },
            "dlAdd" => self.dl_add(v),
            "dlThumb" => {
                let key = text(v, "key");
                shellfx::thumb(
                    PathBuf::from(text(v, "path")),
                    v["size"].as_i64().unwrap_or(96) as i32,
                    Box::new(move |r| {
                        let (content, img) = r.unwrap_or_default();
                        say(json!({"t":"dlThumb","key":key,"content":content,"img":img}));
                    }),
                );
            }
            "dlDrag" => {
                use tao::platform::windows::WindowExtWindows;
                let paths = list(v, "paths");
                let hwnd = windows::Win32::Foundation::HWND(self.window.hwnd() as *mut _);
                let release = self.comp.ui_releaser();
                // Fora do laço do tao: o arrasto do Windows tem o próprio laço de mensagens.
                self.comp.dispatch(move || {
                    let ok = shellfx::drag(hwnd, &paths);
                    release();
                    say(json!({"t":"dlDragEnd","ok":ok}));
                });
            }
            // Terminou com o Solas atrás de outra janela: cartão do lado de fora.
            "dlNotify" => {
                if !self.window.is_focused() || !self.window.is_visible() {
                    let path = text(v, "path");
                    let _ = self.proxy.send_event(Ev::Toast(
                        json!({"app":"solas","appLabel":"Download","title":text(v, "name"),"sub":format!("Pronto · {}", text(v, "size")),"icon":"download","sound":"star","ms":8000,
                            "actions":[{"label":"Abrir","cmd":"open","arg":path,"primary":true},{"label":"Mostrar na pasta","cmd":"reveal","arg":path}]})
                        .to_string(),
                    ));
                }
            }
            "dlCopy" => {
                let ok = shellfx::copy(&list(v, "paths"));
                say(json!({"t":"dlCopied","ok":ok}));
            }
            "dlOpenWith" => {
                use tao::platform::windows::WindowExtWindows;
                let hwnd = self.window.hwnd() as isize;
                let path = PathBuf::from(text(v, "path"));
                std::thread::spawn(move || shellfx::open_with(windows::Win32::Foundation::HWND(hwnd as *mut _), &path));
            }
            "dlTrash" => {
                let (paths, ids) = (list(v, "paths"), v["ids"].clone());
                std::thread::spawn(move || {
                    let there: Vec<_> = paths.into_iter().filter(|p| p.exists()).collect();
                    let r = if there.is_empty() { Ok(()) } else { shellfx::recycle(&there) };
                    say(json!({"t":"dlTrashed","ids":ids,"n":there.len(),"error":r.err()}));
                });
            }
            "dlRename" => {
                let r = rename(Path::new(&text(v, "path")), &text(v, "name"));
                say(match r {
                    Ok(to) => json!({"t":"dlRenamed","id":id,"path":to,"name":to.file_name().map(|n| n.to_string_lossy().into_owned())}),
                    Err(e) => json!({"t":"dlRenamed","id":id,"error":e}),
                });
            }
            "dlHash" => {
                let path = PathBuf::from(text(v, "path"));
                std::thread::spawn(move || {
                    let r = sha256(&path, |a, b| say(json!({"t":"dlHash","id":id,"done":a,"total":b})));
                    say(match r {
                        Ok(h) => json!({"t":"dlHash","id":id,"hash":h}),
                        Err(_) => json!({"t":"dlHash","id":id,"error":"Não deu para ler o arquivo."}),
                    });
                });
            }
            "dlFolder" => {
                let d = base_dir();
                let _ = std::fs::create_dir_all(&d);
                system::open_path(&d.to_string_lossy());
            }
            "dlInfo" => {
                let d = base_dir();
                let handler = !incognito() && default_browser::torrents_ours();
                say(json!({"t":"dlInfo","dir":d,"free":torrents::free_space(&d),"handler":handler,"proxy":self.behind_proxy()}));
            }
            // Sem `why` = pasta padrão; com `why`, a tela sabe quem pediu.
            "dlPickFolder" => {
                let from = Some(text(v, "from")).filter(|f| !f.is_empty()).unwrap_or_else(|| base_dir().to_string_lossy().into_owned());
                let why = v["why"].clone();
                std::thread::spawn(move || {
                    let dir = ai::pick_folder_native(&from);
                    let free = dir.as_ref().and_then(|d| torrents::free_space(Path::new(d)));
                    say(json!({"t":"dlPicked","why":why,"dir":dir,"free":free}));
                });
            }
            "torPick" => {
                let tor = self.tor.clone();
                std::thread::spawn(move || {
                    for f in ai::pick_files("").into_iter().filter(|f| f.to_lowercase().ends_with(".torrent")) {
                        if let Some(t) = &tor {
                            t.handle(json!({"op":"add","src":f}));
                        }
                    }
                });
            }
            "torHandler" if !incognito() => {
                let r = if v["on"] == true { default_browser::register_torrents() } else { default_browser::unregister_torrents() };
                say(json!({"t":"dlInfo","handler":default_browser::torrents_ours(),"error":r.is_err()}));
            }
            _ => return false,
        }
        true
    }

    pub(super) fn dl_shutdown(&self) {
        self.fast.shutdown();
        if let Some(t) = &self.tor {
            t.shutdown();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_tipo_na_sua_pasta() {
        assert_eq!(kind("a.MKV"), Some("Vídeos"));
        assert_eq!(kind("a.tar.gz"), Some("Compactados"));
        assert_eq!(kind("a.xyz"), None);
        assert_eq!(kind("sem extensão"), None);
    }

    #[test]
    fn renomear_nao_passa_por_cima() {
        let d = std::env::temp_dir().join(format!("solas-ren-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.txt"), "a").unwrap();
        std::fs::write(d.join("b.txt"), "b").unwrap();
        assert!(rename(&d.join("a.txt"), "b.txt").is_err());
        assert!(rename(&d.join("falta.txt"), "c.txt").is_err());
        // Um nome com barra não escapa da pasta.
        let to = rename(&d.join("a.txt"), "..\\fora.txt").unwrap();
        assert_eq!(to.parent(), Some(d.as_path()));
        let to = rename(&to, "Certo.txt").unwrap();
        assert_eq!(rename(&to, "certo.txt").unwrap().file_name().unwrap(), "certo.txt");
        assert_eq!(std::fs::read_to_string(d.join("b.txt")).unwrap(), "b");
        assert_eq!(sha256(&d.join("b.txt"), |_, _| {}).unwrap(), "3e23e8160039594a33894f6564e1b1348bbd7a0088d42c4acb73eeaed59c009d");
        std::fs::remove_dir_all(d).unwrap();
    }
}

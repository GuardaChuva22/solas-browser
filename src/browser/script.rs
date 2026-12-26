//! `eval`, `init_script` e os downloads que a página inicia enquanto a IA age.
//! O código roda no mundo da própria página. Numa aba pessoal, `ai::questions` pede permissão por site antes.
use super::*;
use base64::Engine as _;
use std::path::{Component, Path};

/// Resposta do motor, em bytes. 64 MB de arquivo viram uns 86 MB em base64.
pub(super) const RAW_MAX: usize = 100_000_000;
pub(super) const CODE_MAX: usize = 100_000;
const CHAT_MAX: usize = 60_000;
const BAD_FILE: &str = "Em file, use um caminho dentro da pasta Downloads, por exemplo meshy/modelo.glb.";

/// Pode ser lido pela página e fica fora do escopo do código, que assim aceita `return` e não colide com nada.
pub(super) fn init_wrapper(code: &str, origin: Option<&str>) -> String {
    let guard = origin.map(|o| format!("if(location.origin!=={})return;", json!(o))).unwrap_or_default();
    format!("(()=>{{{guard}try{{(()=>{{{code}\n}})();globalThis.__solasInit='ok'}}catch(e){{globalThis.__solasInit='erro: '+(e&&e.stack||e)}}}})()")
}

pub(super) fn site(url: &str) -> Option<String> {
    let u = Url::parse(url).ok()?;
    matches!(u.scheme(), "http" | "https").then(|| u.origin().ascii_serialization())
}

/// Este pedido roda código numa aba pessoal? Devolve o site que precisa de permissão.
pub fn needs_permission(proxy: EventLoopProxy<Ev>, scope: Scope, input: &Value) -> Result<Option<String>, String> {
    let init = input["init_script"].as_str().is_some_and(|s| !s.is_empty());
    if input["action"] != "eval" && (!init || input["action"] == "open") {
        return Ok(None);
    }
    let args = parse(input)?;
    args.validate(scope.write)?;
    let client = Client { task: 0, proxy, scope, tab: args.tab.clone(), deadline: Instant::now() + Duration::from_secs(10), write: true };
    Ok(client.send(Step::Site)?.as_str().map(str::to_owned))
}

fn exception(v: &Value) -> Option<String> {
    let d = v.get("exceptionDetails")?;
    let text = d["exception"]["description"]
        .as_str()
        .or(d["exception"]["value"].as_str())
        .or(d["text"].as_str())
        .unwrap_or("erro sem descrição");
    Some(text.chars().take(2000).collect())
}

/// Só acontece ao compilar: nada do código rodou ainda, então dá para repetir dentro de uma função.
fn top_level_return(v: &Value) -> bool {
    v["exceptionDetails"]["exception"]["description"].as_str().is_some_and(|s| s.starts_with("SyntaxError: Illegal return statement"))
}

enum Output {
    None,
    Text(String),
    Json(String),
    Bytes(Vec<u8>),
}

fn decode(data: &str) -> Result<Vec<u8>, String> {
    let clean: String = data.chars().filter(|c| !c.is_whitespace()).collect();
    base64::engine::general_purpose::STANDARD.decode(clean).map_err(|_| "Base64 inválido no resultado.".into())
}

impl Output {
    /// Uma data URL em base64 vira os bytes dela. Qualquer outro texto é gravado como está.
    fn bytes(self) -> Result<Option<Vec<u8>>, String> {
        Ok(match self {
            Output::None => None,
            Output::Bytes(b) => Some(b),
            Output::Json(s) => Some(s.into_bytes()),
            Output::Text(s) => {
                let data = s.strip_prefix("data:").and_then(|r| r.split_once(',')).filter(|(head, _)| head.ends_with(";base64")).map(|(_, d)| d);
                Some(match data {
                    Some(d) => decode(d)?,
                    None => s.into_bytes(),
                })
            }
        })
    }
    fn chat(self) -> Value {
        let (text, value) = match self {
            Output::None => return json!({"type":"undefined"}),
            Output::Bytes(b) => return json!({"type":"binary","bytes":b.len()}),
            Output::Json(s) => {
                let v = serde_json::from_str(&s).unwrap_or(Value::Null);
                (s, v)
            }
            Output::Text(s) => (s.clone(), json!(s)),
        };
        if text.len() <= CHAT_MAX {
            return json!({ "result": value });
        }
        json!({"truncated":true,"chars":text.chars().count(),"preview":text.chars().take(4000).collect::<String>(),
            "hint":"Resultado grande demais para o chat. Devolva menos dados ou use file para salvar tudo."})
    }
}

/// Pasta e nome do arquivo pedido, sempre dentro de uma das bases.
fn target(file: &str, bases: &[PathBuf]) -> Result<(PathBuf, PathBuf, String), String> {
    let path = PathBuf::from(file.trim().replace('/', "\\"));
    let list = |p: &Path| p.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect::<Vec<_>>();
    let (base, mut rel) = if path.is_absolute() {
        let full = list(&path);
        let base = bases.iter().find(|b| full.starts_with(&list(b))).ok_or(BAD_FILE)?;
        (base, path.components().skip(base.components().count()).collect::<PathBuf>())
    } else {
        (bases.first().ok_or(BAD_FILE)?, path)
    };
    // "Downloads\meshy\x.glb" quer dizer a própria pasta Downloads.
    if rel.components().count() > 1 && list(&rel)[0] == "downloads" {
        rel = rel.components().skip(1).collect();
    }
    let mut parts = Vec::new();
    for c in rel.components() {
        match c {
            Component::Normal(s) => {
                let s = s.to_str().ok_or(BAD_FILE)?;
                if torrents::paths::component(s) != s {
                    return Err(BAD_FILE.into());
                }
                parts.push(s.to_owned());
            }
            _ => return Err(BAD_FILE.into()),
        }
    }
    let name = parts.pop().ok_or(BAD_FILE)?;
    let dir = parts.iter().fold(base.clone(), |d, p| d.join(p));
    Ok((base.clone(), dir, name))
}

fn bases() -> Vec<PathBuf> {
    vec![dlhub::base_dir(), system::downloads_dir()]
}

/// Grava sem passar por cima de nada e com o aviso de "veio da internet" do Windows.
fn save((base, dir, name): (PathBuf, PathBuf, String), data: &[u8], from: &str) -> Result<PathBuf, String> {
    use std::io::Write;
    let fail = |e: std::io::Error| format!("Não foi possível salvar o arquivo: {e}");
    std::fs::create_dir_all(&dir).map_err(fail)?;
    // Uma junção no meio do caminho não pode levar para fora.
    if !std::fs::canonicalize(&dir).map_err(fail)?.starts_with(std::fs::canonicalize(&base).map_err(fail)?) {
        return Err(BAD_FILE.into());
    }
    let path = fastdl::free_path(&dir, &name);
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(fail)?;
    if let Err(e) = f.write_all(data).and_then(|()| f.flush()) {
        drop(f);
        let _ = std::fs::remove_file(&path);
        return Err(fail(e));
    }
    drop(f);
    shellfx::mark_web(&path, from);
    Ok(path)
}

fn fresh(state: &Value, after: u64) -> Vec<Value> {
    state["downloads"].as_array().map(|a| a.iter().filter(|d| d["id"].as_u64() > Some(after)).cloned().collect()).unwrap_or_default()
}

impl Client {
    /// Resposta crua do motor, interpretada aqui e não na linha da interface.
    fn raw(&self, method: &'static str, params: Value) -> Reply {
        let out = self.send(Step::Script(method, params))?;
        serde_json::from_str(out.as_str().unwrap_or_default()).map_err(|_| "Resposta inválida do motor.".into())
    }
    fn left(&self) -> u64 {
        self.deadline.saturating_duration_since(Instant::now()).as_millis() as u64
    }
    /// `Err` de dentro é o erro que a página lançou.
    fn evaluate(&self, code: &str, for_file: bool) -> Result<Result<(Output, bool), String>, String> {
        let go = |code: &str| {
            self.raw(
                "Runtime.evaluate",
                // replMode aceita `await` solto e repetir `const` entre chamadas. Uma Promise devolvida é aguardada logo abaixo.
                json!({"expression":code,"replMode":true,"awaitPromise":true,"returnByValue":false,"userGesture":true,"timeout":self.left(),"objectGroup":"solas-eval"}),
            )
        };
        let mut v = go(code)?;
        if top_level_return(&v) {
            v = go(&format!("(async()=>{{{code}\n}})()"))?;
        }
        if let Some(e) = exception(&v) {
            return Ok(Err(e));
        }
        let r = &v["result"];
        let Some(id) = r["objectId"].as_str() else {
            return Ok(Ok((
                match (r["value"].as_str(), r["type"].as_str()) {
                    (Some(s), _) => Output::Text(s.to_owned()),
                    (_, Some("undefined")) => Output::None,
                    _ => match r["unserializableValue"].as_str() {
                        Some(s) => Output::Text(s.to_owned()),
                        None => Output::Json(r["value"].to_string()),
                    },
                },
                false,
            )));
        };
        let v = self.raw(
            "Runtime.callFunctionOn",
            json!({"objectId":id,"functionDeclaration":include_str!("../browser_eval.js"),"arguments":[{"value":for_file}],"awaitPromise":true,"returnByValue":true,"userGesture":true}),
        )?;
        let _ = self.raw("Runtime.releaseObjectGroup", json!({"objectGroup":"solas-eval"}));
        if let Some(e) = exception(&v) {
            return Ok(Err(e));
        }
        let v = &v["result"]["value"];
        let data = v["data"].as_str().unwrap_or_default();
        Ok(Ok((
            match v["kind"].as_str() {
                Some("bytes") => Output::Bytes(decode(data)?),
                Some("text") => Output::Text(data.to_owned()),
                Some("json") => Output::Json(data.to_owned()),
                _ => Output::None,
            },
            v["binary"] == true,
        )))
    }
    pub(super) fn eval(&self, args: &Args, state: Value) -> Reply {
        let to = if args.file.is_empty() { None } else { Some(target(&args.file, &bases())?) };
        self.overlay(json!({"op":"status","label":"Executando script…"}));
        let last = state["downloads"].as_array().and_then(|a| a.last()).and_then(|d| d["id"].as_u64()).unwrap_or(0);
        let mut out = match self.evaluate(&args.text, to.is_some())? {
            Err(e) => json!({ "exception": e }),
            Ok((v, binary)) => match to {
                None => {
                    let mut chat = v.chat();
                    if binary {
                        chat["hint"] = json!("Conteúdo binário. Repita com file para salvar em Downloads.");
                    }
                    chat
                }
                Some(to) => match v.bytes()? {
                    None => json!({"type":"undefined","saved":null,"hint":"O código não devolveu nada, então nenhum arquivo foi criado."}),
                    Some(data) => {
                        let path = save(to, &data, state["url"].as_str().unwrap_or_default())?;
                        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                        let ts = downloads::now_ms();
                        let _ = self.proxy.send_event(Ev::BrowserDl(json!({"t":"bdl","ev":"done","id":format!("ia_{ts}_{}",devtools::serial()),
                            "name":name,"path":path,"url":"","received":data.len(),"total":data.len(),"ts":ts,"source":"browser"})));
                        json!({"saved":path,"bytes":data.len()})
                    }
                },
            },
        };
        // Um clique em <a download> só vira download um instante depois.
        let grace = Instant::now() + Duration::from_millis(250);
        while let Ok(now) = self.send(Step::State) {
            let list = fresh(&now, last);
            let busy = list.iter().any(|d| d["state"] == "in_progress");
            if list.is_empty() && Instant::now() >= grace || !list.is_empty() && (!busy || self.left() < 1000) {
                if !list.is_empty() {
                    out["downloads"] = json!(list);
                }
                out["state"] = now;
                break;
            }
            std::thread::sleep(Duration::from_millis(120));
        }
        Ok(out)
    }
    /// Depois de carregar: o script antecipado rodou mesmo?
    pub(super) fn init_report(&self, code: &str) -> Value {
        let read = |code: String| self.raw("Runtime.evaluate", json!({"expression":code,"returnByValue":true,"silent":true}));
        match read("globalThis.__solasInit".into()) {
            Ok(v) if v["result"]["value"].is_string() => v["result"]["value"].as_str().unwrap_or_default().chars().take(2000).collect::<String>().into(),
            Ok(_) => match read(format!("(()=>{{{code}\n}}),0")) {
                Ok(v) => json!(format!("não rodou: {}", exception(&v).unwrap_or_else(|| "a página não aceitou o script".into()))),
                Err(e) => json!(format!("não confirmado: {e}")),
            },
            Err(e) => json!(format!("não confirmado: {e}")),
        }
    }
}

type Op = ICoreWebView2DownloadOperation;

/// Estado por aba do que este módulo faz.
#[derive(Default)]
pub(super) struct Hooks {
    /// script antecipado registrado e a navegação que vai usá-lo
    init: RefCell<Option<(String, Option<u64>)>>,
    /// até quando a página pode baixar arquivos por causa de uma ação da IA, e quantos ainda
    armed: Rc<Cell<Option<(Instant, u8)>>>,
    list: RefCell<Vec<(u64, Op)>>,
    /// a navegação em curso virou download: não é erro de página
    download_nav: Cell<bool>,
}

impl Hooks {
    pub(super) fn unscript(&self, core: &ICoreWebView2) {
        if let Some((id, _)) = self.init.take() {
            unsafe {
                let _ = core.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(id));
            }
        }
    }
    pub(super) fn armed(&self) -> Armed {
        self.armed.clone()
    }
    pub(super) fn arm(&self, until: Instant) {
        self.armed.set(Some((until, 10)));
    }
    /// O script acabou: sobra só o tempo de um download atrasado começar.
    pub(super) fn settle(&self) {
        if let Some((until, n)) = self.armed.get() {
            self.armed.set(Some((until.min(Instant::now() + Duration::from_secs(10)), n)));
        }
    }
    pub(super) fn started(&self, nav: u64) {
        self.download_nav.set(false);
        if let Some((_, slot)) = self.init.borrow_mut().as_mut() {
            *slot = Some(nav);
        }
    }
    /// Vale para uma navegação só. Devolve se ela terminou em download.
    pub(super) fn finished(&self, core: Option<&ICoreWebView2>, nav: u64) -> bool {
        if self.init.borrow().as_ref().is_some_and(|(_, n)| *n == Some(nav)) {
            if let Some(core) = core {
                self.unscript(core);
            }
        }
        self.download_nav.replace(false)
    }
    pub(super) fn clear(&self, core: &ICoreWebView2) {
        self.unscript(core);
        self.armed.set(None);
        self.list.take();
    }
    fn take_slot(&self) -> bool {
        match self.armed.get() {
            Some((until, n)) if n > 0 && until > Instant::now() => {
                self.armed.set(Some((until, n - 1)));
                true
            }
            _ => false,
        }
    }
    pub(super) fn describe(&self) -> Value {
        let items = self.list.borrow().iter().filter_map(|(id, op)| {
            let s = unsafe { downloads::inspect_op(op, "", "") }?;
            Some(json!({"id":id,"state":s.state,"reason":s.reason,"path":s.path,"received":s.received,"total":s.total}))
        }).collect::<Vec<_>>();
        json!(items)
    }
}

pub(super) type Armed = Rc<Cell<Option<(Instant, u8)>>>;

/// O Chromium barra o segundo download seguido de uma página. Durante uma ação da IA, o limite é o nosso.
pub(super) unsafe fn allow_downloads(armed: &Armed, args: &ICoreWebView2PermissionRequestedEventArgs) -> windows::core::Result<bool> {
    let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
    args.PermissionKind(&mut kind)?;
    let on = kind == COREWEBVIEW2_PERMISSION_KIND_MULTIPLE_AUTOMATIC_DOWNLOADS
        && armed.get().is_some_and(|(until, n)| n > 0 && until > Instant::now());
    if on {
        args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
        // Vale para este pedido, sem virar preferência do site.
        args.cast::<ICoreWebView2PermissionRequestedEventArgs3>()?.SetSavesInProfile(false)?;
    }
    Ok(on)
}

impl Access {
    /// Pedido de permissão numa aba pessoal compartilhada.
    pub unsafe fn permission(&self, args: &ICoreWebView2PermissionRequestedEventArgs) {
        let _ = allow_downloads(&self.hooks.armed, args);
    }
    /// Um download começou numa aba que a IA controla. Só vale se veio de uma ação dela.
    pub fn accept_download(&self) -> bool {
        self.hooks.take_slot()
    }
    pub fn track_download(&self, op: &Op) {
        let mut list = self.hooks.list.borrow_mut();
        list.push((devtools::serial(), op.clone()));
        if list.len() > 10 {
            list.remove(0);
        }
        // O WebView2 trata o link que vira arquivo como navegação que falhou. A página continua lá.
        self.hooks.download_nav.set(self.loading.get());
        self.error.replace(None);
    }
}

/// Registra o script e só então navega, para ele rodar antes de qualquer script da página.
pub(super) unsafe fn inject(
    core: &ICoreWebView2,
    sh: &Rc<TabShared>,
    code: &str,
    go: impl FnOnce(&ICoreWebView2) -> windows::core::Result<()> + 'static,
) -> Result<(), String> {
    sh.access.hooks.unscript(core);
    let origin = if sh.access.private() { None } else { site(&pw(|p| core.Source(p))) };
    let (c, weak) = (core.clone(), Rc::downgrade(sh));
    core.AddScriptToExecuteOnDocumentCreated(
        &HSTRING::from(init_wrapper(code, origin.as_deref())),
        &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |err, id| {
            let Some(sh) = weak.upgrade() else { return Ok(()) };
            let access = &sh.access;
            if err.is_ok() {
                access.hooks.init.replace(Some((id, None)));
            }
            if !access.guarded() {
                // Revogada enquanto o script era registrado.
                access.hooks.unscript(&c);
                access.loading.set(false);
            } else if let Err(e) = go(&c) {
                access.hooks.unscript(&c);
                access.loading.set(false);
                access.error.replace(Some(win(e)));
            }
            Ok(())
        })),
    )
    .map_err(win)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_stay_inside_downloads() {
        let bases = [PathBuf::from("D:\\Baixados"), PathBuf::from("C:\\Users\\A\\Downloads")];
        let ok = |f: &str| target(f, &bases).map(|(_, d, n)| d.join(n)).ok();
        assert_eq!(ok("meshy/a.glb"), Some(PathBuf::from("D:\\Baixados\\meshy\\a.glb")));
        assert_eq!(ok("Downloads\\meshy\\a.glb"), Some(PathBuf::from("D:\\Baixados\\meshy\\a.glb")));
        assert_eq!(ok("c:\\users\\a\\downloads\\meshy\\a.glb"), Some(PathBuf::from("C:\\Users\\A\\Downloads\\meshy\\a.glb")));
        for bad in [
            "", "..\\a.txt", "meshy/../../a.txt", "C:\\Windows\\a.txt", "C:\\Users\\A\\Downloads2\\a.txt", "C:\\Users\\A\\Downloads",
            "C:\\Users\\A\\Downloads\\..\\a.txt", "\\a.txt", "C:a.txt", "a.txt:oculto", "con.txt", "\\\\srv\\x\\a.txt",
        ] {
            assert_eq!(ok(bad), None, "{bad}");
        }
    }

    #[test]
    fn saves_without_overwriting_and_marks_origin() {
        let base = std::env::temp_dir().join(format!("solas-eval-{}", std::process::id()));
        std::fs::create_dir_all(&base).unwrap();
        let put = |data: &[u8]| save(target("m/a.glb", &[base.clone()]).unwrap(), data, "https://example.org/").unwrap();
        let (a, b) = (put(b"um"), put(b"dois"));
        assert_ne!(a, b);
        assert_eq!(std::fs::read(&a).unwrap(), b"um");
        assert_eq!(std::fs::read(&b).unwrap(), b"dois");
        assert!(std::fs::read_to_string(format!("{}:Zone.Identifier", a.display())).unwrap().contains("ZoneId=3"));
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn output_formats() {
        let text = |s: &str| Output::Text(s.into()).bytes().unwrap().unwrap();
        assert_eq!(text("data:model/gltf-binary;base64,Z2xURg=="), b"glTF");
        assert_eq!(text("data:,oi"), b"data:,oi");
        assert_eq!(text("olá"), "olá".as_bytes());
        assert!(Output::Text("data:a/b;base64,%%".into()).bytes().is_err());
        assert!(Output::None.bytes().unwrap().is_none());
        assert_eq!(Output::Json("{\"a\":1}".into()).chat()["result"]["a"], 1);
        let big = Output::Text("é".repeat(CHAT_MAX)).chat();
        assert_eq!(big["truncated"], true);
        assert!(big.to_string().len() < 20_000);
    }

    #[test]
    fn downloads_need_an_action_and_have_a_limit() {
        let h = Hooks::default();
        assert!(!h.take_slot());
        h.arm(Instant::now() + Duration::from_secs(5));
        assert_eq!((0..20).filter(|_| h.take_slot()).count(), 10);
        h.arm(Instant::now() + Duration::from_secs(120));
        h.settle();
        assert!(h.armed.get().unwrap().0 <= Instant::now() + Duration::from_secs(10));
        h.arm(Instant::now() - Duration::from_millis(1));
        assert!(!h.take_slot());
    }
}

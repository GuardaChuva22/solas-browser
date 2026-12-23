use super::*;
use std::sync::atomic::AtomicU64;

static NEXT: AtomicU64 = AtomicU64::new(1);
pub(super) fn serial() -> u64 {
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub(super) fn action(a: &str) -> bool {
    matches!(
        a,
        "inspect"
            | "html"
            | "styles"
            | "rules"
            | "performance"
            | "storage"
            | "trace_start"
            | "trace_stop"
            | "network"
            | "console"
            | "edit"
            | "history"
            | "undo"
            | "redo"
            | "reset"
            | "baseline"
            | "compare"
            | "responsive"
            | "save_overrides"
            | "overrides"
            | "remove_override"
            | "clear_overrides"
            | "export_css"
            | "export_html"
    )
}
#[derive(Debug)]
pub(super) enum Command {
    Begin(Option<u64>, String),
    Check,
    Log(String, u32),
    Baseline(Option<String>),
    Save(Value),
    Overrides,
    Remove(Option<usize>),
}
struct Active {
    key: u64,
    nav: u64,
    url: String,
    deadline: Instant,
    live: Lease<()>,
    responsive: bool,
}
#[derive(Default)]
pub(super) struct State {
    active: RefCell<Option<Active>>,
    trace: RefCell<trace::Trace>,
    session: Cell<u64>,
    baseline: RefCell<Option<(String, u64, String)>>,
    saved: RefCell<HashMap<String, Value>>,
    local: Arc<()>,
    plan: RefCell<Option<project::Plan>>,
    rollback: RefCell<Option<project::Plan>>,
}
pub(super) fn cleanup(core: &ICoreWebView2, method: &str) {
    unsafe {
        let _ = core.CallDevToolsProtocolMethod(
            &HSTRING::from(method),
            &HSTRING::from("{}"),
            &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(|_, _| Ok(()))),
        );
    }
}
impl State {
    pub(super) fn maintenance(&self, tab: &Tab) {
        if self.trace.borrow().expired() {
            self.trace.borrow_mut().stop(&tab.wv.webview());
        }
        let stale = self
            .active
            .borrow()
            .as_ref()
            .filter(|a| a.deadline <= Instant::now() || a.live.strong_count() == 0)
            .map(|a| a.key);
        if let Some(key) = stale {
            self.end(tab, key)
        }
    }
    pub(super) fn end(&self, tab: &Tab, key: u64) {
        if self.active.borrow().as_ref().is_some_and(|a| a.key == key) {
            if self.active.take().is_some_and(|a| a.responsive) {
                cleanup(&tab.wv.webview(), "Emulation.clearDeviceMetricsOverride");
            }
        }
    }
    pub(super) fn revoke(&self, tab: &Tab) {
        if self.active.take().is_some_and(|a| a.responsive) {
            cleanup(&tab.wv.webview(), "Emulation.clearDeviceMetricsOverride");
        }
        self.trace.borrow_mut().stop(&tab.wv.webview());
        self.trace.take();
        self.session.set(serial());
        self.baseline.take();
        self.saved.take();
        self.plan.take();
        self.rollback.take();
    }
    pub(super) fn check(&self, job: &Job, access: &Access, url: &str) -> Result<(), String> {
        let lock = self.active.borrow();
        if let Some(a) = lock.as_ref() {
            if job.task != a.key {
                return Err("DevTools ocupado nesta aba. Aguarde.".into());
            }
            if a.nav != access.nav.get() || a.url != url || !a.live.ptr_eq(&job.scope.live) {
                return Err(DENIED.into());
            }
        } else if job.task != 0 && !matches!(job.step, Step::Dev(Command::Begin(..))) {
            return Err(DENIED.into());
        }
        if job.task != 0 {
            document_url(url, !access.private())?;
            if access.loading.get() {
                return Err("Página carregando. Aguarde.".into());
            }
        }
        Ok(())
    }
    pub(super) fn dispatch(&self, tab: &Tab, job: &Job, cmd: &Command, url: String) -> Reply {
        let nav = tab.sh.access.nav.get();
        let scope = &job.scope;
        match cmd {
            Command::Begin(expected, _) => {
                if expected.is_some_and(|v| v != nav) {
                    return Err(DENIED.into());
                }
                self.active.replace(Some(Active {
                    key: job.task,
                    nav,
                    url,
                    deadline: job.deadline,
                    live: scope.live.clone(),
                    responsive: false,
                }));
                Ok(json!(self.session.get()))
            }
            Command::Check => Ok(json!(true)),
            Command::Log(action, offset) => {
                let core = tab.wv.webview();
                let mut trace = self.trace.borrow_mut();
                match action.as_str() {
                    "trace_start" => {
                        let result = trace.start(&core, scope, url);
                        if result.is_err() {
                            trace.stop(&core)
                        }
                        result
                    }
                    "trace_stop" => {
                        trace.stop(&core);
                        Ok(json!({"active":false}))
                    }
                    _ => {
                        // The trusted panel may follow this tab's agent trace while its turn is live.
                        let panel = scope.live.ptr_eq(&Arc::downgrade(&self.local));
                        trace.read(scope, &url, action == "console", *offset as usize, panel)
                    }
                }
            }
            Command::Baseline(data) => {
                if let Some(data) = data {
                    self.baseline.replace(Some((url, nav, data.clone())));
                    Ok(json!({"baseline":true}))
                } else {
                    self.baseline
                        .borrow()
                        .as_ref()
                        .filter(|(u, n, _)| *u == url && *n == nav)
                        .map(|(_, _, data)| json!(data))
                        .ok_or("Faça uma captura inicial nesta página.".into())
                }
            }
            Command::Save(_) | Command::Overrides | Command::Remove(_) => self.overrides(cmd, url),
        }
    }
    fn overrides(&self, cmd: &Command, url: String) -> Reply {
        match cmd {
            Command::Save(edits) => {
                let mut saved = self.saved.borrow_mut();
                if edits.as_array().is_none_or(Vec::is_empty) {
                    return Err("Sem edições para salvar.".into());
                }
                if (!saved.contains_key(&url) && saved.len() >= 12)
                    || edits.to_string().len() > 100000
                {
                    return Err("Limite de 12 páginas e 100 KB de edições por página.".into());
                }
                saved.insert(url, edits.clone());
                Ok(json!({"saved":edits}))
            }
            Command::Overrides => Ok(self
                .saved
                .borrow()
                .get(&url)
                .cloned()
                .unwrap_or_else(|| json!([]))),
            Command::Remove(index) => {
                let mut saved = self.saved.borrow_mut();
                if let Some(i) = index {
                    let list = saved
                        .get_mut(&url)
                        .and_then(Value::as_array_mut)
                        .filter(|v| *i < v.len())
                        .ok_or("Índice inválido.")?;
                    list.remove(*i);
                    if list.is_empty() {
                        saved.remove(&url);
                    }
                } else {
                    saved.remove(&url);
                }
                Ok(
                    json!({"saved":saved.get(&url).cloned().unwrap_or_else(||json!([])),"appliesOnReload":true}),
                )
            }
            _ => Err(DENIED.into()),
        }
    }
    pub(super) fn emulating(&self, on: bool) {
        if let Some(a) = self.active.borrow_mut().as_mut() {
            a.responsive = on;
        }
    }
}
impl Client {
    fn command(&self, cmd: Command) -> Reply {
        self.send(Step::Dev(cmd))
    }
    pub(super) fn dev(&mut self, args: &Args, expected: Option<u64>) -> Reply {
        self.task = serial();
        let result = (|| {
            let session = self.command(Command::Begin(expected, args.action.clone()))?;
            let page = self.execute(args, session)?;
            self.command(Command::Check)?;
            Ok(page)
        })();
        let _ = self
            .proxy
            .send_event(Ev::Browser(Request::End(self.tab.clone(), self.task)));
        result
    }
    fn execute(&self, args: &Args, session: Value) -> Reply {
        let a = args.action.as_str();
        let script = include_str!("../browser_devtools.js");
        let dom = |action: &str, operations: Value| {
            self.isolated(
                json!({"action":action,"session":session,
            "selector":args.selector,"offset":args.offset,"operations":operations,
            "op":{"kind":args.kind,"selector":args.selector,"name":args.name,"value":args.value}}),
                script,
            )
        };
        match a {
            "trace_start" | "trace_stop" | "network" | "console" => {
                let res = self.command(Command::Log(a.into(), args.offset))?;
                if a == "trace_start" {
                    if let Err(e) = self
                        .cdp("Network.enable", json!({"maxPostDataSize":0}))
                        .and_then(|_| self.cdp("Runtime.enable", json!({})))
                    {
                        let _ = self.command(Command::Log("trace_stop".into(), 0));
                        return Err(e);
                    }
                }
                Ok(res)
            }
            "save_overrides" => {
                self.command(Command::Save(dom("history", Value::Null)?["edits"].take()))
            }
            "overrides" => Ok(json!({"saved":self.command(Command::Overrides)?})),
            "clear_overrides" | "remove_override" => self.command(Command::Remove(
                (a == "remove_override").then_some(args.offset as usize),
            )),
            "replay" => dom(a, self.command(Command::Overrides)?),
            "responsive" => {
                let mut results = Vec::new();
                let sizes = if args.sizes.is_empty() {
                    &[[390, 844], [768, 1024], [1440, 900]][..]
                } else {
                    &args.sizes
                };
                for [w, h] in sizes {
                    self.cdp(
                        "Emulation.setDeviceMetricsOverride",
                        json!({"width":w,"height":h,"deviceScaleFactor":1,"mobile":false}),
                    )?;
                    std::thread::sleep(Duration::from_millis(150));
                    results.push(dom("viewport", Value::Null)?);
                }
                self.cdp("Emulation.clearDeviceMetricsOverride", json!({}))?;
                Ok(json!({"results":results,"restored":dom("viewport",Value::Null)?}))
            }
            "baseline" | "compare" => {
                dom("visual_check", Value::Null)?;
                let shot = self.cdp(
                    "Page.captureScreenshot",
                    json!({"format":"png","fromSurface":true,"captureBeyondViewport":false}),
                )?;
                dom("visual_check", Value::Null)?;
                let data = shot["data"]
                    .as_str()
                    .filter(|v| !v.is_empty() && v.len() < 5000000)
                    .ok_or("Captura maior que 5 MB.")?;
                if a == "baseline" {
                    self.command(Command::Baseline(Some(data.into())))
                } else {
                    let before = self.command(Command::Baseline(None))?;
                    visual::compare(before.as_str().ok_or(DENIED)?, data)
                }
            }
            _ => dom(a, Value::Null),
        }
    }
}

impl Access {
    fn panel_scope(&self) -> Option<Scope> {
        if self.managed() {
            Some(Scope {
                owner: self.owner.borrow().clone()?,
                live: Arc::downgrade(&self.dev.local),
                write: true,
            })
        } else {
            self.grant.borrow().as_ref().map(|g| Scope {
                owner: String::new(),
                live: g.live.clone(),
                write: g.write,
            })
        }
    }
}
impl App {
    pub(crate) fn dev_reload(&self, id: &str) {
        let Some(tab) = self.tabs.get(id) else { return };
        let state = &tab.sh.access.dev;
        state.baseline.take();
        if state.saved.borrow().contains_key(&source(tab)) {
            self.dev_panel(id, &json!({"action":"replay"}), true);
        }
    }
    pub(crate) fn dev_panel(&self, id: &str, v: &Value, replay: bool) {
        let seq = v["seq"].as_u64().unwrap_or_default();
        let Some(tab) = self.tabs.get(id) else { return };
        let access = &tab.sh.access;
        let Some(scope) = access.panel_scope() else {
            return self.dev_reply(id, seq, Err(DENIED.into()));
        };
        let nav = access.nav.get();
        let url = source(tab);
        let action = v["action"].as_str().unwrap_or("");
        if !access.allowed(&scope, &url, mutates(action))
            || document_url(&url, !access.private()).is_err()
            || access.loading.get()
            || !replay && v["url"] != url
        {
            return self.dev_reply(id, seq, Err(DENIED.into()));
        }
        if action == "confirm_project" || action == "undo_project" {
            let undo = action == "undo_project";
            let mut slot = if undo {
                access.dev.rollback.borrow_mut()
            } else {
                access.dev.plan.borrow_mut()
            };
            let result = slot
                .as_mut()
                .ok_or_else(|| DENIED.to_string())
                .and_then(|p| {
                    p.confirm(
                        v["key"].as_u64().unwrap_or_default(),
                        &url,
                        nav,
                        scope.write,
                    )
                });
            if result.is_ok() {
                if undo {
                    slot.take();
                } else {
                    access.dev.rollback.replace(slot.take());
                }
            }
            self.dev_reply(id, seq, result);
            return;
        }
        let args = Args {
            action: action.into(),
            tab: id.into(),
            selector: v["selector"].as_str().unwrap_or("").into(),
            name: v["name"].as_str().unwrap_or("").into(),
            kind: v["kind"].as_str().unwrap_or("").into(),
            value: v["value"].as_str().map(str::to_string),
            offset: v["offset"].as_u64().unwrap_or_default() as u32,
            ..Default::default()
        };
        if !replay && action != "project" && (!action_allowed(&args, scope.write)) {
            return self.dev_reply(id, seq, Err(DENIED.into()));
        }
        let proxy = self.proxy.clone();
        let tab = id.to_string();
        let write = mutates(action);
        std::thread::spawn(move || {
            let mut client = Client {
                task: 0,
                scope,
                proxy: proxy.clone(),
                tab: tab.clone(),
                write,
                deadline: Instant::now() + Duration::from_secs(20),
            };
            let mut result = client.dev(&args, Some(nav));
            if args.action == "project" {
                result = result.and_then(|changes| {
                    let path = ai::media::pick_devtools_source().ok_or("Seleção cancelada.")?;
                    let plan = project::Plan::preview(&path, changes, url, nav, serial())?;
                    proxy
                        .send_event(Ev::Browser(Request::Preview(
                            tab.clone(),
                            seq,
                            plan,
                            client.scope.clone(),
                        )))
                        .map_err(|_| DENIED)?;
                    Ok(Value::Null)
                });
                if result.is_ok() {
                    return;
                }
            }
            let _ = proxy.send_event(Ev::Browser(Request::Panel(tab, seq, result)));
        });
    }
    pub(super) fn dev_preview(&self, id: &str, seq: u64, plan: project::Plan, scope: Scope) {
        let Some(tab) = self.tabs.get(id) else { return };
        let access = &tab.sh.access;
        if !access.allowed(&scope, &source(tab), true)
            || !plan.matches(&source(tab), access.nav.get())
        {
            return self.dev_reply(id, seq, Err(DENIED.into()));
        }
        let result = plan.diff();
        access.dev.plan.replace(Some(plan));
        self.dev_reply(id, seq, Ok(result));
    }
    pub(super) fn dev_reply(&self, id: &str, seq: u64, result: Reply) {
        let msg = match result {
            Ok(data) => json!({"data":data}),
            Err(e) => json!({"error":e}),
        };
        self.emit(json!({"t":"devReply","id":id,"seq":seq,"result":msg}));
    }
}
fn action_allowed(args: &Args, write: bool) -> bool {
    action(&args.action) && args.validate(write).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overrides_are_exact_and_bounded() {
        let state = State::default();
        let url = "https://example.org/a?x=1";
        let edits = json!([{"selector":"p"},{"selector":"h1"}]);
        let run = |command| state.overrides(&command, url.into());
        assert!(run(Command::Save(json!([]))).is_err());
        assert!(run(Command::Save(json!(["x".repeat(100_000)]))).is_err());
        run(Command::Save(edits.clone())).unwrap();
        assert_eq!(run(Command::Overrides).unwrap(), edits);
        assert_eq!(
            state
                .overrides(&Command::Overrides, "https://example.org/a?x=2".into())
                .unwrap(),
            json!([])
        );
        assert!(run(Command::Remove(Some(2))).is_err());
        assert_eq!(
            run(Command::Remove(Some(0))).unwrap()["saved"],
            json!([{"selector":"h1"}])
        );
        assert_eq!(run(Command::Remove(None)).unwrap()["saved"], json!([]));
        for i in 0..12 {
            state
                .overrides(&Command::Save(edits.clone()), format!("{url}{i}"))
                .unwrap();
        }
        assert!(run(Command::Save(edits)).is_err());
    }
}

//! Only projected metadata enters history. Raw event JSON never crosses the STA.
use super::*;
use std::collections::VecDeque;
const LIMIT: usize = 300;
const EVENTS: [&str; 6] = [
    "Network.requestWillBeSent",
    "Network.responseReceived",
    "Network.loadingFinished",
    "Network.loadingFailed",
    "Runtime.consoleAPICalled",
    "Runtime.exceptionThrown",
];
fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}
pub(super) fn safe_text(s: &str) -> String {
    let lower = s.to_ascii_lowercase();
    if [
        "bearer ",
        "token=",
        "token:",
        "secret",
        "password",
        "senha:",
        "senha=",
        "api_key",
        "api-key",
        "authorization",
        "cookie",
        "session=",
        "://",
        "ghp_",
        "sk-",
        "csrf",
        "eyj",
    ]
    .iter()
    .any(|k| lower.contains(k))
        || s.split_whitespace().any(|v| v.len() >= 32)
    {
        return "[oculto]".into();
    }
    s.chars().take(240).collect()
}
pub(super) fn safe_url(s: &str) -> String {
    let Ok(u) = Url::parse(s) else {
        return String::new();
    };
    if !matches!(u.scheme(), "http" | "https") {
        return String::new();
    }
    let mut path = String::new();
    let mut redact_rest = false;
    for part in u.path().split('/').skip(1).take(12) {
        path.push('/');
        redact_rest |= [
            "token", "secret", "key", "auth", "session", "password", "reset", "invite",
        ]
        .iter()
        .any(|k| part.to_ascii_lowercase().contains(k));
        if redact_rest
            || part.len() > 24
            || !part
                .bytes()
                .all(|b| b.is_ascii_alphabetic() || b"-._".contains(&b))
        {
            path.push_str("…")
        } else {
            path.push_str(part)
        }
    }
    format!("{}{path}", u.origin().ascii_serialization())
}
#[derive(Default)]
pub(super) struct Log {
    started: u64,
    next: u64,
    dropped: u64,
    active: HashMap<String, (u64, f64)>,
    network: VecDeque<Value>,
    console: VecDeque<Value>,
}
impl Log {
    fn event(&mut self, event: &str, e: &Value) {
        let timestamp = e["timestamp"].as_f64().unwrap_or_default();
        if event.starts_with("Runtime.") {
            if timestamp < self.started as f64 {
                return;
            }
            let d = if event == "Runtime.exceptionThrown" {
                &e["exceptionDetails"]
            } else {
                &e["stackTrace"]["callFrames"][0]
            };
            let kind = match e["type"].as_str() {
                Some("log" | "error" | "info" | "warning" | "debug" | "assert" | "trace") => {
                    &e["type"]
                }
                _ => &Value::Null,
            };
            let class = match d["exception"]["className"].as_str() {
                Some(
                    v @ ("Error" | "SyntaxError" | "TypeError" | "ReferenceError" | "RangeError"
                    | "URIError" | "EvalError"),
                ) => v,
                _ => "exception",
            };
            // Console arguments, stack descriptions and thrown strings may be credentials.
            let args = e["args"].as_array().map(|v| v.len());
            let data = json!({"ms":timestamp-self.started as f64,"level":if args.is_some(){kind.clone()}else{json!(class)},
            "arguments":args,"source":safe_url(d["url"].as_str().unwrap_or("")),"line":d["lineNumber"].as_u64().map(|v|v+1),
            "column":d["columnNumber"].as_u64().map(|v|v+1)});
            if self.console.len() >= LIMIT {
                self.console.pop_front();
                self.dropped += 1
            }
            self.console.push_back(data);
            return;
        }
        let Some(id) = e["requestId"].as_str().filter(|s| s.len() < 128) else {
            return;
        };
        let mut data = json!({"event":event.trim_start_matches("Network.")});
        if event == "Network.requestWillBeSent" {
            if e["wallTime"].as_f64().unwrap_or_default() * 1000.0 < self.started as f64 {
                return;
            }
            if self.active.len() >= LIMIT {
                self.dropped += 1;
                return;
            }
            self.next += 1;
            self.active.insert(id.into(), (self.next, timestamp));
            let req = &e["request"];
            data["url"] = json!(safe_url(req["url"].as_str().unwrap_or("")));
            data["method"] = json!(match req["method"].as_str() {
                Some(v @ ("GET" | "HEAD" | "POST" | "PUT" | "DELETE" | "PATCH" | "OPTIONS")) => v,
                _ => "other",
            });
            data["type"] = e["type"].clone();
            data["redirectStatus"] = e["redirectResponse"]["status"].clone();
        }
        let Some(&(key, start)) = self.active.get(id) else {
            return;
        };
        data["id"] = json!(key);
        data["elapsedMs"] = json!(((timestamp - start) * 1000.).round());
        let res = &e["response"];
        match event {
            "Network.responseReceived" => {
                data["status"] = res["status"].clone();
                data["diskCache"] = res["fromDiskCache"].clone();
                data["serviceWorker"] = res["fromServiceWorker"].clone();
                for k in [
                    "dnsStart",
                    "dnsEnd",
                    "connectStart",
                    "connectEnd",
                    "sslStart",
                    "sslEnd",
                    "sendEnd",
                    "receiveHeadersEnd",
                ] {
                    data[k] = res["timing"][k].clone()
                }
            }
            "Network.loadingFinished" => {
                self.active.remove(id);
                data["bytes"] = e["encodedDataLength"].clone();
            }
            "Network.loadingFailed" => {
                self.active.remove(id);
                let code = e["errorText"]
                    .as_str()
                    .and_then(|s| s.strip_prefix("net::ERR_"))
                    .filter(|s| {
                        s.len() < 64 && s.bytes().all(|b| b.is_ascii_uppercase() || b == b'_')
                    });
                data["failure"] = json!(code.unwrap_or("FAILED"));
                data["blocked"] = e["blockedReason"].clone();
                data["cors"] = e["corsErrorStatus"]["corsError"].clone();
                data["canceled"] = e["canceled"].clone();
            }
            _ => {}
        }
        if self.network.len() >= LIMIT {
            self.network.pop_front();
            self.dropped += 1
        }
        self.network.push_back(data);
    }
}
type Listener = (ICoreWebView2DevToolsProtocolEventReceiver, i64);
#[derive(Default)]
pub(super) struct Trace {
    log: Rc<RefCell<Log>>,
    listeners: Vec<Listener>,
    live: Lease<()>,
    url: String,
    until: Option<Instant>,
}
impl Trace {
    pub(super) fn expired(&self) -> bool {
        self.until
            .is_some_and(|t| t <= Instant::now() || self.live.strong_count() == 0)
    }
    pub(super) fn stop(&mut self, core: &ICoreWebView2) {
        for (receiver, id) in self.listeners.drain(..) {
            unsafe {
                let _ = receiver.remove_DevToolsProtocolEventReceived(id);
            }
        }
        if self.until.take().is_some() {
            for method in ["Network.disable", "Runtime.disable"] {
                devtools::cleanup(core, method);
            }
        }
    }
    pub(super) fn start(&mut self, core: &ICoreWebView2, scope: &Scope, url: String) -> Reply {
        self.stop(core);
        self.live = scope.live.clone();
        self.url = url.clone();
        self.log = Rc::new(RefCell::new(Log {
            started: now_ms(),
            ..Default::default()
        }));
        self.until = Some(Instant::now() + Duration::from_secs(300));
        for name in EVENTS {
            let log = Rc::downgrade(&self.log);
            let live = self.live.clone();
            let exact = url.clone();
            let until = self.until.unwrap();
            unsafe {
                let receiver = core
                    .GetDevToolsProtocolEventReceiver(&HSTRING::from(name))
                    .map_err(win)?;
                let mut token = 0;
                receiver
                    .add_DevToolsProtocolEventReceived(
                        &DevToolsProtocolEventReceivedEventHandler::create(Box::new(
                            move |sender, args| {
                                if let (Some(log), Some(core), Some(args)) =
                                    (log.upgrade(), sender, args)
                                {
                                    if live.strong_count() == 0
                                        || Instant::now() >= until
                                        || pw(|p| core.Source(p)) != exact
                                    {
                                        return Ok(());
                                    }
                                    let raw = pw(|p| args.ParameterObjectAsJson(p));
                                    if raw.len() > 256000 {
                                        log.borrow_mut().dropped += 1;
                                    } else if let Ok(event) = serde_json::from_str(&raw) {
                                        log.borrow_mut().event(name, &event)
                                    }
                                }
                                Ok(())
                            },
                        )),
                        &mut token,
                    )
                    .map_err(win)?;
                self.listeners.push((receiver, token));
            }
        }
        Ok(json!({"limitPerStream":LIMIT,"seconds":300,"fromActivation":true,"metadataOnly":true}))
    }
    pub(super) fn read(
        &self,
        scope: &Scope,
        url: &str,
        console: bool,
        offset: usize,
        panel: bool,
    ) -> Reply {
        if self.url != url
            || self.live.strong_count() == 0
            || (!panel && !self.live.ptr_eq(&scope.live))
        {
            return Err("Ative trace_start nesta página e neste turno.".into());
        }
        let log = self.log.borrow();
        let events = if console { &log.console } else { &log.network };
        Ok(
            json!({"active":self.until.is_some()&&!self.expired(),"dropped":log.dropped,"limit":LIMIT,
            "events":events.iter().skip(offset).take(60).collect::<Vec<_>>(),"next":(offset+60<events.len()).then_some(offset+60)}),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn metadata_only() {
        assert_eq!(safe_text("Authorization: Bearer ABC"), "[oculto]");
        assert_eq!(
            safe_url("https://example.org/reset/abcdef?x=SECRET"),
            "https://example.org/…/…"
        );
        let mut log = Log {
            started: 1000,
            ..Default::default()
        };
        log.event(EVENTS[4], &json!({"timestamp":1,"type":"error"}));
        assert!(log.console.is_empty());
        log.event(
            EVENTS[4],
            &json!({"timestamp":1100,"type":"error","args":[{"value":"SECRET"}]}),
        );
        log.event(EVENTS[0],&json!({"requestId":"SECRET","wallTime":2,"timestamp":3,"request":{"url":"https://SECRET@example.org/path?key=SECRET","headers":{"Cookie":"SECRET"},"postData":"SECRET"}}));
        log.event(EVENTS[1],&json!({"requestId":"SECRET","timestamp":3.12,"response":{"status":404,"headers":{"Authorization":"SECRET"}}}));
        log.event(
            EVENTS[3],
            &json!({"requestId":"SECRET","timestamp":4,"errorText":"net::ERR_CONNECTION_RESET"}),
        );
        assert_eq!(log.network[1]["status"], 404);
        assert_eq!(log.network[2]["elapsedMs"], 1000.);
        assert!(!format!("{:?}{:?}", log.network, log.console).contains("SECRET"));
        for _ in 0..350 {
            log.event(EVENTS[5], &json!({"timestamp":1101}))
        }
        assert_eq!(log.console.len(), LIMIT);
        assert_eq!(log.dropped, 51);
    }
}

//! Supply capabilities through IF-29 and drive them through the actual Engine namespace.
mod support;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use support::{Client, packet};
use swbpipe_app::{
    Binding, Bindings, Capabilities, Desktop, Handler, Session, SolveJobRegistry, blank,
};
use swbpipe_assistant_tools::LiveHost;

struct Services(PathBuf);
impl Services {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "swbpipe-tools-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        // Why: Every compiled service needs its own declaration before the host can add another one.
        for file in fs::read_dir("../../app/services").unwrap() {
            let file = file.unwrap();
            fs::copy(file.path(), path.join(file.file_name())).unwrap();
        }
        Self(path)
    }
    fn put(&self, name: &str, kind: Handler, args: Value) {
        let layers = if kind == Handler::Read {
            json!(["window", "assistant"])
        } else {
            json!(["window"])
        };
        fs::write(
            self.0.join(format!("{name}.json")),
            json!({"name":name,"layers":layers,"handler":kind,
     "arguments":args,"description":"An invented capability supplied by the host."})
            .to_string(),
        )
        .unwrap();
    }
    fn session(&self, bindings: Bindings) -> Result<Desktop, String> {
        let list = Capabilities::discover(
            Path::new("../operations/declarations"),
            &self.0,
            Path::new("../results/kinds"),
        )?;
        Session::open(
            Box::leak(Box::new(list)),
            blank(),
            swbpipe_app::WorkingPack::default(),
            Default::default(),
            SolveJobRegistry::native()?,
            bindings,
        )
    }
}

impl Drop for Services {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

struct Echo(Handler, Arc<AtomicUsize>);
impl Binding for Echo {
    fn handler(&self) -> Handler {
        self.0
    }
    fn call(&self, args: &Value) -> Result<Value, String> {
        self.1.fetch_add(1, Ordering::Relaxed);
        Ok(args.clone())
    }
}
fn echo(name: &str, counter: &Arc<AtomicUsize>) -> Bindings {
    let mut bindings = Bindings::new();
    bindings.insert(
        name.to_owned(),
        Box::new(Echo(Handler::Read, counter.clone())),
    );
    bindings
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn one_new_binding_is_offered_and_invoked_and_person_only_bindings_never_reach_tools() {
    let files = Services::new();
    let prior = files.session(Bindings::new()).unwrap();
    let before = LiveHost::start(prior, "test", "trial").await.unwrap();
    let mut client = Client::connect(&before);
    let listed = client.send(json!({"list":true}));
    support::assert_published(&before, &listed["ok"]);
    let names = listed["ok"].as_array().unwrap();
    let extra = "read_invented_temperature";
    assert!(names.iter().all(|t| t["name"] != extra));
    let args = packet("input", 1, json!({"number":23,"unit":"degC"}));
    client.refused(extra, args.clone());
    before.close("close initial offer").await.unwrap();

    let calls = Arc::new(AtomicUsize::new(0));
    files.put(
        extra,
        Handler::Read,
        json!({"number":"number","unit":"text"}),
    );
    assert!(files.session(Bindings::new()).is_err());
    let mut bindings = echo(extra, &calls);
    let personal = Arc::new(AtomicUsize::new(0));
    let kinds = [
        Handler::OpenFile,
        Handler::ImportFile,
        Handler::DeleteFile,
        Handler::PrintFile,
        Handler::ExportFile,
        Handler::SaveFile,
    ];
    for (i, kind) in kinds.iter().enumerate() {
        let name = format!("only_person_{i}");
        files.put(&name, *kind, json!({"path":"path"}));
        bindings.insert(name, Box::new(Echo(*kind, personal.clone())));
    }
    let window = files.session(bindings).unwrap();
    let active = LiveHost::start(window.clone(), "changed", "trial")
        .await
        .unwrap();
    let mut new = Client::connect(&active);
    let after = new.send(json!({"list":true}));
    support::assert_published(&active, &after["ok"]);
    let more = after["ok"].as_array().unwrap();
    assert_eq!(more.len(), names.len() + 1);
    let entry = more.iter().find(|t| t["name"] == extra).unwrap();
    assert_eq!(
        entry["inputSchema"]["properties"]["arguments"]["properties"]["number"]["type"],
        "number"
    );
    let value = new.call(extra, args.clone());
    assert_eq!(value, window.window(extra, &args.to_string()).unwrap());
    assert_eq!(value, args["arguments"]);
    assert_eq!(calls.load(Ordering::Relaxed), 2);
    for i in 0..kinds.len() {
        let name = format!("only_person_{i}");
        assert!(more.iter().all(|v| v["name"] != name));
        let attempt = packet("file", 1, json!({"path":"invented model"}));
        new.refused(&name, attempt.clone());
        assert_eq!(personal.load(Ordering::Relaxed), i);
        assert_eq!(
            window.window(&name, &attempt.to_string()).unwrap(),
            attempt["arguments"]
        );
    }
    assert_eq!(personal.load(Ordering::Relaxed), kinds.len());
    assert_eq!(window.current().0, 1);
    active.close("done").await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn declared_integer_service_has_one_exact_domain_through_both_callers() {
    let files = Services::new();
    files.put("count", Handler::Read, json!({"counter":"integer"}));
    let calls = Arc::new(AtomicUsize::new(0));
    let window = files.session(echo("count", &calls)).unwrap();
    let host = LiveHost::start(window.clone(), "counting", "trial")
        .await
        .unwrap();
    let mut client = Client::connect(&host);
    let raw = |number: &str| {
        packet("request", 1, json!({"counter":"__value__"}))
            .to_string()
            .replace("\"__value__\"", number)
    };
    for (token, number) in [
        ("9007199254740991", 9007199254740991_u64),
        ("9007199254740993", 9007199254740993),
        ("90071992547409930e-1", 9007199254740993),
        ("18446744073709551615", u64::MAX),
        ("-0.0", 0),
    ] {
        let source = raw(token);
        let result = client.raw("count", &source);
        let tool: Value = serde_json::from_str(result["ok"].as_str().unwrap()).unwrap();
        assert_eq!(tool["counter"].as_u64(), Some(number), "{token}");
        assert_eq!(window.window("count", &source).unwrap(), tool);
    }
    for token in [
        "-1",
        "-1e-99",
        "2.999999999999999999",
        "9007199254740992.5",
        "18446744073709551616",
    ] {
        let source = raw(token);
        assert!(client.raw("count", &source)["error"].is_string(), "{token}");
        assert!(window.window("count", &source).is_err());
    }
    assert_eq!(calls.load(Ordering::Relaxed), 10);
    host.close("done").await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn bounded_arguments_and_paged_replies_count_wire_bytes_and_never_repeat_the_action() {
    let files = Services::new();
    let calls = Arc::new(AtomicUsize::new(0));
    files.put("echo", Handler::Read, json!({"word":"text"}));
    let session = files.session(echo("echo", &calls)).unwrap();
    let host = LiveHost::start(session.clone(), "bytes", "trial")
        .await
        .unwrap();
    let mut client = Client::connect(&host);
    let request = |word: &str| packet("request", 1, json!({"word":word})).to_string();
    let count = 64 * 1024 - request("").len();
    let data = "x".repeat(count);
    let entered = request(&data);
    assert_eq!(entered.len(), 64 * 1024);
    let answer = client.raw("echo", &entered);
    assert!(answer["pages"].as_u64().unwrap() > 1);
    assert_eq!(answer["ok"], json!({"word":data}).to_string());
    let too_long = request(&"y".repeat(count + 1));
    assert!(client.raw("echo", &too_long)["error"].is_string());
    assert_eq!(calls.load(Ordering::Relaxed), 1);
    let unicode = "✧\\\"".repeat(7000);
    assert_eq!(
        client.raw("echo", &request(&unicode))["ok"],
        json!({"word":unicode}).to_string()
    );
    assert_eq!(calls.load(Ordering::Relaxed), 2);
    let page = client.send(json!({"name":"echo","raw":entered,"first":true}));
    let partial: Value = serde_json::from_str(page["ok"].as_str().unwrap()).unwrap();
    let next = json!({"next":partial["swbpipe_page"]["next"]});
    client.refused("read_model", next.clone());
    client.refused("echo", json!({"next":"not issued"}));
    let other = client.send(json!({"name":"echo","raw":next.to_string(),"first":true}));
    assert!(other["ok"].is_string());
    client.refused("echo", next);
    assert_eq!(calls.load(Ordering::Relaxed), 3);
    let partial = client.send(json!({"name":"echo","raw":entered,"first":true}));
    let page: Value = serde_json::from_str(partial["ok"].as_str().unwrap()).unwrap();
    let previous = json!({"next":page["swbpipe_page"]["next"]});
    assert!(previous["next"].is_string());
    client.refused("echo", packet("different", 1, json!({"word":false})));
    client.refused("echo", previous);
    assert_eq!(calls.load(Ordering::Relaxed), 4);
    client.refused("open_model", packet("no", 1, json!({})));
    assert_eq!(
        host.last_refusal(),
        Some(chirality_engine_mcp::Refusal::UnknownTool)
    );
    host.close("finished").await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_bad_or_oversized_offer_releases_the_native_request_instead_of_silently_losing_tools() {
    for (prefix, count, reason) in [("mcp__", 1, "tool name"), ("ordinary_", 110, "byte limit")] {
        let files = Services::new();
        let mut bindings = Bindings::new();
        let calls = Arc::new(AtomicUsize::new(0));
        for i in 0..count {
            let name = format!("{prefix}{i}");
            files.put(&name, Handler::Read, json!({}));
            let file = files.0.join(format!("{name}.json"));
            let mut definition: Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
            definition["description"] = json!("A".repeat(1024));
            fs::write(file, definition.to_string()).unwrap();
            bindings.extend(echo(&name, &calls));
        }
        let app = files.session(bindings).unwrap();
        let problem = LiveHost::start(app.clone(), "trial", "oversize")
            .await
            .err()
            .unwrap();
        assert!(problem.contains(reason), "{problem}");
        assert!(app.begin("trial", "following").is_ok());
        assert_eq!(calls.load(Ordering::Relaxed), 0);
        assert_eq!(app.current().0, 1);
    }
}

struct PersonalFile {
    action: Handler,
    chosen: PathBuf,
    content: String,
}

impl Binding for PersonalFile {
    fn handler(&self) -> Handler {
        self.action
    }

    fn call(&self, args: &Value) -> Result<Value, String> {
        if self.action == Handler::Read {
            return Ok(json!({"prepared":self.content}));
        }
        if args["path"] != json!(self.chosen) {
            return Err("Expected the selected test destination".into());
        }
        let path = &self.chosen;
        match self.action {
            Handler::OpenFile | Handler::ImportFile => {
                Ok(json!({"read":fs::read_to_string(path).unwrap()}))
            }
            Handler::DeleteFile => {
                fs::remove_file(path).unwrap();
                Ok(json!({"deleted":true}))
            }
            Handler::PrintFile | Handler::SaveFile | Handler::ExportFile => {
                assert!(!path.exists());
                fs::write(path, self.content.as_bytes()).unwrap();
                Ok(json!({"bytes":self.content.len()}))
            }
            _ => Err("Unexpected file operation".into()),
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn only_the_personal_controls_can_read_write_and_remove_each_selected_file() {
    let services = Services::new();
    let mut bindings = Bindings::new();
    let mut controls = Vec::new();
    let kinds = [
        ("open", Handler::OpenFile),
        ("import", Handler::ImportFile),
        ("delete", Handler::DeleteFile),
        ("print", Handler::PrintFile),
        ("save", Handler::SaveFile),
        ("export", Handler::ExportFile),
    ];
    for (name, action) in kinds {
        let file = services.0.join(format!("chosen-{name}.txt"));
        let act = format!("control_{name}");
        let prepare = format!("prepare_{name}");
        let content = format!("Invented control for {name} • 17\n");
        services.put(&act, action, json!({"path":"path"}));
        bindings.insert(
            act.clone(),
            Box::new(PersonalFile {
                action,
                chosen: file.clone(),
                content: content.clone(),
            }),
        );
        let writes = [Handler::PrintFile, Handler::SaveFile, Handler::ExportFile].contains(&action);
        if writes {
            services.put(&prepare, Handler::Read, json!({}));
            bindings.insert(
                prepare.clone(),
                Box::new(PersonalFile {
                    action: Handler::Read,
                    chosen: file.clone(),
                    content,
                }),
            );
        }
        controls.push((file, act, action, writes, prepare));
    }
    let session = services.session(bindings).unwrap();
    let current = session.current().1;
    let active = LiveHost::start(session.clone(), "file-boundary", "trial")
        .await
        .unwrap();
    let mut client = Client::connect(&active);
    let list = client.send(json!({"list":true}));
    let offered = list["ok"].as_array().unwrap();
    for (file, act, action, writes, prepare) in controls {
        assert!(offered.iter().all(|tool| tool["name"] != act));
        let original = format!("Unopened marker for {act}");
        if !writes {
            fs::write(&file, original.as_bytes()).unwrap();
        }
        let input = packet("choice", 1, json!({"path":file}));
        let prior = fs::read(&file).ok();
        let prepared = if writes {
            assert!(offered.iter().any(|tool| tool["name"] == prepare));
            let data = client.call(&prepare, packet("prepare", 1, json!({})));
            assert_eq!(
                data["prepared"],
                format!(
                    "Invented control for {} • 17\n",
                    act.trim_start_matches("control_")
                )
            );
            data["prepared"].as_str().unwrap().as_bytes().to_vec()
        } else {
            Vec::new()
        };
        let rejected = client.raw(&act, &input.to_string());
        assert!(rejected["error"].is_string() && rejected.get("ok").is_none());
        assert!(!rejected.to_string().contains(&original));
        assert_eq!(fs::read(&file).ok(), prior);
        let personal = session.window(&act, &input.to_string()).unwrap();
        if writes {
            assert_eq!(fs::read(&file).unwrap(), prepared);
            assert_eq!(personal["bytes"], prepared.len());
        } else if action == Handler::DeleteFile {
            assert!(!file.exists());
            assert_eq!(personal["deleted"], true);
        } else {
            assert_eq!(personal["read"], original);
            assert_eq!(fs::read(&file).ok(), prior);
        }
        assert_eq!(session.current().0, 1);
        assert_eq!(session.current().1.stored(), current.stored());
    }
    active.close("File controls complete").await.unwrap();
}

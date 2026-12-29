//! Exercise the registered handler with Tauri's transport and the host on the same application.
#![cfg(test)]
use super::*;
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody};
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::{Listener, WebviewWindow, WebviewWindowBuilder};

fn events(window: &WebviewWindow<MockRuntime>) -> std::sync::mpsc::Receiver<Value> {
    let (sender, receiver) = std::sync::mpsc::channel();
    window.listen("session-change", move |event| {
        sender
            .send(serde_json::from_str(event.payload()).unwrap())
            .unwrap();
    });
    receiver
}

pub(super) fn dispatch(
    window: &WebviewWindow<MockRuntime>,
    name: &str,
    body: InvokeBody,
) -> Result<Value, String> {
    response(window, name, body).map(|v| v.deserialize().unwrap())
}

fn response(
    window: &WebviewWindow<MockRuntime>,
    name: &str,
    body: InvokeBody,
) -> Result<tauri::ipc::InvokeResponseBody, String> {
    get_ipc_response(
        window,
        tauri::webview::InvokeRequest {
            cmd: name.into(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: "tauri://localhost".parse().unwrap(),
            body,
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map_err(|v| v.as_str().unwrap().to_owned())
}

fn raw(input: &str) -> InvokeBody {
    InvokeBody::Raw(input.as_bytes().to_vec())
}

fn slot() -> &'static OnceLock<Capabilities> {
    Box::leak(Box::new(OnceLock::new()))
}

// Why: A connected session delivers events through the smoke gate in the instrumented build.
fn session_builder() -> tauri::Builder<MockRuntime> {
    let builder = mock_builder();
    #[cfg(feature = "native-smoke")]
    let builder = builder.manage(native_smoke::SmokeState::default());
    builder
}

#[test]
fn project_reply_reaches_only_the_main_webview_as_one_json_object() {
    use crate::memory_pool::{
        MemoryPool,
        test_host::{CountingHost, ScriptedHost},
    };
    use tauri::ipc::InvokeResponseBody;
    let host = CountingHost::new(ScriptedHost::normal());
    let pool = MemoryPool::new(host.clone());
    let session = desktop(
        slot(),
        Capabilities::installed(),
        SolveJobRegistry::new(pool.clone()),
        Bindings::new(),
    )
    .unwrap();
    let app = register(session_builder())
        .manage(session)
        .build(mock_context(noop_assets()))
        .unwrap();
    let view = |label: &str| {
        WebviewWindowBuilder::new(&app, label, Default::default())
            .build()
            .unwrap()
    };
    let report = view("report");
    let main = view("main");
    let name = "read_project_history";
    let read = json!({"id":"i","request":"R","expected":{"model":1},"arguments":{}}).to_string();
    let before = host.samples();
    assert_eq!(
        dispatch(&report, name, raw(&read)).unwrap_err(),
        "COMMAND-WEBVIEW-REFUSED"
    );
    assert_eq!(host.samples(), before);
    assert_eq!(pool.reserved_total(), 0);
    let InvokeResponseBody::Json(text) = response(&main, name, raw(&read)).unwrap() else {
        panic!("project reply was not JSON");
    };
    assert_eq!(
        serde_json::from_str::<Value>(&text).unwrap(),
        json!({"revision":1,"states":[]})
    );
    assert!(host.samples() > before);
    // Why: The mock receiver can wake before the resolver returns to the sending thread.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
    while pool.reserved_total() != 0 {
        assert!(std::time::Instant::now() < deadline, "reply still reserved");
        std::thread::yield_now();
    }
}

#[cfg(feature = "native-smoke")]
#[test]
fn only_the_named_window_trial_can_install_the_fixed_table() {
    const RUN: &str = "SWBPIPE_TEST_SUPPLIED_CASE";
    if let Ok(choice) = std::env::var(RUN) {
        let startup = desktop(
            slot(),
            Capabilities::installed(),
            SolveJobRegistry::native(),
            Bindings::new(),
        );
        if choice == "other" {
            assert_eq!(startup.err().unwrap(), "Unknown supplied result");
            return;
        }
        if choice == "damaged" {
            assert_eq!(startup.err().unwrap(), native_smoke::native_smoke_plan().unwrap_err());
            return;
        }
        if choice == "not-an-object" {
            assert_eq!(startup.err().unwrap(), "Expected a window trial object");
            return;
        }
        let session = startup.unwrap();
        let app = mock_builder().build(mock_context(noop_assets())).unwrap();
        app.manage(session.clone());
        let result = native_smoke::native_smoke_supplied(app.state::<Desktop>());
        if choice == "cantilever" {
            let id = result.unwrap();
            let saved = session.solved(&id, 1).unwrap();
            assert_eq!(saved.state, session.current().1.state_id());
            assert!(native_smoke::native_smoke_supplied(app.state::<Desktop>()).is_err());
        } else {
            assert_eq!(session.current().1.state_id(), blank().state_id());
            let reason = if choice == "unset" {
                "SWBPIPE_NATIVE_SMOKE_PLAN unset"
            } else {
                "The window plan did not request supplied results"
            };
            assert_eq!(result.unwrap_err(), reason);
            assert!(session.supply_cantilever().is_err());
        }
        return;
    }
    for name in ["cantilever", "other", "empty", "unset", "damaged", "not-an-object"] {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap());
        child.env_remove("SWBPIPE_NATIVE_SMOKE_PLAN");
        if name == "damaged" {
            child.env("SWBPIPE_NATIVE_SMOKE_PLAN", "{");
        } else if name == "not-an-object" {
            child.env("SWBPIPE_NATIVE_SMOKE_PLAN", "null");
        } else if name != "unset" {
            let plan = if name == "empty" {
                json!({})
            } else {
                json!({"supplied":name})
            };
            child.env("SWBPIPE_NATIVE_SMOKE_PLAN", plan.to_string());
        }
        let run = child
            .arg("only_the_named_window_trial_can_install_the_fixed_table")
            .env(RUN, name)
            .output()
            .unwrap();
        assert!(
            run.status.success(),
            "{}",
            String::from_utf8_lossy(&run.stdout)
        );
        assert!(String::from_utf8_lossy(&run.stdout).contains("1 passed"));
    }
}

#[test]
fn one_catalogue_and_one_session_serve_the_installed_handler_and_the_host() {
    let list = slot();
    let open = || {
        desktop(
            list,
            Capabilities::installed(),
            SolveJobRegistry::native(),
            Bindings::new(),
        )
    };
    let held = open().unwrap();
    assert_eq!(open().err().unwrap(), "Application already started");
    assert!(
        desktop(
            slot(),
            Err("Unavailable bundle".into()),
            SolveJobRegistry::native(),
            Bindings::new()
        )
        .is_err()
    );
    assert_eq!(
        desktop(
            slot(),
            Capabilities::installed(),
            Err("Unavailable".into()),
            Bindings::new()
        )
        .err()
        .unwrap(),
        "Unavailable"
    );
    let app = register(session_builder())
        .build(mock_context(noop_assets()))
        .unwrap();
    let main = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let report = WebviewWindowBuilder::new(&app, "report", Default::default())
        .build()
        .unwrap();
    let changes = events(&main);
    let other = events(&report);
    let next = || {
        changes
            .recv_timeout(std::time::Duration::from_secs(3))
            .unwrap()
    };
    let mut host = None;
    attach(app.handle(), held, |session| host = Some(session));
    let session = host.unwrap();
    let actor = session.begin("S", "R").unwrap();
    assert_eq!(
        next(),
        json!({"event":"started","key":{"session":"S","request":"R","sequence":1}})
    );
    let read = json!({"id":"i","request":"R","arguments":{}}).to_string();
    let window = dispatch(&main, "read_capabilities", raw(&read)).unwrap();
    let tools = actor.call("read_capabilities", &read).unwrap();
    assert_eq!(window, json!(session.window_commands()));
    assert_eq!(tools, json!(actor.tools().unwrap()));
    assert!(window.get("stop_request").is_some());
    assert!(tools.get("stop_request").is_none());
    for (name, definition) in window.as_object().unwrap() {
        let known = |result: Result<Value, String>| {
            result
                .err()
                .is_none_or(|e| !e.starts_with("Unknown or unavailable"))
        };
        assert!(known(dispatch(&main, name, raw(&read))), "{name}");
        assert_eq!(
            known(actor.call(name, &read)),
            tools.get(name).is_some(),
            "{name}"
        );
        if let Some(tool) = tools.get(name) {
            assert_eq!(definition, tool);
        }
    }
    for retired in [
        "save_report_package",
        "native_smoke_plan",
        "native_smoke_supplied",
        "native_smoke_assistant",
        "native_smoke_tool",
        "does_not_exist",
    ] {
        assert!(
            dispatch(&main, retired, raw(&read))
                .unwrap_err()
                .contains("Unknown or unavailable")
        );
        assert!(
            actor
                .call(retired, &read)
                .unwrap_err()
                .contains("Unknown or unavailable")
        );
    }
    assert_eq!(
        dispatch(&report, "read_model", raw(&read)).unwrap_err(),
        "COMMAND-WEBVIEW-REFUSED"
    );
    assert!(
        dispatch(&main, "read_model", InvokeBody::Json(json!({})))
            .unwrap_err()
            .contains("original UTF-8")
    );
    assert!(
        dispatch(&main, "read_model", InvokeBody::Raw(vec![255]))
            .unwrap_err()
            .contains("utf-8")
    );
    let step = window
        .as_object()
        .unwrap()
        .values()
        .find(|d| d["operation"] == json!({"action":"create","record":"node"}))
        .unwrap();
    let edit = json!({"id":"e","request":"R","expected":{"model":1},"arguments":step["example"]})
        .to_string();
    let name = step["name"].as_str().unwrap();
    let receipt = actor.call(name, &edit).unwrap();
    assert_eq!(receipt["model"], 2);
    assert_eq!(
        next(),
        json!({"event":"change", "change":receipt["changes"][0],"model":2,"pack":1})
    );
    let revised = dispatch(&main, "read_model", raw(&read)).unwrap();
    assert_eq!(next(), json!({"event":"view","view":revised}));
    assert!(
        dispatch(&main, name, raw(&edit))
            .unwrap_err()
            .contains("revision")
    );
    assert_eq!(
        dispatch(&main, "read_model", raw(&read)).unwrap(),
        actor.call("read_model", &read).unwrap()
    );
    disconnect(app.handle());
    disconnect(app.handle());
    assert!(changes.try_recv().is_err());
    assert!(other.try_recv().is_err());
}

struct Echo(Handler);
impl Binding for Echo {
    fn handler(&self) -> Handler {
        self.0
    }
    fn call(&self, arguments: &Value) -> Result<Value, String> {
        Ok(arguments.clone())
    }
}

fn check_personal_declaration() {
    let context = crate::context();
    let assets = context.assets();
    let keys: Vec<_> = assets.iter().map(|(key, _)| key).collect();
    let key = keys
        .iter()
        .find(|key| key.ends_with("sample_save.json"))
        .unwrap();
    let original: Value =
        serde_json::from_slice(&assets.get(&key.as_ref().into()).unwrap()).unwrap();
    let load = |entry: Value| {
        Capabilities::from_assets(keys.clone(), |name| {
            if name == key.as_ref() {
                Some(serde_json::to_vec(&entry).unwrap().into())
            } else {
                assets.get(&name.into())
            }
        })
    };
    load(original.clone()).unwrap();
    let mut missing = original.clone();
    missing.as_object_mut().unwrap().remove("handler");
    assert!(load(missing).unwrap_err().contains("missing field `handler`"));
    let mut conflict = original.clone();
    conflict["layers"] = json!(["window", "assistant"]);
    assert!(load(conflict.clone()).unwrap_err().contains("Invalid layers for sample_save"));
    conflict["handler"] = json!("session_read");
    assert!(
        load(conflict)
            .unwrap_err()
            .contains("incompatible service declaration")
    );
    let mut path = original;
    path["arguments"]["path"] = json!("path");
    assert!(load(path).unwrap_err().contains("cannot name a file"));
}

#[test]
fn installed_client() {
    use std::io::{BufRead, Write};
    let supplied = Capabilities::installed().unwrap();
    let bindings: Bindings = supplied
        .bindings()
        .map(|service| {
            let echo: Box<dyn Binding> = Box::new(Echo(service.handler));
            (service.name.to_string(), echo)
        })
        .collect();
    use std::sync::atomic::{AtomicUsize, Ordering};
    static PICKS: AtomicUsize = AtomicUsize::new(0);
    let with_save = supplied
        .descriptions(Layer::Window)
        .contains_key("sample_save");
    if with_save {
        check_personal_declaration();
    }
    let app = session_builder()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(command_webview::main_webview_only(|invoke| {
            command_webview::dispatch_with(invoke, |builder| {
                // Why: The mock picker exposes the pending settings only through Debug.
                let dialog = format!("{builder:?}");
                assert!(dialog.contains(r#"title: Some("Test export")"#));
                assert!(dialog.contains(r#"file_name: Some("sample.txt")"#));
                assert!(dialog.contains(r#"filters: [Filter { name: "Text", extensions: ["txt"] }]"#));
                PICKS.fetch_add(1, Ordering::SeqCst);
                std::env::var_os("SWBPIPE_TEST_CHOICE")
                    .map(|p| tauri_plugin_dialog::FilePath::Path(p.into()))
            })
        }))
        .build(mock_context(noop_assets()))
        .unwrap();
    let shell = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let open = desktop(slot(), Ok(supplied), SolveJobRegistry::native(), bindings).unwrap();
    let mut target = None;
    attach(app.handle(), open, |desktop| target = Some(desktop));
    let session = target.unwrap();
    let assistant = session.begin("test", "R").unwrap();
    let read = r#"{"id":"catalogue","request":"R","arguments":{}}"#;
    assert_eq!(
        dispatch(&shell, "read_capabilities", raw(read)).unwrap(),
        json!(session.window_commands())
    );
    assert_eq!(
        assistant.call("read_capabilities", read).unwrap(),
        json!(assistant.tools().unwrap())
    );
    if std::env::var_os("SWBPIPE_TEST_CLIENT").is_some() {
        let mut count = 0;
        for line in std::io::stdin().lock().lines() {
            let (layer, name, raw_input): (String, String, String) =
                serde_json::from_str(&line.unwrap()).unwrap();
            let result = match layer.as_str() {
                "window" => dispatch(&shell, &name, raw(&raw_input)),
                "assistant" => assistant.call(&name, &raw_input),
                _ => panic!("unknown test client"),
            };
            println!("SWBPIPE_IPC {}", serde_json::to_string(&result).unwrap());
            std::io::stdout().flush().unwrap();
            count += 1;
        }
        assert!(count > 0);
        assert_eq!(PICKS.load(Ordering::SeqCst), usize::from(with_save));
    }
    disconnect(app.handle());
    disconnect(app.handle());
}

#[test]
fn only_a_revision_checked_main_window_can_reach_a_model_picker() {
    use crate::command_webview::{COMMAND_WEBVIEW_REFUSED, main_webview_only, route};
    use std::sync::atomic::{AtomicUsize, Ordering};
    static SAVES: AtomicUsize = AtomicUsize::new(0);
    static OPENS: AtomicUsize = AtomicUsize::new(0);
    let app = session_builder()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(main_webview_only(|invoke| {
            route(
                invoke,
                |builder| {
                    let settings = format!("{builder:?}");
                    assert!(settings.contains("Save model") && settings.contains("model.json"));
                    SAVES.fetch_add(1, Ordering::SeqCst);
                    None
                },
                |_, dialog, loss| {
                    assert_eq!(dialog.title, "Open model");
                    assert_eq!(dialog.warning, "Open another model?");
                    assert_eq!(dialog.act, "Opening another model");
                    assert!(!loss.any());
                    OPENS.fetch_add(1, Ordering::SeqCst);
                    Ok(None)
                },
            )
        }))
        .build(mock_context(noop_assets()))
        .unwrap();
    let window = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let other = WebviewWindowBuilder::new(&app, "other", Default::default())
        .build()
        .unwrap();
    let held = desktop(
        slot(),
        Capabilities::installed(),
        SolveJobRegistry::native(),
        Bindings::new(),
    )
    .unwrap();
    attach(app.handle(), held, drop);
    let input = |revision| {
        raw(
            &json!({"id":"f","request":"R","expected":{"model":revision},"arguments":{}})
                .to_string(),
        )
    };
    for name in ["open_model", "save_model"] {
        assert_eq!(
            dispatch(&other, name, input(1)).unwrap_err(),
            COMMAND_WEBVIEW_REFUSED
        );
        assert!(
            dispatch(&window, name, input(2))
                .unwrap_err()
                .contains("Expected the current model")
        );
    }
    assert_eq!(SAVES.load(Ordering::SeqCst), 0);
    assert_eq!(OPENS.load(Ordering::SeqCst), 0);
    assert_eq!(
        dispatch(&window, "open_model", input(1)).unwrap(),
        Value::Null
    );
    assert_eq!(
        dispatch(&window, "save_model", input(1)).unwrap(),
        Value::Null
    );
    assert_eq!(SAVES.load(Ordering::SeqCst), 1);
    assert_eq!(OPENS.load(Ordering::SeqCst), 1);
    disconnect(app.handle());
}

#[cfg(feature = "native-smoke")]
#[test]
fn the_scripted_client_must_be_installed_once_on_the_desktop_serving_the_window() {
    let _registered = install_commands(tauri::Builder::default());
    fn input() -> Desktop {
        desktop(
            slot(),
            Capabilities::installed(),
            SolveJobRegistry::native(),
            Bindings::new(),
        )
        .unwrap()
    }
    let app = session_builder().build(mock_context(noop_assets())).unwrap();
    let session = input();
    let other = input();
    attach(app.handle(), session.clone(), |_| {});
    let call = || {
        native_smoke::native_smoke_tool(
            app.state::<Desktop>(),
            vec![(
                "read_model".into(),
                json!({"id":"inspect","request":"view","arguments":{}}).to_string(),
            )],
        )
    };
    let read = |held: Desktop, calls: Vec<(String, String)>| {
        calls
            .into_iter()
            .map(|(name, raw)| held.window(&name, &raw))
            .collect()
    };
    other.install_scripted_client(read).unwrap();
    assert_eq!(call().unwrap_err(), "No scripted client in this window");
    session.install_scripted_client(read).unwrap();
    assert_eq!(
        session.install_scripted_client(read).unwrap_err(),
        "A scripted client is already installed"
    );
    let list = Capabilities::installed().unwrap();
    let create = list.operations.operation("create_node").unwrap();
    let edit = session.window_commands()[&create.name]["example"].clone();
    session
        .window(
            &create.name,
            &json!({"id":"move","request":"person","arguments":edit,"expected":{"model":1}})
                .to_string(),
        )
        .unwrap();
    let replies = call().unwrap();
    assert_eq!(replies.len(), 1);
    let answer = &replies[0];
    assert_eq!(answer["revision"], 2);
    assert_eq!(answer["document"]["records"][0]["id"], "outlet");
    assert_eq!(other.current().0, 1);
}

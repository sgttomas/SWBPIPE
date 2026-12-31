//! Compiled host for exercising the native session with the one scripted client.
use serde_json::{Value, json};
use std::{path::Path, time::Duration};
use swbpipe_app::{Capabilities, Desktop, Layer, DocumentChoice as ModelChoice};
use swbpipe_assistant_tools::{Catalog, LiveHost};
mod access;
mod files;
mod names;
mod prepared;
mod services;
mod study;
#[path = "mod.rs"]
mod support;
use support::{Client, OperationNames, desktop, packet};

fn main() {
    let action = std::env::args().nth(1);
    if action.as_deref() == Some(swbpipe_app::SOLVE_WORKER_FLAG) {
        std::process::exit(swbpipe_app::run_solve_worker());
    }
    if action.as_deref() == Some("--catalogue") {
        let entries = Capabilities::installed()
            .unwrap()
            .descriptions(Layer::Assistant);
        println!(
            "{}",
            Catalog::from_descriptions(entries).unwrap().declarations()
        );
        return;
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let argument = std::env::args_os().nth(2);
    match action.as_deref() {
        Some("--cantilever") => runtime.block_on(cantilever(None)),
        Some("--file-controls") => {
            runtime.block_on(cantilever(Some(Path::new(&argument.unwrap()))))
        }
        Some("--unopened") => runtime.block_on(access::unopened()),
        Some("--open-control") => runtime.block_on(access::opened(Path::new(&argument.unwrap()))),
        _ => panic!("Choose a scripted trial"),
    }
}

fn person(session: &Desktop, name: &str, revision: u64, args: Value) -> Value {
    let mut input = packet("window", revision, args);
    input["request"] = json!("window");
    session.window(name, &input.to_string()).unwrap()
}

fn quantity(value: f64, unit: &str) -> Value {
    json!({"value":value,"unit":unit})
}

fn build(client: &mut Client, session: &Desktop) -> Value {
    let commands = session.window_commands();
    let mut changes = Vec::new();
    for (i, id) in ["a", "b"].iter().enumerate() {
        let mut coordinates =
            json!({"x":quantity((2*i)as f64,"m"),"y":quantity(0.,"m"),"z":quantity(0.,"m")});
        if i == 1 {
            coordinates["number"] = json!("10");
        }
        changes.push(json!({"id":id,"operation":"create_node","arguments":{"target":id,"position":i+2,"values":coordinates}}));
    }
    changes.push(json!({"id":"span","operation":"connect_pipe_run","arguments":{"target":"span","position":4,"values":{
        "from_node":"a","to_node":"b","material":"material","section":"section",
        "local_y_x":quantity(0.,"1"),"local_y_y":quantity(1.,"1"),"local_y_z":quantity(0.,"1")
    }}}));
    let request = packet("run", 2, json!({"changes":changes}));
    client.call("check_changes", request.clone());
    assert_eq!(client.call("apply_changes", request)["model"], 3);
    let support = packet(
        "fixed",
        3,
        json!({"target":"fixed","position":5,"values":{
        "node":"a","family":"anchor","restraints":["UX","UY","UZ","RX","RY","RZ"]}}),
    );
    assert_eq!(
        client.call(commands.operation("create_support"), support)["model"],
        4
    );
    let case = packet(
        "tip",
        4,
        json!({"target":"tip-load","position":6,"values":{
        "category":"Invented static check","name":"Main action","loads":[],"pressure_regions":[]}}),
    );
    assert_eq!(
        client.call(commands.operation("create_load_case"), case)["model"],
        5
    );
    let pull = packet(
        "pull",
        5,
        json!({"target":"pull","position":7,"case":"tip-load","values":{
        "node":"b","axes":"model","force_y":quantity(1.,"kN"),"force_z":quantity(-400.,"N")}}),
    );
    assert_eq!(
        client.call(commands.operation("create_primitive_load"), pull)["model"],
        6
    );
    client.call("read_model", packet("built", 6, json!({})))
}

fn opened(path: &Path) -> Desktop {
    let session = desktop();
    let opened = session
        .native_smoke_document(
            "open_model",
            &packet("open", 1, json!({})).to_string(),
            &|choice| {
                assert_eq!(choice, ModelChoice::Open { unsaved: false });
                Ok(Some(path.to_path_buf()))
            },
        )
        .unwrap();
    assert_eq!(opened["revision"], 2);
    session
}

fn properties() -> Desktop {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../app/tests/fixtures/cantilever-properties.json");
    opened(&path)
}

fn solve(session: &Desktop, client: &mut Client) -> (String, u64) {
    let events = session.subscribe();
    let invalid = packet("check-mode", session.current().0, json!({"mode":"static"})).to_string();
    let refusal = session.window("solve", &invalid).unwrap_err();
    let answer = client.raw("solve", &invalid);
    assert_eq!(answer["refused"], true);
    assert_eq!(answer["error"], refusal);
    assert_eq!(
        refusal,
        "Unknown solver mode. Use sparse_interactive or dense_scrutiny."
    );
    assert!(events.try_recv().is_err());
    let request = packet(
        "solve",
        session.current().0,
        json!({"mode":"sparse_interactive"}),
    );
    let start = client.call("solve", request);
    let job = start["job_id"].as_str().unwrap();
    let event = loop {
        let event = events.recv_timeout(Duration::from_secs(40)).unwrap();
        if event["event"] == "outcome" {
            break event;
        }
    };
    assert_eq!(event["report"]["state"], "completed", "{event}");
    assert_eq!(event["report"]["job_id"], job);
    assert_eq!(event["current"], true);
    let worker = event["report"]["resource"]["worker_pid"].as_u64().unwrap();
    assert_ne!(worker, std::process::id() as u64);
    (job.into(), worker)
}

async fn cantilever(folder: Option<&Path>) {
    let session = properties();
    let host = LiveHost::start(session.clone(), "engineering", "trial")
        .await
        .unwrap();
    let mut client = Client::connect(&host);
    let before = client.call("read_model", packet("initial", 2, json!({})));
    assert_eq!(before["document"]["records"].as_array().unwrap().len(), 2);
    let model = build(&mut client, &session);
    assert_eq!(model, person(&session, "read_model", 6, json!({})));
    let history = person(&session, "read_history", 6, json!({}));
    let applied = history["steps"].as_array().unwrap();
    assert_eq!(applied.len(), 4);
    assert!(
        applied
            .iter()
            .all(|row| row["request"] == "trial" && row["author"] == "assistant")
    );
    let undo = client.call("undo", packet("undo", 6, json!({})));
    assert_eq!(undo["model"], 7);
    let reduced = person(&session, "read_model", 7, json!({}));
    assert_eq!(reduced["document"]["records"].as_array().unwrap().len(), 7);
    assert_eq!(reduced["document"]["records"][6]["id"], "tip-load");
    assert_eq!(
        reduced["document"]["records"][6]["fields"]["loads"]["entered"]["value"],
        json!([])
    );
    client.refused("redo", packet("stale", 6, json!({})));
    assert_eq!(
        client.call("redo", packet("redo", 7, json!({})))["model"],
        8
    );
    let restored = person(&session, "read_model", 8, json!({}));
    assert_eq!(model["document"], restored["document"]);
    assert_eq!(model["state"], restored["state"]);
    let required = services::readings(&mut client, &session);
    let (job, worker) = solve(&session, &mut client);
    let job = job.as_str();
    let status = client.call("solve_status", packet("status", 8, json!({"solve":job})));
    assert_eq!(status["revision"], 8);
    let target = json!({"solve":job,"revision":8});
    let solved = client.call("read_solved_view", packet("view", 8, target.clone()));
    assert_eq!(solved["document"], model["document"]);
    if let Some(folder) = folder {
        let printed = files::save(&mut client, &session, job, folder);
        files::discard(&mut client, &session, job);
        let original = json!({"solve":job,"revision":8,"state":model["state"],
            "query":{"offset":0,"limit":128}});
        let before = person(&session, "read_project_page", 8, original.clone());
        let cursor = services::historical_cursor(&mut client, 8, &original);
        host.close("Finished the person's file controls").await.unwrap();
        client.refused("read_project_page", cursor);
        let path = folder.join("Recorded.swbpipe");
        let input = packet("project", 8, json!({})).to_string();
        session.native_smoke_document("save_project", &input, &|_| Ok(Some(path.clone()))).unwrap();
        let next = LiveHost::start(session.clone(), "engineering", "trial").await.unwrap();
        let mut active = Client::connect(&next);
        let cursor = services::historical_cursor(&mut active, 8, &original);
        session.native_smoke_document("open_project", &input, &|_| Ok(Some(path.clone()))).unwrap();
        active.refused("read_project_page", cursor);
        assert!(next.close("Replaced project").await.is_err());
        let commands = session.window_commands();
        person(&session, commands.operation("rename_node"), 9,
            json!({"target":"b","values":{"name":"Changed after reopening"}}));
        assert_ne!(session.current().1.state_id(), model["state"]);
        let fresh = LiveHost::start(session.clone(), "engineering", "trial").await.unwrap();
        let mut reader = Client::connect(&fresh);
        let page = services::compare(&mut reader, &session, "read_project_page", original);
        for key in ["identity", "rows", "names"] {
            assert_eq!(page[key], before[key], "{key}");
        }
        assert_eq!(page["project_revision"], 10);
        let next = services::drawing_cursor(&mut reader, &session);
        fresh.close("Read recorded page").await.unwrap();
        reader.refused("read_project_drawing", next);
        println!("{printed}");
        return;
    }
    services::solved(&mut client, &session, job);
    services::limits(&mut client, &session, job);
    let mut rows = Vec::new();
    for kind in [
        "global_nodal_displacement_x",
        "global_nodal_displacement_y",
        "global_nodal_displacement_z",
        "support_reaction_component_v2",
    ] {
        let mut query = target.clone();
        query["basis"] = json!({"ref_type":"load_case","ref_id":"tip-load"});
        query["kind"] = json!(kind);
        let reading = client.call("read_view_array", packet("array", 8, query.clone()));
        let window = person(&session, "read_view_array", 8, query);
        assert_eq!(reading, window);
        assert_eq!(reading["identity"]["state"], model["state"]);
        assert_eq!(reading["identity"]["solve"], job);
        assert_eq!(reading["identity"]["revision"], 8);
        assert_eq!(reading["current"], true);
        rows.push(reading);
    }
    let mut table = target;
    table["units"] = json!("si");
    table["query"] = json!({"offset":0,"limit":8});
    let content = client.call("prepare_result_table", packet("table", 8, table.clone()));
    let window = person(&session, "prepare_result_table", 8, table);
    assert_eq!(content["rows"], window["rows"]);
    for name in ["open_model", "save_model", "open_project", "save_project", "save_result_table", "save_rule_outcomes"] {
        client.refused(name, packet("file", 8, json!({})));
    }
    services::discard(&mut client, &session, job);
    let second = study::compare(&mut client, &session);
    services::travel_and_weight(&mut client, &session);
    assert_eq!(session.current().1.state_id(), before["state"]);
    let mut samples = std::mem::take(&mut client.examples);
    for (name, description) in session.window_commands() {
        if description.get("operation").is_some()
            && description["layers"]
                .as_array()
                .unwrap()
                .contains(&json!("assistant"))
        {
            samples.insert(name, description["example"].clone());
        }
    }
    let missing: Vec<_> = required
        .iter()
        .filter(|key| !samples.contains_key(*key))
        .collect();
    assert!(
        missing.is_empty(),
        "Unexercised native services: {missing:?}"
    );
    host.close("Completed scripted case").await.unwrap();
    println!(
        "{}",
        json!({"model":restored,"readings":rows,"worker":worker,"solve":job,"services":required,"study":second,"samples":samples})
    );
}

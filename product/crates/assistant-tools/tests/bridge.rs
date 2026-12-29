mod support;

use serde_json::{Value, json};
use support::{Client, OperationNames, desktop, packet};
use swbpipe_assistant_tools::{Catalog, LiveHost};

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn discovery_and_an_edit_cross_the_contained_bridge_on_the_open_session() {
    let window = desktop();
    let host = LiveHost::start(window.clone(), "session", "trial")
        .await
        .unwrap();
    let mut client = Client::connect(&host);
    let offer = client.send(json!({"list":true}));
    let tools = offer["ok"]
        .as_array()
        .expect("the pinned bridge must expose a complete offer");
    let names: Vec<_> = tools
        .iter()
        .map(|item| item["name"].as_str().unwrap())
        .collect();
    let capabilities = window.window_commands();
    let node_command = capabilities.operation("create_node");
    let expected: Vec<_> = capabilities
        .iter()
        .filter_map(|(name, description)| {
            description["layers"]
                .as_array()
                .unwrap()
                .contains(&json!("assistant"))
                .then_some(name.as_str())
        })
        .collect();
    assert_eq!(names, expected);
    let published = Catalog::from_descriptions(
        capabilities
            .iter()
            .filter(|(_, entry)| {
                entry["layers"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("assistant"))
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect(),
    )
    .unwrap()
    .declarations();
    let encoded = serde_json::to_vec(&published).unwrap().len();
    let generated: Value = serde_json::from_str(include_str!(
        "../generated/catalogue/agent-capability-catalog.json"
    ))
    .unwrap();
    assert_eq!(published, generated);
    assert_eq!(
        support::numeric_values(&offer["ok"]),
        support::numeric_values(&published["tools"])
    );
    support::assert_published(&host, &offer["ok"]);
    assert_eq!(host.last_refusal(), None);
    println!(
        "Native MCP catalogue contains {} tools in {encoded} bytes",
        names.len()
    );
    assert!(encoded <= 128 * 1024);
    assert!(names.contains(&"solve") && names.contains(&"read_model") && names.contains(&"undo"));
    for name in [
        "open_model",
        "save_model",
        "save_result_table",
        "stop_request",
        "missing",
        "swbpipe_propose_operations",
        "swbpipe_read_model_summary",
        "swbpipe_read_nodes",
        "swbpipe_read_records",
        "swbpipe_observe_proposal",
        "swbpipe_solve",
        "swbpipe_read_results",
    ] {
        assert!(!names.contains(&name));
        client.refused(name, packet("no", 1, json!({})));
    }
    let model = packet("model", 1, json!({}));
    let original = client.call("read_model", model.clone());
    assert_eq!(original["revision"], 1);
    let change = packet("create", 1, capabilities[node_command]["example"].clone());
    let result = client.call(node_command, change.clone());
    assert_eq!(result["model"], 2);
    client.refused(node_command, change);
    let read = |name: &str| {
        window
            .window(name, &packet("inspect", 2, json!({})).to_string())
            .unwrap()
    };
    let entered = read("read_model");
    assert_eq!(entered["document"]["records"][0]["id"], "outlet");
    assert_eq!(
        entered["document"]["records"][0]["source"]["author"],
        "assistant"
    );
    let history = read("read_history");
    assert_eq!(history["steps"][0]["author"], "assistant");
    assert_eq!(history["steps"][0]["request"], "trial");
    assert_eq!(
        client.call("read_model", packet("model", 2, json!({}))),
        entered
    );
    let full = client.raw(
        "read_capabilities",
        &packet("offer", 2, json!({})).to_string(),
    );
    let list: Value = serde_json::from_str(full["ok"].as_str().unwrap()).unwrap();
    assert_eq!(list.as_object().unwrap().len(), tools.len());
    assert!(full["pages"].as_u64().unwrap() > 1);
    for name in names {
        assert_eq!(list[name], capabilities[name], "{name}");
    }
    println!(
        "The native catalogue arrived in {} reply pages",
        full["pages"]
    );
    host.close("the trial ended").await.unwrap();
    client.refused("read_model", model);
    assert!(window.begin("session", "next").is_ok());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn refused_case_edits_explain_how_to_retry_without_changing_the_open_model() {
    let window = desktop();
    let commands = window.window_commands();
    let host = LiveHost::start(window.clone(), "session", "trial")
        .await
        .unwrap();
    let mut client = Client::connect(&host);
    let node = commands.operation("create_node");
    client.call(node, packet("node", 1, commands[node]["example"].clone()));
    let read = json!({"request":"trial","id":"inspect","arguments":{}});
    let case = commands.operation("create_load_case");
    let mut edit = json!({"id":"case","request":"trial","arguments":commands[case]["example"]});
    let refused = |client: &mut Client, edit: &Value, reason: &str| {
        let before = client.call("read_model", read.clone());
        let history = client.call("read_history", read.clone());
        let raw = edit.to_string();
        let reply = client.raw(case, &raw);
        assert_eq!(reply["refused"], true, "{reply}");
        assert_eq!(reply["error"], reason);
        assert_eq!(window.window(case, &raw).unwrap_err(), reason);
        assert_eq!(client.call("read_history", read.clone()), history);
        let model = client.call("read_model", read.clone());
        assert_eq!(model, before);
        model["revision"].clone()
    };
    let revision = refused(
        &mut client,
        &edit,
        "Missing expected.model. The current model revision is 2. \
         For editable models, call read_model first. Retry with the intended revision in expected.model.",
    );
    edit["expected"] = json!({"model":revision});
    edit["arguments"]["values"]["loads"] = json!(["point_load"]);
    let unknown = "contains an unknown load ID. When creating a case, set loads to [] \
                   and attach new loads afterwards. When checking a model document, \
                   use IDs of loads in that document.";
    let reason = format!("case[operating].loads {unknown}");
    refused(&mut client, &edit, &reason);

    edit["arguments"]["values"]["loads"] = json!([]);
    assert_eq!(client.call(case, edit)["model"], 3);
    let load = commands.operation("create_primitive_load");
    let mut args = commands[load]["example"].clone();
    args["case"] = json!("operating");
    args["values"]["node"] = json!("outlet");
    assert_eq!(client.call(load, packet("load", 3, args))["model"], 4);
    let model = client.call("read_model", read.clone());
    let history = client.call("read_history", read.clone());
    let steps = history["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 3);
    assert!(
        steps
            .iter()
            .all(|s| s["author"] == "assistant" && s["request"] == "trial")
    );

    // Why: The same load ID is valid in the document but cannot be supplied when creating another case.
    let mut document = model["document"].clone();
    let records = document["records"].as_array_mut().unwrap();
    let operating = records.iter_mut().find(|r| r["id"] == "operating").unwrap();
    let loads = &mut operating["fields"]["loads"]["entered"]["value"];
    assert_eq!(*loads, json!(["pull"]));
    *loads = json!(["ghost"]);
    let check = |client: &mut Client, doc: &Value| {
        let args = json!({"scope":"model","text":doc.to_string()});
        client.call("check_document", packet("check", 4, args))["report"].clone()
    };
    let report = check(&mut client, &document);
    assert_eq!(report["blocking"], true);
    assert_eq!(report["diagnostics"][0]["code"], "MODEL-VALUE");
    assert_eq!(report["diagnostics"][0]["message"], reason);
    assert_eq!(check(&mut client, &model["document"])["blocking"], false);

    let mut second = packet("second", 4, commands[case]["example"].clone());
    second["arguments"]["target"] = json!("second");
    second["arguments"]["values"]["loads"] = json!(["ghost"]);
    refused(
        &mut client,
        &second,
        &format!("case[second].loads {unknown}"),
    );
    second["arguments"]["values"]["loads"] = json!(["pull"]);
    refused(
        &mut client,
        &second,
        "Create an empty case before assigning its loads",
    );
    second["arguments"]["values"]["loads"] = json!([]);
    assert_eq!(client.call(case, second)["model"], 5);
    host.close("complete").await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn both_callers_check_original_integer_tokens_before_binary64_rounding() {
    let a = desktop();
    let b = desktop();
    let commands = a.window_commands();
    let node_command = commands.operation("create_node");
    let host = LiveHost::start(a.clone(), "entry", "trial").await.unwrap();
    let mut client = Client::connect(&host);
    let base = r#"{"id":"node","request":"trial","expected":{"model":1e0},"arguments":{"position":0e4,"target":"point","values":{"x":{"value":9007199254740993,"unit":"mm"},"y":{"value":-0.0,"unit":"m"},"z":{"value":1.25e+1,"unit":"ft"}}}}"#;
    for (actual, invalid) in [
        ("1e0", "1.00000000000000001"),
        ("1e0", "0.99999999999999999999"),
        ("1e0", "18446744073709551616"),
        ("0e4", "-1e-400"),
        ("0e4", "1e-400"),
        ("0e4", "18446744073709551616"),
        ("1.25e+1", "1e400"),
    ] {
        let raw = base.replace(actual, invalid);
        let response = client.raw(node_command, &raw);
        assert!(response["error"].is_string(), "{invalid}");
        assert!(b.window(node_command, &raw).is_err());
        assert_eq!(a.current().0, 1);
        assert_eq!(b.current().0, 1);
    }
    let outcome = client.raw(node_command, base);
    assert!(outcome["ok"].is_string(), "{outcome}");
    b.window(node_command, base).unwrap();
    let read = packet("inspect", 2, json!({}));
    let tool = client.call("read_model", read.clone());
    let person = b.window("read_model", &read.to_string()).unwrap();
    for axis in ["x", "y", "z"] {
        let get = |projection: &Value| {
            projection["document"]["records"][0]["fields"][axis]["entered"]["value"].clone()
        };
        assert_eq!(get(&tool), get(&person));
    }
    let coordinates = &tool["document"]["records"][0]["fields"];
    assert_eq!(
        coordinates["x"]["entered"]["value"]["value"]
            .as_f64()
            .unwrap(),
        9007199254740992.
    );
    assert_eq!(
        coordinates["z"]["entered"]["value"]["value"]
            .as_f64()
            .unwrap(),
        12.5
    );
    let snapshot = a.window("read_model", &read.to_string()).unwrap();
    assert_eq!(snapshot["state"], tool["state"]);
    let hostile = base.replace(
        r#""request":"trial""#,
        r#""request":"trial","author":"person""#,
    );
    assert!(client.raw(node_command, &hostile)["error"].is_string());
    assert_eq!(a.current().0, 2);
    host.close("complete").await.unwrap();
}

async fn assert_listener_closed(host: &LiveHost, client: &mut Client) {
    let closed = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        host.endpoint().wait_for_discovery(),
    )
    .await
    .expect("The previous request must close its listener")
    .unwrap_err();
    assert!(closed.to_string().contains("closed"));
    assert!(client.send(json!({"list":true}))["error"].is_string());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn stop_revokes_the_old_lease_and_undo_is_bound_to_the_actual_request() {
    let window = desktop();
    let commands = window.window_commands();
    let node_command = commands.operation("create_node");
    let make = |id: &str, rev: u64| {
        let mut args = commands[node_command]["example"].clone();
        args["target"] = json!(id);
        packet(id, rev, args)
    };
    window
        .window(node_command, &make("personal", 1).to_string())
        .unwrap();
    let host = LiveHost::start(window.clone(), "S", "trial").await.unwrap();
    let mut first = Client::connect(&host);
    assert!(LiveHost::start(window.clone(), "S", "trial").await.is_err());
    let change = make("new", 2);
    for key in ["author", "approval", "acceptance"] {
        let mut altered = change.clone();
        altered[key] = json!("person");
        first.refused(node_command, altered);
    }
    let mut different = change.clone();
    different["request"] = json!("different");
    first.refused(node_command, different);
    let mut missing = change.clone();
    missing.as_object_mut().unwrap().remove("expected");
    first.refused(node_command, missing);
    assert_eq!(first.call(node_command, change)["model"], 3);
    assert_eq!(first.call(node_command, make("second", 3))["model"], 4);
    let stop = packet("stop", 2, serde_json::to_value(host.key()).unwrap());
    first.refused("stop_request", stop.clone());
    let request = packet("catalogue", 4, json!({}));
    let part =
        first.send(json!({"name":"read_capabilities","raw":request.to_string(),"first":true}));
    let reply: Value = serde_json::from_str(part["ok"].as_str().unwrap()).unwrap();
    let cursor = json!({"next":reply["swbpipe_page"]["next"].as_str().unwrap()});
    window.window("stop_request", &stop.to_string()).unwrap();
    first.refused("read_model", packet("stopped", 4, json!({})));
    let next = LiveHost::start(window.clone(), "S", "trial").await.unwrap();
    assert_ne!(host.key().sequence, next.key().sequence);
    assert!(window.window("stop_request", &stop.to_string()).is_err());
    first.refused("read_capabilities", cursor.clone());
    first.refused("read_model", packet("old", 4, json!({})));
    first.refused(node_command, make("forbidden", 4));
    assert_eq!(window.current().0, 4);
    let mut current = Client::connect(&next);
    current.refused("read_capabilities", cursor);
    assert_listener_closed(&host, &mut first).await;
    current.call("undo_request", packet("undo", 4, json!({"step":2})));
    let read = packet("verify", 5, json!({}));
    let view = window.window("read_model", &read.to_string()).unwrap();
    assert_eq!(view["document"]["records"].as_array().unwrap().len(), 1);
    assert_eq!(view["document"]["records"][0]["id"], "personal");
    assert!(host.close("old").await.is_err());
    assert_eq!(current.call("read_model", read), view);
    next.close("complete").await.unwrap();
}

#[cfg(feature = "native-smoke")]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn replacing_the_model_retires_the_endpoint_even_when_the_request_name_is_reused() {
    let window = desktop();
    let old = LiveHost::start(window.clone(), "room", "trial")
        .await
        .unwrap();
    let mut first = Client::connect(&old);
    let read = packet("before", 1, json!({}));
    let before = first.call("read_model", read.clone());
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../app/tests/fixtures/cantilever-properties.json");
    window
        .native_smoke_document("open_model", &read.to_string(), &|_| Ok(None))
        .unwrap();
    assert_eq!(first.call("read_model", read.clone()), before);
    window
        .native_smoke_document("open_model", &read.to_string(), &|_| Ok(Some(file.clone())))
        .unwrap();
    let next = LiveHost::start(window.clone(), "room", "trial")
        .await
        .unwrap();
    assert_ne!(old.key(), next.key());
    let read = packet("after", 2, json!({}));
    let model = window.window("read_model", &read.to_string()).unwrap();
    assert_ne!(model["state"], before["state"]);
    let commands = window.window_commands();
    let name = commands.operation("create_node");
    let change = packet("new", 2, commands[name]["example"].clone());
    first.refused("read_model", read.clone());
    first.refused(name, change.clone());
    assert_listener_closed(&old, &mut first).await;
    let mut second = Client::connect(&next);
    assert_eq!(second.call("read_model", read), model);
    assert!(old.close("late close").await.is_err());
    assert_eq!(second.call(name, change)["model"], 3);
    let history = second.call("read_history", packet("history", 3, json!({})));
    let steps = history["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0]["scope"]["sequence"], next.key().sequence);
    next.close("finished").await.unwrap();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn request_boundaries_survive_personal_edits_and_invalid_revision_tokens() {
    let held = desktop();
    let commands = held.window_commands();
    let node_command = commands.operation("create_node");
    let create = |id: &str, request: &str, at: u64| {
        let mut input = commands[node_command]["example"].clone();
        input["target"] = json!(id);
        let mut payload = packet(id, at, input);
        payload["request"] = json!(request);
        payload
    };
    let visible = |name: &str| {
        held.window(
            name,
            &packet("inspect", held.current().0, json!({})).to_string(),
        )
        .unwrap()
    };
    let last = |id: &str, author: &str, at: u64| {
        let view = visible("read_model");
        assert_eq!(view["revision"], at);
        let entry = view["document"]["records"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == id)
            .unwrap();
        assert_eq!(entry["source"]["author"], author);
        assert_eq!(entry["source"]["pending"], author == "assistant");
    };
    let start = LiveHost::start(held.clone(), "room", "A").await.unwrap();
    let mut a = Client::connect(&start);
    let mut impersonation = create("pretend", "A", 1);
    impersonation["arguments"]["author"] = json!("person");
    a.refused(node_command, impersonation);
    assert_eq!(held.current().0, 1);
    assert_eq!(visible("read_history")["steps"], json!([]));
    a.call(node_command, create("first", "A", 1));
    last("first", "assistant", 2);
    held.window(node_command, &create("own", "editor", 2).to_string())
        .unwrap();
    last("own", "person", 3);
    let personal = visible("read_model");
    assert_eq!(
        a.call("read_model", {
            let mut ask = packet("look", 3, json!({}));
            ask["request"] = json!("A");
            ask
        }),
        personal
    );
    a.call(node_command, create("second", "A", 3));
    last("second", "assistant", 4);
    start.close("A ended").await.unwrap();
    let before_b = visible("read_model");
    let next = LiveHost::start(held.clone(), "room", "B").await.unwrap();
    let mut b = Client::connect(&next);
    b.call(node_command, create("third", "B", 4));
    last("third", "assistant", 5);
    let history = visible("read_history");
    let steps = history["steps"].as_array().unwrap();
    assert_eq!(steps.len(), 4);
    for (step, (request, actor)) in steps.iter().zip([
        ("A", "assistant"),
        ("editor", "person"),
        ("A", "assistant"),
        ("B", "assistant"),
    ]) {
        assert_eq!(step["request"], request);
        assert_eq!(step["author"], actor);
    }
    assert_eq!(steps[0]["scope"], steps[2]["scope"]);
    assert_eq!(steps[0]["scope"]["sequence"], 1);
    assert_eq!(steps[3]["scope"]["sequence"], 2);
    assert_eq!(steps[3]["scope"]["session"], "room");
    let original = visible("read_model");
    let mut absent = create("lost", "B", 5);
    absent.as_object_mut().unwrap().remove("expected");
    for bad in [create("stale", "B", 4), absent, create("old", "A", 5)] {
        b.refused(node_command, bad);
        assert_eq!(visible("read_model"), original);
        assert_eq!(visible("read_history"), history);
    }
    let in_b = |id: &str, at, args| {
        let mut input = packet(id, at, args);
        input["request"] = json!("B");
        input
    };
    b.call(node_command, create("fourth", "B", 5));
    last("fourth", "assistant", 6);
    let both = visible("read_model");
    let mut expected = b.call("read_history", in_b("steps", 6, json!({})));
    assert_eq!(expected, visible("read_history"));
    assert_eq!(expected["steps"].as_array().unwrap()[..4], steps[..]);
    assert_eq!(expected["steps"][4]["scope"], steps[3]["scope"]);
    assert_eq!(expected["steps"][4]["request"], "B");
    assert_eq!(expected["steps"][4]["author"], "assistant");
    let anchor = expected["steps"][3]["step"].clone();
    assert_eq!(anchor, 4);
    for (action, at, args, moved, prior) in [
        ("undo", 6, json!({}), json!([5]), &original),
        ("redo", 7, json!({}), json!([5]), &both),
        (
            "undo_request",
            8,
            json!({"step":anchor}),
            json!([4, 5]),
            &before_b,
        ),
    ] {
        let reply = b.call(action, in_b(action, at, args));
        assert_eq!(reply["model"], at + 1);
        assert_eq!(reply["movement"]["steps"], moved);
        assert_eq!(reply["movement"]["author"], "assistant");
        assert_eq!(reply["movement"]["request"], "B");
        assert_eq!(reply["movement"]["redo"], action == "redo");
        let read = b.call(
            "read_model",
            in_b(&format!("model-{at}"), at + 1, json!({})),
        );
        assert_eq!(read, visible("read_model"));
        assert_eq!(read["revision"], at + 1);
        assert_eq!(read["document"], prior["document"], "{action}");
        assert_eq!(read["state"], prior["state"], "{action}");
        expected["model"] = json!(at + 1);
        expected["steps"][3]["applied"] = json!(action != "undo_request");
        expected["steps"][4]["applied"] = json!(action == "redo");
        let after = b.call(
            "read_history",
            in_b(&format!("steps-{at}"), at + 1, json!({})),
        );
        assert_eq!(after, expected, "{action}");
        assert_eq!(after, visible("read_history"));
    }
    let final_view = visible("read_model");
    assert_eq!(final_view["revision"], 9);
    let ids: std::collections::BTreeSet<_> = final_view["document"]["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["first", "own", "second"].into());
    next.close("B ended").await.unwrap();
}

#[cfg(feature = "native-smoke")]
#[path = "support/library.rs"]
mod library;

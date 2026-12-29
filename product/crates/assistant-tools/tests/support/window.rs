//! Launch the real application with the scripted client attached to its native session.
#[path = "mod.rs"]
mod support;

use chirality_engine_mcp::Refusal;
use serde_json::{Value, json};
use support::Client;
use swbpipe_assistant_tools::{Bindings, Desktop, LiveHost, run_with_host};

fn main() {
    if std::env::args_os().nth(1).as_deref()
        == Some(std::ffi::OsStr::new(swbpipe_app::SOLVE_WORKER_FLAG))
    {
        std::process::exit(swbpipe_app::run_solve_worker());
    }
    run_with_host(Bindings::new(), |window, _| {
        window.install_scripted_client(invoke).unwrap();
    })
    .unwrap();
}

fn view(session: &Desktop) -> Value {
    let (revision, model) = session.current();
    json!({"revision":revision,"state":model.state_id()})
}

fn invoke(session: Desktop, calls: Vec<(String, String)>) -> Result<Vec<Value>, String> {
    let node = option_env!("SWBPIPE_TEST_NODE")
        .ok_or("Build the window with the scripted client's Node executable")?;
    if !std::path::Path::new(node).is_absolute() {
        return Err("Expected an absolute Node path".into());
    }
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .map_err(|e| e.to_string())?;
        runtime.block_on(exercise(session, calls, node))
    })
    .join()
    .map_err(|_| "Scripted client could not complete")?
}

async fn exercise(
    session: Desktop,
    calls: Vec<(String, String)>,
    node: &str,
) -> Result<Vec<Value>, String> {
    let packets: Vec<Value> = calls
        .iter()
        .map(|(_, text)| serde_json::from_str(text).map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    let request = packets
        .first()
        .and_then(|packet| packet["request"].as_str())
        .ok_or("Missing scripted request")?;
    if packets.iter().any(|packet| packet["request"] != request) {
        return Err("Every call in a turn must use the same request".into());
    }
    let host = LiveHost::start(session.clone(), "window", request).await?;
    let result = send(&session, &host, node, &calls, &packets);
    host.close("Scripted window call finished").await?;
    result
}

fn send(
    session: &Desktop,
    host: &LiveHost,
    node: &str,
    calls: &[(String, String)],
    packets: &[Value],
) -> Result<Vec<Value>, String> {
    let mut client = Client::with_node(host, node);
    let mut replies = Vec::new();
    for ((name, input), packet) in calls.iter().zip(packets) {
        let before = view(session);
        let reply = client.raw(name, input);
        let after = view(session);
        let denied = host.last_refusal() == Some(Refusal::UnknownTool);
        let refused = reply.get("error").is_some();
        replies.push(receipt(host, name, packet, before, after, reply, denied)?);
        if refused {
            break;
        }
    }
    Ok(replies)
}

fn receipt(
    host: &LiveHost,
    name: &str,
    packet: &Value,
    before: Value,
    after: Value,
    reply: Value,
    denied: bool,
) -> Result<Value, String> {
    let key = host.key();
    let (result, refusal) = if let Some(text) = reply["ok"].as_str() {
        (
            serde_json::from_str::<Value>(text).map_err(|e| e.to_string())?,
            Value::Null,
        )
    } else {
        let reason = reply["error"].as_str().ok_or("No tool response")?;
        if denied {
            (Value::Null, json!({"reason":"unknown_tool"}))
        } else if reason == format!("Expected the current model revision {}", before["revision"]) {
            (Value::Null, json!({"reason":"stale"}))
        } else if before == after
            && key.request == packet["request"]
            && kept_refusal(name, packet, &before, &reply)
        {
            (Value::Null, json!({"reason":"kept_attribute"}))
        } else {
            return Err(reason.to_owned());
        }
    };
    Ok(
        json!({"route":"engine","key":key,"name":name,"input":packet,"before":before,"after":after,
        "result":result,"refusal":refusal}),
    )
}

const REPLACEMENT: &str = include_str!("../../../operations/declarations/find_and_change.json");

fn kept_field(field: &str) -> bool {
    if let Some(key) = field.strip_prefix("kept.") {
        return !key.is_empty()
            && key
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'));
    }
    if let Some(index) = field
        .strip_prefix("kept[")
        .and_then(|s| s.strip_suffix("].bytes").or_else(|| s.strip_suffix(']')))
    {
        return !index.is_empty()
            && (index == "0" || !index.starts_with('0'))
            && index.bytes().all(|c| c.is_ascii_digit());
    }
    field == "kept"
}

fn kept_refusal(name: &str, packet: &Value, before: &Value, reply: &Value) -> bool {
    // Why: The client also reports transport errors. Only the tool's own negative reply counts.
    if reply != &json!({"error":"Cannot change a kept attribute","refused":true}) {
        return false;
    }
    fn identity(value: &Value) -> Option<&str> {
        value.as_str().filter(|s| !s.is_empty() && s.trim() == *s)
    }
    let entry: Value = serde_json::from_str(REPLACEMENT).unwrap();
    let args = &packet["arguments"];
    let run = &args["run"];
    let Some(ids) = run["range"].as_array() else {
        return false;
    };
    let mut seen = std::collections::HashSet::new();
    entry["name"] == name
        && entry["effect"] == json!({"action":"expand","fields":["range","field","find","replace"]})
        && packet.as_object().is_some_and(|o| o.len() == 4)
        && identity(&packet["id"]).is_some()
        && identity(&packet["request"]).is_some()
        && before["revision"].as_u64().is_some_and(|n| n > 0)
        && packet["expected"] == json!({"model":before["revision"]})
        && args.as_object().is_some_and(|o| o.len() == 2)
        && run.as_object().is_some_and(|o| o.len() == 4)
        && ids.first() == Some(&args["target"])
        && ids
            .iter()
            .all(|id| identity(id).is_some_and(|s| seen.insert(s)))
        && run["find"].is_string()
        && run["replace"].is_string()
        && run["field"].as_str().is_some_and(kept_field)
}

#[test]
fn only_the_native_kept_field_error_on_the_current_edit_is_recognised() {
    let entry: Value = serde_json::from_str(REPLACEMENT).unwrap();
    let name = entry["name"].as_str().unwrap();
    let before = json!({"revision":2});
    let input = support::packet(
        "edit",
        2,
        json!({
            "target":"leg","run":{"range":["leg"],"field":"kept.TAG","find":" 07 A ","replace":"B"}
        }),
    );
    let reply = json!({"error":"Cannot change a kept attribute","refused":true});
    assert!(kept_refusal(name, &input, &before, &reply));
    assert!(!kept_refusal("other", &input, &before, &reply));
    assert!(!kept_refusal(name, &input, &json!({"revision":3}), &reply));
    for wrong in [
        json!({"error":"Cannot change a kept attribute","refused":false}),
        json!({"error":"Cannot change a kept attribute.","refused":true}),
        json!({"error":"No records match the kept attribute","refused":true}),
    ] {
        assert!(!kept_refusal(name, &input, &before, &wrong));
    }
    for (path, value) in [
        ("/id", json!(" pad ")),
        ("/request", json!("trial ")),
        ("/arguments/target", json!("other")),
        ("/arguments/run/range", json!([])),
        ("/arguments/run/range", json!(["leg", "leg"])),
        ("/arguments/run/range", json!(["leg", " "])),
        ("/arguments/run/range", json!(["leg", false])),
        ("/arguments/run/find", Value::Null),
        ("/arguments/run/replace", json!(1)),
    ] {
        let mut other = input.clone();
        *other.pointer_mut(path).unwrap() = value;
        assert!(!kept_refusal(name, &other, &before, &reply), "{other}");
    }
    for path in ["", "/expected", "/arguments", "/arguments/run"] {
        let mut other = input.clone();
        other.pointer_mut(path).unwrap()["extra"] = json!(true);
        assert!(!kept_refusal(name, &other, &before, &reply), "{other}");
    }
    let mut other = input;
    other["arguments"]["run"]["range"] = json!(["leg", "other"]);
    for field in ["kept", "kept.A_B-9", "kept[0]", "kept[0].bytes"] {
        other["arguments"]["run"]["field"] = json!(field);
        assert!(kept_refusal(name, &other, &before, &reply));
    }
    for field in [
        "name",
        "kept.",
        "kept[",
        "keptish",
        "kept.A B",
        "kept.A/B",
        "kept[00]",
        "kept[not-an-index]",
    ] {
        other["arguments"]["run"]["field"] = json!(field);
        assert!(!kept_refusal(name, &other, &before, &reply));
    }
}

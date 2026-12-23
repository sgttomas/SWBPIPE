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
        } else {
            return Err(reason.to_owned());
        }
    };
    Ok(
        json!({"route":"engine","key":key,"name":name,"input":packet,"before":before,"after":after,
        "result":result,"refusal":refusal}),
    )
}

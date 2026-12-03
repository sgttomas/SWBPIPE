//! Domain and host policy checks at the real driver entry point.
use super::*;

fn call(id: usize, tool: Tool, args: Value) -> Value {
    json!({"id":110+id, "method":"item/tool/call", "params":{
        "namespace":"swbpipe","threadId":"thread-1","turnId":"turn-1",
        "callId":format!("call-{id}"),"tool":tool.name(),"arguments":args}})
}

#[test]
fn solver_refusal_and_proposal_history_keep_their_distinct_meaning() {
    let mut h = Harness::new();
    h.active();
    let hash = json!({"algorithm":"sha256","canonicalization":"rfc8785_jcs","payload_scope":"model_payload","payload_ref":"model","value":"a".repeat(64),"hash_status":"computed_local_preview"});
    let mut solved = basis();
    solved["modelHash"] = hash.clone();
    let inputs = [
        (
            Tool::Solve,
            json!({"workspaceHandle":"workspace-1","basis":solved,"claimedModelHash":hash}),
        ),
        (
            Tool::ObserveProposal,
            json!({"workspaceHandle":"workspace-1","basis":basis(),"proposalHandle":"proposal-1"}),
        ),
    ];
    let mut n = 0;
    for (tool, args) in inputs {
        let statuses: &[&str] = if tool == Tool::Solve {
            &["completed", "rejected", "failed", "unknown", "execution_error"]
        } else {
            &["rejected", "withdrawn", "stale_basis", "unknown", "applied"]
        };
        for status in statuses {
            h.input.frame(call(n, tool, args.clone()));
            let r = reference(&h.event());
            let mut actual = outcome();
            actual["status"] = json!(status);
            assert_eq!(h.complete(&r, actual.clone()), Ok(Submission::Queued));
            let sent = h.sent(5 + n).pop().unwrap();
            assert_eq!(sent["id"], 110 + n);
            let success =
                *status != "execution_error" && !(tool == Tool::Solve && matches!(*status, "rejected" | "failed"));
            assert_eq!(sent["result"]["success"], success);
            let read: Value =
                serde_json::from_str(sent["result"]["contentItems"][0]["text"].as_str().unwrap()).unwrap();
            assert_eq!(read, actual);
            n += 1;
        }
    }
}

#[test]
fn unoffered_item_wrong_turn_and_unmapped_events_close_before_dispatch() {
    for frame in [
        json!({"method":"item/completed","params":{"threadId":"thread-1","turnId":"turn-1","item":{"id":"i","type":"otherTool"}}}),
        json!({"method":"item/started","params":{"threadId":"thread-1","turnId":"turn-1","item":{"id":"i","type":"plan"}}}),
        json!({"method":"item/agentMessage/delta","params":{"threadId":"other","turnId":"turn-1","itemId":"i","delta":"x"}}),
        json!({"method":"item/agentMessage/delta","params":{"threadId":"thread-1","turnId":"other","itemId":"i","delta":"x"}}),
        json!({"method":"warning","params":{"threadId":"thread-1","message":"not displayed"}}),
        json!({"method":"unmapped","params":{}}),
    ] {
        let mut h = Harness::new();
        h.active();
        h.input.frame(frame);
        let o = h.wait(|o| o.terminal.is_some());
        assert_eq!(o.terminal, Some(Terminal::Protocol));
        assert!(o.events.unwrap().events().is_empty());
    }
}

#[test]
fn a_reported_tool_outside_the_catalog_ends_the_session_and_says_so() {
    let item = |extra: Value| {
        let mut item = json!({"id":"call-9","type":"dynamicToolCall"});
        item.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        item
    };
    let ours = Tool::Solve.name();
    for (method, reported) in [
        ("item/started", item(json!({"namespace":"other","tool":ours}))),
        ("item/completed", item(json!({"namespace":"other","tool":ours}))),
        ("item/started", item(json!({"namespace":"swbpipe","tool":"shell"}))),
        ("item/completed", item(json!({"namespace":"swbpipe","tool":"shell"}))),
    ] {
        let mut h = Harness::new();
        h.active();
        h.input.frame(json!({"method":method,"params":{"threadId":"thread-1","turnId":"turn-1","item":reported}}));
        let o = h.wait(|o| o.terminal.is_some());
        assert_eq!(o.terminal, Some(Terminal::ForeignTool), "{method} {reported}");
        assert!(o.events.unwrap().events().is_empty());
    }
    // A reported call that names no namespace or no tool is tool activity SWBPIPE does not recognise.
    for (method, reported) in [
        ("item/started", item(json!({"tool":ours}))),
        ("item/completed", item(json!({"namespace":"swbpipe"}))),
        ("item/started", item(json!({"namespace":"swbpipe","tool":1}))),
        ("item/completed", item(json!({}))),
    ] {
        let mut h = Harness::new();
        h.active();
        h.input.frame(json!({"method":method,"params":{"threadId":"thread-1","turnId":"turn-1","item":reported}}));
        let o = h.wait(|o| o.terminal.is_some());
        assert_eq!(o.terminal, Some(Terminal::UnrecognisedTool), "{method} {reported}");
        assert!(o.events.unwrap().events().is_empty());
    }
    // A call the host is asked to run, for a tool outside the catalog, is told the same way.
    let mut h = Harness::new();
    h.active();
    h.input.frame(json!({"id":120,"method":"item/tool/call","params":{
        "namespace":"swbpipe","threadId":"thread-1","turnId":"turn-1","callId":"call-x","tool":"shell","arguments":{}}}));
    assert_eq!(h.wait(|o| o.terminal.is_some()).terminal, Some(Terminal::ForeignTool));
    // A catalog tool refused for another reason (here, another turn) stays a protocol failure.
    let mut h = Harness::new();
    h.active();
    h.input.frame(json!({"id":121,"method":"item/tool/call","params":{
        "namespace":"swbpipe","threadId":"thread-1","turnId":"other","callId":"call-y","tool":Tool::Solve.name(),"arguments":{}}}));
    assert_eq!(h.wait(|o| o.terminal.is_some()).terminal, Some(Terminal::Protocol));
    // A call request naming no tool is malformed: a protocol failure, not a named tool.
    let mut h = Harness::new();
    h.active();
    h.input.frame(json!({"id":122,"method":"item/tool/call","params":{
        "namespace":"swbpipe","threadId":"thread-1","turnId":"turn-1","callId":"call-z","arguments":{}}}));
    assert_eq!(h.wait(|o| o.terminal.is_some()).terminal, Some(Terminal::Protocol));
}

#[test]
fn a_turn_summary_is_checked_like_the_item_reports() {
    let summary = |items: Value| {
        json!({"method":"turn/completed","params":{"threadId":"thread-1",
            "turn":{"id":"turn-1","items":items,"status":"completed"}}})
    };
    let ours = json!({"id":"c","type":"dynamicToolCall","namespace":"swbpipe","tool":Tool::Solve.name()});
    let message = json!({"id":"m","type":"agentMessage","text":"done"});
    for (items, expected) in [
        (json!([message, ours]), None),
        (json!([message, {"id":"c","type":"dynamicToolCall","namespace":"other","tool":"shell"}]), Some(Terminal::ForeignTool)),
        (json!([{"id":"c","type":"dynamicToolCall"}]), Some(Terminal::UnrecognisedTool)),
        (json!([{"id":"x","type":"commandExecution"}]), Some(Terminal::ForeignTool)),
        (json!([{"id":"x","type":"plan"}]), Some(Terminal::Protocol)),
        (json!("not a list"), Some(Terminal::Protocol)),
    ] {
        let mut h = Harness::new();
        h.active();
        h.input.frame(summary(items.clone()));
        let o = h.wait(|o| o.events.is_some() || o.terminal.is_some());
        assert_eq!(o.terminal, expected, "{items}");
    }
}

#[test]
fn a_reported_catalog_tool_in_our_namespace_keeps_the_session() {
    for method in ["item/started", "item/completed"] {
        let mut h = Harness::new();
        h.active();
        h.input.frame(json!({"method":method,"params":{"threadId":"thread-1","turnId":"turn-1",
            "item":{"id":"call-9","type":"dynamicToolCall","namespace":"swbpipe","tool":Tool::Solve.name()}}}));
        let o = h.wait(|o| o.events.is_some() || o.terminal.is_some());
        assert_eq!(o.terminal, None, "{method}");
    }
}

#[test]
fn opened_thread_must_confirm_host_policy_and_configuration() {
    let original = json!({"thread":{"id":"thread-1","ephemeral":true,"environments":[]},
        "cwd":"/test","model":"test","modelProvider":"test","approvalPolicy":"never","sandbox":{"type":"readOnly","networkAccess":false}});
    for (ptr, value) in [
        ("/thread/ephemeral", json!(false)),
        ("/thread/environments", json!([{}])),
        ("/approvalPolicy", json!("on-request")),
        ("/sandbox/type", json!("workspaceWrite")),
        ("/sandbox/networkAccess", Value::Null),
        ("/cwd", json!("/other")),
        ("/model", json!("other")),
        ("/modelProvider", json!("other")),
    ] {
        let mut h = Harness::new();
        h.control(|d| d.initialize("test", "1")).unwrap();
        h.sent(1);
        h.input.frame(json!({"id":1,"result":{"codexHome":"/test","userAgent":"test","platformFamily":"unix","platformOs":"test"}}));
        h.event();
        h.control(|d| d.start_thread(&options())).unwrap();
        let mut result = original.clone();
        *result.pointer_mut(ptr).unwrap() = value;
        h.input.frame(json!({"id":2,"result":result}));
        assert_eq!(
            h.wait(|o| o.terminal.is_some()).terminal,
            Some(Terminal::Protocol),
            "{ptr}"
        );
    }
}

#[test]
fn rejection_shows_only_a_closed_class_and_code() {
    let mut h = Harness::new();
    h.control(|d| d.initialize("test", "1")).unwrap();
    h.input
        .frame(json!({"id":1,"error":{"code":-32600,"message":"configuration private-marker"}}));
    assert_eq!(h.wait(|o| o.terminal.is_some()).terminal, Some(Terminal::Protocol));
    let rejected = serde_json::to_value(h.d().last_rejection().unwrap()).unwrap();
    assert_eq!(
        rejected,
        json!({"method":"initialize","code":-32600,"class":"configuration_load_error"})
    );
    for null in ["initialize", "turn/interrupt"] {
        assert!(!engine_link::valid_reply_shape(r#"{"id":1,"result":null}"#, Some(null)));
    }
}

#[test]
fn proposal_admission_uses_the_actual_working_state_sizes_and_context() {
    let doc: Value = serde_json::from_str(include_str!(
        "../../../../../../../fixtures/reference_system/reference_system.json"
    ))
    .unwrap();
    let states: Vec<String> = doc["load_cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["analysis_state"].to_string())
        .collect();
    let largest = states.iter().max_by_key(|s| s.len()).unwrap();
    let hash = json!({"algorithm":"sha256","canonicalization":"rfc8785_jcs","payload_scope":"model_payload","payload_ref":"model","value":"a".repeat(64),"hash_status":"computed_local_preview"});
    let op = |after: &str| {
        json!({"operation_id":"op1","operation_kind":"modify","target":{"object_type":"Load","ref":"load:RS-OPE"},
        "change":{"change_id":"op1","change_kind":"update_load","field_label":"analysis state","field_path":"analysis_state","before":"not_present","after":after,"unit":"none","dimension":"dimensionless","source_note":"the person's run sheet"},
        "rationale":"enter the operating case's state"})
    };
    let args = |after: &str| json!({"workspaceHandle":"workspace-1","basis":basis(),"claimedModelHash":hash,"operations":[op(after)],"assumptions":[]});
    let bound = Catalog::load().unwrap().limits().argument_bytes as usize;
    let envelope = args("").to_string().len();
    let exact = args(&"x".repeat(bound - envelope));
    assert_eq!(exact.to_string().len(), bound);
    let mut h = Harness::new();
    h.active();
    for (n, arg) in states.iter().map(|s| args(s)).chain([exact]).enumerate() {
        h.input.frame(call(n, Tool::ProposeOperations, arg));
        assert!(matches!(
            h.event().events(),
            [Event::ToolRequested {
                tool: Tool::ProposeOperations,
                ..
            }]
        ));
    }
    let mut mismatched = args(largest);
    mismatched["assumptions"] = json!([{"assumptionId":"a","statement":"reason","affectedOperationIds":["missing"]}]);
    h.input
        .frame(call(states.len() + 1, Tool::ProposeOperations, mismatched));
    assert!(h.wait(|o| o.events.is_some()).events.unwrap().events().is_empty());
    assert_eq!(h.sent(5)[4]["result"]["success"], false);
    // The lexical argument limit is enforced at framing, before dispatch.
    h.input.frame(call(
        states.len() + 2,
        Tool::ProposeOperations,
        args(&"x".repeat(bound - envelope + 1)),
    ));
    let obs = h.wait(|o| o.terminal.is_some());
    assert!(obs
        .events
        .unwrap()
        .events()
        .iter()
        .all(|e| matches!(e, Event::ToolLost { .. })));
}

#[test]
fn codex_built_in_tools_are_named_tools_and_record_their_kind() {
    for kind in ["webSearch", "commandExecution", "fileChange", "mcpToolCall", "imageView", "imageGeneration", "collabAgentToolCall", "laterToolCall"] {
        let recorded = if kind == "laterToolCall" { "other_tool_call" } else { kind };
        for (method, frame) in [
            ("item/started", json!({"method":"item/started","params":{"threadId":"thread-1","turnId":"turn-1","item":{"id":"i","type":kind}}})),
            ("item/completed", json!({"method":"item/completed","params":{"threadId":"thread-1","turnId":"turn-1","item":{"id":"i","type":kind}}})),
            ("turn/completed", json!({"method":"turn/completed","params":{"threadId":"thread-1","turn":{"id":"turn-1","items":[{"id":"i","type":kind}],"status":"completed"}}})),
        ] {
            let mut h = Harness::new();
            h.active();
            h.input.frame(frame);
            assert_eq!(h.wait(|o| o.terminal.is_some()).terminal, Some(Terminal::ForeignTool), "{kind} {method}");
            let detail = h.d().last_rejection().unwrap();
            assert_eq!((detail.method, detail.class), (method, recorded), "{kind}");
        }
    }
}

#[test]
fn a_name_is_present_only_as_a_non_empty_string() {
    let ours = Tool::Solve.name();
    // Reports: an empty or absent name is unrecognised activity.
    for item in [
        json!({"id":"c","type":"dynamicToolCall","namespace":"","tool":""}),
        json!({"id":"c","type":"dynamicToolCall","namespace":"swbpipe","tool":""}),
        json!({"id":"c","type":"dynamicToolCall","namespace":"","tool":ours}),
        json!({"id":"c","type":"dynamicToolCall","namespace":null,"tool":ours}),
    ] {
        for frame in [
            json!({"method":"item/started","params":{"threadId":"thread-1","turnId":"turn-1","item":item.clone()}}),
            json!({"method":"turn/completed","params":{"threadId":"thread-1","turn":{"id":"turn-1","items":[item.clone()],"status":"completed"}}}),
        ] {
            let mut h = Harness::new();
            h.active();
            h.input.frame(frame);
            assert_eq!(h.wait(|o| o.terminal.is_some()).terminal, Some(Terminal::UnrecognisedTool), "{item}");
        }
    }
    // Requests: a non-empty tool not ours (by namespace or catalog) is a named tool;
    // a request naming no tool is malformed.
    let request = |params: Value| {
        let mut params = params;
        let fields = json!({"threadId":"thread-1","turnId":"turn-1","callId":"call-q","arguments":{}});
        params.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        json!({"id":130,"method":"item/tool/call","params":params})
    };
    for (params, expected) in [
        (json!({"tool":"shell"}), Terminal::ForeignTool),
        (json!({"namespace":null,"tool":"shell"}), Terminal::ForeignTool),
        (json!({"namespace":"","tool":ours}), Terminal::ForeignTool),
        (json!({"tool":ours}), Terminal::ForeignTool),
        (json!({"namespace":"swbpipe","tool":""}), Terminal::Protocol),
        (json!({"namespace":"swbpipe","tool":null}), Terminal::Protocol),
    ] {
        let mut h = Harness::new();
        h.active();
        h.input.frame(request(params.clone()));
        assert_eq!(h.wait(|o| o.terminal.is_some()).terminal, Some(expected), "{params}");
    }
}

#[test]
fn an_over_bound_call_has_its_own_ending_and_other_refused_frames_are_protocol() {
    let bound = Harness::new().d().policy.catalog.limits().argument_bytes as usize;
    // The counted span is the raw arguments value, its two quotes included.
    let call = |span: usize| json!({"id":140,"method":"item/tool/call","params":{
        "namespace":"swbpipe","threadId":"thread-1","turnId":"turn-1","callId":"call-big",
        "tool":Tool::Summary.name(),"arguments":"x".repeat(span - 2)}});
    let mut h = Harness::new();
    h.active();
    h.input.frame(call(bound + 1));
    assert_eq!(h.wait(|o| o.terminal.is_some()).terminal, Some(Terminal::ArgumentBound));
    // A tool call missing its arguments is refused by framing as malformed.
    let mut h = Harness::new();
    h.active();
    h.input.frame(json!({"id":141,"method":"item/tool/call","params":{"namespace":"swbpipe","threadId":"thread-1","turnId":"turn-1","callId":"c","tool":Tool::Summary.name()}}));
    assert_eq!(h.wait(|o| o.terminal.is_some()).terminal, Some(Terminal::Protocol));
}

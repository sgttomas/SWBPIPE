//! Exercise both edits through the native commands, including a group that must be atomic.
use super::*;

fn read(s: &Open<'_>, name: &str) -> Value {
    call(s, None, name, json!({}), json!({})).unwrap()
}

fn state(s: &Open<'_>) -> Value {
    let (revision, model) = s.current();
    json!({"revision":revision, "model":model.stored(), "pack":read(s,"read_pack"),
        "history":read(s,"read_history"), "unsaved":s.unsaved().into_iter().collect::<Vec<_>>()})
}

fn batch(operation: &str, arguments: Value) -> Value {
    json!({"changes":[change_force(90.),{"id":"pack","operation":operation,"arguments":arguments}]})
}

#[test]
fn reserved_member_is_refused_without_changing_either_document() {
    let list = catalogue();
    let s = open(&list);
    let token = "$serde_json::private::RawValue";
    let draft = json!({"note":token, "$serde_json::private::RawValueX":"plain text"});
    call(
        &s,
        None,
        "write_rule_pack",
        json!({"pack":1}),
        write(&draft.to_string()),
    )
    .unwrap();
    let actor = s.begin("trial", "R").unwrap();
    let before = state(&s);
    let expected = json!({"model":2,"pack":2});
    for text in [
        json!({token:"{}"}).to_string(),
        r#"{"draft":[{"\u0024serde_json::private::RawValue":"{}"}]}"#.into(),
        r#"{"a":1,"a":2}"#.into(),
        r#"{"a":1} {}"#.into(),
        r#"{"quantity":1e-500}"#.into(),
    ] {
        let input = write(&text);
        let group = batch("write_rule_pack", input.clone());
        for who in [None, Some(&actor)] {
            for (command, args) in [
                ("write_rule_pack", &input),
                ("check_changes", &group),
                ("apply_changes", &group),
            ] {
                let reply = call(&s, who, command, expected.clone(), args.clone());
                assert!(reply.is_err(), "{command} accepted {text}");
                assert_eq!(state(&s), before);
            }
        }
    }
    assert_eq!(read(&s, "read_pack")["document"]["content"], draft);
}

#[test]
fn working_path_limit_counts_empty_containers_and_preserves_draft_numbers() {
    let list = catalogue();
    let s = open(&list);
    let actor = s.begin("trial", "R").unwrap();
    let path = |depth: usize, leaf: &str| {
        format!(
            r#"{{"draft":{}{leaf}{}}}"#,
            "[".repeat(depth - 1),
            "]".repeat(depth - 1)
        )
    };
    for (n, leaf) in ["{}", "[]", "0.3333333333333333"].into_iter().enumerate() {
        let allowed = path(136, leaf);
        let rev = n + 1;
        call(
            &s,
            Some(&actor),
            "write_rule_pack",
            json!({"pack":rev}),
            write(&allowed),
        )
        .unwrap();
        assert_eq!(read(&s, "read_pack")["document"]["content"].to_string(), allowed);
        let before = state(&s);
        let error = call(
            &s,
            None,
            "write_rule_pack",
            json!({"pack":rev+1}),
            write(&path(137, leaf)),
        )
        .unwrap_err();
        assert!(error.contains("nests too deeply"), "{error}");
        assert_eq!(state(&s), before);
    }
}

fn nested(depth: usize) -> Value {
    let mut doc = pack();
    let expr = &mut doc["formula_declarations"][0]["declaration_payload"]["expression_ast"];
    for _ in 1..depth {
        *expr = json!({"node":"aggregate","function":"min","operands":[expr.take()]});
    }
    doc
}

#[test]
fn deepest_expression_survives_preview_stop_and_history() {
    let list = catalogue();
    let s = open(&list);
    let job = solve(&s, 2);
    let actor = s.begin("trial", "R").unwrap();
    let doc = nested(63);
    call(&s, None, "write_rule_pack", json!({"pack":1}), write(&doc.to_string())).unwrap();
    let before = state(&s);
    let text = nested(64).to_string();
    let group = batch("write_rule_pack", write(&text));
    let revisions = json!({"model":2,"pack":2});
    call(&s, Some(&actor), "check_changes", revisions.clone(), group.clone()).unwrap();
    assert_eq!(state(&s), before);
    call(&s, Some(&actor), "apply_changes", revisions, group).unwrap();
    let saved = read(&s, "read_pack");
    assert_eq!(saved["document"]["text"]["pending"], true);
    let page = evaluate(&s, Some(&actor), &job, json!({"limit":100})).unwrap();
    assert_eq!(
        found(&page),
        expected(&movements(&s, &job), [("generous", 3), ("tight", -3)])
    );
    call(&s, None, "stop_request", json!({}), json!(actor.key())).unwrap();
    let then = state(&s);
    assert!(call(&s, Some(&actor), "write_rule_pack", json!({"pack":3}), write("{}")).is_err());
    assert_eq!(state(&s), then);
    call(&s, None, "undo", json!({"model":3,"pack":3}), json!({})).unwrap();
    assert_eq!(read(&s, "read_pack")["document"], before["pack"]["document"]);
    assert_eq!(s.current().1.stored(), before["model"]);
    call(&s, None, "redo", json!({"model":4,"pack":4}), json!({})).unwrap();
    assert_eq!(read(&s, "read_pack")["document"], saved["document"]);
    assert_eq!(
        evaluate(&s, None, &job, json!({"limit":100})).unwrap()["rows"],
        page["rows"]
    );
    // Why: An unfinished draft remains editable even when its expression is too deep to evaluate.
    call(
        &s,
        None,
        "write_rule_pack",
        json!({"pack":5}),
        write(&nested(65).to_string()),
    )
    .unwrap();
    let page = evaluate(&s, None, &job, json!({"limit":100})).unwrap();
    let rows = page["rows"].as_array().unwrap();
    assert!(!rows.is_empty());
    for row in rows {
        assert_eq!(row["result"]["no_outcome"][0]["code"], "ExpressionTooLarge");
    }
}

#[test]
fn changing_the_sign_of_zero_is_an_edit_in_either_direction() {
    let list = catalogue();
    let s = open(&list);
    let actor = s.begin("trial", "R").unwrap();
    let whole = |value: f64| {
        let mut doc = pack();
        doc["value_slots"][1]["supplied_value"]["value"] = json!(value);
        write(&doc.to_string())
    };
    let bits = || {
        read(&s, "read_pack")["document"]["content"]["value_slots"][1]["supplied_value"]["value"]
            .as_f64()
            .unwrap()
            .to_bits()
    };
    call(&s, None, "write_rule_pack", json!({"pack":1}), whole(0.)).unwrap();
    call(&s, None, "write_rule_pack", json!({"pack":2}), whole(-0.)).unwrap();
    assert_eq!(bits(), (-0.0f64).to_bits());
    call(
        &s,
        Some(&actor),
        "set_rule_limit",
        json!({"pack":3}),
        limit("tight", 0.),
    )
    .unwrap();
    assert_eq!(bits(), 0.0f64.to_bits());
    let before = state(&s);
    for (op, args) in [("write_rule_pack", whole(0.)), ("set_rule_limit", limit("tight", 0.))] {
        let group = batch(op, args.clone());
        for (command, input) in [(op, args), ("check_changes", group.clone()), ("apply_changes", group)] {
            let err = call(&s, None, command, json!({"model":2,"pack":4}), input).unwrap_err();
            assert!(err.contains("unchanged"), "{err}");
            assert_eq!(state(&s), before);
        }
    }
    call(&s, None, "set_rule_limit", json!({"pack":4}), limit("tight", -0.)).unwrap();
    assert_eq!(bits(), (-0.0f64).to_bits());
    call(&s, None, "undo", json!({"pack":5}), json!({})).unwrap();
    assert_eq!(bits(), 0.0f64.to_bits());
    assert_eq!(read(&s, "read_pack")["document"]["limits"]["tight"]["pending"], true);
    call(&s, None, "redo", json!({"pack":6}), json!({})).unwrap();
    assert_eq!(bits(), (-0.0f64).to_bits());
}

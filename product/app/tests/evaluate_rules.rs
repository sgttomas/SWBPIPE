//! The person and the assistant evaluate one working pack on a real solve. The expected
//! outcomes are worked out from the values the reader gives, never by the evaluator.
pub mod support;
use std::time::Duration;
use support::*;
use swbpipe_app::WorkingPack;

type Open<'a> = Session<'a, WorkingPack>;
type Actor<'a> = Assistant<'a, WorkingPack>;

const KIND: &str = "displacement_magnitude";

fn open(list: &Capabilities) -> Open<'_> {
    let session = Session::open(list, properties(), WorkingPack::default(), Default::default(), jobs(), Bindings::default()).unwrap();
    session.window("apply_changes", &construction().to_string()).unwrap();
    session
}

fn call(session: &Open<'_>, who: Option<&Actor<'_>>, name: &str, expected: Value, arguments: Value) -> Result<Value, String> {
    let packet = json!({"id":"step","request":"R","expected":expected,"arguments":arguments}).to_string();
    who.map_or_else(|| session.window(name, &packet), |actor| actor.call(name, &packet))
}

fn solve(session: &Open<'_>, revision: u64) -> String {
    let events = session.subscribe();
    let started = call(session, None, "solve", json!({"model":revision}), json!({"mode":"sparse_interactive"})).unwrap();
    let id = started["job_id"].as_str().unwrap().to_owned();
    while wait_for_job(session, &id, &events, Duration::from_secs(15))["event"] != "outcome" {}
    id
}

fn evaluate(session: &Open<'_>, who: Option<&Actor<'_>>, solve: &str, query: Value) -> Result<Value, String> {
    call(session, who, "evaluate_rules", json!({}), json!({"solve":solve,"revision":2,"query":query}))
}

fn write(text: &str) -> Value {
    json!({"target":"rule_pack","values":{"text":text}})
}

fn limit(slot: &str, value: f64) -> Value {
    json!({"target":slot,"values":{"limit":q(value,"mm")}})
}

// Why: One rule every node keeps, and one the loaded end passes.
fn pack() -> Value {
    let refer = |id: &str, kind: &str| json!({"ref_id":id,"ref_type":kind});
    let rules = [("generous", 1000.0), ("tight", 0.001)];
    let each = |make: &dyn Fn(&str, f64) -> Value| rules.iter().map(|(id, value)| make(id, *value)).collect::<Vec<_>>();
    let intent = json!({"dimension":"length","unit_ref":"mm"});
    json!({
        "grammar_version": "1.1.0",
        "metadata": {"rule_pack_id":"invented","name":"My invented limits"},
        "required_inputs": [{"input_id":"moved","source_kind":"solver_result","quantity_intent":intent,
            "solver_result_ref":{"result_kind":KIND,"record_kind":"node"}}],
        "required_load_cases": [{"required_load_case_id":"every","model_category":"Cantilever check"}],
        "load_case_mappings": [{"category_ref":refer("all","stress_category"),"required_load_case_refs":[refer("every","required_load_case")]}],
        "formula_declarations": [{"formula_id":"moved","input_refs":[refer("moved","required_input")],
            "declaration_payload":{"expression_ast":{"node":"variable_ref","variable_id":"moved"}}}],
        "value_slots": each(&|id, value| json!({"slot_id":id,"quantity_intent":intent,"supplied_value":{"value":value,"unit_ref":"mm"}})),
        "check_definitions": each(&|id, _| json!({
            "check_id":id,"category_ref":refer("all","stress_category"),"acceptability_relation":"less_than_or_equal",
            "required_input_refs":[refer("moved","required_input")],"formula_ref":refer("moved","formula"),"value_slot_refs":[refer(id,"value_slot")]
        })),
    })
}

fn movements(session: &Open<'_>, solve: &str) -> Vec<(String, f64)> {
    let basis = json!({"ref_type":"load_case","ref_id":"case"});
    let read = call(session, None, "read_view_array", json!({}), json!({"solve":solve,"revision":2,"basis":basis,"kind":KIND})).unwrap();
    let rows = read["entries"].as_array().unwrap().iter();
    rows.map(|entry| (entry["row"]["entity_ref"].as_str().unwrap().to_string(), entry["row"]["value"].as_f64().unwrap())).collect()
}

fn found(reply: &Value) -> Vec<(String, String, String, f64)> {
    let mut rows: Vec<_> = reply["rows"].as_array().unwrap().iter().map(|row| {
        let text = |value: &Value| value.as_str().unwrap().to_string();
        let ratio = row["result"]["outcome"]["ratio"].as_f64().unwrap();
        (text(&row["rule_id"]), text(&row["places"][0]["entity_ref"]), text(&row["kind"]), ratio)
    }).collect();
    rows.sort_by(|one, other| (&one.0, &one.1).cmp(&(&other.0, &other.1)));
    rows
}

fn expected(moved: &[(String, f64)], limits: [(&str, f64); 2]) -> Vec<(String, String, String, f64)> {
    let judge = |(rule, limit): (&str, f64)| {
        moved.iter().map(move |(node, value)| {
            let kind = if *value <= limit { "within" } else { "exceeding" };
            (rule.to_string(), node.clone(), kind.to_string(), value / limit)
        }).collect::<Vec<_>>()
    };
    let mut rows: Vec<_> = limits.into_iter().flat_map(judge).collect();
    rows.sort_by(|one, other| (&one.0, &one.1).cmp(&(&other.0, &other.1)));
    rows
}

#[test]
fn both_actors_evaluate_the_working_pack_and_see_what_the_results_give() {
    let list = catalogue();
    let session = open(&list);
    let id = solve(&session, 2);
    let all = || json!({"limit":100});
    assert_eq!(evaluate(&session, None, &id, all()).unwrap_err(), "No rule pack is open");
    let written = pack().to_string();
    call(&session, None, "write_rule_pack", json!({"pack":1}), write(&written)).unwrap();
    assert_eq!(session.current().0, 2, "a pack edit leaves the model's revision");

    let moved = movements(&session, &id);
    assert!(moved.len() > 1 && moved.iter().any(|(_, value)| *value > 0.001) && moved.iter().all(|(_, value)| *value < 1000.0));
    let person = evaluate(&session, None, &id, all()).unwrap();
    assert_eq!(found(&person), expected(&moved, [("generous", 1000.0), ("tight", 0.001)]));
    let host = session.begin("demo", "R").unwrap();
    assert_eq!(evaluate(&session, Some(&host), &id, all()).unwrap(), person);
    assert_eq!((&person["pack"]["name"], &person["pack"]["status"], &person["current"]), (&json!("My invented limits"), &json!("draft"), &json!(true)));
    assert_eq!(person["rows"][0]["kind"], "exceeding", "what exceeds comes first");
    assert!(person["summary"]["statements"][0].as_str().unwrap().starts_with("Governing ratio: "), "{person}");

    // Why: A page and a choice of rows are parts of the same evaluation.
    let exceeding = evaluate(&session, None, &id, json!({"limit":1,"show":["exceeding"]})).unwrap();
    let count = found(&person).iter().filter(|row| row.2 == "exceeding").count();
    assert_eq!((exceeding["total"].as_u64(), exceeding["rows"].as_array().unwrap().len()), (Some(count as u64), 1));
    let second = evaluate(&session, None, &id, json!({"offset":1,"limit":1})).unwrap();
    assert_eq!(second["rows"][0], person["rows"][1]);
    for wrong in [json!({"limit":0}), json!({"limit":501}), json!({"limit":1,"show":["passed"]}), json!({"limit":1,"other":1})] {
        assert!(evaluate(&session, None, &id, wrong).is_err());
    }
}

#[test]
fn a_changed_limit_changes_the_outcome_and_undo_gives_the_first_pack_back() {
    let list = catalogue();
    let session = open(&list);
    let id = solve(&session, 2);
    call(&session, None, "write_rule_pack", json!({"pack":1}), write(&pack().to_string())).unwrap();
    let first = evaluate(&session, None, &id, json!({"limit":100})).unwrap();
    let host = session.begin("demo", "R").unwrap();
    let edit = |who: Option<&Actor<'_>>, revision: u64, value: f64| {
        call(&session, who, "set_rule_limit", json!({"pack":revision}), limit("tight", value))
    };
    assert!(edit(None, 1, 5.0).is_err(), "an edit made against an earlier pack is refused");
    edit(Some(&host), 2, 1000.0).unwrap();
    let moved = movements(&session, &id);
    let changed = evaluate(&session, None, &id, json!({"limit":100})).unwrap();
    assert_eq!(found(&changed), expected(&moved, [("generous", 1000.0), ("tight", 1000.0)]));
    assert_ne!(changed["pack"]["sha256"], first["pack"]["sha256"]);
    assert_eq!(changed["pack"]["name"], first["pack"]["name"]);

    let marks = |session: &Open<'_>| call(session, None, "read_pack", json!({}), json!({})).unwrap()["document"]["limits"]["tight"].clone();
    assert_eq!((&marks(&session)["pending"], &marks(&session)["author"]), (&json!(true), &json!("assistant")));
    call(&session, None, "undo", json!({"model":2,"pack":3}), json!({})).unwrap();
    let back = evaluate(&session, None, &id, json!({"limit":100})).unwrap();
    assert_eq!((&back["pack"]["sha256"], &back["rows"]), (&first["pack"]["sha256"], &first["rows"]));
    edit(None, 4, 1000.0).unwrap();
    assert_eq!(marks(&session)["pending"], json!(false), "the person's own change needs no second look");
    assert!(call(&session, None, "set_rule_limit", json!({"pack":5}), limit("nowhere", 1.0)).unwrap_err().contains("nowhere"));
}

#[test]
fn a_changed_model_keeps_the_pack_and_its_old_solve_is_never_called_current() {
    let list = catalogue();
    let session = open(&list);
    let id = solve(&session, 2);
    call(&session, None, "write_rule_pack", json!({"pack":1}), write(&pack().to_string())).unwrap();
    let before = evaluate(&session, None, &id, json!({"limit":100})).unwrap();
    let change = change_force(9000.0);
    call(&session, None, "update_load", json!({"model":2}), change["arguments"].clone()).unwrap();
    let after = evaluate(&session, None, &id, json!({"limit":100})).unwrap();
    assert_eq!((&after["rows"], &after["model_state"]), (&before["rows"], &before["model_state"]));
    assert_eq!((&before["current"], &after["current"]), (&json!(true), &json!(false)));
    assert_eq!(after["pack"]["revision"], before["pack"]["revision"], "a model edit leaves the pack's revision");
    assert!(session.unsaved().contains_key(&Work::Pack));
    assert!(matches!(session.request_close(CloseKind::Window), CloseDecision::Ask { .. }));
}

#[test]
fn a_text_that_is_no_pack_changes_nothing() {
    let list = catalogue();
    let session = open(&list);
    for wrong in ["[]", "{", "{\"a\":1,\"a\":2}", "7"] {
        assert!(call(&session, None, "write_rule_pack", json!({"pack":1}), write(wrong)).is_err(), "{wrong}");
    }
    assert!(call(&session, None, "set_rule_limit", json!({"pack":1}), limit("tight", 1.0)).unwrap_err().contains("No rule pack is open"));
    assert!(!session.unsaved().contains_key(&Work::Pack));
    let read = call(&session, None, "read_pack", json!({}), json!({})).unwrap();
    assert_eq!((&read["revision"], &read["document"]["content"]), (&json!(1), &Value::Null));
}

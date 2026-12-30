//! The person and the assistant evaluate one working pack on a real solve. The expected
//! outcomes are worked out from the values the reader gives, never by the evaluator.
pub mod support;
use std::time::Duration;
use support::*;
use swbpipe_app::WorkingPack;

type Open<'a> = Session<'a, WorkingPack>;
type Actor<'a> = Assistant<'a, WorkingPack>;

#[path = "support/rule_pack.rs"]
mod rule_pack;
use rule_pack::{KIND, pack};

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

// Why: The language divides the shortest decimals and rounds once. By a power of ten, that moves the point.
fn expected(moved: &[(String, f64)], powers_of_ten: [(&str, i32); 2]) -> Vec<(String, String, String, f64)> {
    let judge = |(rule, power): (&str, i32)| {
        let limit: f64 = format!("1e{power}").parse().unwrap();
        moved.iter().map(move |(node, value)| {
            let kind = if *value <= limit { "within" } else { "exceeding" };
            (rule.to_string(), node.clone(), kind.to_string(), format!("{value}e{}", -power).parse().unwrap())
        }).collect::<Vec<_>>()
    };
    let mut rows: Vec<_> = powers_of_ten.into_iter().flat_map(judge).collect();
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
    call(&session, None, &operations().operation("write_rule_pack").unwrap().name, json!({"pack":1}), write(&written)).unwrap();
    assert_eq!(session.current().0, 2, "a pack edit leaves the model's revision");

    let moved = movements(&session, &id);
    assert!(moved.len() > 1 && moved.iter().any(|(_, value)| *value > 0.001) && moved.iter().all(|(_, value)| *value < 1000.0));
    let person = evaluate(&session, None, &id, all()).unwrap();
    assert_eq!(found(&person), expected(&moved, [("generous", 3), ("tight", -3)]));
    let host = session.begin("demo", "R").unwrap();
    assert_eq!(evaluate(&session, Some(&host), &id, all()).unwrap(), person);
    assert_eq!((&person["pack"]["name"], &person["pack"]["status"], &person["current"]), (&json!("My invented limits"), &json!("draft"), &json!(true)));
    assert_eq!(person["rows"][0]["kind"], "exceeding", "what exceeds comes first");
    assert!(person["summary"]["statements"][0].as_str().unwrap().starts_with("Governing ratio: "), "{person}");

    // Why: The words of the table go to both actors, and its numbers are those of the outcome.
    let keys: Vec<&str> = person["columns"].as_array().unwrap().iter().map(|column| column[0].as_str().unwrap()).collect();
    for row in person["rows"].as_array().unwrap() {
        let cell = |key: &str| row["cells"][keys.iter().position(|one| *one == key).unwrap()].as_str().unwrap().to_string();
        assert_eq!(cell("outcome").to_lowercase(), row["kind"].as_str().unwrap());
        let ratio = row["result"]["outcome"]["ratio"].as_f64().unwrap();
        assert!((cell("ratio").parse::<f64>().unwrap() - ratio).abs() <= ratio * 5.0e-6, "{row}");
        assert_eq!(cell("place"), row["places"][0]["entity_ref"].as_str().unwrap());
        assert_eq!(person["names"][cell("place")]["kind"], "node");
    }
    let save = json!({"solve":id,"revision":2,"evaluated_pack":person["pack"]["sha256"],"query":{}});
    assert_eq!(call(&session, None, "save_rule_outcomes", json!({}), save.clone()).unwrap_err(), "Save rule outcomes from the native window");
    assert!(call(&session, Some(&host), "save_rule_outcomes", json!({}), save).is_err(), "only the person chooses a file");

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

// Why: Both rules read the same displacement. Only the second needs the guide, load and lookup.
fn pack_with_adjusted_displacement() -> Value {
    let mut rules = pack();
    let intent = |dimension: &str, unit: &str| json!({"dimension":dimension,"unit_ref":unit});
    rules["required_inputs"] = json!([
        {"input_id":"moved","source_kind":"solver_result","quantity_intent":intent("length","mm"),
            "solver_result_ref":{"result_kind":"global_nodal_displacement_y","entity_ref":"tip",
                "location":"node","component":"nodal_displacement_y"}},
        {"input_id":"reaction","source_kind":"solver_result","quantity_intent":intent("force","N"),
            "solver_result_ref":{"result_kind":"support_reaction_component_v2","entity_ref":"guide",
                "location":"node","component":"Fz"}},
        {"input_id":"force","source_kind":"model_input","quantity_intent":intent("force","N"),
            "model_value_ref":{"record_ref":"pull","field":"force_z"}},
        {"input_id":"temperature","source_kind":"user_supplied_rule_value","quantity_intent":intent("temperature","degC"),
            "supplied_value":{"value":20.0,"unit_ref":"degC"}}
    ]);
    let variable = |id: &str| json!({"node":"variable_ref","variable_id":id});
    let factor = |id: &str, n: f64| json!({"node":"binary","operator":"divide","left":variable(id),
        "right":{"node":"literal","quantity":{"value":n,"unit_ref":"N","dimension":"force"}}});
    let lookup = json!({"node":"lookup","mode":"exact","argument":variable("temperature"),
        "table":{"table_id":"scale","rows":[{"argument":20.0,"result":2.0}],
            "argument_dimension":"temperature","argument_unit_ref":"degC",
            "result_dimension":"dimensionless","result_unit_ref":"1"}});
    let multiply = |left: Value, right: Value| json!({"node":"binary","operator":"multiply","left":left,"right":right});
    let adjusted = multiply(multiply(variable("moved"), multiply(factor("reaction", 400.), factor("force", -400.))), lookup);
    let inputs = ["moved", "reaction", "force", "temperature"].map(|id| json!({"ref_id":id,"ref_type":"required_input"}));
    rules["formula_declarations"].as_array_mut().unwrap().push(json!({
        "formula_id":"adjusted","input_refs":inputs,"declaration_payload":{"expression_ast":adjusted}
    }));
    rules["check_definitions"][1]["formula_ref"]["ref_id"] = json!("adjusted");
    rules["check_definitions"][1]["required_input_refs"] = json!(inputs);
    rules["value_slots"][1]["supplied_value"]["value"] = json!(0.8);
    rules
}

#[test]
fn both_callers_lose_only_the_outcome_that_needs_the_missing_value() {
    use open_pipe_stress_operation_applier::editor::{Action, RecordKinds};
    use swbpipe_model_records::binary64::engineering::Canonical;

    let list = catalogue();
    let support = operations().operation("create_support").unwrap();
    assert!(matches!(
        &support.effect,
        Action::Create { record: RecordKinds::Fixed(kind), .. } if kind == "support"
    ));
    let rules = pack_with_adjusted_displacement();
    // Why: The tip guide acts only on Z. The Y deflection remains F L³ / (3 E I) in all four solves.
    let inertia = std::f64::consts::PI * (0.2_f64.powi(4) - 0.18_f64.powi(4)) / 64.;
    let tip_mm = 1000. * 1000. * 2_f64.powi(3) / (3. * 200e9 * inertia);
    let check_number = |actual: &Value, expected: f64| {
        let n = actual.as_f64().unwrap();
        assert!((n - expected).abs() <= expected.abs() * 1e-10, "{n} expected {expected}");
    };
    for (force, guide) in [(Some(-400.), true), (None, true), (Some(0.), true), (Some(-400.), false)] {
        let session = Session::open(&list, properties(), WorkingPack::default(), Default::default(), jobs(), Bindings::default()).unwrap();
        let mut build = construction();
        let edits = build["arguments"]["changes"].as_array_mut().unwrap();
        let pull = edits.iter_mut().find(|edit| edit["arguments"]["target"] == "pull").unwrap();
        let values = pull["arguments"]["values"].as_object_mut().unwrap();
        match force {
            Some(z) => { values.insert("force_z".into(), q(z, "N")); }
            None => { values.remove("force_z").unwrap(); }
        }
        if guide {
            edits.push(step(&support.name, "guide", json!({"node":"tip","family":"guide","restraints":["UZ"]})));
        }
        session.window("apply_changes", &build.to_string()).unwrap();
        let job = solve(&session, 2);
        let get = |name: &str, args| call(&session, None, name, json!({}), args).unwrap();
        let state = session.current().1.state_id();
        let identity = json!({"solve":job,"revision":2,"state":state});
        let load = get("read_solved_record", json!({"solve":job,"revision":2,"record":"pull"}));
        assert_eq!(load["solve"], job);
        assert_eq!(load["revision"], 2);
        assert_eq!(load["state"], state);
        assert_eq!(load["record"]["id"], "pull");
        assert_eq!(load["record"]["fields"].get("force_z").is_some(), force.is_some());
        assert_eq!(load["record"].pointer("/fields/force_z/entered/value").cloned(), force.map(|n| q(n, "N")));

        let read = |kind: &str, entity: &str| {
            let page = get("read_result_page", json!({"solve":job,"revision":2,"query":{"offset":0,"limit":10,
                "filter":{"kinds":[kind],"entities":[entity],"case":"load_case:case"}}}));
            assert_eq!(page["identity"], identity);
            assert_eq!(page["current"], true);
            assert_eq!(page["total"], page["rows"].as_array().unwrap().len());
            page
        };
        let motion = read("global_nodal_displacement_y", "tip");
        assert_eq!(motion["total"], 1);
        let tip = &motion["rows"][0];
        assert_eq!(tip["row"]["unit"], "mm");
        check_number(&tip["row"]["value"], tip_mm);
        let reactions = read("support_reaction_component_v2", "guide");
        let reaction = reactions["rows"].as_array().unwrap().iter().find(|r| r["row"]["metadata"]["component"] == "Fz");
        assert_eq!(reaction.is_some(), guide);
        assert_eq!(session.current().1.get("guide").is_some(), guide);
        if guide {
            let solved = get("read_solved_record", json!({"solve":job,"revision":2,"record":"guide"}));
            assert_eq!(solved["solve"], job);
            assert_eq!(solved["revision"], 2);
            assert_eq!(solved["state"], state);
            let record = &solved["record"];
            assert_eq!(record["kind"], "support");
            assert_eq!(record["id"], "guide");
            assert_eq!(record["fields"]["node"]["entered"]["value"], "tip");
            assert_eq!(record["fields"]["family"]["entered"]["value"], "guide");
            assert_eq!(record["fields"]["restraints"]["entered"]["value"], json!(["UZ"]));
        }
        if let Some(entry) = reaction {
            assert_eq!(entry["row"]["unit"], "N");
            check_number(&entry["row"]["value"], -force.unwrap_or(0.));
        }
        let reading = |id: &str, entry: &Value| json!({"input_id":id,"ordinal":entry["ordinal"],"row_id":entry["row"]["id"],
            "read":{"value":entry["row"]["value"],"unit":entry["row"]["unit"]}});
        let mut needed = vec![reading("moved", tip)];
        if let Some(entry) = reaction {
            needed.push(reading("reaction", entry));
        }

        let host = session.begin("completeness", "R").unwrap();
        let check = |candidate: &Value, expected: Result<f64, (&str, &str)>| {
            let revision = get("read_pack", json!({}))["revision"].as_u64().unwrap();
            let text = candidate.to_string();
            call(&session, None, &operations().operation("write_rule_pack").unwrap().name, json!({"pack":revision}), write(&text)).unwrap();
            let draft = get("read_pack", json!({}));
            let sha = Canonical::parse(&text).unwrap().sha256();
            assert_eq!(Canonical::parse(&draft["document"]["content"].to_string()).unwrap().sha256(), sha);
            let page = evaluate(&session, None, &job, json!({"limit":2})).unwrap();
            assert_eq!(evaluate(&session, Some(&host), &job, json!({"limit":2})).unwrap(), page);
            assert_eq!(page["identity"], identity);
            assert_eq!(page["current"], true);
            assert_eq!(page["pack"]["sha256"], sha);
            assert_eq!(page["pack"]["revision"], revision + 1);
            assert_eq!(page["total"], 2);
            let row = |id: &str| page["rows"].as_array().unwrap().iter().find(|r| r["rule_id"] == id).unwrap();
            let independent = row("generous");
            let adjusted = row("tight");
            assert_eq!(independent["basis"], json!({"ref_type":"load_case","ref_id":"case"}));
            assert_eq!(adjusted["basis"], independent["basis"]);
            assert_eq!(independent["readings"], json!([needed[0]]));
            assert_eq!(independent["kind"], "within");
            check_number(&independent["result"]["outcome"]["value"]["value"], tip_mm);
            check_number(&independent["result"]["outcome"]["ratio"], tip_mm / 1000.);
            assert_eq!(adjusted["readings"], json!(needed));
            let exceeds = expected.is_ok_and(|n| n > 0.8);
            assert_eq!(page["summary"]["within"], 1 + usize::from(expected.is_ok() && !exceeds));
            assert_eq!(page["summary"]["exceeding"], usize::from(exceeds));
            assert_eq!(page["summary"]["governing"], expected.is_ok());
            assert_eq!(page["summary"]["without_an_outcome"], usize::from(expected.is_err()));
            match expected {
                Ok(n) => {
                    assert_eq!(adjusted["kind"], if exceeds { "exceeding" } else { "within" });
                    let outcome = &adjusted["result"]["outcome"];
                    assert_eq!(outcome["value"]["unit"], "mm");
                    assert_eq!(outcome["limit"], q(0.8, "mm"));
                    check_number(&outcome["value"]["value"], n);
                    check_number(&outcome["ratio"], n / 0.8);
                }
                Err((code, subject)) => {
                    assert_eq!(adjusted["kind"], "no_outcome", "{subject}");
                    assert!(adjusted["result"].get("outcome").is_none());
                    let reasons = adjusted["result"]["no_outcome"].as_array().unwrap();
                    assert_eq!(reasons.len(), 1);
                    assert_eq!(reasons[0]["code"], code);
                    assert_eq!(reasons[0]["subject"], subject);
                    assert_eq!(adjusted["cells"][1], "No ratio: no outcome");
                    assert!(adjusted["cells"][11].as_str().unwrap().contains(subject));
                }
            }
            assert_eq!(get("read_pack", json!({})), draft);
        };
        match (force, guide) {
            (None, _) => check(&rules, Err(("RULE_MODEL_VALUE_MISSING", "force"))),
            (_, false) => check(&rules, Err(("RULE_SOLVER_RESULT_ROW_MISSING", "reaction"))),
            (Some(0.), _) => check(&rules, Ok(0.)),
            _ => {
                check(&rules, Ok(2. * tip_mm));
                for (parent, field, code, subject) in [
                    ("/value_slots/1", "supplied_value", "RULE_LIMIT_MISSING", "tight"),
                    ("/check_definitions/1", "value_slot_refs", "RULE_LIMIT_MISSING", "value_slot_refs"),
                    ("/required_inputs/3", "supplied_value", "RuleInputMissing", "temperature"),
                    ("/formula_declarations/1/declaration_payload/expression_ast/right", "table", "DECODE_ERROR", "adjusted"),
                ] {
                    let mut missing = rules.clone();
                    missing.pointer_mut(parent).unwrap().as_object_mut().unwrap().remove(field).unwrap();
                    check(&missing, Err((code, subject)));
                }
                let mut empty = rules.clone();
                empty["formula_declarations"][1]["declaration_payload"]["expression_ast"]["right"]["table"]["rows"] = json!([]);
                check(&empty, Err(("TableMalformed", "scale (expression.right.table)")));
                check(&rules, Ok(2. * tip_mm));
            }
        }
    }
}

#[test]
fn a_changed_limit_changes_the_outcome_and_undo_gives_the_first_pack_back() {
    let list = catalogue();
    let session = open(&list);
    let id = solve(&session, 2);
    call(&session, None, &operations().operation("write_rule_pack").unwrap().name, json!({"pack":1}), write(&pack().to_string())).unwrap();
    let first = evaluate(&session, None, &id, json!({"limit":100})).unwrap();
    let host = session.begin("demo", "R").unwrap();
    let edit = |who: Option<&Actor<'_>>, revision: u64, value: f64| {
        call(&session, who, &operations().operation("set_rule_limit").unwrap().name, json!({"pack":revision}), limit("tight", value))
    };
    assert!(edit(None, 1, 5.0).is_err(), "an edit made against an earlier pack is refused");
    edit(Some(&host), 2, 1000.0).unwrap();
    let moved = movements(&session, &id);
    let changed = evaluate(&session, None, &id, json!({"limit":100})).unwrap();
    assert_eq!(found(&changed), expected(&moved, [("generous", 3), ("tight", 3)]));
    assert_ne!(changed["pack"]["sha256"], first["pack"]["sha256"]);
    assert_eq!(changed["pack"]["name"], first["pack"]["name"]);

    let marks = |session: &Open<'_>| call(session, None, "read_pack", json!({}), json!({})).unwrap()["document"]["limits"]["tight"].clone();
    assert_eq!((&marks(&session)["pending"], &marks(&session)["author"]), (&json!(true), &json!("assistant")));
    call(&session, None, "undo", json!({"model":2,"pack":3}), json!({})).unwrap();
    let back = evaluate(&session, None, &id, json!({"limit":100})).unwrap();
    assert_eq!((&back["pack"]["sha256"], &back["rows"]), (&first["pack"]["sha256"], &first["rows"]));
    edit(None, 4, 1000.0).unwrap();
    assert_eq!(marks(&session)["pending"], json!(false), "the person's own change needs no second look");
    assert!(call(&session, None, &operations().operation("set_rule_limit").unwrap().name, json!({"pack":5}), limit("nowhere", 1.0)).unwrap_err().contains("nowhere"));
}

#[test]
fn a_changed_model_keeps_the_pack_and_its_old_solve_is_never_called_current() {
    let list = catalogue();
    let session = open(&list);
    let id = solve(&session, 2);
    call(&session, None, &operations().operation("write_rule_pack").unwrap().name, json!({"pack":1}), write(&pack().to_string())).unwrap();
    let before = evaluate(&session, None, &id, json!({"limit":100})).unwrap();
    let change = change_force(9000.0);
    call(&session, None, &operations().operation("update_load").unwrap().name, json!({"model":2}), change["arguments"].clone()).unwrap();
    let after = evaluate(&session, None, &id, json!({"limit":100})).unwrap();
    assert_eq!((&after["rows"], &after["identity"]), (&before["rows"], &before["identity"]));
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
        assert!(call(&session, None, &operations().operation("write_rule_pack").unwrap().name, json!({"pack":1}), write(wrong)).is_err(), "{wrong}");
    }
    assert!(call(&session, None, &operations().operation("set_rule_limit").unwrap().name, json!({"pack":1}), limit("tight", 1.0)).unwrap_err().contains("No rule pack is open"));
    assert!(!session.unsaved().contains_key(&Work::Pack));
    let read = call(&session, None, "read_pack", json!({}), json!({})).unwrap();
    assert_eq!((&read["revision"], &read["document"]["content"]), (&json!(1), &Value::Null));
}

#[cfg(feature = "native-smoke")]
#[test]
fn the_csv_uses_the_same_rows_as_the_window_and_tool_and_never_replaces_a_file() {
    let list = catalogue();
    let session = open(&list);
    let id = solve(&session, 2);
    let mut rules = pack();
    rules["metadata"]["name"] = json!("Invented, \"limits\"");
    call(&session, None, &operations().operation("write_rule_pack").unwrap().name, json!({"pack":1}), write(&rules.to_string())).unwrap();
    let host = session.begin("demo", "R").unwrap();
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).unwrap();
    let path = std::env::temp_dir().join(format!("rule-outcomes-{nonce:x?}.csv"));
    let mut saved = Value::Null;
    for filter in [json!({}), json!({"show":["exceeding"]})] {
        let mut query = filter.clone();
        query["limit"] = json!(100);
        let shown = evaluate(&session, None, &id, query.clone()).unwrap();
        assert_eq!(evaluate(&session, Some(&host), &id, query).unwrap(), shown);
        let args = json!({"solve":id,"revision":2,"evaluated_pack":shown["pack"]["sha256"],"query":filter});
        saved = request(args, 2);
        let wire = saved.to_string();
        let save = || session.native_smoke_save_outcomes(&wire, &|| Ok(Some(path.clone())));
        assert_eq!(session.native_smoke_save_outcomes(&wire, &|| Ok(None)).unwrap(), Value::Null);
        assert!(!path.exists());
        let receipt = save().unwrap();
        let bytes = std::fs::read_to_string(&path).unwrap();
        let again = save();
        let kept = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(again.unwrap_err(), "Choose a new file name. The existing file is unchanged.");
        assert_eq!(kept, bytes);
        assert_eq!(receipt["byte_count"], bytes.len());
        assert_eq!(receipt["identity"], shown["identity"]);
        assert_eq!(receipt["pack"], shown["pack"]["sha256"]);
        assert_eq!(receipt["rows"], shown["total"]);
        assert!(bytes.starts_with("\u{feff}\"Rule pack\",\"Invented, \"\"limits\"\"\"\r\n"));
        let quote = |cells: Vec<&str>| cells.iter().map(|s| format!("\"{}\"", s.replace('"', "\"\""))).collect::<Vec<_>>().join(",");
        let mut expected = vec![quote(shown["columns"].as_array().unwrap().iter().map(|c| c[1].as_str().unwrap()).collect())];
        for row in shown["rows"].as_array().unwrap() {
            expected.push(quote(row["cells"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect()));
        }
        let lines: Vec<_> = bytes.trim_end().split("\r\n").collect();
        assert_eq!(lines[lines.len() - expected.len()..], expected);
    }
    call(&session, None, &operations().operation("set_rule_limit").unwrap().name, json!({"pack":2}), limit("tight", 3.)).unwrap();
    let stale = session.native_smoke_save_outcomes(&saved.to_string(), &|| panic!("stale export reached the chooser"));
    assert_eq!(stale.unwrap_err(), "The rule pack has changed. Look at its outcomes before saving.");
}

#[test]
fn request_undo_keeps_an_interleaved_limit_and_refuses_to_lose_a_confirmation() {
    let list = catalogue();
    let session = open(&list);
    let original = session.current().1;
    call(&session, None, &operations().operation("write_rule_pack").unwrap().name, json!({"pack":1}), write(&pack().to_string())).unwrap();
    let host = session.begin("demo", "R").unwrap();
    let read = || call(&session, None, "read_pack", json!({}), json!({})).unwrap();
    let history = || call(&session, None, "read_history", json!({}), json!({})).unwrap();
    let state = || (session.current().0, session.current().1.stored().to_owned(), read(), history(), session.unsaved());
    let force = change_force(900.)["arguments"].clone();
    let edit = call(&session, Some(&host), &operations().operation("update_load").unwrap().name, json!({"model":2}), force.clone()).unwrap();
    let changed = session.current().1;
    assert_ne!(changed.stored(), original.stored());
    call(&session, None, &operations().operation("set_rule_limit").unwrap().name, json!({"pack":2}), limit("generous", 20.)).unwrap();
    let personal = read();
    let before = state();
    assert!(call(&session, Some(&host), &operations().operation("update_load").unwrap().name, json!({"model":2,"pack":3}), force).is_err());
    assert!(call(&session, Some(&host), &operations().operation("set_rule_limit").unwrap().name, json!({"model":3,"pack":2}), limit("tight", 7.)).is_err());
    assert_eq!(state(), before);
    let slot = call(&session, Some(&host), &operations().operation("set_rule_limit").unwrap().name, json!({"pack":3}), limit("tight", 7.)).unwrap();
    assert_eq!(slot["changes"][0]["request"], "R");
    let mixed = read();
    let mark = &mixed["document"]["limits"]["tight"];
    assert_eq!(mark["pending"], true);
    assert_eq!(mark["author"], "assistant");
    assert_eq!(mark["origin"]["kind"], "entered_by_assistant");
    let travel = |name, model, pack, args| call(&session, None, name, json!({"model":model,"pack":pack}), args);
    let step = json!({"step":slot["step"]});
    travel("undo_change", 3, 4, step.clone()).unwrap();
    assert_eq!(read()["document"], personal["document"]);
    assert_eq!(session.current().1.stored(), changed.stored());
    travel("redo_change", 3, 5, step).unwrap();
    assert_eq!(read()["document"], mixed["document"]);
    let group = json!({"step":edit["step"]});
    travel("undo_request", 3, 6, group.clone()).unwrap();
    assert_eq!(read()["document"], personal["document"]);
    assert_eq!(session.current().1.stored(), original.stored());
    travel("redo", 4, 7, json!({})).unwrap();
    assert_eq!(read()["document"], mixed["document"]);
    assert_eq!(session.current().1.stored(), changed.stored());
    let confirm = json!({"target":"tight","values":{"confirm":true}});
    let before = state();
    assert_eq!(call(&session, Some(&host), &operations().operation("set_rule_limit").unwrap().name, json!({"pack":8}), confirm.clone()).unwrap_err(),
        "Only the person can confirm a rule pack change");
    assert_eq!(state(), before);
    call(&session, None, &operations().operation("set_rule_limit").unwrap().name, json!({"pack":8}), confirm).unwrap();
    let confirmed = read();
    let source = &confirmed["document"]["limits"]["tight"];
    assert_eq!(source["pending"], false);
    assert_eq!(source["confirmation"]["by"], "person");
    assert_eq!(source["origin"], mark["origin"]);
    assert_eq!(source["author"], mark["author"]);
    let before = state();
    assert!(travel("undo_request", 5, 9, group).unwrap_err().contains("depends on tight.confirm"));
    assert_eq!(state(), before);
    travel("undo", 5, 9, json!({})).unwrap();
    assert_eq!(read()["document"], mixed["document"]);
}

#[test]
fn a_slot_cannot_migrate_to_an_earlier_pack_and_its_name_can_be_rule_pack() {
    let list = catalogue();
    let session = Session::open(&list, properties(), WorkingPack::default(), Default::default(), jobs(), Bindings::default()).unwrap();
    let host = session.begin("demo", "R").unwrap();
    let draft = |name| write(&json!({"metadata":{"name":name},"value_slots":[{"slot_id":"rule_pack"},{"slot_id":"other"}]}).to_string());
    call(&session, None, &operations().operation("write_rule_pack").unwrap().name, json!({"pack":1}), draft("First")).unwrap();
    let second = call(&session, Some(&host), &operations().operation("write_rule_pack").unwrap().name, json!({"pack":2}), draft("Second")).unwrap();
    let read = || call(&session, None, "read_pack", json!({}), json!({})).unwrap();
    assert_eq!(read()["document"]["text"]["pending"], true);
    let slot = call(&session, None, &operations().operation("set_rule_limit").unwrap().name, json!({"pack":3}), limit("rule_pack", 80.)).unwrap();
    call(&session, None, &operations().operation("set_rule_limit").unwrap().name, json!({"pack":4}), limit("other", 70.)).unwrap();
    let before = read();
    let history = || call(&session, None, "read_history", json!({}), json!({})).unwrap();
    let state = || (session.current().0, session.current().1.stored().to_owned(), read(), history(), session.unsaved());
    let prior = state();
    let undo = |pack, step: &Value| call(&session, None, "undo_change", json!({"pack":pack}), json!({"step":step["step"]}));
    assert!(undo(5, &second).unwrap_err().contains("depends on rule_pack.limit"));
    assert_eq!(state(), prior);
    undo(5, &slot).unwrap();
    assert_eq!(read()["document"]["limits"]["other"], before["document"]["limits"]["other"]);
    assert!(read()["document"]["limits"].get("rule_pack").is_none());
    let confirm = json!({"target":"rule_pack","values":{"confirm":true}});
    assert!(call(&session, Some(&host), &operations().operation("write_rule_pack").unwrap().name, json!({"pack":6}), confirm.clone()).is_err());
    let confirmation = call(&session, None, &operations().operation("write_rule_pack").unwrap().name, json!({"pack":6}), confirm).unwrap();
    assert_eq!(read()["document"]["text"]["confirmation"]["by"], "person");
    assert_eq!(read()["document"]["text"]["origin"]["kind"], "entered_by_assistant");
    assert_eq!(session.current().0, 1);
    assert!(!session.unsaved().contains_key(&Work::Model));
    assert!(session.unsaved().contains_key(&Work::Pack));
    let CloseDecision::Ask { request_id, attempt, .. } = session.request_close(CloseKind::Window) else {
        panic!("The pack alone must guard the window");
    };
    assert_eq!(session.resolve_close(request_id, attempt, false), None);
    assert_eq!(read()["revision"], 7);
    let later = &operations().operation("set_rule_limit").unwrap().name;
    call(&session, None, later, json!({"pack":7}), limit("other", 60.)).unwrap();
    let confirmed = read()["document"].clone();
    undo(8, &confirmation).unwrap();
    let after = read();
    assert_eq!(after["document"]["text"]["pending"], true);
    assert_eq!(after["document"]["limits"], confirmed["limits"]);
    assert_eq!(after["document"]["content"], confirmed["content"]);
    call(&session, None, "redo", json!({"pack":9}), json!({})).unwrap();
    assert_eq!(read()["document"], confirmed);
}

#[test]
fn restoring_the_persons_original_pack_does_not_pin_an_assistants_load() {
    let list = catalogue();
    let session = open(&list);
    let host = session.begin("demo", "R").unwrap();
    let original = session.current().1;
    let contents = |value| json!({"metadata":{"name":"Mine"},"value_slots":[
        {"slot_id":"x","quantity_intent":{"dimension":"stress","unit_ref":"MPa"},
            "supplied_value":{"value":value,"unit_ref":"MPa"}}]});
    let text = write(&contents(100).to_string());
    let whole = &operations().operation("write_rule_pack").unwrap().name;
    let slot = &operations().operation("set_rule_limit").unwrap().name;
    let load = &operations().operation("update_load").unwrap().name;
    let read = || call(&session, None, "read_pack", json!({}), json!({})).unwrap();
    let history = || call(&session, None, "read_history", json!({}), json!({})).unwrap();
    call(&session, None, whole, json!({"pack":1}), text.clone()).unwrap();
    let unchanged = json!({"target":"x","values":{"limit":q(100., "MPa")}});
    assert_eq!(call(&session, Some(&host), slot, json!({"pack":2}), unchanged).unwrap_err(), "The limit x is unchanged");
    assert_eq!(read()["revision"], 2);
    let edit = call(&session, Some(&host), load, json!({"model":2}), change_force(900.)["arguments"].clone()).unwrap();
    let loaded = session.current().1;
    let limit = json!({"target":"x","values":{"limit":q(80.,"MPa")}});
    let changed = call(&session, Some(&host), slot, json!({"pack":2}), limit).unwrap();
    let pending = read();
    assert_eq!(pending["document"]["limits"]["x"]["pending"], true);

    // Why: Re-entering identical text cannot clear a mark, including in the middle of a batch.
    let revs = json!({"model":3,"pack":3});
    let before = history();
    let same = write(&contents(80).to_string());
    let batch = json!({"changes":[change_force(500.),{"id":"pack","operation":whole,"arguments":same}]});
    for (name, input) in [(whole.as_str(), same), ("check_changes", batch.clone()), ("apply_changes", batch)] {
        let error = call(&session, None, name, revs.clone(), input).unwrap_err();
        assert!(error.contains("The rule pack is unchanged"), "{error}");
        assert_eq!(read(), pending);
        assert_eq!(history(), before);
        assert_eq!(session.current().1.stored(), loaded.stored());
    }
    call(&session, None, whole, json!({"pack":3}), text).unwrap();
    let restored = read()["document"].clone();
    assert_eq!(restored["content"], contents(100));
    assert_eq!(restored["text"]["author"], "person");
    assert_eq!(restored["limits"], json!({}));
    let steps = history()["steps"].clone();
    let single = json!({"step":changed["step"]});
    call(&session, None, "undo_change", json!({"pack":4}), single.clone()).unwrap();
    assert_eq!(session.current().1.stored(), loaded.stored());
    assert_eq!(read()["document"], restored);
    call(&session, None, "redo_change", json!({"pack":5}), single).unwrap();
    assert_eq!(history()["steps"], steps);
    let group = json!({"step":edit["step"]});
    call(&session, None, "undo_request", json!({"model":3,"pack":6}), group).unwrap();
    assert_eq!(session.current().1.stored(), original.stored());
    assert_eq!(read()["document"], restored);
    call(&session, None, "redo", json!({"model":4,"pack":7}), json!({})).unwrap();
    assert_eq!(session.current().1.stored(), loaded.stored());
    assert_eq!(read()["document"], restored);
    assert_eq!(history()["steps"], steps);
}

#[test]
fn undoing_a_request_that_restated_units_leaves_a_later_weight_in_place() {
    let list = catalogue();
    let session = open(&list);
    let edits = operations();
    let write_pack = &edits.operation("write_rule_pack").unwrap().name;
    let place = &edits.operation("set_field").unwrap().name;
    let set_limit = &edits.operation("set_rule_limit").unwrap().name;
    let add_load = &edits.operation("create_primitive_load").unwrap().name;
    call(&session, None, write_pack, json!({"pack":1}), write(&pack().to_string())).unwrap();
    let read = || call(&session, None, "read_pack", json!({}), json!({})).unwrap();
    let original = read();
    let host = session.begin("editor", "R").unwrap();
    let units = json!({"target":"tip","record":"node","values":{"x":q(2., "m")}});
    let changed = call(&session, Some(&host), place, json!({"model":2}), units).unwrap();
    let edited = call(&session, Some(&host), set_limit, json!({"pack":2}), limit("tight", 7.)).unwrap();
    let weight = json!({"target":"weight","position":0,"case":"case","record":"distributed_load",
        "values":{"element":"pipe","axes":"local","is_weight":true,"z":q(-5., "N/m")}});
    call(&session, None, add_load, json!({"model":3}), weight).unwrap();
    let before = session.current().1;
    let draft = read();
    assert_eq!(before.get("tip").unwrap().quantity("x").unwrap().unit, "m");
    assert_eq!(draft["document"]["limits"]["tight"]["pending"], true);
    let group = json!({"step":changed["step"]});
    let undo = call(&session, None, "undo_request", json!({"model":4,"pack":3}), group).unwrap();
    assert_eq!(undo["movement"]["steps"], json!([changed["step"], edited["step"]]));
    let (revision, after) = session.current();
    assert_eq!(revision, 5);
    assert_eq!(read()["revision"], 4);
    assert_eq!(after.get("weight"), before.get("weight"));
    assert_eq!(after.get("tip").unwrap().quantity("x").unwrap().unit, "mm");
    assert_eq!(read()["document"], original["document"]);
    let redo = call(&session, None, "redo", json!({"model":5,"pack":4}), json!({})).unwrap();
    assert_eq!(redo["movement"]["steps"], undo["movement"]["steps"]);
    assert_eq!(redo["movement"]["author"], "person");
    let changes = redo["movement"]["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 2);
    for change in changes {
        assert_eq!(change["author"], "assistant");
        assert_eq!(change["request"], "R");
    }
    assert_eq!(session.current().1.stored(), before.stored());
    assert_eq!(read()["document"], draft["document"]);
}

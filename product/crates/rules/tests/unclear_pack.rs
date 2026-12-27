//! A pack or a model that could be read in more than one way never gives a number for it.

mod common;

use common::*;
use serde_json::{json, Value};
use swbpipe_rules::rule_check_runner::{evaluate_rule_pack, LibraryValue, RunInput, Standing};
use Standing::{Exceeding, Within};

fn refer(id: &str, kind: &str) -> Value {
    json!({"ref_id": id, "ref_type": kind})
}

fn fixed(id: &str, entity: &str) -> Value {
    result_input(id, json!({"result_kind": "invented_stress", "entity_ref": entity, "location": "i", "component": "total"}))
}

#[test]
fn what_a_pack_declares_twice_is_never_chosen_by_its_order() {
    let model = model(vec![case("case", "A", "x"), record("pipe", "P", &[]), record("pipe", "Q", &[])]);
    let results = held(&model, &[stress("A", "P", 40.0), stress("A", "Q", 80.0)]);
    let on = [On::Case("A")];
    let doubtful = Rule { reads: vec!["doubtful"], formula: read("doubtful"), ..stress_rule("doubtful", 50.0, &on) };
    let clear = Rule { reads: vec!["clear"], formula: read("clear"), ..stress_rule("clear", 50.0, &on) };
    let whole = pack("Invented", vec![fixed("doubtful", "P"), fixed("clear", "P")], &[doubtful, clear]);
    assert!(run(&whole, &model, &results).evaluations.iter().all(|one| outcome(one).standing == Within));

    let formula = |ast: Value| json!({"formula_id": "doubtful", "declaration_payload": {"expression_ast": ast}, "input_refs": [refer("doubtful", "required_input")]});
    let mut slot = mpa(10.0);
    slot["slot_id"] = json!("doubtful");
    let mut check = whole["check_definitions"][0].clone();
    check["value_slot_refs"] = json!([refer("clear", "value_slot")]);
    for (list, second, subject) in [
        ("required_inputs", fixed("doubtful", "Q"), "doubtful"),
        ("formula_declarations", formula(binary("add", read("doubtful"), read("doubtful"))), "doubtful"),
        ("value_slots", slot, "doubtful"),
        ("check_definitions", check, "doubtful"),
    ] {
        let mut last = whole.clone();
        last[list].as_array_mut().unwrap().push(second.clone());
        let mut first = whole.clone();
        first[list].as_array_mut().unwrap().insert(0, second);
        for pack in [last, first] {
            let run = run(&pack, &model, &results);
            for evaluation in &run.evaluations {
                if evaluation.rule_id.starts_with("doubtful") {
                    assert_eq!(reasons(evaluation), [("RULE_DECLARED_TWICE", subject)], "{list}");
                } else {
                    assert_eq!(outcome(evaluation).standing, Within, "{list}");
                }
            }
            let mut labels: Vec<String> = run.evaluations.iter().map(|one| one.label()).collect();
            labels.dedup();
            assert_eq!(labels.len(), run.evaluations.len(), "{labels:?}");
            assert!(!run.summary().governing);
        }
    }
}

#[test]
fn a_library_value_given_twice_is_not_read() {
    let model = model(vec![case("case", "A", "x")]);
    let input = json!({"input_id": "limit", "source_kind": "private_library_value", "quantity_intent": {"dimension": "stress", "unit_ref": "MPa"}});
    let rule = Rule { formula: read("limit"), reads: vec!["limit"], ..stress_rule("rule", 50.0, &[On::Case("A")]) };
    let pack = pack("Invented", vec![input], &[rule]);
    let value = |value| LibraryValue { input_id: "limit".into(), value, unit: "MPa".into() };
    let results = held(&model, &[]);
    assert_eq!(outcome(&run_with(&pack, &model, &results, &[value(40.0)]).evaluations[0]).standing, Within);
    for given in [[value(40.0), value(80.0)], [value(80.0), value(40.0)]] {
        assert_eq!(reasons(&run_with(&pack, &model, &results, &given).evaluations[0]), [("RULE_DECLARED_TWICE", "limit")]);
    }
}

#[test]
fn a_reference_that_names_nothing_is_said_and_never_passed_over() {
    let model = model(vec![case("case", "A", "x")]);
    let results = held(&model, &[stress("A", "pipe", 40.0)]);
    let whole = pack("Invented", vec![of_every_pipe()], &[stress_rule("rule", 50.0, &[On::Case("A")])]);
    let refused = |change: &dyn Fn(&mut Value)| {
        let mut pack = whole.clone();
        change(&mut pack);
        let run = run(&pack, &model, &results);
        let reasons = run.evaluations.iter().flat_map(|one| one.result.as_ref().unwrap_err().clone());
        reasons.map(|reason| (reason.code, reason.subject)).collect::<Vec<_>>()
    };
    let nothing = |subject: &str| vec![("INVALID_REFERENCE".to_string(), subject.to_string())];
    // Why: An expression whose own id is empty must not stand in for one the rule does not name.
    let unnamed = |pack: &mut Value| {
        pack["formula_declarations"][0]["formula_id"] = json!("");
        pack["check_definitions"][0].as_object_mut().unwrap().remove("formula_ref");
    };
    assert_eq!(refused(&unnamed), nothing("formula_ref"));
    let foreign = |pack: &mut Value| pack["check_definitions"][0]["formula_ref"]["ref_type"] = json!("external_record");
    assert_eq!(refused(&foreign), nothing("formula_ref"));
    let good = |kind: &str| refer(if kind == "value_slot" { "rule" } else { "stress" }, kind);
    for spoil in [
        |good: Value| json!([good, {}]),
        |good: Value| json!([good, {"ref_id": 4, "ref_type": good["ref_type"]}]),
        |good: Value| json!([{"ref_id": good["ref_id"], "ref_type": "external_record"}]),
        |good: Value| json!([{"ref_id": good["ref_id"]}]),
        |good: Value| good,
    ] {
        let unusable = spoil(good("required_input"));
        let changed = |pack: &mut Value| pack["check_definitions"][0]["required_input_refs"] = unusable.clone();
        assert_eq!(refused(&changed), nothing("required_input_refs"), "{unusable}");
        let changed = |pack: &mut Value| pack["formula_declarations"][0]["input_refs"] = unusable.clone();
        assert_eq!(refused(&changed), nothing("input_refs"), "{unusable}");
        let unusable = spoil(good("value_slot"));
        let changed = |pack: &mut Value| pack["check_definitions"][0]["value_slot_refs"] = unusable.clone();
        assert_eq!(refused(&changed), nothing("value_slot_refs"), "{unusable}");
    }
    let changed = |pack: &mut Value| { pack["check_definitions"][0].as_object_mut().unwrap().remove("check_id"); };
    assert_eq!(refused(&changed), nothing("check_id"));
}

#[test]
fn a_pack_without_a_name_or_a_list_of_rules_has_no_outcomes() {
    let model = model(vec![case("case", "A", "x")]);
    let results = held(&model, &[stress("A", "pipe", 40.0)]);
    let whole = pack("Invented", vec![of_every_pipe()], &[stress_rule("rule", 50.0, &[On::Case("A")])]);
    let refused = |change: &dyn Fn(&mut Value)| {
        let mut pack = whole.clone();
        change(&mut pack);
        evaluate_rule_pack(RunInput { pack: &pack, model: &model, results: &results, library_values: &[] }).unwrap_err()
    };
    for metadata in [json!({"rule_pack_id": "invented"}), json!({"name": " "}), json!(null)] {
        assert_eq!(refused(&|pack| pack["metadata"] = metadata.clone()), "The rule pack has no name");
    }
    for checks in [json!({"rule": {}}), json!([]), json!(null)] {
        let said = refused(&|pack| pack["check_definitions"] = checks.clone());
        assert_eq!(said, "The rule pack 'Invented' has no list of rules");
    }
}

#[test]
fn a_model_record_is_followed_only_through_a_field_that_refers_to_one() {
    let model = model(vec![
        case("case", "A", "S"),
        record("section", "S", &[("wall_thickness", size(2.0, "mm"))]),
        record("pipe", "P", &[("section", word("S")), ("name", word("S"))]),
    ]);
    let results = held(&model, &[stress("A", "P", 40.0)]);
    let thin = |id, reference| {
        let limit = Some(number(3.0, "mm", "length"));
        (model_input(id, "length", reference), Rule { formula: read(id), reads: vec![id], limit, ..stress_rule(id, 0.0, &[On::Case("A")]) })
    };
    let all = [
        thin("section", json!({"record_ref": "P", "field": "section.wall_thickness"})),
        thin("category", json!({"record_at": "case", "field": "category.wall_thickness"})),
        thin("name", json!({"record_ref": "P", "field": "name.wall_thickness"})),
    ];
    let run = run(&pack("Invented", all.iter().map(|one| one.0.clone()).collect(), &all.map(|one| one.1)), &model, &results);
    assert_eq!(outcome(&run.evaluations[0]).value.as_ref().unwrap().value, 2.0);
    assert_eq!(reasons(&run.evaluations[1]), [("RULE_MODEL_VALUE_MISSING", "category")]);
    assert_eq!(reasons(&run.evaluations[2]), [("RULE_MODEL_VALUE_MISSING", "name")]);
}

#[test]
fn a_rule_that_names_one_place_reads_the_model_there() {
    let model = model(vec![
        case("case", "A", "x"),
        record("section", "S", &[("wall_thickness", size(2.0, "mm"))]),
        record("pipe", "P", &[("section", word("S"))]),
    ]);
    let wall = model_input("wall", "length", json!({"record_at": "place", "field": "section.wall_thickness"}));
    let scaled = binary("multiply", read("stress"), binary("divide", literal(4.0, "mm", "length"), read("wall")));
    let rule = Rule { formula: scaled, reads: vec!["stress", "wall"], ..stress_rule("fixed", 50.0, &[On::Case("A")]) };
    let pack = pack("Invented", vec![fixed("stress", "P"), wall], &[rule]);
    let found = run(&pack, &model, &held(&model, &[stress("A", "P", 40.0)]));
    assert_eq!(standings(&found), [("fixed, Case A, P at i".to_string(), Some(Exceeding))]);
    assert_eq!((outcome(&found.evaluations[0]).value.as_ref().unwrap().value, outcome(&found.evaluations[0]).ratio.number()), (80.0, Some(1.6)));
    let missing = run(&pack, &model, &held(&model, &[]));
    assert_eq!(missing.summary().statements()[0], "Without an outcome, 1: fixed, Case A, P at i (RULE_SOLVER_RESULT_ROW_MISSING)");
}

#[test]
fn an_expression_past_the_depth_limit_is_refused_before_it_is_read() {
    let model = model(vec![case("case", "A", "x")]);
    let deep = |parts: usize| {
        let (open, close) = (r#"{"node": "unary", "operator": "abs", "operand": "#.repeat(parts - 1), "}".repeat(parts - 1));
        serde_json::from_str(&format!("{open}{}{close}", literal(3.0, "MPa", "stress"))).unwrap()
    };
    // Why: A JSON document nests at most 127 deep, and the pack around the expression takes some of that.
    for (parts, refused) in [(64, false), (65, true), (120, true)] {
        let rule = Rule { formula: deep(parts), reads: Vec::new(), ..stress_rule("deep", 5.0, &[On::Case("A")]) };
        let run = run(&pack("Invented", Vec::new(), &[rule]), &model, &held(&model, &[]));
        if refused {
            assert_eq!(reasons(&run.evaluations[0]), [("ExpressionTooLarge", "deep")], "{parts}");
        } else {
            assert_eq!(outcome(&run.evaluations[0]).standing, Within, "{parts}");
        }
    }
}

#[test]
fn cases_and_rules_of_one_name_are_told_apart() {
    let named = |id| record("case", id, &[("name", word("same")), ("category", word("x"))]);
    let model = model(vec![named("A"), named("B"), case("case", "C", "x")]);
    let all = [stress("A", "pipe", 40.0), stress("B", "pipe", 40.0), stress("C", "pipe", 40.0)];
    let mut pack = pack("Invented", vec![of_every_pipe()], &[stress_rule("one", 50.0, &[On::Category("x")]), stress_rule("two", 50.0, &[On::Case("C")])]);
    let first = |gone: usize| {
        let found: Vec<Found> = all.iter().enumerate().filter(|(index, _)| *index != gone).map(|(_, one)| one.clone()).collect();
        run(&pack, &model, &held(&model, &found)).summary().statements().into_iter().find(|line| line.starts_with("Without")).unwrap()
    };
    assert_eq!(first(0), "Without an outcome, 1: one, same (id \"A\"), pipe at i (RULE_SOLVER_RESULT_ROW_MISSING)");
    assert_eq!(first(1), "Without an outcome, 1: one, same (id \"B\"), pipe at i (RULE_SOLVER_RESULT_ROW_MISSING)");
    for index in 0..2 {
        pack["check_definitions"][index]["name"] = json!("Limit");
    }
    let labels: Vec<String> = run(&pack, &model, &held(&model, &all)).evaluations.iter().map(|one| one.label()).collect();
    assert_eq!(labels, [
        "Limit (id \"one\"), same (id \"A\"), pipe at i",
        "Limit (id \"one\"), same (id \"B\"), pipe at i",
        "Limit (id \"one\"), Case C, pipe at i",
        "Limit (id \"two\"), Case C, pipe at i",
    ]);
}

#[test]
fn every_evaluation_with_the_greatest_ratio_is_named() {
    let model = model(vec![case("case", "A", "x")]);
    let bit = |parts: f64| binary("add", literal(50.0, "MPa", "stress"), literal(parts * 1e-16, "MPa", "stress"));
    let rule = |id, parts| Rule { formula: bit(parts), reads: Vec::new(), ..stress_rule(id, 100.0, &[On::Case("A")]) };
    let run = run(&pack("Invented", Vec::new(), &[rule("smaller", 1.0), rule("larger", 2.0)]), &model, &held(&model, &[]));
    assert_eq!(run.summary().statements()[0], "Governing ratio: 0.5 (within), smaller, Case A; larger, Case A");
}

#[test]
fn a_result_on_the_section_a_component_is_compared_with_is_not_the_components() {
    let model = model(vec![case("case", "A", "x")]);
    let held = held_rows(&model, &[stress("A", "pipe", 40.0)], json!([]), |row| {
        let body = json!({"component_ref": "pipe", "stiffness_scale": 0.5, "section_role": "reference_pipe_section"});
        row.component_body = Some(serde_json::from_value(body).unwrap());
    });
    let run = run(&pack("Invented", vec![of_every_pipe()], &[stress_rule("rule", 50.0, &[On::Case("A")])]), &model, &held);
    assert_eq!(reasons(&run.evaluations[0]), [(swbpipe_results::component_body::BODY_REFERENCE_SECTION, "stress")]);
}

#[test]
fn a_name_that_spells_another_label_is_told_apart_too() {
    let named = |id, name| record("case", id, &[("name", word(name)), ("category", word("x"))]);
    let model = model(vec![named("A", "same"), named("B", "same"), named("C", "same (id \"A\")"), named("D", "same (A)")]);
    let all = ["A", "B", "C", "D"].map(|id| stress(id, "pipe", 40.0));
    let pack = pack("Invented", vec![of_every_pipe()], &[stress_rule("rule", 50.0, &[On::Category("x")])]);
    let give = |code: &str, case: &str| json!({"id": code, "code": code, "severity": "warning", "message": "Invented.", "affected_refs": [case]});
    let run = run(&pack, &model, &held_with(&model, &all, json!([give("WA", "A"), give("WC", "C"), give("WD", "D")])));
    let warned = run.summary().solved_with_a_warning;
    assert_eq!(warned.values().map(|codes| codes.iter().cloned().collect::<Vec<_>>()).collect::<Vec<_>>(), [["WD"], ["WA"], ["WC"]]);
    let labels: std::collections::BTreeSet<String> = run.evaluations.iter().map(|one| one.label()).collect();
    assert_eq!(labels.len(), 4, "{labels:?}");
}

#[test]
fn a_rule_of_no_id_of_its_own_never_takes_another_rules_place() {
    let model = model(vec![case("case", "A", "x")]);
    let results = held(&model, &[stress("A", "pipe", 50.0)]);
    let rule = |id| stress_rule(id, 100.0, &[On::Case("A")]);
    for ids in [["x", "x", "x rule 1"], ["x rule 1", "x", "x"], ["", "rule 1", "rule 1 rule 1"], ["rule 3", "rule 3 rule 3", ""]] {
        let mut whole = pack("Invented", vec![of_every_pipe()], &["one", "two", "three"].map(rule));
        for (index, name) in ["First", "Second", "Third"].into_iter().enumerate() {
            whole["check_definitions"][index]["check_id"] = json!(ids[index]);
            whole["check_definitions"][index]["name"] = json!(name);
        }
        let run = run(&whole, &model, &results);
        let labels: Vec<String> = run.evaluations.iter().map(|one| one.label()).collect();
        assert_eq!(labels, ["First", "Second", "Third"].map(|name| format!("{name}, Case A, pipe at i")), "{ids:?}");
        let broken = |id: &str| id.is_empty() || ids.iter().filter(|other| **other == id).count() > 1;
        let summary = run.summary();
        let named: Vec<String> = summary.not_evaluated.iter().flat_map(|group| group.names().collect::<Vec<_>>()).collect();
        let expected: Vec<&String> = labels.iter().zip(ids).filter(|(_, id)| broken(id)).map(|(label, _)| label).collect();
        assert_eq!(named.iter().collect::<Vec<_>>(), expected, "{ids:?}");
        assert!(summary.not_evaluated.iter().all(|group| group.of == 1));
    }
}

#[test]
fn a_combination_the_model_lacks_has_no_warnings_of_a_case_with_its_id() {
    let model = model(vec![case("case", "A", "x")]);
    let warned = json!([{"id": "W", "code": "W", "severity": "warning", "message": "Invented.", "affected_refs": ["A"]}]);
    let results = held_with(&model, &[stress("A", "pipe", 50.0)], warned);
    let evaluated = |on| run(&pack("Invented", vec![of_every_pipe()], &[stress_rule("rule", 100.0, &[on])]), &model, &results);
    assert_eq!(evaluated(On::Case("A")).evaluations[0].warnings.len(), 1);
    let missing = evaluated(On::Combination("A"));
    assert_eq!(reasons(&missing.evaluations[0]), [("RULE_REQUIRED_LOAD_CASE_MISSING", "A")]);
    assert!(missing.evaluations[0].warnings.is_empty() && missing.summary().solved_with_a_warning.is_empty());
}

// Why: Read together, one input would take the value of the other's place.
#[test]
fn inputs_that_read_different_places_are_never_read_as_one() {
    let model = model(vec![case("case", "A", "x"), record("bend", "B", &[])]);
    let at = |location, value| Found { location, ..stress("A", "pipe", value) };
    let results = held(&model, &[at("i", 10.0), at("j", 30.0)]);
    let every = |id: &str, kind: &str, locations: Value| result_input(id, json!({
        "result_kind": "invented_stress", "record_kind": kind, "locations": locations, "component": "total"
    }));
    let sum = Rule { formula: binary("add", read("left"), read("right")), reads: vec!["left", "right"], ..stress_rule("sum", 50.0, &[On::Case("A")]) };
    let run = |right: Value| {
        let pack = pack("Invented", vec![every("left", "pipe", json!(["i", "j"])), right], &[sum.clone()]);
        run(&pack, &model, &results)
    };
    for right in [
        every("right", "pipe", json!(["j"])),
        every("right", "pipe", json!(["i", "typo"])),
        every("right", "bend", json!(["i", "j"])),
        every("right", "elbow", json!(["i", "j"])),
    ] {
        let run = run(right.clone());
        assert_eq!(run.evaluations.len(), 1, "{right}");
        assert_eq!(reasons(&run.evaluations[0]), [("RULE_PLACES_DIFFER", "right")], "{right}");
        assert!(run.summary().greatest.is_none());
    }
    let same = run(every("right", "pipe", json!(["j", "i"])));
    let values: Vec<f64> = same.evaluations.iter().map(|one| outcome(one).value.as_ref().unwrap().value).collect();
    assert_eq!(values, [20.0, 60.0]);
}

#[test]
fn a_place_of_its_own_is_named_beside_every_place_a_rule_reads() {
    let wall = |id| record("section", id, &[("wall_thickness", size(2.0, "mm"))]);
    let model = model(vec![case("case", "A", "x"), wall("S1"), wall("S2"), record("pipe", "Q", &[])]);
    let found = [stress("A", "S1", 10.0), stress("A", "S2", 20.0), stress("A", "Q", 30.0)];
    let thickness = model_input("wall", "length", json!({"record_at": "place", "field": "wall_thickness"}));
    let sum = Rule { formula: binary("add", read("stress"), read("own")), reads: vec!["stress", "own"], ..stress_rule("sum", 100.0, &[On::Case("A")]) };
    let scaled = binary("divide", binary("multiply", binary("add", read("stress"), read("own")), read("wall")), literal(1.0, "mm", "length"));
    let walled = Rule { formula: scaled, reads: vec!["stress", "own", "wall"], ..stress_rule("walled", 100.0, &[On::Case("A")]) };
    let pack = pack("Invented", vec![of_every("section", &["i"]), fixed("own", "Q"), thickness], &[sum, walled]);
    let whole = run(&pack, &model, &held(&model, &found));
    let labels: Vec<String> = whole.evaluations.iter().map(|one| one.label()).collect();
    assert_eq!(labels[..2], ["sum, Case A, S1 at i and Q at i", "sum, Case A, S2 at i and Q at i"]);
    assert_eq!(outcome(&whole.evaluations[1]).value.as_ref().unwrap().value, 50.0);
    // Why: Two records are read here, and the rule does not say which one's wall it means.
    for evaluation in &whole.evaluations[2..] {
        assert_eq!(reasons(evaluation), [("RULE_MODEL_VALUE_MISSING", "wall")]);
    }
    // Why: The model has no bend, and the value at Q must not stand in for one.
    let mut none = pack.clone();
    none["required_inputs"][0]["solver_result_ref"]["record_kind"] = json!("bend");
    let none = run(&none, &model, &held(&model, &found));
    assert_eq!(none.evaluations[0].label(), "sum, Case A, Q at i");
    assert_eq!(reasons(&none.evaluations[0]), [("RULE_PLACE_MISSING", "stress")]);

    let missing = run(&pack, &model, &held(&model, &found[..2])).summary().statements();
    assert!(missing[0].contains("sum, Case A, at 2 of 2 places: S1 at i and Q at i, S2 at i and Q at i (RULE_SOLVER_RESULT_ROW_MISSING)"), "{missing:?}");
}

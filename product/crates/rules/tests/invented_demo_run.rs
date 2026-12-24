//! The invented example pack, evaluated once it holds numbers and names its relation.

mod common;

use std::{fs, path::PathBuf};

use common::*;
use serde_json::{json, Value};
use swbpipe_rules::rule_check_runner::Standing::{Exceeding, Within};

fn example() -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../examples/rule_packs/invented_demo.yaml");
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

// Why: The example leaves its numbers and its relation to the person, and its unit is invented.
fn filled(mut pack: Value) -> Value {
    for input in pack["required_inputs"].as_array_mut().unwrap() {
        input["quantity_intent"]["unit_ref"] = json!("MPa");
    }
    pack["required_inputs"][0]["solver_result_ref"]["location"] = json!("i");
    pack["required_inputs"][0]["solver_result_ref"]["component"] = json!("total");
    pack["required_inputs"][1]["supplied_value"] = json!({"value": 100.0, "unit_ref": "MPa"});
    pack["value_slots"][0]["supplied_value"] = json!({"value": 1.0, "unit_ref": "ratio"});
    pack["check_definitions"][0]["acceptability_relation"] = json!("less_than_or_equal");
    pack
}

#[test]
fn the_example_pack_gives_the_outcome_of_its_invented_ratio() {
    let model = model(vec![case("case", "load:L-100", "x"), case("case", "load:L-200", "x")]);
    let demo = |case, value| Found { kind: "invented_demo_quantity", ..stress(case, "pipe:P-100", value) };
    let results = held(&model, &[demo("load:L-100", 50.0), demo("load:L-200", 150.0)]);
    let run = run(&filled(example()), &model, &results);
    let read = |index: usize| {
        let outcome = outcome(&run.evaluations[index]);
        (outcome.standing, outcome.value.as_ref().unwrap().value, outcome.ratio.number())
    };
    // Why: 50 and 150 over 100 are 0.5 and 1.5, against a limit of 1.
    assert_eq!([read(0), read(1)], [(Within, 0.5, Some(0.5)), (Exceeding, 1.5, Some(1.5))]);
    assert_eq!(run.rule_pack, "Invented Demonstration Rule Pack");
}

#[test]
fn the_example_pack_as_it_stands_has_no_outcome_and_says_what_is_missing() {
    let model = model(vec![case("case", "load:L-100", "x"), case("case", "load:L-200", "x")]);
    let run = run(&example(), &model, &held(&model, &[]));
    assert_eq!(run.evaluations.len(), 2);
    for evaluation in &run.evaluations {
        assert_eq!(reasons(evaluation), [
            ("RULE_SOLVER_RESULT_ROW_MISSING", "demo_actual_quantity"),
            ("RuleInputMissing", "demo_limit_quantity"),
        ]);
    }
}

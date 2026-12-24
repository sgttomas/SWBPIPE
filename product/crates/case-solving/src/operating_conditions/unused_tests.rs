use super::*;
use serde_json::{json, Value};

fn model(conditions: Value, cases: Value) -> PreviewModel {
    let mut document: Value = serde_json::from_str(include_str!("../../../../../fixtures/product_preview/invented_demo_model.json")).unwrap();
    document.as_object_mut().unwrap().remove("combinations");
    let template = document["pipe_segments"][0].clone();
    let pipes = ["P1", "P2"].map(|id| {
        let mut pipe = template.clone();
        pipe["id"] = json!(id);
        pipe["condition_set_ref"] = json!("set");
        pipe
    });
    document["pipe_segments"] = json!(pipes);
    document["condition_sets"] = json!([{"id": "set", "provenance": "test", "conditions": conditions}]);
    document["load_cases"] = cases;
    serde_json::from_value(document).unwrap()
}

fn case(id: &str, using: Value, pressures: &[(&str, f64, &str)]) -> Value {
    let regions = pressures.iter().enumerate().map(|(i, (pipe, value, unit))| {
        json!({"id": format!("R{i}"), "member_pipe_ids": [pipe], "pressure_basis": "gauge", "pressure": {"value": value, "unit": unit}})
    });
    let mut case = json!({"id": id, "primitive_loads": [], "pressure_regions": regions.collect::<Vec<_>>()});
    if !using.is_null() {
        case["condition_use"] = using;
    }
    case
}

fn hot(pressure: f64) -> Value {
    json!([{"key": "HOT", "temperature": {"value": 80.0, "unit": "degC"}, "pressure": {"value": pressure, "unit": "MPa"}}])
}

fn stated(model: &PreviewModel) -> Vec<(String, Vec<String>)> {
    warnings(model).into_iter().map(|d| {
        assert_eq!((d.code.as_str(), d.severity.as_str()), (OPERATING_CONDITION_VALUES_NOT_USED, "warning"));
        (d.message, d.affected_refs)
    }).collect()
}

const END: &str = " If the case already has an equal entry, do not add another.";

#[test]
fn a_pressure_that_did_not_act_names_its_condition_and_case() {
    let takes = json!({"temperature": "HOT"});
    let found = stated(&model(hot(1.5), json!([case("C1", takes.clone(), &[]), case("C2", Value::Null, &[("P1", 1.5, "MPa"), ("P2", 1.5, "MPa")])])));
    assert_eq!(found, [(
        format!("Operating condition `HOT` holds values that are not in these results. Its temperature is used in load case `C1`. Its pressure does not act in load case `C1` (2 of 2 pipes). A load case takes such a value from an entry of its own: a pressure region with the same pressure.{END}"),
        vec!["HOT".to_string(), "C1".to_string()],
    )]);
    // Why: One pipe without the pressure, or another pressure in the region, leaves the entered number out.
    for pressures in [&[("P1", 1.5, "MPa")][..], &[("P1", 1.5, "MPa"), ("P2", 1.6, "MPa")]] {
        let (message, _) = stated(&model(hot(1.5), json!([case("C1", takes.clone(), pressures)]))).remove(0);
        assert!(message.contains("Its pressure does not act in load case `C1` (pipe `P2`)."), "{message}");
    }
}

#[test]
fn values_that_acted_are_not_named() {
    let takes = json!({"temperature": "HOT"});
    // Why: The region may state the same pressure in another unit, and rounding must not separate the two.
    for pressures in [[("P1", 1.5, "MPa"), ("P2", 1.5, "MPa")], [("P1", 15.0, "bar"), ("P2", 1.5e6, "Pa")], [("P1", 1500.0, "kPa"), ("P2", 1500.000000001, "kPa")]] {
        assert_eq!(stated(&model(hot(1.5), json!([case("C1", takes.clone(), &pressures)]))), []);
    }
    let apart = [("P1", 1500.0, "kPa"), ("P2", 1500.00000001, "kPa")];
    assert_eq!(stated(&model(hot(1.5), json!([case("C1", takes.clone(), &apart)]))).len(), 1);
    // Why: A pressure of zero is what a case without a region already has.
    assert_eq!(stated(&model(hot(0.0), json!([case("C1", takes, &[])]))), []);
    assert_eq!(stated(&model(json!([]), json!([case("C1", Value::Null, &[])]))), []);
}

#[test]
fn a_joint_in_the_place_of_a_pipe_takes_the_pressure_of_its_region() {
    let mut one = model(hot(1.5), json!([case("C1", json!({"temperature": "HOT"}), &[("P1", 1.5, "MPa")])]));
    assert_eq!(stated(&one).len(), 1);
    let joint = json!({"id": "J", "kind": "expansion_joint", "node": "N", "objective_connector": {"topology": {"type": "replaces_span", "span_ref": "P2"}}});
    one.components = vec![serde_json::from_value(joint).unwrap()];
    assert_eq!(stated(&one).len(), 1, "the region does not list the joint");
    one.load_cases[0].pressure_regions.as_mut().unwrap()[0].member_connector_ids = Some(vec!["J".to_string()]);
    assert_eq!(stated(&one), []);
    one.load_cases[0].pressure_regions.as_mut().unwrap()[0].pressure.as_mut().unwrap().value = 1.6;
    assert_eq!(stated(&one).len(), 1);
}

#[test]
fn a_condition_that_no_case_takes_names_each_value() {
    let held = json!([{"key": "COLD", "temperature": {"value": 5.0, "unit": "degC"}, "pressure": {"value": 2.0, "unit": "MPa"},
        "contents_density": {"value": 1000.0, "unit": "kg/m^3"}}]);
    let found = stated(&model(held, json!([case("C1", Value::Null, &[])])));
    assert_eq!(found, [(
        format!("Operating condition `COLD` holds values that are not in these results. Its temperature (on 2 pipes) acts in no load case. Its contents density (on 2 pipes) acts in no load case. No load case applies its pressure on all 2 pipes that hold it. A load case takes such a value from an entry of its own: a temperature load with the change from the installation temperature, a distributed load with the weight of the contents, a pressure region with the same pressure.{END}"),
        vec!["COLD".to_string()],
    )]);
}

#[test]
fn a_case_that_uses_one_value_is_named_when_another_did_not_act() {
    let mut held = hot(1.5);
    held[0]["contents_density"] = json!({"value": 1000.0, "unit": "kg/m^3"});
    let (message, refs) = stated(&model(held, json!([case("C1", json!({"temperature": "HOT"}), &[("P1", 1.5, "MPa"), ("P2", 1.5, "MPa")])]))).remove(0);
    assert!(message.contains("Its temperature is used in load case `C1`. Its contents density (on 2 pipes) acts in no load case."), "{message}");
    assert!(!message.contains("pressure"), "{message}");
    assert_eq!(refs, ["HOT", "C1"]);
}

#[test]
fn names_that_differ_only_in_punctuation_keep_their_own_identity() {
    let held = json!([{"key": "a:b", "pressure": {"value": 1.0, "unit": "MPa"}}, {"key": "a-b", "pressure": {"value": 1.0, "unit": "MPa"}}]);
    let ids: Vec<String> = warnings(&model(held, json!([case("C1", Value::Null, &[])]))).into_iter().map(|d| d.id).collect();
    assert_eq!(ids, ["diagnostic:operating-condition:not-used:3:a:b", "diagnostic:operating-condition:not-used:3:a-b"]);
}

#[test]
fn the_message_does_not_grow_with_the_cases_or_their_names() {
    let long = "n".repeat(5_000);
    for name in ["C", long.as_str()] {
        let cases: Vec<Value> = (0..400).map(|i| case(&format!("{name}{i}"), json!({"temperature": "HOT"}), &[])).collect();
        let (message, refs) = stated(&model(hot(1.5), json!(cases))).remove(0);
        assert!(message.contains(" and 390 more"), "{message}");
        assert!(message.len() < 2_500 && refs.len() == 11, "{}", message.len());
        assert_eq!(refs[1], format!("{name}0"), "the reference keeps the whole name");
    }
}

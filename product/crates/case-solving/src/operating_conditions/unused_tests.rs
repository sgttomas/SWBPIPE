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

#[test]
fn a_pressure_that_did_not_act_names_its_condition_and_case() {
    let takes = json!({"temperature": "HOT"});
    let found = stated(&model(hot(1.5), json!([case("C1", takes.clone(), &[]), case("C2", Value::Null, &[("P1", 1.5, "MPa"), ("P2", 1.5, "MPa")])])));
    assert_eq!(found, [(
        "Operating condition `HOT` holds values that are not in these results. Its pressure was not applied in load case `C1` (2 of 2 pipes), which used the condition's other values. To apply it, enter the same pressure in a pressure region that the load case lists.".to_string(),
        vec!["HOT".to_string(), "C1".to_string()],
    )]);
    // Why: One pipe without the pressure, or another pressure in the region, leaves the entered number out.
    for pressures in [&[("P1", 1.5, "MPa")][..], &[("P1", 1.5, "MPa"), ("P2", 1.6, "MPa")]] {
        let (message, _) = stated(&model(hot(1.5), json!([case("C1", takes.clone(), pressures)]))).remove(0);
        assert!(message.contains("was not applied in load case `C1` (pipe `P2`), which"), "{message}");
    }
}

#[test]
fn values_that_acted_are_not_named() {
    let takes = json!({"temperature": "HOT"});
    // Why: The region may state the same pressure in another unit.
    for pressures in [[("P1", 1.5, "MPa"), ("P2", 1.5, "MPa")], [("P1", 1500.0, "kPa"), ("P2", 1.5e6, "Pa")]] {
        assert_eq!(stated(&model(hot(1.5), json!([case("C1", takes.clone(), &pressures)]))), []);
    }
    // Why: A pressure of zero is what a case without a region already has.
    assert_eq!(stated(&model(hot(0.0), json!([case("C1", takes, &[])]))), []);
    assert_eq!(stated(&model(json!([]), json!([case("C1", Value::Null, &[])]))), []);
}

#[test]
fn a_condition_that_no_case_takes_names_each_value() {
    let held = json!([{"key": "COLD", "temperature": {"value": 5.0, "unit": "degC"}, "pressure": {"value": 2.0, "unit": "MPa"},
        "contents_density": {"value": 1000.0, "unit": "kg/m^3"}}]);
    let found = stated(&model(held, json!([case("C1", Value::Null, &[])])));
    assert_eq!(found, [(
        "Operating condition `COLD` holds values that are not in these results. No load case took its temperature (on 2 pipes). To apply one, enter the change from the installation temperature as a temperature load in the load case. No load case took its contents density (on 2 pipes). To include the weight of the contents, enter it as a distributed load in the load case. No load case applied its pressure on all 2 pipes that hold it. To apply it, enter the same pressure in a pressure region that the load case lists.".to_string(),
        vec!["COLD".to_string()],
    )]);
}

#[test]
fn the_message_does_not_grow_with_the_cases() {
    let cases: Vec<Value> = (0..400).map(|i| case(&format!("C{i}"), json!({"temperature": "HOT"}), &[])).collect();
    let (message, refs) = stated(&model(hot(1.5), json!(cases))).remove(0);
    assert!(message.contains("`C9` (2 of 2 pipes) and 390 more"), "{message}");
    assert!(message.len() < 700 && refs.len() == 11);
    let long = "n".repeat(5_000);
    let cases: Vec<Value> = (0..400).map(|i| case(&format!("{long}{i}"), json!({"temperature": "HOT"}), &[])).collect();
    let (message, refs) = stated(&model(hot(1.5), json!(cases))).remove(0);
    assert!(message.len() < 1_300, "{}", message.len());
    assert_eq!(refs[1], format!("{long}0"), "the reference keeps the whole name");
}

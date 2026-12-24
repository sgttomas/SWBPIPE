//! A solve names the condition values it left out, and changes nothing else.
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION};
use serde_json::{json, Value};

#[path = "common/condition_twin.rs"]
mod twin;

#[path = "common/unused_conditions.rs"]
mod unused_conditions;
use unused_conditions::set_aside;

fn solve(model: &Value, mode: PreviewSolverMode) -> Value {
    serde_json::to_value(run_linear_static_preview_value_with_mode(json!({"model": model, "materials": []}), mode).unwrap()).unwrap()
}

#[test]
fn an_entered_pressure_changes_only_the_warning() {
    let plain = twin::document(MODEL_SCHEMA_VERSION);
    let mut entered = plain.clone();
    for set in entered["condition_sets"].as_array_mut().unwrap() {
        for condition in set["conditions"].as_array_mut().unwrap() {
            condition["pressure"] = json!({"value": 1.5, "unit": "MPa"});
        }
    }
    for mode in [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny] {
        let (_, before) = set_aside(solve(&plain, mode));
        let (named, after) = set_aside(solve(&entered, mode));
        assert_eq!(before["status"]["mechanics"], "MECHANICS_SOLVED");
        assert_eq!(before, after, "{mode:?}");
        if cfg!(swbpipe_replay) {
            assert!(named.is_empty(), "replay gives the earlier version's reply");
            continue;
        }
        let user = named.iter().find(|d| d["affected_refs"].as_array().unwrap().contains(&json!("OPE"))).expect("the case that takes the temperature");
        assert_eq!(user["severity"], "warning");
        assert!(user["message"].as_str().unwrap().contains("Its pressure does not act in load case `OPE` (3 of 3 pipes)"), "{user}");
    }
}

const SOURCE: &str = include_str!("../../../../fixtures/product_preview/pressure_source/physics_source/n05.request.json");

/// The recorded case that source recovery solves, with conditions no case takes.
fn recovered(keys: &[&str], cases: usize) -> (Value, Value) {
    let request: Value = serde_json::from_str(SOURCE).unwrap();
    let mut plain = request["model"].clone();
    let template = plain["load_cases"][0].clone();
    let copies = (0..cases).map(|i| {
        let mut case = template.clone();
        case["id"] = json!(format!("case{i}"));
        case["primitive_loads"][0]["id"] = json!(format!("torque{i}"));
        case
    });
    plain["load_cases"] = json!(copies.collect::<Vec<_>>());
    let mut entered = plain.clone();
    let conditions: Vec<Value> = keys.iter().map(|key| json!({"key": key, "pressure": {"value": 1, "unit": "MPa"}})).collect();
    entered["condition_sets"] = json!([{"id": "S", "provenance": "invented", "installation_temperature": {"value": 20, "unit": "degC"}, "conditions": conditions}]);
    entered["pipe_segments"][0]["condition_set_ref"] = json!("S");
    (plain, entered)
}

#[test]
fn the_warning_never_decides_how_a_case_is_recovered() {
    // Why: Two names alike but for punctuation once met in one identity, and 28 cases leave the recovery almost no work to spare.
    let one = recovered(&["a:b", "a-b"], 1);
    let many = recovered(&["OPE0", "OPE1", "OPE2"], 28);
    for (label, (plain, entered), count) in [("punctuation", one, 2), ("budget", many, 3)] {
        let (_, before) = set_aside(solve(&plain, PreviewSolverMode::SparseInteractive));
        let (named, after) = set_aside(solve(&entered, PreviewSolverMode::SparseInteractive));
        assert_eq!(before["results"], after["results"], "{label}");
        assert_eq!(before["diagnostics"], after["diagnostics"], "{label}");
        assert_eq!(before["numerical_quality"], after["numerical_quality"], "{label}");
        let work = |envelope: &Value| envelope["source_block_recovery"]["body"]["invocation_work"]["limit"].clone();
        assert!(work(&before).is_number() && work(&before) == work(&after), "{label}: source recovery solves both");
        assert_eq!(named.len(), if cfg!(swbpipe_replay) { 0 } else { count }, "{label}");
    }
}

#[test]
fn contents_that_a_test_leaves_out_on_one_pipe_are_named() {
    let models: Value = serde_json::from_str(include_str!("../../../../fixtures/hydrostatic_test/four_span_reader_models.json")).unwrap();
    let mut model = models["models"]["journey"].clone();
    let last = model["pipe_segments"].as_array().unwrap().iter().position(|pipe| pipe["id"] == "pipe:d-e").unwrap();
    let mut set = model["condition_sets"][0].clone();
    set["id"] = json!("S2");
    model["condition_sets"].as_array_mut().unwrap().push(set);
    model["pipe_segments"][last]["condition_set_ref"] = json!("S2");
    let whole = set_aside(solve(&model, PreviewSolverMode::SparseInteractive)).0;
    let test = model["load_cases"].as_array_mut().unwrap().iter_mut().find(|case| case["id"] == "HT-4S-TEST").unwrap();
    test["primitive_loads"].as_array_mut().unwrap().retain(|load| load["target"]["pipe"] != "pipe:d-e");
    let (named, envelope) = set_aside(solve(&model, PreviewSolverMode::SparseInteractive));
    assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED");
    if cfg!(swbpipe_replay) {
        return assert!(named.is_empty());
    }
    let says = |found: &[Value]| found.iter().any(|d| d["message"].as_str().unwrap().contains("Its contents density does not act in load case `HT-4S-TEST` (pipe `pipe:d-e`)."));
    assert!(says(&named) && !says(&whole), "{named:?}");
}

#[test]
fn a_refused_solve_keeps_its_own_reasons() {
    let mut early = twin::document(MODEL_SCHEMA_VERSION);
    early["load_cases"][0]["condition_use"]["temperature"] = json!("MISSING");
    // Why: This one is refused only while the stiffness is being prepared.
    let mut late = recovered(&["HOT"], 1).1;
    late["supports"] = json!([]);
    for document in [early, late] {
        let (named, envelope) = set_aside(solve(&document, PreviewSolverMode::SparseInteractive));
        assert!(named.is_empty());
        assert_eq!(envelope["status"]["mechanics"], "MODEL_INCOMPLETE");
    }
}

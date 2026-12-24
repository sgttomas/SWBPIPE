//! A solve names the condition values it left out, and changes nothing else.
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION};
use serde_json::{json, Value};

#[path = "common/condition_twin.rs"]
mod twin;

const CODE: &str = "OPERATING_CONDITION_VALUES_NOT_USED";

fn solve(model: &Value, mode: PreviewSolverMode) -> Value {
    serde_json::to_value(run_linear_static_preview_value_with_mode(json!({"model": model, "materials": []}), mode).unwrap()).unwrap()
}

fn split(mut envelope: Value) -> (Vec<Value>, Value) {
    let (named, other): (Vec<Value>, Vec<Value>) =
        envelope["diagnostics"].as_array().unwrap().iter().cloned().partition(|d| d["code"] == CODE);
    envelope["diagnostics"] = json!(other);
    (named, envelope)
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
        let (_, before) = split(solve(&plain, mode));
        let (named, after) = split(solve(&entered, mode));
        assert_eq!(before["status"]["mechanics"], "MECHANICS_SOLVED");
        assert_eq!(before, after, "{mode:?}");
        if cfg!(swbpipe_replay) {
            assert!(named.is_empty(), "replay gives the earlier version's reply");
            continue;
        }
        let user = named.iter().find(|d| d["affected_refs"].as_array().unwrap().contains(&json!("OPE"))).expect("the case that takes the temperature");
        assert_eq!(user["severity"], "warning");
        assert!(user["message"].as_str().unwrap().contains("was not applied in load case `OPE`"), "{user}");
    }
}

#[test]
fn a_refused_solve_keeps_its_own_reasons() {
    let mut document = twin::document(MODEL_SCHEMA_VERSION);
    document["load_cases"][0]["condition_use"]["temperature"] = json!("MISSING");
    let (named, envelope) = split(solve(&document, PreviewSolverMode::SparseInteractive));
    assert!(named.is_empty());
    assert_eq!(envelope["status"]["mechanics"], "MODEL_INCOMPLETE");
}

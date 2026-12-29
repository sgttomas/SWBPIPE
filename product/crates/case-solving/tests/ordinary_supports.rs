//! `src/ordinary_support_tests.rs` declares a contract with no pressure and no corrosion, because a
//! unit-test build then takes the ordinary route. In an ordinary build that form changes no result.
#![cfg(not(swbpipe_replay))]
use open_pipe_stress_product_physics::PreviewSolverMode;
use serde_json::{json, Value};

#[path = "common/declared_no_pressure.rs"]
mod declared_no_pressure;
use declared_no_pressure::same_results_and_solved;

#[test]
fn a_declared_line_with_no_pressure_solves_as_the_undeclared_one() {
    let doc: Value = serde_json::from_str(include_str!("../../../reference/supports/motion.json")).unwrap();
    let mut cases = 0;
    for (name, row) in doc["requests"].as_object().unwrap() {
        for case in row["document"]["model"]["load_cases"].as_array().unwrap() {
            let mut request = row["document"].clone();
            request["model"]["schema_version"] = json!("0.9.0");
            request["model"]["load_cases"] = json!([case]);
            let at = format!("{name} {}", case["id"]);
            let tie = row["cases"][case["id"].as_str().unwrap()]["strict_states"].as_array().unwrap().is_empty();
            for mode in [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny] {
                assert!(same_results_and_solved(&at, &request, mode) || tie, "{at} {mode:?}: no result");
            }
            cases += 1;
        }
    }
    assert_eq!(cases, 94);
}

#[path = "common/first_contact.rs"]
mod first_contact;

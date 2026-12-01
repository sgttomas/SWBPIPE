//! DEL-07-05 REQ-023: a mixed result the solver writes, committed as
//! `fixtures/results/health_one_rule_mixed-sparse_interactive.raw.json`. Its request
//! (`fixtures/results/health_one_rule_mixed.request.json`) is the cantilever of
//! `core/product_physics/src/s11f_tests.rs` `unauditable_tip_request` (2 nodes, one
//! pipe, anchored at the root) with two load cases: `load:A` carries (4e15, -4e15,
//! 1e-300) N at the tip in UY, whose net the solver's load-fidelity audit cannot
//! represent, so the solver publishes the case sensitive with
//! LOAD_CONTRIBUTION_ABSORBED; `load:B` carries 100 N at the tip in UY and is
//! published checks passed. It is solved here through the desktop's own solve
//! entry (`run_linear_static_preview_value_with_mode` with `{"model", "materials"}`,
//! `src-tauri/src/lib.rs`, sparse interactive) and must equal the committed file
//! byte for byte; `HEALTH_ONE_RULE_MIXED_WRITE=1` rewrites it.
use open_pipe_stress_operation_applier::reader_dispatch_json;
use open_pipe_stress_product_physics::result_export::reader_verdict::ordinary_case_records;
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode};
use serde_json::{json, Value};
use std::path::PathBuf;

const REQUEST: &str = "fixtures/results/health_one_rule_mixed.request.json";
const RESULT: &str = "fixtures/results/health_one_rule_mixed-sparse_interactive.raw.json";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

#[test]
fn the_solver_writes_a_mixed_result_whose_checks_passed_case_the_reader_accepts() {
    let request: Value = serde_json::from_str(&std::fs::read_to_string(root().join(REQUEST)).unwrap()).unwrap();
    let envelope = run_linear_static_preview_value_with_mode(request.clone(), PreviewSolverMode::SparseInteractive).expect("solve");
    let written = serde_json::to_string(&envelope).unwrap();
    if std::env::var_os("HEALTH_ONE_RULE_MIXED_WRITE").is_some() {
        std::fs::write(root().join(RESULT), &written).unwrap();
    }
    assert!(std::fs::read_to_string(root().join(RESULT)).unwrap_or_default() == written, "the committed mixed result is the solver's (HEALTH_ONE_RULE_MIXED_WRITE=1 rewrites it)");
    let source: Value = serde_json::from_str(&written).unwrap();
    let states: Vec<(Value, Value)> = source["numerical_quality"]["cases"].as_array().unwrap().iter()
        .map(|c| (c["basis_ref"]["ref_id"].clone(), c["solve_quality"].clone())).collect();
    assert_eq!(states, vec![(json!("load:A"), json!("sensitive")), (json!("load:B"), json!("checks_passed"))]);
    assert_eq!(source["numerical_quality"]["status"], "sensitive");
    // The reader's findings are exactly the two its cases account for, and its case check accepts
    // the checks-passed case's record.
    let model = serde_json::to_string(&request["model"]).unwrap();
    let dispatched: Value = serde_json::from_str(&reader_dispatch_json(&written, Some(&model), None).unwrap()).unwrap();
    assert_eq!(dispatched["standing"]["findings"], json!(["NUMERICAL_INTEGRITY_NOT_QUALIFIED", "NUMERICAL_CASE_EVIDENCE_INCOMPLETE"]));
    assert_eq!(ordinary_case_records(&source), vec![false, true]);
}

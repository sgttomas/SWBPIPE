//! The weak torsional spring forces a retained-source solve at the public entry.
#![cfg(not(swbpipe_replay))]

use open_pipe_stress_product_physics::{
    run_linear_static_preview_value_with_mode, PreviewSolverMode,
};
use serde_json::{json, Value};

fn dry_request() -> Value {
    let mut request: Value = serde_json::from_str(include_str!(
        "../../../../fixtures/product_preview/pressure_source/physics_source/n05.request.json"
    ))
    .unwrap();
    let model = &mut request["model"];
    model.as_object_mut().unwrap().remove("pressure_contract");
    model["load_cases"][0]
        .as_object_mut()
        .unwrap()
        .remove("pressure_regions");
    model["pipe_segments"][0]["section"]
        .as_object_mut()
        .unwrap()
        .remove("corrosion_allowance");
    request
}

fn solve(request: Value, mode: PreviewSolverMode) -> Value {
    let out = run_linear_static_preview_value_with_mode(request, mode).unwrap();
    assert_eq!(
        out.status.mechanics, "MECHANICS_SOLVED",
        "{:?}",
        out.diagnostics
    );
    assert!(out
        .diagnostics
        .iter()
        .any(|d| d.code == "REDUCED_SECTION_ALLOWANCE_MISSING"));
    assert!(out
        .diagnostics
        .iter()
        .any(|d| d.code == "SOURCE_BLOCK_RECOVERY_SELECTED"));
    let out = serde_json::to_value(out).unwrap();
    let case = &out["source_block_recovery"]["body"]["cases"][0];
    assert_eq!(case["selected_method"], "retained_source_blocks_exact_v1");
    assert!(out["summary"]["max_open_formula_stress_nominal_section"].is_object());
    assert!(out["summary"]["max_open_formula_stress_reduced_section"].is_null());
    out
}

fn reading(out: &Value, id: &str) -> f64 {
    out["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == id)
        .unwrap()["value"]
        .as_f64()
        .unwrap()
}

#[test]
fn dry_recovery_uses_the_stiffness_wall_and_binds_each_stress_to_its_own_wall() {
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        let original = solve(dry_request(), mode);
        let mut request = dry_request();
        let section = &mut request["model"]["pipe_segments"][0]["section"];
        section["mill_tolerance"] = json!({"unit":"m","value":0.0});
        let zero = solve(request.clone(), mode);
        assert_eq!(zero["results"], original["results"]);
        assert!(zero["summary"]
            .get("max_open_formula_stress_mill_section")
            .is_none());
        let checks = |out: &Value| {
            out["source_block_recovery"]["body"]["cases"][0]["section_stress_checks"]
                .as_array()
                .unwrap()
                .len()
        };
        assert_eq!(checks(&original), 20);
        request["model"]["pipe_segments"][0]["section"]["mill_tolerance"]["value"] = json!(0.0005);
        let milled = solve(request, mode);
        assert_eq!(checks(&milled), 40);
        assert!(milled["summary"]["max_open_formula_stress_mill_section"].is_object());
        let section = &milled["contract_evidence"]["exact_cases"][0]["pipe_sections"][0];
        assert_eq!(section["stiffness_basis"], "mill_section");
        assert_eq!(section["nominal_section"]["wall_m"], 0.01);
        assert_eq!(section["mill_section"]["wall_m"], 0.0095);
        let twist = |out: &Value| {
            reading(out, "result:disp:independent-tip:rx")
                - reading(out, "result:disp:independent-root:rx")
        };
        assert!(twist(&milled) > twist(&original));
        let mut stress = Vec::new();
        for check in milled["source_block_recovery"]["body"]["cases"][0]["section_stress_checks"]
            .as_array()
            .unwrap()
        {
            if check["component"] != "torsional_shear_stress" || check["location"] != "end_i" {
                continue;
            }
            let id = check["result_id"].as_str().unwrap();
            let basis = id.rsplit(':').next().unwrap().replace('-', "_");
            let polar = &section[&basis]["J_m4"];
            assert_eq!(&check["parameters"]["torsion_constant_m4"], polar);
            let value = reading(&milled, id);
            assert_eq!(
                value,
                check["action"]["value"].as_f64().unwrap() * 0.1 / polar.as_f64().unwrap() / 1e6
            );
            stress.push(value);
        }
        assert_eq!(stress.len(), 2);
        assert!(stress[1] > stress[0]);
    }
}

#[test]
fn mixed_members_publish_local_stresses_and_withhold_incomplete_headlines() {
    let mut request = dry_request();
    let model = &mut request["model"];
    let mut middle = model["nodes"][1].clone();
    middle["id"] = json!("middle");
    middle["position"]["x"] = json!(1.);
    model["nodes"].as_array_mut().unwrap().push(middle);
    let mut next = model["pipe_segments"][0].clone();
    next["id"] = json!("next");
    next["from"] = json!("middle");
    next["section"]["corrosion_allowance"] = json!({"unit":"m","value":0.001});
    model["pipe_segments"][0]["to"] = json!("middle");
    model["pipe_segments"][0]["section"]["mill_tolerance"] = json!({"unit":"m","value":0.0005});
    model["pipe_segments"].as_array_mut().unwrap().push(next);
    let out = solve(request, PreviewSolverMode::SparseInteractive);
    assert_eq!(
        out["summary"].get("max_open_formula_stress_mill_section"),
        Some(&Value::Null)
    );
    let coverage = &out["contract_evidence"]["exact_cases"][0]["stress_maximum_coverage"];
    assert_eq!(
        coverage,
        &json!([
            {"section_basis":"nominal_section","complete":true,"unavailable_pipe_ids":[]},
            {"section_basis":"reduced_section","complete":false,"unavailable_pipe_ids":["independent-member"]},
            {"section_basis":"mill_section","complete":false,"unavailable_pipe_ids":["next"]}
        ])
    );
    assert!(
        reading(
            &out,
            "result:stress:independent-member:end-i:torsional-shear:mill-section"
        ) > 0.0
    );
    assert!(
        reading(
            &out,
            "result:stress:next:end-i:torsional-shear:reduced-section"
        ) > 0.0
    );
}

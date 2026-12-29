//! The base readers and the retained route's unavailable notice, kept from `retained_facade_tests.rs`
//! when R-1 removed the retained-precision route: the test solves only on the ordinary route, adds the
//! notice to the ordinary publication itself and asks the surviving `result_export` readers whether they
//! still admit it (and still refuse a notice that names a missing row). No retained entry runs. The
//! readers' notice support is R-2's; this test goes, or changes, with it.
use super::*;
use serde_json::{json, Value};

const MILESTONE: &str = include_str!("../../../../fixtures/product_preview/rf_skew_t_cant_off_122_r1e-04.request.json");
const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];

// Why: the legacy reader needs explicit allowance and cannot read the derived chord marker rows.
pub(super) fn with_allowance(mut request: Value) -> Value {
    if let Some(components) = request["model"].get_mut("components").and_then(Value::as_array_mut) {
        components.retain(|c| c["id"] != "component:C-110");
    }
    for pipe in request["model"]["pipe_segments"].as_array_mut().unwrap() {
        pipe["section"]["corrosion_allowance"] = json!({"value":0.0,"unit":"m"});
    }
    request
}

fn raw() -> Value {
    serde_json::from_str(MILESTONE).unwrap()
}

fn u8_two_body_case_a() -> Value {
    let mut raw = raw();
    let p = "invented_t3_g5_witness_input_no_library_data";
    let model = &mut raw["model"];
    model["nodes"].as_array_mut().unwrap().extend([
        json!({"id": "node:section-a", "position": {"x": 5.0, "y": 0.0, "z": 0.0}, "provenance": p}),
        json!({"id": "node:section-b", "position": {"x": 6.0, "y": 0.0, "z": 0.0}, "provenance": p}),
    ]);
    model["pipe_segments"].as_array_mut().unwrap().push(json!({"id": "pipe:source-section", "from": "node:section-a", "to": "node:section-b",
        "material": "material:section", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0},
        "section": {"outside_diameter": {"value": 4e-77, "unit": "m"}, "wall_thickness": {"value": 1e-77, "unit": "m"}}, "provenance": p}));
    model["materials"].as_array_mut().unwrap().push(json!({"id": "material:section", "elastic_modulus": {"value": 1.0, "unit": "Pa"},
        "shear_modulus": {"value": 0.4545, "unit": "Pa"}, "provenance": p}));
    model["supports"].as_array_mut().unwrap().push(json!({"id": "support:section-a", "node": "node:section-a", "family": "anchor",
        "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": p}));
    raw
}

fn u8_two_body_case_b() -> Value {
    let mut raw = u8_two_body_case_a();
    let (tip, p) = (f64::from_bits(0x0031fa182c40c60d), "invented_t3_g5_witness_input_no_library_data");
    raw["model"]["load_cases"][0]["primitive_loads"] = json!([
        {"id": "load:tip-y", "category": "concentrated_force", "target": {"type": "node", "node": "node:section-b"}, "direction": "global_y",
            "dimension": "force", "magnitude": {"value": tip, "unit": "N"}, "provenance": p},
        {"id": "load:tip-torque", "category": "concentrated_moment", "target": {"type": "node", "node": "node:section-b"}, "direction": "rotation_x",
            "dimension": "moment", "magnitude": {"value": tip, "unit": "N*m"}, "provenance": p}]);
    raw
}

fn w_c2_case_c() -> Value {
    let mut raw = u8_two_body_case_a();
    let tip = u8_two_body_case_b()["model"]["load_cases"][0]["primitive_loads"].as_array().unwrap().clone();
    raw["model"]["load_cases"][0]["primitive_loads"].as_array_mut().unwrap().extend(tip);
    raw
}

fn w_c2() -> Value {
    let mut raw = u8_two_body_case_a();
    let template = raw["model"]["load_cases"][0].clone();
    let loads_a = template["primitive_loads"].clone();
    let loads_b = u8_two_body_case_b()["model"]["load_cases"][0]["primitive_loads"].clone();
    let mut loads_c = w_c2_case_c()["model"]["load_cases"][0]["primitive_loads"].clone();
    for load in loads_c.as_array_mut().unwrap() {
        load["id"] = json!(format!("{}:c", load["id"].as_str().unwrap()));
    }
    let case = |id: &str, loads: Value| {
        let mut case = template.clone();
        case["id"] = json!(id);
        case["primitive_loads"] = loads;
        case
    };
    raw["model"]["load_cases"] = json!([case("case-a", loads_a), case("case-b", loads_b), case("case-c", loads_c)]);
    raw
}

/// R-2's condition (ROOT, NUM efde9ca2d1): result_export's base preview-physics-2
/// readers accept a base publication carrying one info RETAINED_PRECISION_UNAVAILABLE
/// diagnostic as N1 specifies (case refs only, fixed text, no receipt reference),
/// and its classification and standing are unchanged: on the Sensitive milestone and
/// on an exportable (checks-passed) solve. The negative control shows the same readers
/// do refuse a malformed notice. `I61_R2_OUT` writes the bytes for the evidence lanes.
///
/// B1 SP (DESIGN_v2 T-12; RV105 N-4): W-C2's base carries several N1 notices, one per case in
/// A (case-a's, then case-c's), plain, or with C1:68's detail on the selected case-a's notice
/// only. The same readers accept it with the same contract and standing; the bytes are written
/// out (`w_c2_noticed_*`) for SR-PY and SR-TS.
#[test]
fn u3_r2_base_readers_accept_the_unavailable_notice() {
    use open_pipe_stress_result_export::semantic_contract as sc;
    const PLAIN: &str = "Retained-precision recovery is unavailable for this load case. Its published rows keep their ordinary values, standing and diagnostics.";
    let notice = |case: &str, message: &str, refs: Value| json!({"id":format!("diagnostic:retained-precision:{case}:unavailable"),
        "code":"RETAINED_PRECISION_UNAVAILABLE","severity":"info","message":message,"source":"core/product_physics","affected_refs":refs});
    let mut exportable = json!({"model": serde_json::from_str::<Value>(include_str!("../tests/fixtures/preview_physics_invented_model.json")).unwrap(), "materials": []});
    for case in exportable["model"]["load_cases"].as_array_mut().unwrap() {
        for load in case["primitive_loads"].as_array_mut().unwrap() {
            if load["category"] == "pressure" || load["dimension"] == "pressure" { load["magnitude"]["value"] = json!(0.0); }
        }
    }
    for original in [
        include_str!("../../../../fixtures/results/preview_physics_invented_sparse.json"),
        include_str!("../../../../fixtures/results/preview_physics_invented_dense.json"),
    ] {
        let base: Value = serde_json::from_str(original).unwrap();
        assert!(sc::for_source(&base).is_ok());
        let bases: Vec<_> = base["numerical_quality"]["cases"].as_array().unwrap().iter()
            .map(|c| c["basis_ref"].clone()).collect();
        for text in [PLAIN.to_string(), format!("{PLAIN} Reason: receipt_encoding; detail: work_counter_inconsistent.")] {
            let mut noticed = base.clone();
            for (i, basis) in bases.iter().enumerate() {
                let case = basis["ref_id"].as_str().unwrap();
                noticed["diagnostics"].as_array_mut().unwrap().push(notice(case, if i == 0 { &text } else { PLAIN }, json!([case])));
            }
            assert_eq!(sc::for_source(&noticed), sc::for_source(&base));
            assert_eq!(sc::numerical_use_standing(&noticed, &bases), sc::numerical_use_standing(&base, &bases));
            noticed["diagnostics"].as_array_mut().unwrap().last_mut().unwrap()["affected_refs"] = json!(["result:not-a-row"]);
            assert!(sc::for_source(&noticed).unwrap_err().contains("DANGLING_RESULT_REF"));
        }
    }
    let mut standings = std::collections::BTreeSet::new();
    for (label, raw) in [("milestone", raw()), ("exportable", exportable), ("w_c2", w_c2())] {
        let case = raw["model"]["load_cases"][0]["id"].as_str().unwrap().to_owned();
        // T-12: the notices of A, in request order (W-C2: A and C; otherwise the one case).
        let noticed_cases: Vec<String> = if label == "w_c2" { vec!["case-a".into(), "case-c".into()] } else { vec![case.clone()] };
        let bases: Vec<Value> = raw["model"]["load_cases"].as_array().unwrap().iter().map(|c| json!({"ref_type":"load_case","ref_id":c["id"]})).collect();
        for mode in MODES {
            let current = serde_json::to_value(run_linear_static_preview_value_with_mode(raw.clone(), mode).unwrap()).unwrap();
            assert_eq!(current["status"]["mechanics"], "MECHANICS_SOLVED", "{label}: {}", current["diagnostics"]);
            assert!(sc::for_source(&current).is_err());
            let raw = with_allowance(raw.clone());
            let base = serde_json::to_value(run_linear_static_preview_value_with_mode(raw.clone(), mode).unwrap()).unwrap();
            let invocation = json!({"request": raw, "solver_mode": mode.as_str()});
            assert_eq!(base["producer"]["semantic_contract_id"], json!("openpipestress.result_semantics/0.3.0/pressure-3"), "{label}");
            assert!(sc::for_source(&base).is_ok(), "{label}: {:?} {}",sc::for_source(&base),base["diagnostics"]);
            let receipt = format!("{PLAIN} Reason: receipt_encoding; detail: work_counter_inconsistent.");
            for message in [PLAIN, receipt.as_str()] {
                let mut noticed = base.clone();
                for (k, case) in noticed_cases.iter().enumerate() {
                    // The detail goes only on the first (selected) case's notice.
                    let text = if k == 0 { message } else { PLAIN };
                    noticed["diagnostics"].as_array_mut().unwrap().push(notice(case, text, json!([case])));
                }
                assert_eq!(sc::for_source(&noticed), sc::for_source(&base), "{label} {mode:?}: admitted with the same contract");
                assert_eq!(sc::standing_reason(&noticed), sc::standing_reason(&base));
                let standing = sc::numerical_use_standing_with_context(&noticed, &bases, Some(&invocation));
                assert_eq!(standing, sc::numerical_use_standing_with_context(&base, &bases, Some(&invocation)));
                assert_eq!(sc::numerical_use_standing(&noticed, &bases), sc::numerical_use_standing(&base, &bases));
                standings.insert(standing);
                println!("I61_R2_RUST {label} {} for_source=ok standing={standing}", mode.as_str());
                if let Ok(dir) = std::env::var("I61_R2_OUT") {
                    let kind = if message == PLAIN { "plain" } else { "receipt" };
                    let dir = std::path::Path::new(&dir);
                    std::fs::write(dir.join(format!("{label}_noticed_{kind}_{}.json", mode.as_str())), serde_json::to_vec(&noticed).unwrap()).unwrap();
                    std::fs::write(dir.join(format!("{label}_base_{}.json", mode.as_str())), serde_json::to_vec(&base).unwrap()).unwrap();
                    std::fs::write(dir.join(format!("{label}_request.json")), serde_json::to_vec(&raw).unwrap()).unwrap();
                }
            }
            let mut dangling = base.clone();
            dangling["results"][0]["source_result_refs"] = json!(["result:not-a-row"]);
            assert!(sc::for_source(&dangling).is_err(), "{label}: dangling source");

        }
    }
    println!("I61_R2_RUST standings={standings:?}");
}

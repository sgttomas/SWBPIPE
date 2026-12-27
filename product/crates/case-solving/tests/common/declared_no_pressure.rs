//! A model that declares a contract with no pressure and no corrosion, against the same model as entered.
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, MechanicsEnvelope, PreviewSolverMode};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn declared(plain: &Value) -> Value {
    let mut request = plain.clone();
    let model = &mut request["model"];
    model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
    for material in model["materials"].as_array_mut().unwrap() {
        let modulus = |key: &str| material[key]["value"].as_f64().unwrap();
        let ratio = modulus("elastic_modulus") / (2.0 * modulus("shear_modulus")) - 1.0;
        material["poisson_ratio"] = json!({"value": ratio, "unit": "1"});
        material["constitutive_basis"] = json!("homogeneous_isotropic_E_nu_v1");
    }
    for pipe in model["pipe_segments"].as_array_mut().unwrap() {
        pipe["section"]["corrosion_allowance"] = json!({"value": 0.0, "unit": "m"});
    }
    for case in model["load_cases"].as_array_mut().unwrap() {
        case["pressure_regions"] = json!([]);
    }
    request
}

// Why: The unit-test build requires a corrosion allowance, which adds results on the reduced section and changes none.
pub fn same_results_and_solved(at: &str, plain: &Value, mode: PreviewSolverMode) -> bool {
    let solve = |wire: &Value| run_linear_static_preview_value_with_mode(wire.clone(), mode).unwrap();
    let (tested, plain) = (solve(&declared(plain)), solve(plain));
    assert_eq!(plain.status.mechanics, tested.status.mechanics, "{at} {mode:?}");
    let blocking = |o: &MechanicsEnvelope| o.diagnostics.iter().filter(|d| d.severity == "blocking").map(|d| d.code.clone()).collect::<Vec<_>>();
    assert_eq!(blocking(&plain), blocking(&tested), "{at} {mode:?}");
    let mut rows: BTreeMap<_, _> = tested.results.iter().map(|r| (&r.id, serde_json::to_vec(r).unwrap())).collect();
    for row in &plain.results {
        assert!(rows.remove(&row.id) == Some(serde_json::to_vec(row).unwrap()), "{at} {mode:?}: {}", row.id);
    }
    for id in rows.keys() {
        assert!(id.ends_with(":reduced-section") || id.ends_with(":reduced_section"), "{at} {mode:?}: extra {id}");
    }
    !plain.results.is_empty()
}

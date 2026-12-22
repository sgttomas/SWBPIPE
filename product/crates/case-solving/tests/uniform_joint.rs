//! Exercise the public typed entry separately from the historical pressure-free route.
use open_pipe_stress_product_physics::{
    PreviewSolverMode, run_linear_static_preview_value_with_mode, run_linear_static_preview_with_mode,
};
use serde_json::{Value, json};
use std::f64::consts::PI;

fn joint() -> Value {
    let data: Value = serde_json::from_str(include_str!("fixtures/s11f/rf_cancel_cases.json")).unwrap();
    let mut cases = data["cases"].as_array().unwrap().iter()
        .filter(|case| case["id"] == "RF-CANCEL-UDL-W1e80");
    let request = cases.next().unwrap()["request"].clone();
    assert!(cases.next().is_none());
    request
}

#[test]
fn the_typed_joint_keeps_the_small_couple_between_equal_distributed_loads() {
    let original = joint();
    let actions = original["model"]["load_cases"][0]["primitive_loads"].as_array().unwrap();
    assert_eq!(actions.len(), 3);
    assert_eq!(actions[0]["magnitude"]["value"], 1e-8);
    for (index, member) in [(1, "A"), (2, "B")] {
        assert_eq!(actions[index]["target"]["pipe"], member);
        assert_eq!(actions[index]["magnitude"]["value"], 1e80);
    }
    // Why: Two fixed 2 m spans resist the joint rotation with stiffness 8 EI/L.
    let inertia = PI * (0.2_f64.powi(4) - 0.18_f64.powi(4)) / 64.0;
    for mode in [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny] {
        let reason = run_linear_static_preview_value_with_mode(original.clone(), mode).unwrap_err();
        assert!(reason.starts_with("CHECKED-JSON-UNSAFE-INTEGRAL-FLOAT"), "{reason}");
        for moment in [1e-8, -1e-8, 1.0, -1.0] {
            for offset in 0..3 {
                let mut request = original.clone();
                let loads = request["model"]["load_cases"][0]["primitive_loads"].as_array_mut().unwrap();
                loads[0]["magnitude"]["value"] = json!(moment);
                loads.rotate_left(offset);
                let envelope = run_linear_static_preview_with_mode(serde_json::from_value(request).unwrap(), mode);
                let mut rows = envelope.results.iter().filter(|item| item.id == "result:disp:S1:rz");
                let rotation = rows.next().unwrap();
                assert!(rows.next().is_none());
                assert_eq!(rotation.unit, "rad");
                if cfg!(swbpipe_replay) {
                    // Why: Retain the original S11-F observation on its original input until D-4 closes.
                    if moment == 1e-8 && offset == 0 {
                        let bits = match mode {
                            PreviewSolverMode::SparseInteractive => 0x4bc8_d898_83b9_41b9,
                            PreviewSolverMode::DenseScrutiny => 0x4bc8_d898_83b9_41ba,
                        };
                        assert_eq!(rotation.value.to_bits(), bits);
                    }
                } else {
                    let expected = moment / (4.0 * 200e9 * inertia);
                    assert_eq!(rotation.value.signum(), moment.signum());
                    assert!((rotation.value - expected).abs() <= expected.abs() * 1e-6,
                            "{mode:?} order {offset} expected {expected:e}, got {:e}", rotation.value);
                }
            }
        }
    }
}

//! Exercise the public typed entry separately from the historical pressure-free route.
use open_pipe_stress_frame_kernel::{
    FrameNode,
    open_pipe_stress_straight_pipe::{
        GlobalPointForce, SpannedGlobalUniformLoad, StraightPipeElement, StraightPipeSectionProperties,
        UniformLoadSpan,
    },
};
use open_pipe_stress_product_physics::{
    NumericalQualityStatus, PreviewSolverMode, run_linear_static_preview_value_with_mode, run_linear_static_preview_with_mode,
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

fn beam(end: [f64; 3], reference: [f64; 3], shear: bool) -> StraightPipeElement {
    let section = if shear {
        StraightPipeSectionProperties::timoshenko(2e11, 8e10, 0.01, 2e-5, 2e-5, 4e-5, 0.005, None)
    } else {
        StraightPipeSectionProperties::new(2e11, 8e10, 0.01, 2e-5, 2e-5, 4e-5, None)
    };
    StraightPipeElement::new(
        "member", FrameNode::new(0, [0.; 3]).unwrap(), FrameNode::new(1, end).unwrap(),
        section.unwrap(), reference,
    ).unwrap()
}

#[test]
fn a_skew_span_carries_only_the_entered_global_force_and_its_couple() {
    let span = [1., 2., 2.];
    let x = [1., 0., 0.];
    let y = [0., 1., 0.];
    let z = [0., 0., 1.];
    for shear in [false, true] {
        for reference in [x, y, z] {
            let pipe = beam(span, reference, shear);
            assert_eq!(pipe.length().unwrap(), 3.);
            for (axis, moment) in [(x, [0., 5e7, -5e7]), (y, [-5e7, 0., 2.5e7]), (z, [5e7, -2.5e7, 0.])] {
                let load = SpannedGlobalUniformLoad::full(axis.map(|v| v * 1e8)).unwrap();
                let (formed, _) = pipe.equivalent_global_nodal_loads_with_spans_formed(&[load]).unwrap();
                assert_eq!(formed, pipe.equivalent_global_nodal_loads_with_spans(&[load], &[]).unwrap());
                if cfg!(swbpipe_replay) {
                    // Why: F1a's archived cancellation loads are the negatives of these original global actions.
                    if reference == x && axis == y {
                        assert_eq!(formed[6..9], [2f64.powi(-27), 1.5e8, 2f64.powi(-26)]);
                        assert_eq!(formed[3..6], [-50000000.000000015, 2f64.powi(-29), 25000000.000000007]);
                        assert_eq!(formed[9..], [49999999.999999985, -2f64.powi(-29), -24999999.999999993]);
                    }
                } else {
                    assert_eq!(formed[..3], axis.map(|v| v * 1.5e8));
                    assert_eq!(formed[6..9], formed[..3]);
                    assert_eq!(formed[3..6], moment);
                    assert_eq!(formed[9..], moment.map(|v| -v));
                }
            }
        }
    }
}

#[test]
fn a_full_load_does_not_round_away_a_point_or_partial_load() {
    let pipe = beam([2., 0., 0.], [0., 1., 0.], false);
    let whole = SpannedGlobalUniformLoad::full([3e80, 1e80, 0.]).unwrap();
    let half = SpannedGlobalUniformLoad::new([-4e80, 0., 0.], UniformLoadSpan::new(0., 0.5).unwrap()).unwrap();
    let point = GlobalPointForce::new(0.5, [0., -2e80, 0.]).unwrap();
    let small = GlobalPointForce::new(0.5, [2., -2., 0.]).unwrap();
    for line in [[whole, half], [half, whole]] {
        for points in [[point, small], [small, point]] {
            let actions = pipe.equivalent_global_nodal_loads_with_spans(&line, &points).unwrap();
            assert_eq!((actions[0], actions[1], actions[7]), (1., -1., -1.));
        }
    }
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
                let contract = if cfg!(swbpipe_replay) { "preview-physics-2" } else { "pressure-3" };
                assert_eq!(envelope.producer.semantic_contract_id,
                           format!("openpipestress.result_semantics/0.3.0/{contract}"));
                assert_eq!(envelope.numerical_quality.status, NumericalQualityStatus::Sensitive);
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

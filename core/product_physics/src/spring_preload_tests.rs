//! The preload law's unit tests (DEL-04-11 REQ-014).
//!
//! Wherever the formation check gives a member bound, the published support
//! action is the certified row (`certified_publication::support`), which
//! `tests/spring_preload_references.rs` examines. Without the bound the case
//! loop's binary64 action is published ([`super::with_cold_load`]); the
//! test-only `U4A_FORCE_BINARY64` hook withdraws the bound so that this path
//! is compared with the same frozen reference, on both routes and modes.
use crate::PreviewSolverMode;
use serde_json::Value;

#[path = "../tests/common/spring_preload_model.rs"]
mod model;
use model::{compare_block, document, model_of, reference, Route, ROUTES, UNHELD};

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];

fn binary64_solve(document: &Value, mode: PreviewSolverMode) -> Value {
    crate::U4A_FORCE_BINARY64.with(|flag| flag.set(true));
    let envelope = crate::run_linear_static_preview_value_with_mode(document.clone(), mode);
    crate::U4A_FORCE_BINARY64.with(|flag| flag.set(false));
    serde_json::to_value(envelope.expect("the entry accepts the document")).unwrap()
}

/// The frozen preload reference (`validation/references/hanger_sizing/preload.json`)
/// on the binary64 support-action path, every unheld case, both routes and modes.
#[test]
fn the_binary64_support_action_carries_the_cold_load() {
    let reference = reference();
    for case_id in UNHELD {
        let (_, case) = model_of(&reference, case_id);
        for route in ROUTES {
            for mode in MODES {
                let what = format!("{case_id} {route:?} {mode:?} binary64");
                let envelope = binary64_solve(&document(case_id, route, crate::MODEL_SCHEMA_VERSION), mode);
                assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{what}: {:#?}", envelope["diagnostics"]);
                compare_block(&envelope, &case["expected"], &what);
            }
        }
    }
}

/// The source recovery (`source_recovery`) with the preload: its force fold must equal
/// the live case force, which carries the preload term (`add_loads`), and its support
/// row is F_cold - k·u. The recovery is entered directly, as its own fixture does, on
/// that fixture's two-node cantilever
/// (`fixtures/product_preview/numerical_sensitive_torsion_model.json`) with a variable
/// spring hanger added at the tip on UZ (k = 2e5 N/m, F_cold = 500 N) and P = -300 N on
/// UZ at the tip. Oracle, by statics, independent of the product: the tip's vertical
/// stiffness is k_b = 3EI/L³ (Euler-Bernoulli cantilever, D = 0.2 m, t = 0.01 m,
/// E = 2e11 Pa, L = 2 m), the spring adds k in parallel and the cold load adds F_cold to
/// the load, so u = (P + F_cold)/(k_b + k), and the spring publishes F_cold - k·u.
#[test]
fn the_source_recovery_carries_the_cold_load_in_its_force_and_support_row() {
    let (k, cold, load) = (2.0e5, 500.0, -300.0);
    let mut document: Value = serde_json::from_str(include_str!("../../../fixtures/product_preview/numerical_sensitive_torsion_model.json")).unwrap();
    let q = |value: f64, unit: &str| serde_json::json!({"value": value, "unit": unit});
    document["supports"].as_array_mut().unwrap().push(serde_json::json!({"id": "hanger", "node": "tip", "family": "variable_spring_hanger", "restraints": ["UZ"],
        "hanger": {"hanger_type": "variable_spring_hanger", "stiffness": {"dof": "UZ", "value": q(k, "N/m")},
            "installed_load": q(cold, "N"), "cold_load": q(cold, "N"), "hot_load": q(cold, "N"), "travel_range": q(0.05, "m"), "source_reference": "invented"},
        "provenance": "invented"}));
    document["load_cases"][0]["primitive_loads"] = serde_json::json!([{"id": "down", "category": "concentrated_force", "dimension": "force", "direction": "global_z",
        "magnitude": q(load, "N"), "target": {"type": "node", "node": "tip"}, "provenance": "invented"}]);
    let model: crate::PreviewModel = serde_json::from_value(document).unwrap();
    let mut diagnostics = Vec::new();
    let built = crate::build_model(&model, &model.materials, &mut diagnostics).unwrap();
    let boundary = crate::prepare_boundary(built.nodes.len(), &built.supports);
    let mut stiffness = crate::assemble_global_stiffness_with_connectors(built.nodes.len(), &built.frame_elements, &built.connectors).unwrap();
    for spring in &boundary.springs {
        let dof = spring.node_dof.global_index();
        stiffness[dof][dof] += spring.stiffness.value;
    }
    let load_case = &model.load_cases[0];
    let primitives = crate::build_load_case_primitive_loads(&model, load_case, &mut diagnostics);
    let loads = crate::prepare_loads(built.nodes.len(), built.pipes.len(), &primitives);
    let mut ledger = crate::case_force_ledger(&model, &built, &loads, &std::collections::HashMap::new(), &[], None, &load_case.id, &mut diagnostics);
    super::add_loads(&mut ledger, &model);
    let force = ledger.finish(built.nodes.len() * crate::DOF_PER_NODE).unwrap();
    let prescribed: Vec<_> = boundary.restrained_dofs.iter().map(|&d| (d, 0.0)).collect();
    let free: Vec<usize> = (0..force.len()).filter(|d| !boundary.restrained_dofs.contains(d)).collect();
    let input = crate::source_recovery::Input {
        model: &model, built: &built, stiffness: &stiffness, force: &force, free: &free, prescribed: &prescribed,
        spring_entries: &boundary.springs, load_case, load_application: &loads, thermal_loads: &[], load_state: None,
    };
    let recovery = crate::source_recovery::solve_ordinary(input, Default::default(), open_pipe_stress_frame_kernel::ForceScale::UNSCALED)
        .unwrap_or_else(|failure| panic!("{failure:?}"));
    let (d, t, e, l) = (0.2_f64, 0.01_f64, 2.0e11_f64, 2.0_f64);
    let i = std::f64::consts::PI * (d.powi(4) - (d - 2.0 * t).powi(4)) / 64.0;
    let k_b = 3.0 * e * i / l.powi(3);
    let u = (load + cold) / (k_b + k);
    let action = recovery.support_actions().iter().find(|a| a.support_id == "hanger").unwrap();
    model::assert_close(action.values[2], cold - k * u, "recovered hanger force");
    // Published nodal translations are in millimetres; the tip is node 1.
    model::assert_close(recovery.published_nodal_components()[6 + 2] / 1000.0, u, "recovered tip UZ");
}

#[test]
fn each_not_applied_reason_has_its_fixed_token() {
    use super::NotApplied as N;
    use crate::FrameDof;
    let pinned = [
        (N::NonlinearRecord, "nonlinear_record"),
        (N::ColdLoadMissing, "cold_load_missing"),
        (N::ColdLoadNotPositive, "cold_load_not_positive"),
        (N::StiffnessDofUnreadable, "stiffness_dof_unreadable"),
        (N::RotationalDof(FrameDof::Ry), "rotational_dof"),
        (N::UnknownNode, "unknown_node"),
    ];
    for (reason, token) in &pinned {
        assert_eq!(reason.token(), *token);
    }
    // No payload enters the token.
    assert_eq!(N::RotationalDof(FrameDof::Rx).token(), N::RotationalDof(FrameDof::Rz).token());
}

/// The retained sub-route declines a model with a variable spring hanger by the supports
/// rule's hanger reason (D1, `AdmissionLaw::domain`), forms no successor, and publishes
/// the ordinary result byte for byte, which carries the preload (P-A's SH-3 applies the
/// reference's 6000 N).
#[test]
fn the_retained_sub_route_declines_a_hanger_by_its_hanger_reason() {
    use crate::retained_memory::{AdmissionRefusal, D1Clause, FamilyFact};
    let hanger = Some(AdmissionRefusal::Family(D1Clause::Supports, FamilyFact::Hanger));
    let document = document("PA-WT", Route::PressureFree, crate::MODEL_SCHEMA_VERSION);
    for mode in MODES {
        let ordinary = crate::run_linear_static_preview_value_with_mode(document.clone(), mode).unwrap();
        let retained = crate::run_linear_static_preview_value_with_retained_direct(document.clone(), mode, crate::RetainedByteLimit::new(12_884_901_888)).unwrap();
        let law = retained.admission().expect("the census ran").law();
        assert_eq!(law.domain, hanger, "{mode:?}: the request is outside D1 for its hanger");
        if matches!(law.refusal, Some(AdmissionRefusal::Family(..))) {
            assert_eq!(law.refusal, hanger, "{mode:?}");
        }
        assert!(law.refusal.is_some(), "{mode:?}: admitted");
        assert!(retained.successor().is_none(), "{mode:?}");
        assert_eq!(serde_json::to_vec(retained.envelope()).unwrap(), serde_json::to_vec(&ordinary).unwrap(), "{mode:?}");
        let ordinary = serde_json::to_value(&ordinary).unwrap();
        model::assert_close(model::applied(&ordinary, "SH-3"), 6000.0, &format!("{mode:?}"));
    }
}

/// The demo's one combination, `combination:C-OPER-ALT` (mechanics, `load:L-100`
/// factor 1.0 and `load:L-200` factor 0.5), on the demo without its nonlinear
/// supports, for three tests in `lib.rs`. Its only fixed-load source is
/// `support:SH-140`, a variable spring hanger whose 430 N cold load is applied in
/// every case; `support:CE-120` declares no restraint DOF and is not consumed. By
/// the count rule of DEL-05-02 (Scope "Fixed-load count", REQ-011), worked by hand: a
/// load case has κ = 1, so κ = 1.0·1 + 0.5·1 = 1.5, which differs from 1 by more than
/// 64 epsilon; its operands are load cases, none withheld; no nonlinear support
/// remains; it is not a subtraction or envelope. It is withheld whole, by name, under
/// the unit factor-sum code with the message naming the spring, and publishes no
/// row, so no note about its stress maxima either.
///
/// Its twin, the same document with the first factor 0.5, has κ = 0.5·1 + 0.5·1 = 1
/// exactly and is admitted (the cold load counted once); it keeps the combination
/// algebra tested. Returns (the demo's result, the twin's result).
pub(crate) fn c_oper_alt_withheld_and_its_unit_twin(
    input: crate::LinearStaticPreviewRequest,
) -> (crate::MechanicsEnvelope, crate::MechanicsEnvelope) {
    const CODE: &str = "CONSTANT_EFFORT_COMBINATION_REQUIRES_SOLVE";
    const TEXT: &str = "Combination withheld: a variable spring hanger's cold load would be counted by the sum of factors instead of once.";
    let mut twin = input.clone();
    assert_eq!(twin.model.combinations.len(), 1);
    let combination = &mut twin.model.combinations[0];
    assert_eq!(combination.id, "combination:C-OPER-ALT");
    let factors: Vec<(&str, f64)> = combination.terms.iter().map(|t| (t.load_case.as_str(), t.factor)).collect();
    assert_eq!(factors, vec![("load:L-100", 1.0), ("load:L-200", 0.5)]);
    combination.terms[0].factor = 0.5;

    let withheld = crate::run_linear_static_preview(input);
    assert_eq!(withheld.status.mechanics, "MECHANICS_SOLVED", "{:?}", withheld.diagnostics);
    let gate: Vec<_> = withheld.diagnostics.iter().filter(|item| item.code == CODE).collect();
    assert_eq!(gate.len(), 1, "factor sum 1.5 withholds C-OPER-ALT once: {:?}", withheld.diagnostics);
    assert_eq!(gate[0].affected_refs, vec!["combination:C-OPER-ALT".to_string()]);
    assert_eq!(gate[0].message, TEXT);
    assert!(!withheld.results.iter().any(|item| item.basis_ref.as_ref().is_some_and(|b| b.ref_type == "combination")));
    assert!(!withheld.diagnostics.iter().any(|item| item.code == "COMBINATION_STRESS_MAXIMUM_UNAVAILABLE"));

    let unit = crate::run_linear_static_preview(twin);
    assert_eq!(unit.status.mechanics, "MECHANICS_SOLVED", "{:?}", unit.diagnostics);
    assert!(!unit.diagnostics.iter().any(|item| item.code == CODE), "factor sum 1 is admitted: {:?}", unit.diagnostics);
    (withheld, unit)
}

/// DEL-04-03 REQ-014: n, the line along which a hanger pushes the pipe, does not depend on
/// the scale of its authored direction, because it is taken from the canonical power-of-two
/// scaling the skew basis builds the stiffness from (`restraint_basis::SkewDirection`): bit
/// for bit at a power-of-two scale, and to the rounding of the scaled components (a few ulps)
/// at any other, where plain squaring under- or overflows at 1e-200 and 1e200. The scales
/// 1e200 and 2^1000 cannot reach a solve through a document (the entry refuses an integral
/// float beyond 2^53), so they are shown here on the routine; 1e-200 is shown through the
/// entry in `tests/directed_hanger.rs`.
/// A direction with no usable n has none: the record rules and the skew admission refuse
/// it by name before any site reads it.
#[test]
fn a_hanger_direction_has_one_unit_vector_at_every_scale() {
    let bits = |n: [f64; 3]| n.map(f64::to_bits);
    for unit in [[1.0, 0.0, 1.0], [3.0, 0.0, 4.0], [0.0, 0.0, -1.0], [-2.0, 3.0, 6.0], [0.0, 1.0, 0.0]] {
        let n = super::unit_direction(unit).expect("a usable direction");
        for scale in [2f64.powi(-1000), 2f64.powi(1000), 2f64.powi(-530) * 2f64.powi(-530), 0.5] {
            let scaled = unit.map(|c| c * scale);
            assert_eq!(bits(super::unit_direction(scaled).expect("a usable direction")), bits(n), "{unit:?} x {scale:e}");
        }
        for scale in [1e-200, 1e200, 1e-300, 1e300, 0.1, 7.0] {
            let scaled = unit.map(|c| c * scale);
            let m = super::unit_direction(scaled).expect("a usable direction");
            for c in 0..3 {
                assert!((m[c] - n[c]).abs() <= 4.0 * f64::EPSILON, "{unit:?} x {scale:e}: component {c} {} vs {}", m[c], n[c]);
            }
        }
        let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        assert!((length - 1.0).abs() <= 4.0 * f64::EPSILON, "{unit:?}: |n| = {length}");
        for c in 0..3 {
            assert_eq!(n[c].signum() == unit[c].signum() || unit[c] == 0.0, true, "{unit:?} sign of component {c}");
        }
    }
    // An axis-aligned direction is exactly its axis with its sign, however small.
    assert_eq!(super::unit_direction([0.0, 0.0, -5e-324]), Some([0.0, 0.0, -1.0]));
    assert_eq!(super::unit_direction([0.0, 1e-300, 0.0]), Some([0.0, 1.0, 0.0]));
    // The reference's own values: (1, 0, 1)/sqrt(2) and (3, 0, 4)/5, correctly rounded.
    assert_eq!(super::unit_direction([1.0, 0.0, 1.0]), Some([1.0 / 2f64.sqrt(), 0.0, 1.0 / 2f64.sqrt()]));
    assert_eq!(super::unit_direction([3.0, 0.0, 4.0]), Some([0.6, 0.0, 0.8]));
    // No n: zero, not finite, a subnormal canonical component.
    assert_eq!(super::unit_direction([0.0, 0.0, 0.0]), None);
    assert_eq!(super::unit_direction([f64::NAN, 0.0, 1.0]), None);
    assert_eq!(super::unit_direction([f64::INFINITY, 0.0, 1.0]), None);
    assert_eq!(super::unit_direction([5e-324, 0.0, 1.0]), None);
}

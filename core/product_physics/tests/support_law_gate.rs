//! The nonlinear support law gate through the product's value entry (DEL-04-07).
//!
//! Two kinds of test, said of each:
//! - **Untouched where right** (`committed_nonlinear_documents_publish_untouched`):
//!   every committed request with nonlinear supports that solves is published and
//!   carries no `NONLINEAR_SUPPORT_LAW_UNMET`.
//! - **LIM-048's shared-DOF arrangements** (`shared_dof_arrangements_publish_each_member_s_own_force`):
//!   nonlinear supports sharing a node and DOF (a group) publish each member's own
//!   force on both routes, with no withheld attribution; each arrangement publishes
//!   the one state the laws allow, with each member's force as hand statics gives it.
//!   A started state the laws do not allow settles to the lawful one before the gate.
//!
//! The refusal of each law on each route, on altered rows that need no defect of
//! the product, is in `src/support_law_gate_tests.rs`.
use open_pipe_stress_product_physics::{run_linear_static_preview_value_with_mode, PreviewSolverMode, MODEL_SCHEMA_VERSION, SUPPORT_LAW_PROBE};
use serde_json::{json, Value};

const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];
const CODE: &str = "NONLINEAR_SUPPORT_LAW_UNMET";
const PROV: &str = "support_law_gate_test_invented";

fn solve(document: &Value, mode: PreviewSolverMode) -> Value {
    serde_json::to_value(run_linear_static_preview_value_with_mode(document.clone(), mode).expect("the entry accepts the document")).unwrap()
}

fn law_codes(envelope: &Value) -> Vec<&Value> {
    envelope["diagnostics"].as_array().unwrap().iter().filter(|d| d["code"] == CODE).collect()
}

/// The committed requests with nonlinear supports that the value entry admits
/// (an older document version is re-versioned as the reference tests do, and
/// nothing else is changed): (file, solved cases expected to carry state rows).
const COMMITTED: &[&str] = &[
    "validation/references/kd5_nonlinear/f1_request.json",
    "validation/references/kd5_nonlinear/f1_explicit_request.json",
    "validation/references/kd5_nonlinear/f1_mu0_request.json",
    "validation/references/kd5_nonlinear/f2_request.json",
    "validation/references/kd5_nonlinear/u1_request.json",
    "validation/references/kd5_nonlinear/u1_rx_request.json",
    "validation/references/kd5_nonlinear/u1_spring_request.json",
    "validation/references/kd5_nonlinear_preload/u1_preload_request.json",
    "validation/references/kd5_nonlinear_preload/u1_spring_twin_request.json",
    "validation/references/pf_timoshenko/requests/PFT-NL-FRICTION-EULER-BERNOULLI.request.json",
    "validation/references/pf_timoshenko/requests/PFT-NL-FRICTION-TIMOSHENKO.request.json",
    "validation/references/pf_timoshenko/requests/PFT-NL-GAP-EULER-BERNOULLI.request.json",
    "validation/references/pf_timoshenko/requests/PFT-NL-GAP-TIMOSHENKO.request.json",
    "validation/references/pf_timoshenko/requests/PFT-NL-ONEWAY-EULER-BERNOULLI.request.json",
    "validation/references/pf_timoshenko/requests/PFT-NL-ONEWAY-TIMOSHENKO.request.json",
    "validation/references/rt_a3_s6/requests/c1.json",
    "validation/references/rt_a3_s6/requests/c1_gap.json",
    "validation/references/rt_a3_s6/requests/c1_ls.json",
    "validation/references/rt_a3_s6/requests/c1_tied.json",
    "validation/references/rt_a3_s6/requests/c1_timoshenko.json",
    "validation/references/rt_a3_s6/requests/ls1_a1.json",
    "validation/references/rt_a3_s6/requests/ls1_c5.json",
    "validation/references/rt_a3_s6/requests/ls1_c5_timoshenko.json",
    "validation/references/rt_a3_s6/requests/ls1_d3.json",
    "validation/references/rt_a3_s6/requests/ls1_d3_timoshenko.json",
    "validation/references/inverse_norm_witness/requests/one_way_negative.request.json",
    "validation/references/inverse_norm_witness/requests/one_way_positive.request.json",
    "validation/references/w16_nonlinear_motion/requests/a2.json",
    "validation/references/w16_nonlinear_motion/requests/a2_translated.json",
    "validation/references/w16_nonlinear_motion/requests/a3.json",
    "validation/references/w16_nonlinear_motion/requests/b1.json",
    "validation/references/w16_nonlinear_motion/requests/b1_rot.json",
    "validation/references/w16_nonlinear_motion/requests/b1_spring.json",
    "validation/references/w16_nonlinear_motion/requests/b1_translated.json",
    "validation/references/w16_nonlinear_motion/requests/b2.json",
    "validation/references/w16_nonlinear_motion/requests/b2_negative_clearance.json",
    "validation/references/w16_nonlinear_motion/requests/b2_positive.json",
    "validation/references/w16_nonlinear_motion/requests/b2_translated.json",
    "validation/references/w16_nonlinear_motion/requests/b3.json",
    "validation/references/w16_nonlinear_motion/requests/b3_explicit.json",
    "validation/references/w16_nonlinear_motion/requests/b3_px.json",
    "validation/references/w16_nonlinear_motion/requests/b3_translated.json",
    "validation/references/w16_nonlinear_motion/requests/c5.json",
    "validation/references/w16_nonlinear_motion/requests/c5_translated.json",
    "validation/references/w16_nonlinear_motion/requests/c7.json",
    "validation/references/w16_nonlinear_motion/requests/d1.json",
    "validation/references/w16_nonlinear_motion/requests/d1_translated.json",
    "validation/references/w16_nonlinear_motion/requests/d2.json",
    "validation/references/w16_nonlinear_motion/requests/d3.json",
    "fixtures/results/modal_state_friction_sliding.request.json",
    "fixtures/results/modal_state_one_way_pressed.request.json",
    "fixtures/results/rt_a3_s6_c1_correction_unavailable.json",
];

/// A committed request that main refuses in one mode for a reason of its own (the
/// sparse loop does not converge): the gate is not reached there and adds nothing.
const REFUSED_BEFORE_THE_GATE: &[(&str, PreviewSolverMode)] = &[("validation/references/rt_a3_s6/requests/ls1_a1.json", PreviewSolverMode::SparseInteractive)];

#[test]
fn committed_nonlinear_documents_publish_untouched() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut published = 0;
    for file in COMMITTED {
        let text = std::fs::read_to_string(root.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        let mut request: Value = serde_json::from_str(&text).unwrap();
        if request.get("request").is_some() {
            request = request["request"].clone();
        }
        let mut document = json!({"model": request["model"].clone(), "materials": request.get("materials").cloned().unwrap_or(json!([]))});
        document["model"]["schema_version"] = json!(MODEL_SCHEMA_VERSION);
        for mode in MODES {
            let envelope = solve(&document, mode);
            assert!(law_codes(&envelope).is_empty(), "{file} [{mode:?}]: {:?}", law_codes(&envelope));
            if REFUSED_BEFORE_THE_GATE.contains(&(*file, mode)) {
                assert!(envelope["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "NONLINEAR_SUPPORT_NONCONVERGENCE"), "{file} [{mode:?}]");
                continue;
            }
            assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{file} [{mode:?}]");
            let states = envelope["results"].as_array().unwrap().iter().filter(|r| r["kind"] == "nonlinear_support_active_set_state_code").count();
            assert!(states > 0, "{file} [{mode:?}]: the gate judged no support");
            published += 1;
        }
    }
    assert_eq!(published, 2 * COMMITTED.len() - REFUSED_BEFORE_THE_GATE.len());
}

/// A frictionless or all but frictionless slider with a bearing normal is the
/// friction law's own answer, published as today (round two, C, Agent 0's
/// decision: no law refuses a zero capacity): the held-status reader corpus's
/// `h15c_zero_limit` (a coefficient of 5e-324 on an entered 0.25 N, sliding with
/// zero force), a desktop fixture; kd5 `f1_mu0` (a coefficient of 0) is among
/// `COMMITTED` above.
#[test]
fn a_slider_of_zero_capacity_on_a_bearing_normal_publishes() {
    let corpus: Value = serde_json::from_str(include_str!("../../../fixtures/results/preview_physics_held_status_corpus.json")).unwrap();
    let entry = corpus["documents"].as_array().unwrap().iter().find(|d| d["name"] == "h15c_zero_limit").unwrap();
    let document = json!({"model": entry["model"].clone(), "materials": json!([])});
    let state = |envelope: &Value, case: &str| {
        envelope["results"].as_array().unwrap().iter().find(|r| r["kind"] == "nonlinear_support_active_set_state_code" && r["entity_ref"] == "support:t" && r["basis_ref"]["ref_id"] == case).map(|r| r["value"].as_f64().unwrap())
    };
    for mode in MODES {
        let envelope = solve(&document, mode);
        assert!(law_codes(&envelope).is_empty(), "[{mode:?}]: {:?}", law_codes(&envelope));
        assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "[{mode:?}]");
        for case in ["case:S", "case:O"] {
            assert_eq!(state(&envelope, case), state(&entry["document"], case), "{case} [{mode:?}]");
        }
    }
}

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

/// An invented 1 m cantilever, its nonlinear supports at the tip (as in the unit
/// tests), on either route.
fn document(exact: bool, span: f64, supports: Vec<Value>, loads: &[(&str, f64)]) -> Value {
    let mut section = json!({"outside_diameter": q(0.12, "m"), "wall_thickness": q(0.01, "m")});
    let mut material = json!({"id": "material:m", "elastic_modulus": q(200e9, "Pa"), "provenance": PROV});
    if exact {
        section["mill_tolerance"] = q(0.0, "m");
        section["corrosion_allowance"] = q(0.0, "m");
        material["constitutive_basis"] = json!("homogeneous_isotropic_E_nu_v1");
        material["poisson_ratio"] = q(0.25, "1");
    } else {
        material["shear_modulus"] = q(80e9, "Pa");
    }
    let mut all = vec![json!({"id": "support:root", "node": "node:0", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV})];
    all.extend(supports.into_iter().map(|spec| json!({"id": spec["id"], "node": "node:1", "family": "nonlinear", "restraints": [], "provenance": PROV, "nonlinear": spec["nonlinear"]})));
    let loads: Vec<Value> = loads.iter().enumerate().map(|(i, (axis, f))| json!({"id": format!("load:{i}"), "category": "concentrated_force",
        "target": {"type": "node", "node": "node:1"}, "direction": format!("global_{axis}"), "magnitude": q(*f, "N"), "dimension": "force", "provenance": PROV})).collect();
    let mut case = json!({"id": "case:c", "primitive_loads": loads, "provenance": PROV});
    let mut model = json!({"schema_version": MODEL_SCHEMA_VERSION, "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "project:law", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": [{"id": "node:0", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": PROV}, {"id": "node:1", "position": {"x": span, "y": 0.0, "z": 0.0}, "provenance": PROV}],
        "pipe_segments": [{"id": "pipe:0-1", "from": "node:0", "to": "node:1", "section": section, "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV}],
        "materials": [material], "supports": all, "components": [], "load_cases": [], "combinations": []});
    if exact {
        model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
        case["pressure_regions"] = json!([]);
    }
    model["load_cases"] = json!([case]);
    json!({"model": model, "materials": []})
}

fn nl(id: &str, spec: Value) -> Value {
    json!({"id": id, "nonlinear": spec})
}

/// THE REASON the withheld linear source's guard is UNREACHABLE THROUGH THE MODEL BUILD
/// TODAY. The guard (core/reporting/result_export/src/support_law.rs:
/// a second rigid or nonlinear holder on the source's degree of freedom is a case the
/// check cannot judge, and is refused) is reachable by no model while the model build
/// refuses both arrangements that would give it. This pins both refusals through the
/// product, on both routes and in both modes, so that if validation ever admits either
/// a test fails and the guard's reach is known: two rigid guides on one degree of
/// freedom (SUPPORT_INPUT_INVALID, "restrained DOF ... is repeated"), and a rigid guide
/// beside a one-way support on it (SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT), each with a
/// friction support whose normal is derived from the guide.
#[test]
fn the_model_build_refuses_what_the_linear_source_guard_judges() {
    let shoe = nl("support:shoe", json!({"behavior": "friction", "dof": "UX", "initial_state": "sticking", "friction_coefficient": q(0.3, "1"), "normal_reaction_source": {"support_ref": "support:guide-1", "dof": "UY"}}));
    let rest = nl("support:rest", json!({"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}));
    let guide = |id: &str| json!({"id": id, "node": "node:1", "family": "guide", "restraints": ["UY"], "provenance": PROV});
    let loads = [("y", -1000.0), ("x", 100.0)];
    for exact in [false, true] {
        for mode in MODES {
            let codes = |doc: &Value| -> Vec<(String, String)> {
                let out = solve(doc, mode);
                assert_ne!(out["status"]["mechanics"], "MECHANICS_SOLVED", "{doc}");
                out["diagnostics"].as_array().unwrap().iter().filter(|d| d["severity"] == "blocking").map(|d| (d["code"].as_str().unwrap().to_string(), d["message"].as_str().unwrap().to_string())).collect()
            };
            let mut two = document(exact, 1.0, vec![shoe.clone()], &loads);
            two["model"]["supports"].as_array_mut().unwrap().extend([guide("support:guide-1"), guide("support:guide-2")]);
            let found = codes(&two);
            assert!(found.iter().any(|(c, m)| c == "SUPPORT_INPUT_INVALID" && m.contains("is repeated")), "two guides [exact {exact}, {mode:?}]: {found:?}");
            let mut beside = document(exact, 1.0, vec![shoe.clone(), rest.clone()], &loads);
            beside["model"]["supports"].as_array_mut().unwrap().push(guide("support:guide-1"));
            let found = codes(&beside);
            assert!(found.iter().any(|(c, _)| c == "SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT"), "a guide beside a one-way [exact {exact}, {mode:?}]: {found:?}");
        }
    }
}

/// LIM-048's arrangements: a rest and a hold-down on one DOF; a two-sided
/// clearance (two opposed 1 mm gaps) with 50 kN across, as its entry gives it; and
/// a shoe beside a gap, the admissibility sweep's smallest wrong state, started
/// sticking and started sliding (a start the laws do not allow).
fn arrangements(exact: bool) -> Vec<(&'static str, Value)> {
    let rest_hold = vec![
        nl("support:rest", json!({"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"})),
        nl("support:hold-down", json!({"behavior": "lift_off", "dof": "UY", "initial_state": "inactive", "contact_when": "negative_reaction"})),
    ];
    let guide = |dof: &str| vec![
        nl("support:guide-neg", json!({"behavior": "gap", "dof": dof, "initial_state": "inactive", "closes_when": "negative_displacement", "gap": q(0.001, "m")})),
        nl("support:guide-pos", json!({"behavior": "gap", "dof": dof, "initial_state": "inactive", "closes_when": "positive_displacement", "gap": q(0.001, "m")})),
    ];
    // The sweep's smallest wrong state: a 6 m cantilever, a 2 mm gap closing upward and
    // a shoe of 0.3 x 10 kN on UZ at its tip, 500 N up.
    let shoe = |start: &str| vec![
        nl("support:gap", json!({"behavior": "gap", "dof": "UZ", "initial_state": "inactive", "closes_when": "positive_displacement", "gap": q(0.002, "m")})),
        nl("support:shoe", json!({"behavior": "friction", "dof": "UZ", "initial_state": start, "friction_coefficient": q(0.3, "1"), "normal_reaction": q(10000.0, "N")})),
    ];
    vec![
        ("rest and hold-down", document(exact, 1.0, rest_hold, &[("y", 5000.0)])),
        ("two-sided clearance", document(exact, 1.0, guide("UZ"), &[("z", 50000.0)])),
        ("shoe beside a gap, started sticking", document(exact, 6.0, shoe("sticking"), &[("z", 500.0)])),
        ("shoe beside a gap, started sliding", document(exact, 6.0, shoe("sliding"), &[("z", 500.0)])),
    ]
}

/// Each arrangement, on both routes and in both modes, publishes the one state the
/// laws allow (the expected state and forces from hand statics of the invented
/// cantilever, not from the solver): the hold-down carries the 5 kN whole and the rest
/// is released; the positive gap closes and carries the load less the cantilever's own
/// stiffness over its 1 mm clearance (3 E I c / L^3), the negative one open; the shoe
/// sticks with the 500 N whole and the gap stays open, whether it was started sticking
/// or sliding. Nothing is withheld and the gate adds nothing.
#[test]
fn shared_dof_arrangements_publish_each_member_s_own_force() {
    let i = std::f64::consts::PI / 64.0 * (0.12f64.powi(4) - 0.10f64.powi(4));
    let clearance = -(50000.0 - 3.0 * 200e9 * i * 0.001 / 1.0f64.powi(3));
    let expected: [&[(&str, f64, f64)]; 4] = [
        &[("support:rest", 0.0, 0.0), ("support:hold-down", 1.0, -5000.0)],
        &[("support:guide-neg", 0.0, 0.0), ("support:guide-pos", 1.0, clearance)],
        &[("support:gap", 0.0, 0.0), ("support:shoe", 2.0, -500.0)],
        &[("support:gap", 0.0, 0.0), ("support:shoe", 2.0, -500.0)],
    ];
    for exact in [true, false] {
        for ((name, doc), want) in arrangements(exact).into_iter().zip(expected) {
            for mode in MODES {
                let envelope = solve(&doc, mode);
                let at = format!("{name} [exact {exact}, {mode:?}]");
                assert!(law_codes(&envelope).is_empty(), "{at}: {:?}", law_codes(&envelope));
                assert_eq!(envelope["status"]["mechanics"], "MECHANICS_SOLVED", "{at}");
                assert!(!envelope["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "SUPPORT_ACTION_ATTRIBUTION_WITHHELD"), "{at}");
                let row = |kind: &str, id: &str| {
                    envelope["results"].as_array().unwrap().iter().find(|r| r["kind"] == kind && r["entity_ref"] == id).map(|r| r["value"].as_f64().unwrap()).unwrap_or_else(|| panic!("{at}: no {kind} for {id}"))
                };
                for (id, state, force) in want {
                    assert_eq!(row("nonlinear_support_active_set_state_code", id), *state, "{at}: {id}");
                    let published = row("nonlinear_support_final_reaction", id);
                    assert!((published - force).abs() <= 1e-9 * 50000.0, "{at}: {id} published {published}, hand statics {force}");
                }
            }
        }
    }
}

/// The reviewer entry `support_law_probe` is opt-in: no dev-dependency enables it,
/// so the ordinary test build has no way to alter what the gate reads. A probe run
/// (`--features support-law-probe`) does not run this test.
#[cfg(not(feature = "support-law-probe"))]
#[test]
fn support_law_probe_is_off_in_the_ordinary_test_build() {
    assert!(!SUPPORT_LAW_PROBE, "product_physics was compiled with the support law probe in an ordinary test build");
}

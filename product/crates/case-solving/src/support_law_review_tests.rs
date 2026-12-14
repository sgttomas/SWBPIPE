//! The first independent review's cases of the nonlinear support law gate (PR 657,
//! round 1), each by the reviewer's own inputs: the document builder, supports,
//! loads and alterations below are the review's, carried into the product's tests
//! so that every defect it showed stays refused (or, for the case within the
//! tolerance, stays pinned as what it is).
use crate::support_law_gate::{GateCall, ALTERATION, RECORD};
use crate::{run_linear_static_preview_value_with_mode, PreviewSolverMode, ResultItem};
use open_pipe_stress_result_export::support_law::{Law, CODE};
use serde_json::{json, Value};

const STATE: &str = "nonlinear_support_active_set_state_code";
const FORCE: &str = "nonlinear_support_final_reaction";
const MOTION: &str = "nonlinear_support_final_displacement";
const COMPONENT: &str = "support_reaction_component_v2";
const PROVENANCE: &str = "independent PR 657 review";
const MODES: [PreviewSolverMode; 2] = [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny];

fn q(value: f64, unit: &str) -> Value {
    json!({"value": value, "unit": unit})
}

fn nonlinear(id: &str, node: &str, details: Value) -> Value {
    json!({"id": id, "node": node, "family": "nonlinear", "restraints": [], "nonlinear": details, "provenance": PROVENANCE})
}

fn gap(id: &str, dof: &str, direction: &str, clearance: f64) -> Value {
    nonlinear(id, "tip", json!({"behavior": "gap", "dof": dof, "initial_state": "inactive", "closes_when": direction, "gap": q(clearance, "m")}))
}

fn rest(id: &str, dof: &str, direction: &str) -> Value {
    nonlinear(id, "tip", json!({"behavior": "lift_off", "dof": dof, "initial_state": "active", "contact_when": direction}))
}

fn shoe(id: &str, dof: &str, capacity: f64, start: &str) -> Value {
    nonlinear(id, "tip", json!({"behavior": "friction", "dof": dof, "initial_state": start, "friction_coefficient": q(0.25, "1"), "normal_reaction": q(4.0 * capacity, "N")}))
}

/// The review's cantilever: root anchored, the tip at `tip` (m), OD 120 mm, wall
/// 10 mm, E 200 GPa; on the exact route its pressure contract with no region.
fn document(exact: bool, tip: [f64; 3], mut supports: Vec<Value>, loads: &[(&str, f64)]) -> Value {
    supports.insert(0, json!({"id": "root-anchor", "node": "root", "family": "anchor", "restraints": ["UX","UY","UZ","RX","RY","RZ"], "provenance": PROVENANCE}));
    let loads = loads
        .iter()
        .enumerate()
        .map(|(i, (direction, value))| {
            json!({"id": format!("load-{i}"), "category": "concentrated_force", "dimension": "force", "target": {"type": "node", "node": "tip"}, "direction": direction, "magnitude": q(*value, "N"), "provenance": PROVENANCE})
        })
        .collect::<Vec<_>>();
    let mut model = json!({
        "schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
        "project": {"id": "review-657", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
        "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
        "nodes": [{"id": "root", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": PROVENANCE},
                  {"id": "tip", "position": {"x": tip[0], "y": tip[1], "z": tip[2]}, "provenance": PROVENANCE}],
        "pipe_segments": [{"id": "leg", "from": "root", "to": "tip", "material": "steel", "section": {"outside_diameter": q(0.12,"m"), "wall_thickness": q(0.01,"m")}, "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROVENANCE}],
        "materials": [{"id": "steel", "elastic_modulus": q(200e9,"Pa"), "provenance": PROVENANCE}],
        "supports": supports, "components": [], "combinations": [],
        "load_cases": [{"id": "service", "primitive_loads": loads, "provenance": PROVENANCE}]
    });
    if exact {
        model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
        model["materials"][0]["constitutive_basis"] = json!("homogeneous_isotropic_E_nu_v1");
        model["materials"][0]["poisson_ratio"] = q(0.25, "1");
        model["pipe_segments"][0]["section"]["mill_tolerance"] = q(0.0, "m");
        model["pipe_segments"][0]["section"]["corrosion_allowance"] = q(0.0, "m");
        model["load_cases"][0]["pressure_regions"] = json!([]);
    } else {
        model["materials"][0]["shear_modulus"] = q(80e9, "Pa");
    }
    json!({"model": model, "materials": []})
}

/// Solves `doc` with `alter` (if any) installed on the gate: the envelope and the
/// gate's calls.
fn run(doc: &Value, mode: PreviewSolverMode, alter: Option<Box<dyn Fn(&mut Vec<ResultItem>, &mut Vec<f64>)>>) -> (Value, Vec<GateCall>) {
    RECORD.with(|r| r.borrow_mut().clear());
    ALTERATION.with(|a| {
        *a.borrow_mut() = alter.map(|f| Box::new(move |_: &str, held: bool, rows: &mut Vec<ResultItem>, reactions: &mut Vec<f64>| {
            assert!(!held);
            f(rows, reactions)
        }) as crate::support_law_gate::Alteration)
    });
    let out = run_linear_static_preview_value_with_mode(doc.clone(), mode).expect("the entry accepts the document");
    ALTERATION.with(|a| *a.borrow_mut() = None);
    let calls = RECORD.with(|r| std::mem::take(&mut *r.borrow_mut()));
    (serde_json::to_value(out).unwrap(), calls)
}

fn value(out: &Value, kind: &str, id: &str) -> f64 {
    out["results"].as_array().unwrap().iter().find(|r| r["kind"] == kind && r["entity_ref"] == id).unwrap_or_else(|| panic!("no {kind} of {id}"))["value"].as_f64().unwrap()
}

fn refused(out: &Value, label: &str) {
    assert_eq!(out["status"]["mechanics"], "MODEL_INCOMPLETE", "{label}: {}", out["diagnostics"]);
    assert!(out["results"].as_array().unwrap().is_empty(), "{label}");
    assert!(out["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == CODE && d["severity"] == "blocking"), "{label}: {}", out["diagnostics"]);
}

/// Finding 1: a 6 m cantilever, 500 N at the tip, a 2 mm positive gap and a 3,000 N
/// shoe started sliding on the tip's UZ, with (and without) a 125 N/m spring there.
/// Before PR 646 the solve published the impossible group (the gap closed and the
/// shoe sliding at 3,000 N, so the closed gap had to pull) and the gate refused it.
/// Since 646 the solve publishes the one lawful state (by independent statics: the
/// shoe sticks at -500 N, inside its 3,000 N, and the gap is open), and the gate
/// publishes it; the impossible group, written into those rows, is refused, with and
/// without the spring, in both modes.
#[test]
fn review_1_a_soft_parallel_spring_does_not_hide_an_impossible_group() {
    let clearance = 0.002;
    let load = 500.0;
    let bare = document(false, [6.0, 0.0, 0.0], vec![gap("stop", "UZ", "positive_displacement", clearance), shoe("shoe", "UZ", 3000.0, "sliding")], &[("global_z", load)]);
    let mut spring = bare.clone();
    spring["model"]["supports"].as_array_mut().unwrap().push(json!({
        "id": "parallel-spring", "node": "tip", "family": "spring", "restraints": ["UZ"],
        "stiffness": {"dof": "UZ", "value": q(125.0, "N/m")}, "provenance": PROVENANCE
    }));
    for mode in MODES {
        for (label, doc) in [("no spring", &bare), ("with the spring", &spring)] {
            let (out, calls) = run(doc, mode, None);
            published(&out, label);
            assert!(calls[0].laws.is_empty(), "{label}: {:?}", calls[0].laws);
            assert_eq!((value(&out, STATE, "shoe"), value(&out, FORCE, "shoe"), value(&out, STATE, "stop")), (2.0, -load, 0.0), "{label}");
            let (out, calls) = run(doc, mode, Some(Box::new(|rows, reactions| impossible_group(rows, reactions, ("stop", "shoe", "tip"), ("Fz", 8), 2.0, 3000.0))));
            refused(&out, label);
            assert!(calls[0].laws.contains(&Law::GroupInfeasible), "{label}: {:?}", calls[0].laws);
        }
    }
}

/// The impossible group the solve published before PR 646 at a stop beside a
/// shoe, written into the published rows of the right state: the stop closed at its
/// clearance (`clearance_mm`) and the shoe sliding at its `capacity` against a slip
/// the same way, the stop carrying the rest of the node total in reaction-vector
/// `slot`, so the node balances and the closed stop must pull.
fn impossible_group(rows: &mut [ResultItem], reactions: &mut [f64], (stop, shoe, node): (&str, &str, &str), (axis, slot): (&str, usize), clearance_mm: f64, capacity: f64) {
    let total = reactions[slot];
    set(rows, STATE, stop, 1.0);
    set(rows, STATE, shoe, 3.0);
    set(rows, FORCE, shoe, -capacity);
    component(rows, shoe, axis, -capacity);
    set(rows, FORCE, stop, total + capacity);
    component(rows, stop, axis, total + capacity);
    set_motion(rows, stop, node, clearance_mm);
    set_motion(rows, shoe, node, clearance_mm);
}

fn set(rows: &mut [ResultItem], kind: &str, entity: &str, value: f64) {
    rows.iter_mut().find(|r| r.kind == kind && r.entity_ref == entity).unwrap_or_else(|| panic!("no {kind} of {entity}")).value = value;
}

/// A support's displacement published in every row that states it: its own row and
/// its node's row at its DOF (part B of round two holds the two equal).
fn set_motion(rows: &mut [ResultItem], support: &str, node: &str, value: f64) {
    let dof = rows.iter().find(|r| r.kind == MOTION && r.entity_ref == support).and_then(|r| r.metadata.as_ref()).map(|m| m.location.to_ascii_uppercase()).unwrap_or_else(|| panic!("no displacement row of {support}"));
    let slot = ["UX", "UY", "UZ", "RX", "RY", "RZ"].iter().position(|d| *d == dof).unwrap_or_else(|| panic!("{support}: DOF {dof}"));
    for row in rows.iter_mut().filter(|r| (r.kind == MOTION && r.entity_ref == support) || (r.kind == crate::support_law_gate::NODAL[slot] && r.entity_ref == node)) {
        row.value = value;
    }
}

fn component(rows: &mut [ResultItem], entity: &str, name: &str, value: f64) {
    rows.iter_mut().find(|r| r.kind == COMPONENT && r.entity_ref == entity && r.metadata.as_ref().unwrap().component == name).unwrap_or_else(|| panic!("no {name} of {entity}")).value = value;
}

fn scale_of(out: &Value, unit: &str) -> f64 {
    out["results"].as_array().unwrap().iter().filter(|r| r["unit"] == unit).map(|r| r["value"].as_f64().unwrap().abs()).fold(0.0, f64::max)
}

fn published(out: &Value, label: &str) {
    assert_eq!(out["status"]["mechanics"], "MECHANICS_SOLVED", "{label}: {}", out["diagnostics"]);
    assert!(!out["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == CODE), "{label}");
}

/// Finding 3 (first review): the only support's state code set to 9 with a −3 N
/// force and total: the unknown state is a finding (it was dropped from judgment).
/// And its published Fy component set to +7 N beside a right final reaction: the
/// two rows of one force disagree (only the reaction row was read).
#[test]
fn review_1_an_unknown_state_and_a_disagreeing_component_are_refused() {
    for exact in [false, true] {
        for mode in MODES {
            let open = document(exact, [2.4, 0.0, 0.0], vec![gap("open", "UY", "negative_displacement", 0.02)], &[("global_y", 730.0)]);
            let (out, calls) = run(&open, mode, None);
            published(&out, "open gap");
            assert!(calls[0].laws.is_empty());
            let (out, calls) = run(&open, mode, Some(Box::new(|rows, reactions| {
                set(rows, STATE, "open", 9.0);
                set(rows, FORCE, "open", -3.0);
                reactions[7] = -3.0;
            })));
            refused(&out, "state code 9");
            assert_eq!(calls[0].laws, [Law::StateUnknown]);
            let (out, calls) = run(&open, mode, Some(Box::new(|rows, _| component(rows, "open", "Fy", 7.0))));
            refused(&out, "component +7 N");
            assert_eq!(calls[0].laws, [Law::ForceRowsDisagree]);
        }
    }
}

/// Finding 4 (first review): a released UX gap and two orthogonal 2 kN loads; the
/// anchor's resultant 2,828.427 N is the case's largest published force, on both
/// routes (the pressure-free scale now takes the magnitudes its render publishes).
/// A released force of 0.99 of the tolerance passes, 1.01 is refused, on both.
#[test]
fn review_1_the_pressure_free_scale_takes_the_published_magnitudes() {
    for mode in MODES {
        for exact in [false, true] {
            let doc = document(exact, [1.1, 0.0, 0.0], vec![gap("open", "UX", "negative_displacement", 0.01)], &[("global_y", 2000.0), ("global_z", 2000.0)]);
            let (out, _) = run(&doc, mode, None);
            published(&out, "released UX gap");
            let scale = scale_of(&out, "N");
            assert!((scale - value(&out, "support_reaction_force_magnitude_v2", "root-anchor")).abs() < 1e-8);
            for fraction in [0.99, 1.01] {
                let force = fraction * 1e-9 * scale;
                let (out, calls) = run(&doc, mode, Some(Box::new(move |rows, reactions| {
                    set(rows, FORCE, "open", force);
                    component(rows, "open", "Fx", force);
                    reactions[6] = force;
                })));
                if fraction < 1.0 {
                    published(&out, &format!("{fraction} exact={exact}"));
                } else {
                    refused(&out, &format!("{fraction} exact={exact}"));
                    assert!(calls[0].laws.contains(&Law::ReleasedCarriesForce), "{:?}", calls[0].laws);
                }
            }
        }
    }
}

/// Finding 5 (first review), pinned as what it is: on the exact route a lift-off
/// support and an open gap on UY of a 0.18 m cantilever, −0.00025 N on UY beside
/// 500 kN along X. Before PR 646 each published +0.00025 N (the shared-DOF
/// duplicate, within the check's tolerance of 1e-9 of the case's largest force, so
/// it published). Now the holder carries the load and the open gap none, and it
/// publishes. By hand statics: the holder fixes the tip's UY, where the only UY load
/// acts, so the beam takes no UY force and the holder carries the whole 0.00025 N.
#[test]
fn review_1_a_shared_load_within_the_tolerance_publishes() {
    let doc = document(true, [0.18, 0.0, 0.0], vec![rest("holder", "UY", "positive_reaction"), gap("open", "UY", "positive_displacement", 0.01)], &[("global_y", -2.5e-4), ("global_x", 5.0e5)]);
    for mode in MODES {
        let (out, _) = run(&doc, mode, None);
        published(&out, "within tolerance");
        let holder = value(&out, FORCE, "holder");
        assert_eq!(value(&out, STATE, "holder"), 1.0);
        assert_eq!(value(&out, STATE, "open"), 0.0);
        let tolerance = 1e-9 * scale_of(&out, "N");
        assert!((holder - 2.5e-4).abs() <= tolerance && value(&out, FORCE, "open").abs() <= tolerance, "holder {holder}, open {}", value(&out, FORCE, "open"));
        assert!(holder <= tolerance);
    }
}

/// Finding 2 (first review): two sliding shoes of 2 and 3 pN on the pressure-free
/// route at the 1,270 m member's free UX, one published slip reversed. The group's
/// point set with that slip reversed misses the total by about 4 pN, inside the
/// row's bound (about 1.4e-11 N), so the group law alone would admit it; the
/// reversed slip is refused first, because the two sliders' displacement rows and
/// the node's row at their DOF state one displacement and the reversal contradicts
/// them.
#[test]
fn review_1_two_sliders_with_one_slip_reversed_contradict_the_node_row() {
    let doc = document(false, [1270.0, 421.0, 193.0], vec![shoe("slider-a", "UX", 2.0e-12, "sliding"), shoe("slider-b", "UX", 3.0e-12, "sliding")], &[("global_z", 7.2e-7)]);
    for mode in MODES {
        let (out, calls) = run(&doc, mode, None);
        published(&out, "two sliders");
        let bound = calls[0].bounds[0].1.unwrap();
        let total = calls[0].totals[0].2.unwrap();
        let motion = value(&out, MOTION, "slider-a");
        let wrong = 2.0e-12_f64.copysign(motion) - 3.0e-12_f64.copysign(motion);
        let miss = (total - wrong).abs();
        eprintln!("review 1 two sliders {mode:?}: total {total:.6e}, wrong point {wrong:.6e}, miss {miss:.6e}, row bound {bound:.6e}, case tolerance {:.6e}", 1e-9 * scale_of(&out, "N"));
        assert!(miss > 1e-9 * scale_of(&out, "N") && miss < bound);
        // Round two, part B: one slider's slip reversed alone contradicts the node's
        // row, which the other slider at the same DOF also states; such rows are no
        // consistent publication and are refused by name before any group law.
        let (out, calls) = run(&doc, mode, Some(Box::new(move |rows, _| set_motion(rows, "slider-a", "tip", -motion))));
        refused(&out, "one slip reversed");
        assert_eq!(calls[0].laws, [Law::DisplacementRowsDisagree]);
    }
}

/// Each kind of linear support that can share a nonlinear support's degree of
/// freedom, by statics at the tip node: the nonlinear supports' total (support on
/// pipe) is the member's end force on the element less the applied load less the
/// linear support's own force on the pipe, each from the published rows and the
/// model; the gate's node total must equal it. A spring acts with its stiffness
/// (force −k·u); a variable spring hanger with its stiffness and its cold load, a
/// constant force on the pipe along the positive axis of its DOF (DEL-04-03 REQ-014,
/// DEL-04-11 REQ-014), so its force on the pipe is F_cold − k·u: here
/// 430 − 42,000·u, which at the closed gap's u = 0.002 m is 430 − 84 = 346 N; a
/// consumed constant-effort support with its constant load along its DOF. The cold
/// load and the constant-effort force are loads in the case's force, so the residual
/// at the tip's UZ, which the gate reads, is the gap's own force. The 6 m
/// cantilever's tip bears, 500 N up, on a gap closing at +2 mm, so every term is not
/// zero (the beam's end force, the linear support's force at 2 mm, the load); the
/// hanger's 430 N acts up with the load, so its gap closes too.
#[test]
fn review_linear_supports_sharing_a_dof_hand_checks() {
    let hanger = |k: f64| json!({"id": "hanger", "node": "tip", "family": "variable_spring_hanger", "restraints": [], "provenance": PROVENANCE,
        "hanger": {"hanger_type": "variable_spring_hanger", "cold_load": q(430.0, "N"), "hot_load": q(390.0, "N"), "installed_load": q(460.0, "N"),
            "load_side_review_reference": "invented_review_only_hot_cold_load_metadata", "manufacturer_reference": "invented_user_entered_variable_hanger_reference_no_catalog",
            "mechanics_consumption": "linear_spring_primitive_user_stiffness", "source_reference": "invented_user_entered_spring_hanger_values_no_catalog",
            "stiffness": {"dof": "UZ", "value": q(k, "N/m")}, "travel_range": q(0.045, "m")}});
    let constant = |load: f64| json!({"id": "constant", "node": "tip", "family": "constant_effort_support", "restraints": ["UZ"], "provenance": PROVENANCE,
        "hanger": {"hanger_type": "constant_effort_support", "constant_load": q(load, "N"),
            "load_side_review_reference": "review_only_constant_load_not_combined_as_load_effect", "manufacturer_reference": "invented_user_entered_constant_effort_reference_no_catalog",
            "mechanics_consumption": "load_side_review_only_no_global_solve_consumption", "source_reference": "invented_user_entered_constant_effort_values_no_catalog", "travel_range": q(0.04, "m")}});
    let spring = |k: f64| json!({"id": "spring", "node": "tip", "family": "spring", "restraints": ["UZ"], "stiffness": {"dof": "UZ", "value": q(k, "N/m")}, "provenance": PROVENANCE});
    let rest_up = gap("rest", "UZ", "positive_displacement", 0.002);
    // (label, linear support, its force on the pipe from the published tip UZ in m, a
    // load that closes the gap)
    let kinds: Vec<(&str, Value, Box<dyn Fn(f64) -> f64>, f64)> = vec![
        ("spring 125 N/m", spring(125.0), Box::new(|u| -125.0 * u), 500.0),
        ("spring 1e6 N/m", spring(1e6), Box::new(|u| -1e6 * u), 5000.0),
        ("variable spring hanger 42 kN/m, cold load 430 N", hanger(42_000.0), Box::new(|u| 430.0 - 42_000.0 * u), 500.0),
        ("constant-effort support 375 N", constant(375.0), Box::new(|_| 375.0), 500.0),
    ];
    for (label, linear, force_on_pipe, load) in &kinds {
        let load = *load;
        for exact in [false, true] {
            let doc = document(exact, [6.0, 0.0, 0.0], vec![rest_up.clone(), linear.clone()], &[("global_z", load)]);
            for mode in MODES {
                let (out, calls) = run(&doc, mode, None);
                published(&out, label);
                let u = out["results"].as_array().unwrap().iter().find(|r| r["kind"] == "global_nodal_displacement_z" && r["entity_ref"] == "tip").unwrap()["value"].as_f64().unwrap() / 1000.0;
                let end = out["results"].as_array().unwrap().iter()
                    .find(|r| r["kind"] == "element_global_end_force_v1" && r["entity_ref"] == "leg" && r["id"].as_str().unwrap().contains("end_j") && r["metadata"]["component"].as_str().unwrap().ends_with('z'))
                    .unwrap_or_else(|| panic!("no j-end Fz row"))["value"].as_f64().unwrap();
                let hand = end - load - force_on_pipe(u);
                let total = calls[0].totals[0].2.expect("formed");
                assert_eq!(value(&out, STATE, "rest"), 1.0, "{label}: the gap is closed");
                assert!((u - 0.002).abs() < 1e-12 && end.abs() > 1.0, "{label}: u {u}, end {end}");
                eprintln!("hand check {label} exact={exact} {mode:?}: u {u:.6e} m, end {end:.9}, linear {:.9}, hand {hand:.9}, gate {total:.9}", force_on_pipe(u));
                assert!((total - hand).abs() <= 1e-9 * load.abs(), "{label} exact={exact} {mode:?}: hand {hand} gate {total}");
                assert!((value(&out, FORCE, "rest") - total).abs() <= 1e-9 * load.abs());
            }
        }
    }
    // A rigid restraint or a snubber on the nonlinear support's DOF is refused by model
    // validation before any solve (so no group of an ordinary solve meets a rigid DOF).
    for linear in [json!({"id": "guide", "node": "tip", "family": "guide", "restraints": ["UZ"], "provenance": PROVENANCE}),
                   json!({"id": "snubber", "node": "tip", "family": "snubber", "restraints": ["UZ"], "provenance": PROVENANCE})] {
        for exact in [false, true] {
            let doc = document(exact, [6.0, 0.0, 0.0], vec![rest_up.clone(), linear.clone()], &[("global_z", 500.0)]);
            let (out, _) = run(&doc, PreviewSolverMode::SparseInteractive, None);
            assert_eq!(out["status"]["mechanics"], "MODEL_INCOMPLETE", "{linear}");
            assert!(out["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == "SUPPORT_LINEAR_NONLINEAR_DOF_CONFLICT"), "{linear}: {}", out["diagnostics"]);
        }
    }
}

/// The soft-spring witness with each other elastic kind in the spring's place, on
/// both routes and in both modes: since PR 646 the solve publishes the lawful state
/// (the shoe sticking, the stop open; my statics agrees), and the impossible group (a
/// closed gap beside a 3,000 N slider needing it to pull), written into those rows,
/// is refused.
#[test]
fn review_linear_supports_sharing_a_dof_pins() {
    let shared = |linear: Value, exact: bool| {
        let mut d = document(exact, [6.0, 0.0, 0.0], vec![gap("stop", "UZ", "positive_displacement", 0.002), shoe("shoe", "UZ", 3000.0, "sliding")], &[("global_z", 500.0)]);
        d["model"]["supports"].as_array_mut().unwrap().push(linear);
        d
    };
    let linears = [
        json!({"id": "spring", "node": "tip", "family": "spring", "restraints": ["UZ"], "stiffness": {"dof": "UZ", "value": q(125.0, "N/m")}, "provenance": PROVENANCE}),
        json!({"id": "hanger", "node": "tip", "family": "variable_spring_hanger", "restraints": [], "provenance": PROVENANCE,
            "hanger": {"hanger_type": "variable_spring_hanger", "cold_load": q(430.0, "N"), "hot_load": q(390.0, "N"), "installed_load": q(460.0, "N"),
                "load_side_review_reference": "invented_review_only_hot_cold_load_metadata", "manufacturer_reference": "invented_user_entered_variable_hanger_reference_no_catalog",
                "mechanics_consumption": "linear_spring_primitive_user_stiffness", "source_reference": "invented_user_entered_spring_hanger_values_no_catalog",
                "stiffness": {"dof": "UZ", "value": q(125.0, "N/m")}, "travel_range": q(0.045, "m")}}),
        json!({"id": "constant", "node": "tip", "family": "constant_effort_support", "restraints": ["UZ"], "provenance": PROVENANCE,
            "hanger": {"hanger_type": "constant_effort_support", "constant_load": q(20.0, "N"),
                "load_side_review_reference": "review_only_constant_load_not_combined_as_load_effect", "manufacturer_reference": "invented_user_entered_constant_effort_reference_no_catalog",
                "mechanics_consumption": "load_side_review_only_no_global_solve_consumption", "source_reference": "invented_user_entered_constant_effort_values_no_catalog", "travel_range": q(0.04, "m")}}),
    ];
    for linear in linears {
        for exact in [false, true] {
            for mode in MODES {
                let label = format!("{} exact={exact} {mode:?}", linear["family"]);
                let (out, calls) = run(&shared(linear.clone(), exact), mode, None);
                published(&out, &label);
                assert!(calls[0].laws.is_empty(), "{label}: {:?}", calls[0].laws);
                // The one lawful state, by independent statics: the shoe sticking with the gap
                // open. With the constant-effort support (whose 20 N load the lane's statics
                // do not model) by a hand step: the shoe then holds 520 N, inside its
                // 3,000 N, so sticking is still the one lawful state (Agent 0's ruling (c)).
                // With the variable spring hanger, whose 430 N cold load acts up on the pipe
                // (DEL-04-11 REQ-014), by the same hand step: sticking holds the tip at
                // u = 0, where the hanger's force is 430 − 125·0 = 430 N, so the shoe holds
                // 500 + 430 = 930 N, inside its 3,000 N; sticking is still the one lawful state.
                assert_eq!((value(&out, STATE, "shoe"), value(&out, STATE, "stop")), (2.0, 0.0), "{label}");
                let (out, calls) = run(&shared(linear.clone(), exact), mode, Some(Box::new(|rows, reactions| impossible_group(rows, reactions, ("stop", "shoe", "tip"), ("Fz", 8), 2.0, 3000.0))));
                refused(&out, &label);
                assert!(calls[0].laws.contains(&Law::GroupInfeasible), "{label}: {:?}", calls[0].laws);
            }
        }
    }
}

/// A variable spring hanger beside a one-way support on one DOF, on the pressure-free
/// route, through the gate, against the frozen independent reference
/// `validation/references/kd5_nonlinear_preload/u1_preload_oracle.json` (its generator
/// imports no product code): the request `u1_preload_request.json`, case
/// PRESSED-PRELOAD (−1000 N at C on UZ; SH-C k = 100 kN/m, F_cold = 430 N). The
/// oracle's one admissible state has the one-way support active with reaction 570 N
/// (= 1000 − 430, the hanger's cold load carrying 430 N of the load at u_C = 0) and
/// SH-C's force 430 N. The gate's node total at C's UZ is the nonlinear support's own
/// force, since the hanger's rate is in the stiffness and its cold load in the loads:
/// it must be the oracle's 570 N, as the one-way support's published reaction is,
/// and the hanger's published force the oracle's 430 N. Both modes.
#[test]
fn a_preloaded_hanger_beside_a_one_way_support_matches_the_frozen_preload_oracle_through_the_gate() {
    const REQUEST: &str = include_str!("../../../reference/validation/references/kd5_nonlinear_preload/u1_preload_request.json");
    const ORACLE: &str = include_str!("../../../reference/validation/references/kd5_nonlinear_preload/u1_preload_oracle.json");
    let oracle: Value = serde_json::from_str(ORACLE).unwrap();
    let state = &oracle["cases"]["load:PRESSED-PRELOAD"]["strict_states"][0];
    assert_eq!(state["states"]["support:NL-U"], "active");
    let pair = |v: &Value| (v[0].as_f64().unwrap(), v[1].as_f64().unwrap());
    let (r_lo, r_hi) = pair(&state["margins"]["support:NL-U"]["value"]);
    let (h_lo, h_hi) = pair(&state["hanger_force"]["support:SH-C"]["value"]);
    assert_eq!((r_lo, r_hi, h_lo, h_hi), (570.0, 570.0, 430.0, 430.0), "the oracle's exact values");
    let request: Value = serde_json::from_str(REQUEST).unwrap();
    let mut doc = json!({"model": request["model"].clone(), "materials": request.get("materials").cloned().unwrap_or(json!([]))});
    doc["model"]["schema_version"] = json!(crate::MODEL_SCHEMA_VERSION);
    doc["model"]["load_cases"].as_array_mut().unwrap().retain(|c| c["id"] == "load:PRESSED-PRELOAD");
    doc["model"]["combinations"] = json!([]);
    for mode in MODES {
        let (out, calls) = run(&doc, mode, None);
        published(&out, "u1 preload");
        assert_eq!(calls.len(), 1, "{mode:?}");
        assert!(calls[0].laws.is_empty(), "{mode:?}: {:?}", calls[0].laws);
        assert_eq!(value(&out, STATE, "support:NL-U"), 1.0, "{mode:?}: the one-way support is active");
        let total = calls[0].totals.iter().find(|(node, dof, _)| node == "node:C" && *dof == "UZ").unwrap_or_else(|| panic!("{mode:?}: {:?}", calls[0].totals)).2.expect("formed");
        assert!((total - r_lo).abs() <= 1e-9 * r_lo, "{mode:?}: gate total {total} against the oracle's {r_lo}");
        assert!((value(&out, FORCE, "support:NL-U") - r_lo).abs() <= 1e-9 * r_lo, "{mode:?}: published reaction");
        let hanger = out["results"].as_array().unwrap().iter()
            .find(|r| r["kind"] == COMPONENT && r["entity_ref"] == "support:SH-C" && r["metadata"]["component"] == "Fz").unwrap()["value"].as_f64().unwrap();
        assert!((hanger - h_lo).abs() <= 1e-9 * h_lo, "{mode:?}: hanger force {hanger} against the oracle's {h_lo}");
    }
}

/// The second review's cases, by its own inputs (its builder, supports and loads).
mod second {
    use super::{refused, run, published, MODES};
    use crate::{PreviewSolverMode, ResultItem};
    use open_pipe_stress_result_export::support_law::Law;
    use serde_json::{json, Value};

    const PROV: &str = "neon_pr657_r1_invented";
    const STATE: &str = "nonlinear_support_active_set_state_code";
    const DISPLACEMENT: &str = "nonlinear_support_final_displacement";
    const REACTION: &str = "nonlinear_support_final_reaction";
    const COMPONENT: &str = "support_reaction_component_v2";

    fn q(value: f64, unit: &str) -> Value {
        json!({"value": value, "unit": unit})
    }

    fn set_row(rows: &mut [ResultItem], kind: &str, entity: &str, value: f64) {
        rows.iter_mut().find(|r| r.kind == kind && r.entity_ref == entity).unwrap_or_else(|| panic!("missing row {kind} for {entity}")).value = value;
    }

    fn base_cantilever(exact: bool, tip: (f64, f64, f64), supports: Vec<Value>, loads: &[(&str, f64)]) -> Value {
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
        all.extend(supports);
        let loads: Vec<Value> = loads
            .iter()
            .enumerate()
            .map(|(i, (axis, f))| json!({"id": format!("load:{i}"), "category": "concentrated_force", "target": {"type": "node", "node": "node:1"}, "direction": format!("global_{axis}"), "magnitude": q(*f, "N"), "dimension": "force", "provenance": PROV}))
            .collect();
        let mut case = json!({"id": "case:c", "primitive_loads": loads, "provenance": PROV});
        let mut model = json!({
            "schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
            "project": {"id": "project:r1", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
            "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
            "nodes": [{"id": "node:0", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": PROV}, {"id": "node:1", "position": {"x": tip.0, "y": tip.1, "z": tip.2}, "provenance": PROV}],
            "pipe_segments": [{"id": "pipe:0-1", "from": "node:0", "to": "node:1", "section": section, "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV}],
            "materials": [material], "supports": all, "components": [], "load_cases": [], "combinations": []
        });
        if exact {
            model["pressure_contract"] = json!({"version": "3.0.0", "mode": "exact_pressure_v3", "shear_model": "euler_bernoulli"});
            case["pressure_regions"] = json!([]);
        }
        model["load_cases"] = json!([case]);
        json!({"model": model, "materials": []})
    }

    fn nl_sup(id: &str, node: &str, spec: Value) -> Value {
        json!({"id": id, "node": node, "family": "nonlinear", "restraints": [], "provenance": PROV, "nonlinear": spec})
    }

    fn spring_sup(id: &str, node: &str, dof: &str, k_n_per_m: f64) -> Value {
        json!({"id": id, "node": node, "family": "spring", "restraints": [], "provenance": PROV, "stiffness": {"dof": dof, "value": q(k_n_per_m, "N/m")}})
    }

    /// Its `make_stiff_pf`: a 10 m flexible pipe and a 0.05 m stiff stub, the
    /// nonlinear supports at node:1, `load_n` along Y at node:2; pressure-free.
    fn make_stiff_pf(nl_supports: Vec<Value>, load_n: f64) -> Value {
        let p = PROV;
        let mut sups = vec![json!({"id": "support:root", "node": "node:0", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": p})];
        sups.extend(nl_supports);
        json!({"model": {
            "schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
            "project": {"id": "project:g", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
            "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
            "nodes": [{"id": "node:0", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": p}, {"id": "node:1", "position": {"x": 10.0, "y": 0.0, "z": 0.0}, "provenance": p}, {"id": "node:2", "position": {"x": 10.05, "y": 0.01, "z": 0.0}, "provenance": p}],
            "pipe_segments": [
                {"id": "pipe:flex", "from": "node:0", "to": "node:1", "section": {"outside_diameter": q(0.12, "m"), "wall_thickness": q(0.01, "m")}, "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": p},
                {"id": "pipe:stiff", "from": "node:1", "to": "node:2", "section": {"outside_diameter": q(0.50, "m"), "wall_thickness": q(0.05, "m")}, "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": p}],
            "materials": [{"id": "material:m", "elastic_modulus": q(200e9, "Pa"), "shear_modulus": q(80e9, "Pa"), "provenance": p}],
            "supports": sups, "components": [],
            "load_cases": [{"id": "case:c", "primitive_loads": [{"id": "load:0", "category": "concentrated_force", "target": {"type": "node", "node": "node:2"}, "direction": "global_y", "magnitude": q(load_n, "N"), "dimension": "force", "provenance": p}], "provenance": p}],
            "combinations": []
        }, "materials": []})
    }

    fn g2b() -> Value {
        let mut doc = make_stiff_pf(
            vec![
                nl_sup("support:shoe", "node:1", json!({"behavior": "friction", "dof": "UX", "initial_state": "sliding", "friction_coefficient": q(0.3, "1"), "normal_reaction": q(1e-4, "N")})),
                nl_sup("support:gap", "node:1", json!({"behavior": "gap", "dof": "UX", "initial_state": "inactive", "closes_when": "positive_displacement", "gap": q(0.05, "m")})),
            ],
            100.0,
        );
        doc["model"]["load_cases"][0]["primitive_loads"].as_array_mut().unwrap().push(json!({
            "id": "load:1", "category": "concentrated_force", "target": {"type": "node", "node": "node:2"}, "direction": "global_x", "magnitude": q(1000.0, "N"), "dimension": "force", "provenance": PROV
        }));
        doc
    }

    /// Its S1: a one-way rest and a 10 kN/m spring on UY; the node total altered by
    /// +10,000 N is refused on both routes and in both modes (the spring made the total
    /// not formable).
    #[test]
    fn review_2_s1_a_spring_does_not_disable_the_node_balance() {
        for exact in [true, false] {
            let doc = base_cantilever(exact, (1.0, 0.0, 0.0), vec![spring_sup("support:spr", "node:1", "UY", 10_000.0), nl_sup("support:rest", "node:1", json!({"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}))], &[("y", -5000.0)]);
            for mode in MODES {
                let (out, calls) = run(&doc, mode, None);
                published(&out, "S1 unaltered");
                assert!(calls[0].totals[0].2.is_some(), "the total is formed beside a spring");
                let (out, calls) = run(&doc, mode, Some(Box::new(|_, reactions| reactions[7] += 10_000.0)));
                refused(&out, "S1 altered");
                assert!(calls[0].laws.contains(&Law::NodeOutOfBalance), "{:?}", calls[0].laws);
            }
        }
    }

    /// Its S2 (its `repro_pf_wrong_state_with_spring.json`): LIM-048's 6 m cantilever,
    /// 2 mm gap and 10 kN shoe started sliding, 500 N up, with a 100 N/m spring, on the
    /// pressure-free route. Before PR 646 the solve published the wrong state and the
    /// gate refused it; since 646 it publishes the lawful one (the shoe sticking at
    /// -500 N, the gap open; my statics agrees), and the wrong state, written into those
    /// rows, is refused, in both modes.
    #[test]
    fn review_2_s2_the_pressure_free_wrong_state_beside_a_spring_is_refused() {
        let doc = base_cantilever(false, (6.0, 0.0, 0.0), vec![
            spring_sup("support:spr", "node:1", "UZ", 100.0),
            nl_sup("support:gap", "node:1", json!({"behavior": "gap", "dof": "UZ", "initial_state": "inactive", "closes_when": "positive_displacement", "gap": q(0.002, "m")})),
            nl_sup("support:shoe", "node:1", json!({"behavior": "friction", "dof": "UZ", "initial_state": "sliding", "friction_coefficient": q(0.3, "1"), "normal_reaction": q(10000.0, "N")})),
        ], &[("z", 500.0)]);
        for mode in MODES {
            let (out, calls) = run(&doc, mode, None);
            published(&out, "S2 unaltered");
            assert!(calls[0].laws.is_empty(), "{:?}", calls[0].laws);
            let (out, calls) = run(&doc, mode, Some(Box::new(|rows, reactions| super::impossible_group(rows, reactions, ("support:gap", "support:shoe", "node:1"), ("Fz", 8), 2.0, 3000.0))));
            refused(&out, "S2");
            assert!(calls[0].laws.contains(&Law::GroupInfeasible), "{:?}", calls[0].laws);
        }
    }

    /// Its S3 (its `repro_exact_out_of_balance_with_spring.json`): a 1 m exact-route
    /// cantilever, a 1,000 N/m spring, a 1 mm gap and a 10 kN shoe started sliding on
    /// UY, the tip load set so the nonlinear total is −3,000 N. Before PR 646 main
    /// published −3,000 N under both supports (the duplicate) and the gate refused it.
    /// The pipe comes to rest exactly at the gap's clearance with the shoe sliding at its
    /// capacity: by independent statics two states are lawful, the gap open or closed
    /// with the shoe sliding at −3,000 N against +UY slip. What DEL-04-04 AC-011 asks
    /// of each mode is the disjunction: refused as not converged, or published in a
    /// state the laws accept, never published in a wrong state; the test asserts that
    /// and prints which happened. Where a mode publishes, the duplicate (−3,000 N under
    /// both supports), written into those rows, is refused.
    /// Agent 0's ruling: a test that fails on the day the dense mode settles a lawful
    /// case would be guarding a defect, so the refusal is not pinned. Observed, dated:
    /// on main 653ebe3931 (a runner built there, all six entered starts) the sparse mode
    /// settles and the dense mode refuses as a cycle, before the gate. Where no mode
    /// publishes, the duplicate's finding is not reached on this document and the test
    /// says so and passes; NodeOutOfBalance is pinned without the solver in
    /// `support_law::tests::the_published_forces_at_a_node_sum_to_its_total`.
    #[test]
    fn review_2_s3_the_exact_route_duplicate_beside_a_spring_is_refused() {
        let od: f64 = 0.12;
        let id: f64 = 0.10;
        let i_sec = std::f64::consts::PI / 64.0 * (od.powi(4) - id.powi(4));
        let k_pipe = 3.0 * 200e9 * i_sec / 1.0_f64.powi(3);
        let k_spring = 1000.0;
        let f_ext = (k_pipe + k_spring) * 0.001 + 3000.0;
        let doc = base_cantilever(true, (1.0, 0.0, 0.0), vec![
            spring_sup("support:spr", "node:1", "UY", k_spring),
            nl_sup("support:gap", "node:1", json!({"behavior": "gap", "dof": "UY", "initial_state": "active", "closes_when": "positive_displacement", "gap": q(0.001, "m")})),
            nl_sup("support:shoe", "node:1", json!({"behavior": "friction", "dof": "UY", "initial_state": "sliding", "friction_coefficient": q(0.3, "1"), "normal_reaction": q(10000.0, "N")})),
        ], &[("y", f_ext)]);
        let mut judged = 0;
        for mode in MODES {
            let (out, calls) = run(&doc, mode, None);
            if out["status"]["mechanics"] != "MECHANICS_SOLVED" {
                // Refused: only as not converged, by the loop, before the gate.
                let codes: Vec<&str> = out["diagnostics"].as_array().unwrap().iter().map(|d| d["code"].as_str().unwrap()).collect();
                assert!(codes.contains(&"NONLINEAR_SUPPORT_NONCONVERGENCE") && calls.is_empty() && !codes.contains(&open_pipe_stress_result_export::support_law::CODE), "{mode:?}: a refusal other than not converged: {codes:?}");
                eprintln!("S3 {mode:?}: refused as not converged (NONLINEAR_SUPPORT_NONCONVERGENCE)");
                continue;
            }
            // Published: only in one of the two lawful states.
            published(&out, "S3 unaltered");
            let (gap, shoe) = (super::value(&out, STATE, "support:gap"), super::value(&out, STATE, "support:shoe"));
            let shoe_force = super::value(&out, REACTION, "support:shoe");
            assert!((gap == 0.0 || gap == 1.0) && shoe == 3.0 && (shoe_force + 3000.0).abs() <= 1e-9 * f_ext, "{mode:?}: published gap {gap}, shoe {shoe} at {shoe_force} N, not a lawful state");
            eprintln!("S3 {mode:?}: published, gap {}, shoe sliding at {shoe_force} N", if gap == 1.0 { "closed" } else { "open" });
            judged += 1;
            let (out, calls) = run(&doc, mode, Some(Box::new(|rows, _| {
                set_row(rows, STATE, "support:gap", 1.0);
                set_row(rows, REACTION, "support:gap", -3000.0);
                rows.iter_mut().find(|r| r.kind == COMPONENT && r.entity_ref == "support:gap" && r.metadata.as_ref().unwrap().component == "Fy").unwrap().value = -3000.0;
            })));
            refused(&out, "S3");
            assert!(calls[0].laws.contains(&Law::NodeOutOfBalance), "{:?}", calls[0].laws);
        }
        if judged == 0 {
            eprintln!("S3: the duplicate's finding was not reached on this document in either mode (no mode published); the product is not at fault");
        }
    }

    /// Its S4: a released rest's state code set to 4.0 and its reaction to 99,999 N.
    #[test]
    fn review_2_s4_an_invalid_state_code_is_refused() {
        let doc = base_cantilever(true, (1.0, 0.0, 0.0), vec![nl_sup("support:rest", "node:1", json!({"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}))], &[("y", 5000.0)]);
        let (out, calls) = run(&doc, PreviewSolverMode::DenseScrutiny, Some(Box::new(|rows, _| {
            set_row(rows, STATE, "support:rest", 4.0);
            set_row(rows, REACTION, "support:rest", 99999.0);
        })));
        refused(&out, "S4");
        assert_eq!(calls[0].laws, [Law::StateUnknown]);
        // A missing state row and a missing displacement row are findings too.
        let (out, calls) = run(&doc, PreviewSolverMode::DenseScrutiny, Some(Box::new(|rows, _| rows.retain(|r| !(r.kind == STATE && r.entity_ref == "support:rest")))));
        refused(&out, "no state row");
        assert_eq!(calls[0].laws, [Law::StateUnknown]);
        let (out, calls) = run(&doc, PreviewSolverMode::DenseScrutiny, Some(Box::new(|rows, _| rows.retain(|r| !((r.kind == DISPLACEMENT && r.entity_ref == "support:rest") || r.kind == "global_nodal_displacement_y")))));
        refused(&out, "no displacement row");
        assert_eq!(calls[0].laws, [Law::NotFinite]);
        let (out, calls) = run(&doc, PreviewSolverMode::DenseScrutiny, Some(Box::new(|rows, _| rows.retain(|r| !(r.kind == REACTION && r.entity_ref == "support:rest")))));
        refused(&out, "no reaction row");
        assert!(calls[0].laws.contains(&Law::NotFinite), "{:?}", calls[0].laws);
    }

    /// Its S6: a released rest's Fy component set to 5,000 N while its final reaction
    /// stays 0 N, on both routes: the rows of one force disagree.
    #[test]
    fn review_2_s6_a_component_off_its_final_reaction_is_refused() {
        for exact in [true, false] {
            let doc = base_cantilever(exact, (1.0, 0.0, 0.0), vec![nl_sup("support:rest", "node:1", json!({"behavior": "one_way", "dof": "UY", "initial_state": "active", "active_when": "positive_reaction"}))], &[("y", 5000.0)]);
            let (out, calls) = run(&doc, PreviewSolverMode::DenseScrutiny, Some(Box::new(|rows, _| {
                rows.iter_mut().find(|r| r.kind == COMPONENT && r.entity_ref == "support:rest" && r.metadata.as_ref().is_some_and(|m| m.component == "Fy")).unwrap().value = 5000.0;
            })));
            refused(&out, &format!("S6 exact={exact}"));
            assert_eq!(calls[0].laws, [Law::ForceRowsDisagree]);
        }
    }

    /// Its S7: the H-2 held-status model with +10 N on the held solve's node total. The
    /// document's own cases publish and the held combination is withheld; the withheld
    /// combination's diagnostic now says why: the law finding and its support.
    #[test]
    fn review_2_s7_a_held_refusal_says_why() {
        let l: f64 = 4.0;
        let k: f64 = 1_048_576.0;
        let inner: f64 = 0.12 - 0.02;
        let modulus = 4.0 * k / (std::f64::consts::FRAC_PI_4 * (0.12 * 0.12 - inner * inner));
        let tip = |id: &str, dof: &str| nl_sup(id, "node:b", json!({"behavior": "one_way", "dof": dof, "initial_state": "active", "active_when": "positive_reaction"}));
        let fx = |id: &str, f: f64| json!({"id": id, "category": "concentrated_force", "target": {"type": "node", "node": "node:b"}, "direction": "global_x", "magnitude": q(f, "N"), "dimension": "force", "provenance": PROV});
        let fz = |id: &str, f: f64| json!({"id": id, "category": "concentrated_force", "target": {"type": "node", "node": "node:b"}, "direction": "global_z", "magnitude": q(f, "N"), "dimension": "force", "provenance": PROV});
        let thermal = |id: &str, dt: f64| json!({"id": id, "category": "thermal", "target": {"type": "element", "pipe": "pipe:a-b"}, "direction": "global_x", "magnitude": q(dt, "degC"), "dimension": "temperature_interval", "provenance": PROV});
        let doc = json!({"model": {
            "schema_version": "0.9.0", "document_kind": "openpipestress.product_preview.model",
            "project": {"id": "project:held-s7", "units": {"length": "m", "force": "N", "angle": "rad", "pressure": "Pa", "stress": "Pa", "temperature": "degC"}},
            "analysis_status": {"mechanics": "ready_for_preview_diagnostics", "rule_check": "not_performed_user_rule_inputs_missing", "professional_acceptance": "not_provided"},
            "nodes": [{"id": "node:a", "position": {"x": 0.0, "y": 0.0, "z": 0.0}, "provenance": PROV}, {"id": "node:b", "position": {"x": l, "y": 0.0, "z": 0.0}, "provenance": PROV}],
            "pipe_segments": [{"id": "pipe:a-b", "from": "node:a", "to": "node:b", "section": {"outside_diameter": q(0.12, "m"), "wall_thickness": q(0.01, "m")}, "material": "material:m", "y_reference": {"x": 0.0, "y": 1.0, "z": 0.0}, "provenance": PROV}],
            "supports": [{"id": "support:a", "node": "node:a", "family": "anchor", "restraints": ["UX", "UY", "UZ", "RX", "RY", "RZ"], "provenance": PROV}, tip("support:t", "UX"), tip("support:v", "UZ")],
            "components": [],
            "materials": [{"id": "material:m", "elastic_modulus": q(modulus, "Pa"), "shear_modulus": q(modulus / 2.6, "Pa"), "thermal_expansion_coefficient": q(1.0 / 65_536.0, "1/degC"), "provenance": PROV}],
            "load_cases": [
                {"id": "case:S", "primitive_loads": [fx("f-s", 512.0), fz("v-s", -1000.0)], "provenance": PROV},
                {"id": "case:O", "primitive_loads": [fx("f-o", 512.0), fz("v-o", -1000.0), thermal("t-o", -16.0)], "provenance": PROV}
            ],
            "combinations": [{"id": "comb:o-s-held", "basis": "result_state_subtraction", "minuend_id": "case:O", "subtrahend_id": "case:S", "difference_basis": "operating_minus_sustained", "subtrahend_support_state": "minuend_final", "provenance": PROV}]
        }, "materials": []});
        crate::support_law_gate::RECORD.with(|r| r.borrow_mut().clear());
        crate::support_law_gate::ALTERATION.with(|a| *a.borrow_mut() = Some(Box::new(|_: &str, held: bool, _: &mut Vec<ResultItem>, reactions: &mut Vec<f64>| if held { reactions[6] += 10.0; })));
        let out = crate::run_linear_static_preview_value_with_mode(doc, PreviewSolverMode::DenseScrutiny).unwrap();
        crate::support_law_gate::ALTERATION.with(|a| *a.borrow_mut() = None);
        let out = serde_json::to_value(out).unwrap();
        assert_eq!(out["status"]["mechanics"], "MECHANICS_SOLVED");
        assert!(!out["results"].as_array().unwrap().is_empty());
        let failed = out["diagnostics"].as_array().unwrap().iter().find(|d| d["code"] == "HELD_STATUS_SOLVE_FAILED").expect("the held combination is withheld");
        let message = failed["message"].as_str().unwrap();
        eprintln!("S7 held refusal reads: {message}");
        assert!(message.contains("NONLINEAR_SUPPORT_LAW_UNMET") && message.contains("support:t") && message.contains("The combination it serves is withheld"), "{message}");
        assert!(!message.contains("No result of this document is published"), "{message}");
    }

    /// Its G2b, a RIGHT case Agent 0's rule admits: a sliding shoe of 3e-5 N capacity
    /// beside an open 50 mm gap at the stiff neighbour's free UX, pressure-free, whose
    /// unaltered total is about 14 case tolerances off the shoe's point, inside the row's
    /// bound (no member active or sticking). And its alteration to a total 1,499
    /// capacities the wrong side, at 0.9999 of the bound: also inside the bound, so
    /// admitted; reported to Agent 0 with its magnitude. At 1.0001 of the bound, refused:
    /// since PR 646 the members' forces are published, so the altered total breaks the
    /// node balance as well as the group's feasibility.
    #[test]
    fn review_2_g2b_a_right_slider_beside_a_stiff_neighbour_is_admitted() {
        let doc = g2b();
        for mode in MODES {
            let (out, calls) = run(&doc, mode, None);
            published(&out, "G2b unaltered");
            let bound = calls[0].bounds[0].1.unwrap();
            let total = calls[0].totals[0].2.unwrap();
            let scale = super::scale_of(&out, "N");
            eprintln!("G2b {mode:?}: total {total:.6e} (shoe point -3e-5), off by {:.3} case tolerances; bound {bound:.6e} = {:.3e} case tolerances", (total + 3e-5).abs() / (1e-9 * scale), bound / (1e-9 * scale));
            assert!((total + 3e-5).abs() > 1e-9 * scale);
            for (fraction, admitted) in [(0.9999, true), (1.0001, false)] {
                let wrong = -3e-5 + fraction * bound;
                let (out, calls) = run(&doc, mode, Some(Box::new(move |_, reactions| reactions[6] = wrong)));
                if admitted {
                    published(&out, "G2b altered within the bound");
                } else {
                    refused(&out, "G2b altered past the bound");
                    assert_eq!(calls[0].laws, [Law::NodeOutOfBalance, Law::GroupInfeasible]);
                }
            }
        }
    }

    /// Its G3: a one-way rest published active at its seat beside an open gap on the
    /// stiff neighbour's free UX, the total pulling it by 0.999 of the row bound: the
    /// holder on a free row is a finding (and the group is on the case scale). The
    /// unaltered case has two lawful states by independent statics, the rest holding at
    /// its seat or free at it, with the gap open: they are one point to rounding (u = 0,
    /// R = 0), a tie at the stop. DEL-04-04 fixes the point and not the label there:
    /// "For one group with entered normals in an otherwise linear model the group's law
    /// is monotone, so the displacement and the total reaction at the degree of freedom
    /// are unique" (Completion and Reliance Basis); its state-switched test decides from
    /// a present state. So each mode is held to membership in the two lawful states and
    /// prints which it published. The finding needs the rest released on a free row (a
    /// row's bound); where a mode publishes it holding, the alteration is not run there,
    /// and where no mode does, the test says so and passes. HolderOnFreeRow is pinned
    /// without the solver in `support_law::tests::review_a_holder_on_a_free_row_is_a_finding`.
    #[test]
    fn review_2_g3_a_holder_on_a_free_row_is_refused() {
        let doc = make_stiff_pf(vec![
            nl_sup("support:rest", "node:1", json!({"behavior": "one_way", "dof": "UX", "initial_state": "inactive", "active_when": "positive_reaction"})),
            nl_sup("support:gap", "node:1", json!({"behavior": "gap", "dof": "UX", "initial_state": "inactive", "closes_when": "positive_displacement", "gap": q(0.05, "m")})),
        ], 100.0);
        let mut shown = 0;
        for mode in MODES {
            let (out, calls) = run(&doc, mode, None);
            published(&out, "G3 unaltered");
            let (rest, gap) = (super::value(&out, STATE, "support:rest"), super::value(&out, STATE, "support:gap"));
            assert!((rest == 1.0 || rest == 0.0) && gap == 0.0, "{mode:?}: published rest {rest}, gap {gap}, not a lawful state");
            eprintln!("G3 {mode:?}: published, the rest {}, the gap open", if rest == 1.0 { "holding at its seat" } else { "free at its seat" });
            let Some(bound) = calls[0].bounds.iter().find(|(id, _)| id == "support:rest").and_then(|b| b.1) else {
                eprintln!("G3 {mode:?}: the rest's row is held (no free-row bound); the alteration is not run in this mode");
                continue;
            };
            shown += 1;
            let (out, calls) = run(&doc, mode, Some(Box::new(move |rows, reactions| {
                set_row(rows, STATE, "support:rest", 1.0);
                super::set_motion(rows, "support:rest", "node:1", 0.0);
                reactions[6] = -0.999 * bound;
            })));
            refused(&out, "G3");
            assert!(calls[0].laws.contains(&Law::HolderOnFreeRow), "{:?}", calls[0].laws);
        }
        if shown == 0 {
            eprintln!("G3: the holder-on-a-free-row finding was not reached on this document in either mode (no mode published the rest released on a free row); the product is not at fault");
        }
    }
}

/// What round two's reviewers are asked to show through the probe, shown here:
/// a group whose total the gate cannot form (the reaction vector emptied: no total
/// at the DOF) is refused in an ordinary solve; a judged fact set to NaN is refused.
#[test]
fn review_the_probe_can_express_a_group_it_cannot_judge_and_a_fact_that_is_not_a_number() {
    for exact in [false, true] {
        for mode in MODES {
            let doc = document(exact, [2.4, 0.0, 0.0], vec![gap("open", "UY", "negative_displacement", 0.02)], &[("global_y", 730.0)]);
            let (out, calls) = run(&doc, mode, Some(Box::new(|_, reactions| reactions.clear())));
            refused(&out, "no total");
            assert_eq!(calls[0].laws, [Law::TotalNotFormable]);
            assert_eq!(calls[0].totals[0].2, None);
            let (out, calls) = run(&doc, mode, Some(Box::new(|rows, _| set(rows, MOTION, "open", f64::NAN))));
            refused(&out, "NaN displacement");
            assert_eq!(calls[0].laws, [Law::NotFinite]);
        }
    }
}

/// The gate's scale is the scale of what is published: on both routes, the force
/// family's largest published magnitude (rows a route withholds do not enter; the
/// magnitudes its render publishes do). A two-sided clearance of 1 mm with 50,000 N
/// across, whose closed gap's own force is published on both routes, and a released
/// gap on a free UX.
#[test]
fn review_the_gate_s_scale_is_the_published_scale() {
    let clearance = |exact: bool| document(exact, [1.0, 0.0, 0.0], vec![gap("gap-neg", "UZ", "negative_displacement", 0.001), gap("gap-pos", "UZ", "positive_displacement", 0.001)], &[("global_z", 50_000.0)]);
    let released = |exact: bool| document(exact, [1.1, 0.0, 0.0], vec![gap("open", "UX", "negative_displacement", 0.01)], &[("global_y", 2000.0), ("global_z", 2000.0)]);
    for exact in [false, true] {
        for mode in MODES {
            for (label, doc) in [("two-sided clearance", clearance(exact)), ("released UX gap", released(exact))] {
                let (out, calls) = run(&doc, mode, None);
                published(&out, label);
                let published = scale_of(&out, "N");
                eprintln!("scale {label} exact={exact} {mode:?}: gate {:.9e}, published {published:.9e}", calls[0].scale[0]);
                assert_eq!(calls[0].scale[0], published, "{label} exact={exact} {mode:?}");
            }
        }
    }
}

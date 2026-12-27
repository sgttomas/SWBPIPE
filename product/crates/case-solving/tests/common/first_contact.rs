//! First contact under a small axial force beside a much larger transverse load (#962).

use open_pipe_stress_product_physics::{
    run_linear_static_preview_value_with_mode, run_linear_static_preview_with_mode, MechanicsEnvelope,
    PreviewSolverMode::{DenseScrutiny, SparseInteractive},
};
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy)]
enum Form {
    Original,
    Unmarked,
    Declared,
}

fn request(fx: f64, fy: f64, initial: &str, form: Form) -> Value {
    let q = |value: f64, unit: &str| json!({"value":value,"unit":unit});
    let node = |id: &str, x: f64, y: f64| {
        json!({
            "id":id, "position":{"x":x,"y":y,"z":0.0}, "provenance":"invented"
        })
    };
    let span = |id: &str, from: &str, to: &str, od: f64, wall: f64| {
        json!({
            "id":id, "from":from, "to":to, "material":"steel", "provenance":"invented",
            "section":{"outside_diameter":q(od,"m"),"wall_thickness":q(wall,"m")},
            "y_reference":{"x":0.0,"y":1.0,"z":0.0}
        })
    };
    let force = |at: &str, axis: &str, value: f64| {
        json!({
            "id":format!("load:{at}"),"category":"concentrated_force","dimension":"force",
            "target":{"type":"node","node":at},"direction":axis,"magnitude":q(value,"N"),
            "provenance":"invented"
        })
    };
    let mut loads = vec![force("C", "global_y", fy)];
    if fx != 0.0 {
        loads.push(force("B", "global_x", fx));
    }
    let mut model = json!({
        "schema_version":"0.9.0","document_kind":"openpipestress.product_preview.model",
        "project":{"id":"first-contact","units":{"length":"m","force":"N","angle":"rad","pressure":"Pa","stress":"Pa","temperature":"degC"}},
        "analysis_status":{"mechanics":"not_run","rule_check":"not_run","professional_acceptance":"not_requested"},
        "nodes":[node("A",0.,0.),node("B",10.,0.),node("C",10.05,0.01)],
        "pipe_segments":[span("AB","A","B",0.12,0.01),span("BC","B","C",0.5,0.05)],
        "materials":[{"id":"steel","elastic_modulus":q(200e9,"Pa"),"provenance":"invented"}],
        "load_cases":[{"id":"service","primitive_loads":loads,"provenance":"invented"}],
        "supports":[
            {"id":"root","node":"A","family":"anchor","restraints":["UX","UY","UZ","RX","RY","RZ"],"provenance":"invented"},
            {"id":"rest","node":"B","family":"nonlinear","restraints":[],"provenance":"invented",
             "nonlinear":{"behavior":"one_way","dof":"UX","initial_state":initial,"active_when":"positive_reaction"}},
            {"id":"gap","node":"B","family":"nonlinear","restraints":[],"provenance":"invented",
             "nonlinear":{"behavior":"gap","dof":"UX","initial_state":"inactive","closes_when":"positive_displacement","gap":q(0.05,"m")}}
        ]
    });
    if matches!(form, Form::Declared) {
        model["pressure_contract"] =
            json!({"version":"3.0.0","mode":"exact_pressure_v3","shear_model":"euler_bernoulli"});
        model["load_cases"][0]["pressure_regions"] = json!([]);
    }
    if matches!(form, Form::Original) {
        model["materials"][0]["shear_modulus"] = q(80e9, "Pa");
    } else {
        model["materials"][0]["constitutive_basis"] = json!("homogeneous_isotropic_E_nu_v1");
        model["materials"][0]["poisson_ratio"] = q(0.25, "1");
        for span in model["pipe_segments"].as_array_mut().unwrap() {
            span["section"]["corrosion_allowance"] = q(0., "m");
            span["section"]["mill_tolerance"] = q(0., "m");
        }
    }
    json!({"model":model,"materials":[]})
}

fn result(out: &MechanicsEnvelope, id: &str, kind: &str, component: Option<&str>, unit: &str, at: &str) -> f64 {
    let mut rows = out.results.iter().filter(|r| {
        r.entity_ref == id
            && r.kind == kind
            && component.is_none_or(|name| r.metadata.as_ref().unwrap().component == name)
    });
    let r = rows.next().unwrap_or_else(|| panic!("{at} missing {kind} on {id}"));
    assert!(rows.next().is_none(), "{at} duplicate {kind} on {id}");
    assert_eq!(r.unit, unit, "{at} {kind} on {id}");
    r.value
}

fn check(out: &MechanicsEnvelope, fx: f64, gap: Option<f64>, at: &str) {
    let row = |id, kind, unit| result(out, id, kind, None, unit, at);
    // On a cut through AB only the sum of the X forces on B and C acts
    // axially. The pull extends AB until the positive stop is reached.
    // Under compression the rest takes the entire push. At zero either label
    // describes the same point, with zero displacement and zero reaction.
    let area = std::f64::consts::PI * 0.01 * (0.12 - 0.01);
    let stiffness = 200e9 * area / 10.;
    let pull = fx.max(0.).min(gap.unwrap_or(f64::INFINITY) * stiffness);
    let ux_mm = 1000. * pull / stiffness;
    let stop = pull - fx.max(0.);
    let state = |id| row(id, "nonlinear_support_active_set_state_code", "state_code");
    let rest = state("rest");
    if gap.is_some() {
        assert_eq!(state("gap"), if stop < 0. { 1. } else { 0. }, "{at}");
    }
    assert!((rest == 0. && fx >= 0.) || (rest == 1. && fx <= 0.), "{at} rest {rest}");
    let close = |id: &str, got: f64, expected: f64| {
        assert!((got - expected).abs() <= expected.abs() * 1e-6, "{at} {id} got {got}, expected {expected}");
    };
    close("B", row("B", "global_nodal_displacement_x", "mm"), ux_mm);
    for (id, reaction) in [("root", -pull), ("rest", (-fx).max(0.)), ("gap", stop)] {
        if id == "gap" && gap.is_none() {
            continue;
        }
        close(id, result(out, id, "support_reaction_component_v2", Some("Fx"), "N", at), reaction);
        if id != "root" {
            close(id, row(id, "nonlinear_support_final_reaction", "N"), reaction);
            close(id, row(id, "nonlinear_support_final_displacement", "mm"), ux_mm);
        }
    }
}

fn solve(doc: &Value, label: &str, check: impl Fn(&MechanicsEnvelope, &str)) {
    for mode in [DenseScrutiny, SparseInteractive] {
        let value = run_linear_static_preview_value_with_mode(doc.clone(), mode).unwrap();
        let typed = run_linear_static_preview_with_mode(serde_json::from_value(doc.clone()).unwrap(), mode);
        for (entry, out) in [("value", value), ("typed", typed)] {
            let at = format!("{label} {mode:?} {entry}");
            assert_eq!(out.status.mechanics, "MECHANICS_SOLVED", "{at} {:?}", out.diagnostics);
            assert!(out.producer.semantic_contract_id.ends_with("/pressure-3"), "{at}");
            check(&out, &at);
        }
    }
}

fn exercise(fx: f64, fy: f64, lift: bool, grouped: bool) {
    for form in [Form::Original, Form::Unmarked, Form::Declared] {
        for initial in ["inactive", "active"] {
            let mut doc = request(fx, fy, initial, form);
            let supports = doc["model"]["supports"].as_array_mut().unwrap();
            if lift {
                supports[1]["nonlinear"] = json!({
                    "behavior":"lift_off","dof":"UX","initial_state":initial,"contact_when":"positive_reaction"
                });
            }
            if !grouped {
                supports.pop();
            }
            let at = format!("{form:?} {initial} Fx={fx} Fy={fy} lift={lift} grouped={grouped}");
            solve(&doc, &at, |out, at| check(out, fx, grouped.then_some(0.05), at));
        }
    }
}

#[test]
fn a_pull_releases_the_rest() {
    for lift in [false, true] {
        exercise(0.00016, 1600., lift, true);
        exercise(0.00001, 100., lift, false);
    }
}

#[test]
fn a_push_is_carried_by_the_rest() {
    for lift in [false, true] {
        exercise(-0.00016, 1600., lift, true);
        exercise(-0.00001, 100., lift, false);
    }
}

#[test]
fn no_axial_load_allows_either_rest_label_at_the_seat() {
    exercise(0., 100., false, true);
    exercise(0., 1600., true, false);
}

#[test]
fn opposite_axial_forces_at_the_two_nodes_and_a_closing_gap() {
    let mut doc = request(-0.00016, 1600., "active", Form::Original);
    let loads = doc["model"]["load_cases"][0]["primitive_loads"].as_array_mut().unwrap();
    let mut extra = loads[1].clone();
    extra["id"] = json!("tip-pull");
    extra["target"]["node"] = json!("C");
    extra["magnitude"]["value"] = json!(0.00032);
    loads.push(extra);
    solve(&doc, "net pull", |out, at| check(out, 0.00016, Some(0.05), at));

    let mut doc = request(4000., 1600., "active", Form::Declared);
    doc["model"]["supports"][2]["nonlinear"]["gap"]["value"] = json!(0.00001);
    solve(&doc, "closed gap", |out, at| check(out, 4000., Some(0.00001), at));
}

// On release the root takes all the transverse load and its moment about A.
// The axial load at B is on the centreline and has no moment about A.
#[test]
fn released_root_shear_and_moment_balance_the_transverse_load() {
    for form in [Form::Original, Form::Declared] {
        for initial in ["inactive", "active"] {
            let doc = request(0.00016, 1600., initial, form);
            solve(&doc, &format!("{form:?} {initial}"), |out, at| {
                for (component, unit, expected) in [("Fy", "N", -1600.0_f64), ("Mz", "N*m", -1600.0 * 10.05)] {
                    let got = result(out, "root", "support_reaction_component_v2", Some(component), unit, at);
                    // Each is the largest of its kind in this comparison (CON-02).
                    assert!(
                        (got - expected).abs() <= 1e-4 + 1e-6 * expected.abs(),
                        "{at} {component} got {got}, expected {expected}"
                    );
                }
            });
        }
    }
}

#[test]
fn an_inclined_first_span_keeps_the_transverse_contribution_to_ux() {
    let mut doc = request(0., 100., "active", Form::Declared);
    let nodes = &mut doc["model"]["nodes"];
    nodes[0]["position"]["y"] = json!(1.);
    nodes[2]["position"] = json!({"x":12.,"y":0.4,"z":0.});

    // AB has tangent (10,-1)/L and normal (1,10)/L. Resolve the tip
    // force and its 200 N m couple at B, then project the motion back onto X.
    let length = 101_f64.sqrt();
    let area = std::f64::consts::PI * 0.01 * 0.11;
    let inertia = std::f64::consts::PI * (0.12_f64.powi(4) - 0.1_f64.powi(4)) / 64.;
    let axial = (-100. / length) * length / (200e9 * area);
    let normal = ((1000. / length) * length.powi(3) / 3. + 200. * length.powi(2) / 2.) / (200e9 * inertia);
    let expected_mm = 1000. * (10. * axial + normal) / length;
    solve(&doc, "inclined AB", |out, at| {
        for id in ["rest", "gap"] {
            assert_eq!(result(out, id, "nonlinear_support_active_set_state_code", None, "state_code", at), 0., "{at}");
        }
        let ux = result(out, "B", "global_nodal_displacement_x", None, "mm", at);
        assert!((ux - expected_mm).abs() <= 1e-6 * expected_mm, "{at} got {ux}, expected {expected_mm}");
    });
}

// Compare both ends, including the zero axial load on BC and the nonzero
// axial force and moment that must survive an eccentric tip load.
fn end_actions(out: &MechanicsEnvelope, at: &str, rotated: bool, reversed: bool, pull: f64, tip: f64, couple: f64) {
    let transverse = 1600.;
    let at_b = couple + 0.05 * transverse - 0.01 * tip;
    let at_a = at_b + 10. * transverse;
    let axes = if rotated { ["Fy", "Fz", "Mx"] } else { ["Fx", "Fy", "Mz"] };
    let (b, c) = if reversed { ("end_j", "end_i") } else { ("end_i", "end_j") };
    for (pipe, end, expected) in [
        ("AB", "end_i", [-pull, -transverse, -at_a]),
        ("AB", "end_j", [pull, transverse, at_b]),
        ("BC", b, [-tip, -transverse, -at_b]),
        ("BC", c, [tip, transverse, couple]),
    ] {
        for (component, target) in axes.into_iter().zip(expected) {
            let (kind, unit, peak) = if component.starts_with('F') {
                ("element_global_end_force_v1", "N", transverse)
            } else {
                ("element_global_end_moment_v1", "N*m", at_a.abs())
            };
            let r = out
                .results
                .iter()
                .find(|r| {
                    r.entity_ref == pipe
                        && r.kind == kind
                        && r.metadata.as_ref().is_some_and(|m| m.component == component && m.location == end)
                })
                .unwrap();
            assert_eq!(r.unit, unit);
            let allowance = 1e-4 + (1e-6 * target.abs()).max(1e-8 * peak);
            assert!(
                (r.value - target).abs() <= allowance,
                "{at} {pipe} {end} {component} got {}, expected {target}",
                r.value
            );
        }
    }
    for (component, target, unit) in [(axes[0], -pull, "N"), (axes[1], -transverse, "N"), (axes[2], -at_a, "N*m")] {
        let got = result(out, "root", "support_reaction_component_v2", Some(component), unit, at);
        assert!(
            (got - target).abs() <= 1e-4 + 1e-6 * target.abs(),
            "{at} root {component} got {got}, expected {target}"
        );
    }
}

#[test]
fn small_relative_motion_recovers_both_end_actions_in_either_orientation() {
    for (fx, tip, couple) in [(0.00016, 0., 0.), (-0.00016, 0., 0.), (0.00016, 25., 37.), (-0.00016, -25., -37.)] {
        for (rotated, reversed) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut doc = request(fx, 1600., "inactive", Form::Declared);
            let model = &mut doc["model"];
            if rotated {
                // A cyclic permutation is a proper rotation. The arm and all
                // polar and axial vectors rotate together from XY to YZ.
                for node in model["nodes"].as_array_mut().unwrap() {
                    let p = &mut node["position"];
                    *p = json!({"x":p["z"],"y":p["x"],"z":p["y"]});
                }
                for pipe in model["pipe_segments"].as_array_mut().unwrap() {
                    pipe["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
                }
                for support in &mut model["supports"].as_array_mut().unwrap()[1..] {
                    support["nonlinear"]["dof"] = json!("UY");
                }
            }
            if reversed {
                model["pipe_segments"][1]["from"] = json!("C");
                model["pipe_segments"][1]["to"] = json!("B");
            }
            let loads = model["load_cases"][0]["primitive_loads"].as_array_mut().unwrap();
            let (along, across, axis) =
                if rotated { ("global_y", "global_z", "rotation_x") } else { ("global_x", "global_y", "rotation_z") };
            loads[0]["direction"] = json!(across);
            loads[1]["direction"] = json!(along);
            if tip != 0. {
                let mut force = loads[0].clone();
                force["id"] = json!("tip-axial");
                force["direction"] = json!(along);
                force["magnitude"]["value"] = json!(tip);
                loads.push(force);
                loads.push(json!({"id":"tip-moment","category":"concentrated_moment","dimension":"moment",
                    "direction":axis,"magnitude":{"value":couple,"unit":"N*m"},"target":{"type":"node","node":"C"},"provenance":"invented"}));
            }
            let label = format!("Fx={fx} tip={tip} rotated={rotated} reversed={reversed}");
            solve(&doc, &label, |out, at| {
                let rest = result(out, "rest", "nonlinear_support_active_set_state_code", None, "state_code", at);
                assert_eq!(rest, if fx + tip < 0. { 1. } else { 0. }, "{at}");
                end_actions(out, at, rotated, reversed, (fx + tip).max(0.), tip, couple);
            });
        }
    }
}

#[test]
fn a_rigid_guide_and_an_unrestrained_tip_recover_the_same_overhang_load() {
    for guided in [false, true] {
        let mut doc = request(-0.00016, 1600., "inactive", Form::Original);
        let supports = doc["model"]["supports"].as_array_mut().unwrap();
        supports.truncate(1);
        if guided {
            supports
                .push(json!({"id":"guide","node":"B","family":"guide","restraints":["UX"],"provenance":"invented"}));
        }
        solve(&doc, &format!("guided={guided}"), |out, at| {
            end_actions(out, at, false, false, if guided { 0. } else { -0.00016 }, 0., 0.);
            if guided {
                let force = result(out, "guide", "support_reaction_component_v2", Some("Fx"), "N", at);
                assert!((force - 0.00016).abs() < 1e-4, "{at} guide load {force}");
            }
        });
    }
}

// The two equilibrium positions of the short, nearly solid arm differ
// only by the axial stretch of AB. No applied moment arm has changed.
#[test]
fn releasing_the_seat_does_not_add_rotation_or_moment() {
    for form in [Form::Original, Form::Declared] {
        let mut doc = request(1000., 100., "active", form);
        let model = &mut doc["model"];
        model["supports"].as_array_mut().unwrap().pop();
        let dx = 0.009488369010721408 / 1.04_f64.sqrt();
        model["nodes"][2]["position"] = json!({"x":10.+dx,"y":0.2*dx,"z":0.});
        model["pipe_segments"][1]["section"]["wall_thickness"]["value"] = json!(0.249);
        model["pipe_segments"][1]["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
        model["load_cases"][0]["primitive_loads"][1]["target"]["node"] = json!("C");
        solve(&doc, &format!("{form:?} short arm"), |out, at| {
            let extension_mm = 1000. * 1000. * 10. / (200e9 * std::f64::consts::PI * 0.01 * 0.11);
            for (axis, unit, expected, allowance) in [
                ("translation", "mm", extension_mm, 1e-9 + 1e-6 * extension_mm),
                ("rotation", "rad", 0., 1e-12),
                ("force_reaction", "N", 1000., 1e-4 + 1e-3),
                ("moment_reaction", "N*m", 0., 1e-4),
            ] {
                let kind = format!("nonlinear_support_observed_max_{axis}_delta");
                let got = result(out, "nonlinear_supports", &kind, None, unit, at);
                assert!((got - expected).abs() <= allowance, "{at} {axis} got {got}, expected {expected}");
            }
        });
    }
}

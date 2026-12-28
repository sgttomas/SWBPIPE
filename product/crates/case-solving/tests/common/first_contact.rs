//! First contact under a small axial force beside a much larger transverse load.

use open_pipe_stress_product_physics::{
    run_linear_static_preview_value_with_mode, run_linear_static_preview_with_mode, MechanicsEnvelope,
    PreviewSolverMode::{DenseScrutiny, SparseInteractive},
};
use serde_json::{json, Value};

#[path = "axial_stations.rs"]
mod axial_stations;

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
    // Why: The sum of the two axial loads stretches AB up to the stop. At zero load either seat label is admissible.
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
fn a_small_clearance_shares_the_axial_load_even_under_large_transverse_motion() {
    let thrust = 0.00016;
    let area = std::f64::consts::PI * 0.01 * (0.12 - 0.01);
    // Why: Setting the stop halfway to the free extension leaves half the thrust in the feed.
    let gap = 0.5 * thrust * 10. / (200e9 * area);
    let mut doc = request(thrust, 1600., "inactive", Form::Original);
    let m = &mut doc["model"];
    m["nodes"][2]["position"] = json!({"x":10.,"y":0.005,"z":0.});
    for span in m["pipe_segments"].as_array_mut().unwrap() {
        span["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
    }
    m["load_cases"][0]["primitive_loads"][1]["target"]["node"] = json!("C");
    m["supports"].as_array_mut().unwrap().remove(1);
    m["supports"][1]["nonlinear"]["gap"]["value"] = json!(gap);
    for initial in ["inactive", "active"] {
        doc["model"]["supports"][1]["nonlinear"]["initial_state"] = json!(initial);
        solve(&doc, initial, |out, at| {
            let state = result(out, "gap", "nonlinear_support_active_set_state_code", None, "state_code", at);
            assert_eq!(state, 1., "{at}");
            let travel = result(out, "gap", "nonlinear_support_final_displacement", None, "mm", at);
            assert!((travel - gap * 1000.).abs() <= gap * 1e-3, "{at} travel {travel}");
            for id in ["gap", "root"] {
                let force = result(out, id, "support_reaction_component_v2", Some("Fx"), "N", at);
                assert!((force + thrust / 2.).abs() <= 1e-6 * thrust, "{at} {id} {force}");
            }
        });
    }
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

// Why: The axial load at B acts on the centreline, so only the transverse force contributes to the root moment.
#[test]
fn released_root_shear_and_moment_balance_the_transverse_load() {
    for form in [Form::Original, Form::Declared] {
        for initial in ["inactive", "active"] {
            let doc = request(0.00016, 1600., initial, form);
            solve(&doc, &format!("{form:?} {initial}"), |out, at| {
                for (component, unit, expected) in [("Fy", "N", -1600.0_f64), ("Mz", "N*m", -1600.0 * 10.05)] {
                    let got = result(out, "root", "support_reaction_component_v2", Some(component), unit, at);
                    // Why: Each compared root action is the largest of its kind.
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

    // Why: Resolve the tip force and its 200 N m couple along AB with tangent (10,−1)/L and normal (1,10)/L.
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

// Why: An eccentric tip load distinguishes recovered end actions from an assumed zero axial force.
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
                // Why: A cyclic permutation rotates the force and couple together without reflection.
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

// Why: The moment arms stay fixed when the seat releases. Only the axial stretch of AB changes.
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

// Why: No support at C acts in Y. The Y cut stays exact even if the X restraint takes most of the load.
fn tip_shear(out: &MechanicsEnvelope, at: &str) {
    for (end, expected) in [("end_i", -1600.), ("end_j", 1600.)] {
        let row = out.results.iter().find(|r| {
            r.entity_ref == "BC" && r.kind == "element_global_end_force_v1"
                && r.metadata.as_ref().is_some_and(|m| m.component == "Fy" && m.location == end)
        }).unwrap();
        assert_eq!(row.unit, "N");
        assert!((row.value - expected).abs() <= 1e-4 + 1e-6 * 1600., "{at} {end} Fy {}", row.value);
    }
}

fn seat(out: &MechanicsEnvelope, at: &str, id: &str, active: bool, expected: f64) {
    let state = result(out, id, "nonlinear_support_active_set_state_code", None, "state_code", at);
    assert_eq!(state, if active { 1. } else { 0. }, "{at} {id}");
    for force in [
        result(out, id, "nonlinear_support_final_reaction", None, "N", at),
        result(out, id, "support_reaction_component_v2", Some("Fx"), "N", at),
    ] {
        assert!((force - expected).abs() <= 1e-4 + 1e-6 * expected.abs(), "{at} {id} got {force}, expected {expected}");
    }
}

fn split_feed(model: &mut Value, stations: &[(&str, f64)]) {
    for (index, &(id, x)) in stations.iter().enumerate() {
        let nodes = model["nodes"].as_array_mut().unwrap();
        let mut mid = nodes[0].clone();
        mid["id"] = json!(id);
        mid["position"]["x"] = json!(x);
        nodes.insert(index + 1, mid);
        let pipes = model["pipe_segments"].as_array_mut().unwrap();
        let mut segment = pipes[index].clone();
        segment["id"] = json!(format!("to-{id}"));
        segment["to"] = json!(id);
        pipes[index]["from"] = json!(id);
        pipes.insert(index, segment);
    }
}

#[test]
fn subdividing_the_feed_span_preserves_the_axial_load_path() {
    for fx in [-0.00016, 0.00016] {
        for initial in [None, Some("active"), Some("inactive")] {
            let mut doc = request(fx, 1600., initial.unwrap_or("inactive"), Form::Original);
            let model = &mut doc["model"];
            model["supports"].as_array_mut().unwrap().truncate(if initial.is_some() { 2 } else { 1 });
            split_feed(model, &[("M", 4.)]);
            solve(&doc, &format!("split Fx={fx} {initial:?}"), |out, at| {
                tip_shear(out, at);
                let carried = if initial.is_some() { fx.max(0.) } else { fx };
                if initial.is_some() {
                    seat(out, at, "rest", fx < 0., carried - fx);
                }
                let root = result(out, "root", "support_reaction_component_v2", Some("Fx"), "N", at);
                assert!((root + carried).abs() < 1e-4, "{at} root {root}");
                for (node, length) in [("M", 4.), ("B", 10.)] {
                    let ux = result(out, node, "global_nodal_displacement_x", None, "mm", at);
                    let extension = 1000. * carried * length / (200e9 * std::f64::consts::PI * 0.01 * 0.11);
                    assert!((ux - extension).abs() <= 1e-9, "{at} {node} got {ux}, expected {extension}");
                }
            });
        }
    }
}

fn transverse_arm(fx: f64, initial: &str, form: Form, tip: (f64, f64), split: bool, uniform: bool) -> Value {
    let mut doc = request(fx, 1600., initial, form);
    let model = &mut doc["model"];
    model["supports"].as_array_mut().unwrap().pop();
    model["nodes"][1]["position"]["x"] = json!(0.5);
    model["nodes"][2]["position"] = json!({"x":tip.0,"y":tip.1,"z":0.});
    if uniform {
        model["pipe_segments"][0]["section"] = model["pipe_segments"][1]["section"].clone();
    }
    for span in model["pipe_segments"].as_array_mut().unwrap() {
        span["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
    }
    let loads = model["load_cases"][0]["primitive_loads"].as_array_mut().unwrap();
    let mut lateral = loads[0].clone();
    lateral["id"] = json!("tip-z");
    lateral["direction"] = json!("global_z");
    lateral["magnitude"]["value"] = json!(300.);
    loads.insert(1, lateral);
    if split {
        split_feed(model, &[("M", 0.2)]);
    }
    doc
}

#[test]
fn the_sign_of_a_small_thrust_decides_contact_even_with_a_stiff_feed() {
    for (tip, split, uniform, thrust) in [
        ((0.5, 0.05), false, true, 1e-12),
        ((0.5, 0.3), false, true, 1e-12),
        ((0.7, 0.3), true, true, 1e-12),
        ((0.5, 1.0), true, false, 1e-12),
        ((0.5, 0.05), true, false, 1e-9),
    ] {
        let section = if uniform { 0.05 * 0.45 } else { 0.01 * 0.11 };
        let ea = 200e9 * std::f64::consts::PI * section;
        for form in [Form::Original, Form::Declared] {
            for initial in ["active", "inactive"] {
                for fx in [thrust, -thrust] {
                    let doc = transverse_arm(fx, initial, form, tip, split, uniform);
                    let label = format!("tip {tip:?} split={split} {form:?} {initial} Fx={fx}");
                    solve(&doc, &label, |out, at| {
                        tip_shear(out, at);
                        seat(out, at, "rest", fx < 0., (-fx).max(0.));
                        // Why: Only axial strain in the feed can translate B in X. The free tip applies no X load.
                        for (id, target) in [("root", -fx.max(0.)), ("rest", (-fx).max(0.))] {
                            let force = result(out, id, "support_reaction_component_v2", Some("Fx"), "N", at);
                            assert!((force - target).abs() <= target.abs() * 1e-6, "{at} {id} got {force}");
                        }
                        for (node, x) in [("B", 0.5), ("M", 0.2)] {
                            if node == "M" && !split {
                                continue;
                            }
                            let ux = result(out, node, "global_nodal_displacement_x", None, "mm", at);
                            let target = 1000. * x * fx.max(0.) / ea;
                            assert!((ux - target).abs() <= target * 1e-6, "{at} {node} got {ux}, expected {target}");
                        }
                    });
                }
            }
        }
    }
}

#[test]
fn a_station_with_load_or_thermal_strain_changes_the_force_at_the_seat() {
    let ea = 200e9 * std::f64::consts::PI * 0.05 * 0.45;
    for thermal in [false, true] {
        for sign in [-1., 1.] {
            let fx = -sign * 10.;
            let mut doc = transverse_arm(fx, "inactive", Form::Original, (0.5, 0.3), true, true);
            let model = &mut doc["model"];
            model["materials"][0]["thermal_expansion_coefficient"] = json!({"value":1.2e-5,"unit":"1/degC"});
            let load = if thermal {
                json!({"id":"t","category":"thermal","target":{"type":"element","pipe":"AB"},"direction":"global_x",
                       "magnitude":{"value":sign,"unit":"degC"},"dimension":"temperature_interval","provenance":"invented"})
            } else {
                json!({"id":"q","category":"distributed_force","target":{"type":"element","pipe":"AB"},
                       "direction":"global_x","magnitude":{"value":sign*1000.,"unit":"N/m"},
                       "dimension":"force_per_length","provenance":"invented"})
            };
            model["load_cases"][0]["primitive_loads"].as_array_mut().unwrap().push(load);
            // Why: The final 0.3 m expands freely or carries a line load with its resultant at 0.35 m.
            let line = if thermal { 0. } else { sign * 1000. * 0.3 };
            let extension = (fx * 0.5 + line * 0.35) / ea + if thermal { sign * 1.2e-5 * 0.3 } else { 0. };
            let rest = (-extension * ea / 0.5).max(0.);
            solve(&doc, &format!("thermal={thermal} sign={sign}"), |out, at| {
                seat(out, at, "rest", extension < 0., rest);
                let root = result(out, "root", "support_reaction_component_v2", Some("Fx"), "N", at);
                let ux = result(out, "B", "global_nodal_displacement_x", None, "mm", at);
                assert!((root + rest + fx + line).abs() <= 1e-4 + 1e-6 * root.abs(), "{at} root {root}");
                assert!((ux - 1000. * extension.max(0.)).abs() <= 1e-9 + 1e-6 * ux.abs(), "{at} B moved {ux}");
            });
        }
    }
}

#[test]
fn an_intermediate_load_spring_or_guide_changes_which_end_takes_the_thrust() {
    let ea = 200e9 * std::f64::consts::PI * 0.05 * 0.45;
    for (kind, tip, magnitude) in [
        ("load", (0.5, 0.05), 1e-12),
        ("spring", (0.7, 0.3), 1e-12),
        ("guide", (0.5, 0.05), 1e-9),
    ] {
        for fx in [-magnitude, magnitude] {
            let mut doc = transverse_arm(fx, "active", Form::Original, tip, true, true);
            let model = &mut doc["model"];
            let mid_force = if kind == "load" { -3. * fx } else { 0. };
            let spring = if kind == "spring" { 5e10 } else { 0. };
            let guided = kind == "guide";
            if guided {
                // Why: Rotate the feed onto Z and lengthen it to two metres.
                for node in model["nodes"].as_array_mut().unwrap() {
                    let p = &node["position"];
                    node["position"] = json!({"x":p["y"],"y":p["z"],"z":4.*p["x"].as_f64().unwrap()});
                }
                for span in model["pipe_segments"].as_array_mut().unwrap() {
                    span["y_reference"] = json!({"x":0.,"y":1.,"z":0.});
                }
                for (load, axis) in model["load_cases"][0]["primitive_loads"].as_array_mut().unwrap()
                    .iter_mut().zip(["global_x", "global_y", "global_z"]) {
                    load["direction"] = json!(axis);
                }
                model["supports"][1]["nonlinear"]["dof"] = json!("UZ");
                model["supports"].as_array_mut().unwrap().push(json!({
                    "id":"mid","node":"M","family":"guide","restraints":["UZ"],"provenance":"invented"
                }));
            } else if spring > 0. {
                model["supports"].as_array_mut().unwrap().push(json!({
                    "id":"mid","node":"M","family":"spring","restraints":["UX"],"provenance":"invented",
                    "stiffness":{"dof":"UX","value":{"value":spring,"unit":"N/m"}}
                }));
            } else {
                let loads = model["load_cases"][0]["primitive_loads"].as_array_mut().unwrap();
                let mut extra = loads.last().unwrap().clone();
                extra["id"] = json!("mid");
                extra["target"]["node"] = json!("M");
                extra["magnitude"]["value"] = json!(mid_force);
                loads.push(extra);
            }
            // Why: When the rest closes, the load at M divides between the two spans and the spring.
            let left = ea / if guided { 0.8 } else { 0.2 };
            let right = ea / if guided { 1.2 } else { 0.3 };
            let free_mid = if guided { 0. } else { (mid_force + fx) / (left + spring) };
            let free_end = free_mid + fx / right;
            let seated = free_end < 0.;
            let mid = if seated { mid_force / (left + right + spring) } else { free_mid };
            let rest = if seated { -fx - right * mid } else { 0. };
            let (component, movement) = if guided { ("Fz", "global_nodal_displacement_z") }
                                      else { ("Fx", "global_nodal_displacement_x") };
            solve(&doc, &format!("{kind} thrust {fx}"), |out, at| {
                let state = result(out, "rest", "nonlinear_support_active_set_state_code", None, "state_code", at);
                assert_eq!(state, if seated { 1. } else { 0. }, "{at}");
                let reaction = |id| result(out, id, "support_reaction_component_v2", Some(component), "N", at);
                let check = |actual: f64, target: f64| {
                    assert!((actual - target).abs() <= 1e-6 * target.abs(), "{at} got {actual}, expected {target}");
                };
                check(reaction("root"), -left * mid);
                check(reaction("rest"), rest);
                check(result(out, "rest", "nonlinear_support_final_reaction", None, "N", at), rest);
                if guided || spring > 0. {
                    check(reaction("mid"), if guided { -fx.max(0.) } else { -spring * mid });
                }
                for (node, u) in [("M", mid), ("B", free_end.max(0.))] {
                    check(result(out, node, movement, None, "mm", at), 1000. * u);
                }
            });
        }
    }
}

#[test]
fn two_loaded_stations_preserve_the_spring_share_and_the_rest_state() {
    let k = 200e9 * std::f64::consts::PI * 0.05 * 0.45 / 0.125;
    for fx in [-1e-9, 1e-9] {
        let mut doc = transverse_arm(fx, "inactive", Form::Original, (0.5, 0.3), false, true);
        let model = &mut doc["model"];
        split_feed(model, &[("M", 0.125), ("N", 0.375)]);
        model["supports"].as_array_mut().unwrap().push(json!({
            "id":"spring","node":"M","family":"spring","restraints":["UX"],"provenance":"invented",
            "stiffness":{"dof":"UX","value":{"value":k,"unit":"N/m"}}
        }));
        let loads = model["load_cases"][0]["primitive_loads"].as_array_mut().unwrap();
        let template = loads.last().unwrap().clone();
        for (node, force) in [("M", -fx), ("N", -2. * fx)] {
            let mut load = template.clone();
            load["id"] = json!(format!("thrust-{node}"));
            load["target"]["node"] = json!(node);
            load["magnitude"]["value"] = json!(force);
            loads.push(load);
        }
        // Why: With the spring parallel to the root span, the compliances are 1/(2k), 2/k and 1/k.
        let rest = (4. / 7.) * fx.max(0.);
        let m = (-2. * fx + rest) / (2. * k);
        let n = m + 2. * (-fx + rest) / k;
        let b = (-2. * fx / k).max(0.);
        solve(&doc, &format!("two stations Fx={fx}"), |out, at| {
            seat(out, at, "rest", fx > 0., rest);
            for (id, expected) in [("root", -k * m), ("spring", -k * m), ("rest", rest)] {
                let f = result(out, id, "support_reaction_component_v2", Some("Fx"), "N", at);
                assert!((f - expected).abs() <= expected.abs() * 1e-6, "{at} {id} got {f}, expected {expected}");
            }
            for (id, expected) in [("M", m), ("N", n), ("B", b)] {
                let u = result(out, id, "global_nodal_displacement_x", None, "mm", at) / 1000.;
                assert!((u - expected).abs() <= expected.abs() * 1e-6, "{at} {id} got {u}, expected {expected}");
            }
        });
    }
}

#[test]
fn the_sensitive_frame_keeps_its_passive_tip_motion() {
    let fx = 0.00016;
    let mut doc = request(fx, 1600., "inactive", Form::Original);
    let model = &mut doc["model"];
    model["nodes"][2]["position"] = json!({"x":10.,"y":0.005,"z":0.});
    for span in model["pipe_segments"].as_array_mut().unwrap() {
        span["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
    }
    model["supports"][2] = json!({"id":"tip","node":"C","family":"guide","restraints":["UY"],"provenance":"invented"});
    solve(&doc, "transversely held tip", |out, at| {
        // Why: The guide takes the entire tip load. The only free motion is axial extension carried to the tip.
        let guide = result(out, "tip", "support_reaction_component_v2", Some("Fy"), "N", at);
        assert!((guide + 1600.).abs() <= 1e-4 + 1e-6 * 1600., "{at} guide {guide}");
        check(out, fx, None, at);
        let joint = result(out, "B", "global_nodal_displacement_x", None, "mm", at);
        let tip = result(out, "C", "global_nodal_displacement_x", None, "mm", at);
        assert!((joint - tip).abs() <= joint.abs() * 1e-6, "{at} joint {joint}, tip {tip}");
        assert!(out.diagnostics.iter().any(|d| d.code == "NUMERICAL_INTEGRITY_SENSITIVE"), "{at}");
    });
}

#[test]
fn a_second_axial_hold_on_the_split_run_changes_who_carries_the_thrust() {
    let ab = 10.;
    let ae = 15.;
    for (guide, fx) in [("M1", -53.), ("E", 0.00016)] {
        for initial in ["inactive", "active"] {
            let mut doc = request(fx, 1600., initial, Form::Original);
            let model = &mut doc["model"];
            split_feed(model, &[("M0", 2.), ("M1", 7.)]);
            let supports = model["supports"].as_array_mut().unwrap();
            supports.pop();
            let hold = json!({"id":"guide","node":guide,"family":"guide","restraints":["UX"],"provenance":"invented"});
            if guide == "E" {
                supports.insert(1, hold);
                model["nodes"][4]["position"] = json!({"x":ab,"y":0.005,"z":0.});
                for (from, to, x) in [("B", "D", 12.), ("D", "E", ae)] {
                    let mut node = model["nodes"][0].clone();
                    node["id"] = json!(to);
                    node["position"]["x"] = json!(x);
                    model["nodes"].as_array_mut().unwrap().push(node);
                    let mut span = model["pipe_segments"][0].clone();
                    span["id"] = json!(format!("{from}{to}"));
                    span["from"] = json!(from);
                    span["to"] = json!(to);
                    model["pipe_segments"].as_array_mut().unwrap().push(span);
                }
            } else {
                supports.push(hold);
            }
            for span in model["pipe_segments"].as_array_mut().unwrap() {
                span["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
            }
            solve(&doc, &format!("guide at {guide} {initial}"), |out, at| {
                tip_shear(out, at);
                let reaction = |id| result(out, id, "support_reaction_component_v2", Some("Fx"), "N", at);
                let balance = fx + reaction("root") + reaction("guide") + reaction("rest");
                assert!(balance.abs() <= fx.abs() * 1e-6, "{at} axial imbalance {balance} N");
                // Why: A seated B leaves both sides of M1 unstrained. A free B loads AB and BE in proportion to EA/L.
                seat(out, at, "rest", fx < 0., (-fx).max(0.));
                let be = ae - ab;
                let pull = fx.max(0.);
                for (id, expected) in [("root", -pull * be / ae), ("guide", -pull * ab / ae)] {
                    let got = reaction(id);
                    assert!((got - expected).abs() <= expected.abs() * 1e-6, "{at} {id} got {got}, expected {expected}");
                }
            });
        }
    }
}

#[test]
fn small_inclinations_can_reverse_contact_under_the_same_push() {
    use std::f64::consts::PI;
    for rise in [-1e-5_f64, -1e-11, -1e-13, 1e-13, 1e-11, 1e-5] {
        let fx = -0.00016;
        let mut doc = request(fx, 1600., "inactive", Form::Original);
        doc["model"]["supports"].as_array_mut().unwrap().pop();
        doc["model"]["nodes"][0]["position"]["y"] = json!(rise);
        // Why: Project the axial stretch and transverse deflection of AB onto X, including the tip couple.
        let length = 10_f64.hypot(rise);
        let axial = length / (200e9 * PI * 0.01 * 0.11);
        let ei = 200e9 * PI * (0.12_f64.powi(4) - 0.1_f64.powi(4)) / 64.;
        let lateral = length.powi(3) / (3. * ei);
        let (c, s) = (10. / length, rise / length);
        let compliance = c * c * axial + s * s * lateral;
        let free = fx * compliance + 1600. * s * (c * (lateral - axial) + 0.05 * length.powi(2) / (2. * ei));
        solve(&doc, &format!("root height={rise}"), |out, at| {
            tip_shear(out, at);
            seat(out, at, "rest", free < 0., (-free / compliance).max(0.));
            let ux = result(out, "B", "global_nodal_displacement_x", None, "mm", at);
            assert!((ux - 1000. * free.max(0.)).abs() <= 1e-9, "{at} B ux {ux}");
        });
    }
}

#[test]
fn the_tip_guide_or_spring_carries_a_real_horizontal_force() {
    use std::f64::consts::PI;
    let ea = 200e9 * PI * 0.01 * 0.11;
    let ei = 200e9 * PI * (0.12_f64.powi(4) - 0.1_f64.powi(4)) / 64.;
    let arm_ea = 200e9 * PI * 0.05 * 0.45;
    let arm_ei = 200e9 * PI * (0.5_f64.powi(4) - 0.4_f64.powi(4)) / 64.;
    let (x, y) = (0.05_f64, 0.01);
    let length = x.hypot(y);
    // Why: A unit X force stretches AB, bends it through lever y, and stretches and bends BC.
    let compliance = 10. / ea + y * y * 10. / ei + x * x / (length * arm_ea) + y * y * length / (3. * arm_ei);
    for (fx, k) in [(-0.00016, None), (0.00016, Some(1e12)), (-0.00016, Some(1e7)), (0.00016, Some(1e3))] {
        let free = fx * 10. / ea - y * 1600. * (50. + x * 10.) / ei
            + x * y * 1600. * (1. / (length * arm_ea) - length / (3. * arm_ei));
        let reaction = -free / (compliance + k.map_or(0., |rate| 1. / rate));
        for initial in [None, Some("active"), Some("inactive")] {
            let mut doc = request(fx, 1600., initial.unwrap_or("inactive"), Form::Original);
            let supports = doc["model"]["supports"].as_array_mut().unwrap();
            supports.truncate(if initial.is_some() { 2 } else { 1 });
            let mut tip = json!({"id":"tip","node":"C","family":"guide","restraints":["UX"],"provenance":"invented"});
            if let Some(rate) = k {
                tip["family"] = json!("spring");
                tip["stiffness"] = json!({"dof":"UX","value":{"value":rate,"unit":"N/m"}});
            }
            supports.push(tip);
            solve(&doc, &format!("tip {k:?} {initial:?}"), |out, at| {
                end_actions(out, at, false, false, fx + reaction, reaction, 0.);
                let force = result(out, "tip", "support_reaction_component_v2", Some("Fx"), "N", at);
                assert!((force - reaction).abs() <= 1e-4 + 1e-6 * reaction.abs(), "{at} tip {force}");
                if initial.is_some() {
                    seat(out, at, "rest", false, 0.);
                }
            });
        }
    }
}

#[test]
fn a_gap_or_a_second_rest_has_its_own_contact_state() {
    for fx in [-0.00016, 0.00016] {
        let mut doc = request(fx, 1600., "inactive", Form::Original);
        doc["model"]["supports"][2]["nonlinear"]["gap"]["value"] = json!(1e-12);
        doc["model"]["supports"].as_array_mut().unwrap().remove(1);
        solve(&doc, &format!("stop Fx={fx}"), |out, at| {
            let limit = 200e9 * std::f64::consts::PI * 0.01 * 0.11 / 10. * 1e-12;
            seat(out, at, "gap", fx > limit, fx.min(limit) - fx);
            end_actions(out, at, false, false, fx.min(limit), 0., 0.);
        });
        let mut doc = request(fx, 1600., "inactive", Form::Original);
        let supports = &mut doc["model"]["supports"];
        supports[2] = supports[1].clone();
        supports[2]["id"] = json!("other");
        supports[2]["node"] = json!("C");
        supports[2]["nonlinear"]["active_when"] = json!("negative_reaction");
        solve(&doc, &format!("two rests Fx={fx}"), |out, at| {
            seat(out, at, "rest", fx < 0., (-fx).max(0.));
            seat(out, at, "other", false, 0.);
            end_actions(out, at, false, false, fx.max(0.), 0., 0.);
        });
    }
}

#[test]
fn orthogonal_and_collinear_arms_also_transmit_the_tip_load() {
    for (x, y, couple) in [(0., 0.005, 0.), (0., 0.05, 0.), (0., 0.05, 160000.), (0.01, 0., 0.)] {
        for fx in [0.00016, -0.00016, 53.] {
            for (initial, grouped) in [("inactive", true), ("active", true), ("inactive", false), ("active", false)] {
                let mut doc = request(fx, 1600., initial, Form::Original);
                let model = &mut doc["model"];
                if !grouped {
                    model["supports"].as_array_mut().unwrap().pop();
                }
                model["nodes"][2]["position"] = json!({"x":10.+x,"y":y,"z":0.});
                model["pipe_segments"][1]["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
                if couple != 0. {
                    model["load_cases"][0]["primitive_loads"].as_array_mut().unwrap().push(json!({
                        "id":"tip-moment","category":"concentrated_moment","dimension":"moment","direction":"rotation_z",
                        "magnitude":{"value":couple,"unit":"N*m"},"target":{"type":"node","node":"C"},"provenance":"invented"
                    }));
                }
                solve(&doc, &format!("BC=({x},{y}) Fx={fx} Mz={couple} {initial} grouped={grouped}"), |out, at| {
                    tip_shear(out, at);
                    seat(out, at, "rest", fx < 0., (-fx).max(0.));
                    if grouped {
                        seat(out, at, "gap", false, 0.);
                    }
                    let root = result(out, "root", "support_reaction_component_v2", Some("Fx"), "N", at);
                    assert!((root + fx.max(0.)).abs() <= 1e-4, "{at} root {root}");
                    let moment = result(out, "root", "support_reaction_component_v2", Some("Mz"), "N*m", at);
                    let expected = -1600. * (10. + x) - couple;
                    assert!((moment - expected).abs() <= 1e-4 + 1e-6 * expected.abs(), "{at} root moment {moment}");
                });
            }
        }
    }
}

#[test]
fn a_free_row_still_reports_equilibrium_without_loading_the_released_support() {
    for (id, fx) in [("rest", 53.), ("gap", 1000.)] {
        let mut doc = request(fx, 1600., "inactive", Form::Original);
        let supports = doc["model"]["supports"].as_array_mut().unwrap();
        supports.retain(|s| s["id"] == "root" || s["id"] == id);
        solve(&doc, id, |out, at| {
            seat(out, at, id, false, 0.);
            for (kind, component) in [
                ("nonlinear_support_final_reaction", None),
                ("support_reaction_component_v2", Some("Fx")),
                ("support_reaction_force_magnitude_v2", Some("force_magnitude")),
            ] {
                assert_eq!(result(out, id, kind, component, "N", at), 0., "{at} {kind}");
            }
            let residual = result(out, "nonlinear_supports", "nonlinear_support_observed_free_dof_force_residual", None, "N", at);
            assert!(residual.is_finite() && residual > 0., "{at} free row residual {residual}");
            end_actions(out, at, false, false, fx, 0., 0.);
        });
    }
}

#[test]
fn a_transverse_force_alone_keeps_the_split_span_at_the_seat() {
    let splits: &[&[(&str, f64)]] = &[&[("M", 4.)], &[("M", 2.), ("N", 7.)]];
    for stations in splits {
        for (x, y) in [(0., 0.05), (0.05, 0.01), (0.05, -0.01)] {
            for initial in ["inactive", "active"] {
                let mut doc = request(0., 1600., initial, Form::Original);
                let model = &mut doc["model"];
                model["supports"].as_array_mut().unwrap().pop();
                model["nodes"][2]["position"] = json!({"x":10.+x,"y":y,"z":0.});
                model["pipe_segments"][1]["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
                split_feed(model, stations);
                solve(&doc, &format!("{stations:?} BC=({x},{y}) {initial}"), |out, at| {
                    tip_shear(out, at);
                    let state = result(out, "rest", "nonlinear_support_active_set_state_code", None, "state_code", at);
                    seat(out, at, "rest", state == 1., 0.);
                    for &(node, _) in stations.iter().chain(&[("B", 10.)]) {
                        let ux = result(out, node, "global_nodal_displacement_x", None, "mm", at);
                        assert!(ux.abs() <= 1e-9, "{at} {node} moved {ux} mm");
                    }
                });
            }
        }
    }
}

#[test]
fn a_loaded_intermediate_node_has_its_own_extension() {
    let mut doc = request(53., 1600., "inactive", Form::Original);
    let model = &mut doc["model"];
    model["supports"].as_array_mut().unwrap().pop();
    split_feed(model, &[("M", 4.)]);
    model["load_cases"][0]["primitive_loads"][1]["target"]["node"] = json!("M");
    solve(&doc, "pull at M", |out, at| {
        let expected = 1000. * 53. * 4. / (200e9 * std::f64::consts::PI * 0.01 * 0.11);
        for node in ["M", "B"] {
            let ux = result(out, node, "global_nodal_displacement_x", None, "mm", at);
            assert!((ux - expected).abs() <= 1e-9 + 1e-6 * expected, "{at} {node} moved {ux} mm");
        }
        seat(out, at, "rest", false, 0.);
        tip_shear(out, at);
    });
}

#[test]
fn an_unloaded_perpendicular_tip_follows_the_lift_off_joint() {
    let ea = 200e9 * std::f64::consts::PI * 0.01 * 0.11;
    for initial in ["active", "inactive"] {
        for force in [-0.00016, 0.00016, -0.01, -1e-9] {
            let mut doc = request(force, 0., initial, Form::Original);
            let model = &mut doc["model"];
            model["nodes"][1]["position"] = json!({"x":0.,"y":0.,"z":2.});
            model["nodes"][2]["position"] = json!({"x":0.05,"y":0.,"z":2.});
            model["pipe_segments"][1]["section"] = model["pipe_segments"][0]["section"].clone();
            model["pipe_segments"][0]["y_reference"] = json!({"x":1.,"y":0.,"z":0.});
            model["pipe_segments"][1]["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
            let loads = model["load_cases"][0]["primitive_loads"].as_array_mut().unwrap();
            loads.remove(0);
            loads[0]["direction"] = json!("global_z");
            model["supports"].as_array_mut().unwrap().pop();
            model["supports"][1]["nonlinear"] = json!({"behavior":"lift_off","dof":"UZ",
                "initial_state":initial,"contact_when":"negative_reaction"});
            solve(&doc, &format!("lift-off {initial} Fz={force}"), |out, at| {
                let state = result(out, "rest", "nonlinear_support_active_set_state_code", None, "state_code", at);
                assert_eq!(state, if force > 0. { 1. } else { 0. }, "{at}");
                // Why: The unloaded tip adds no stiffness to translation of B along the feed.
                let axial = force.min(0.);
                for (node, expected) in [("root", -axial), ("rest", axial - force)] {
                    let got = result(out, node, "support_reaction_component_v2", Some("Fz"), "N", at);
                    assert!((got - expected).abs() <= force.abs() * 1e-6, "{at} {node} got {got}");
                }
                let target = 1000. * 2. * axial / ea;
                for node in ["B", "C"] {
                    let uz = result(out, node, "global_nodal_displacement_z", None, "mm", at);
                    assert!((uz - target).abs() <= target.abs() * 1e-6, "{at} {node} got {uz}");
                }
            });
        }
    }
}

fn fork(
    nodes: &[(&str, [f64; 3])],
    pipes: &[(&str, &str, f64, f64, [f64; 3])],
    loads: &[(&str, &str, f64)],
) -> Value {
    let mut doc = request(1., 0., "inactive", Form::Original);
    let model = &mut doc["model"];
    model["supports"].as_array_mut().unwrap().truncate(1);
    let xyz = |[x, y, z]: [f64; 3]| json!({"x":x,"y":y,"z":z});
    model["nodes"] = nodes.iter().map(|&(id,p)| json!({
        "id":id,"position":xyz(p),"provenance":"invented"
    })).collect();
    model["pipe_segments"] = pipes.iter().map(|&(a,b,diameter,wall,reference)| json!({
        "id":format!("{a}-{b}"),"from":a,"to":b,"material":"steel","y_reference":xyz(reference),
        "section":{"outside_diameter":{"value":diameter,"unit":"m"},"wall_thickness":{"value":wall,"unit":"m"}},
        "provenance":"invented"
    })).collect();
    model["load_cases"][0]["primitive_loads"] = loads.iter().enumerate().map(|(i,&(node,axis,value))| json!({
        "id":format!("f{i}"),"category":"concentrated_force","dimension":"force","target":{"type":"node","node":node},
        "direction":axis,"magnitude":{"value":value,"unit":"N"},"provenance":"invented"
    })).collect();
    doc
}

#[test]
fn a_linear_guide_does_not_restrain_the_other_two_arms_in_the_feed_direction() {
    let z = [0., 0., 1.];
    let mut doc = fork(
        &[("A",[0.;3]), ("M",[0.,0.8,0.]), ("B",[0.,2.,0.]), ("C",[0.,1.8,0.5]), ("E",[0.,2.,-0.05])],
        &[("A","M",0.12,0.01,z), ("M","B",0.12,0.01,z), ("B","C",0.12,0.01,z), ("B","E",0.5,0.05,[1.,0.,0.])],
        &[("B","global_y",-1000.)],
    );
    doc["model"]["supports"].as_array_mut().unwrap().push(json!({
        "id":"hold","node":"C","family":"guide","restraints":["UZ"],"provenance":"invented"
    }));
    solve(&doc, "two linear arms", |out, at| {
        let reaction = result(out, "hold", "support_reaction_component_v2", Some("Fz"), "N", at);
        assert!(reaction.abs() <= 1e-4, "{at} {reaction}");
        let ea = 200e9 * std::f64::consts::PI * 0.01 * 0.11;
        for (id, x) in [("M",0.8), ("B",2.), ("C",2.), ("E",2.)] {
            let y = result(out, id, "global_nodal_displacement_y", None, "mm", at);
            let expected = -1000. * 1000. * x / ea;
            assert!((y - expected).abs() <= 1e-6 * expected.abs(), "{at} {id} {y}");
        }
    });
}

#[test]
fn opposite_axial_loads_leave_the_guided_tee_unloaded() {
    let x = [1., 0., 0.];
    let z = [0., 0., 1.];
    let f = 0.00016;
    let mut doc = fork(
        &[("A",[0.;3]), ("M",[0.,0.,0.4]), ("N",[0.,0.,0.8]), ("B",[0.,0.,2.]),
          ("C",[0.005,0.,2.]), ("T",[0.4,0.,0.4])],
        &[("A","M",0.12,0.01,x), ("M","N",0.12,0.01,x), ("N","B",0.5,0.05,x),
          ("B","C",0.12,0.01,z), ("M","T",0.12,0.01,z)],
        &[("B","global_z",f), ("M","global_z",-f)],
    );
    let supports = doc["model"]["supports"].as_array_mut().unwrap();
    supports.push(json!({"id":"rest","node":"B","family":"nonlinear","restraints":[],"provenance":"invented",
        "nonlinear":{"behavior":"one_way","dof":"UZ","initial_state":"inactive","active_when":"positive_reaction"}}));
    supports.push(json!({"id":"guide","node":"T","family":"guide","restraints":["UZ"],"provenance":"invented"}));
    solve(&doc, "guided tee", |out, at| {
        // Why: Only MN and NB extend. The equal opposite forces leave AM and MT at rest.
        let extension = f * (0.4 / (0.01 * 0.11) + 1.2 / (0.05 * 0.45)) / (200e9 * std::f64::consts::PI);
        let z = result(out, "B", "global_nodal_displacement_z", None, "mm", at);
        assert!((z - 1000. * extension).abs() <= 1e-6 * 1000. * extension, "{at} {z}");
        for id in ["root","rest","guide"] {
            let reaction = result(out, id, "support_reaction_component_v2", Some("Fz"), "N", at);
            assert!(reaction.abs() <= f * 1e-6, "{at} {id} {reaction}");
        }
    });
}

#[test]
fn a_small_transverse_force_still_bends_the_feed_beside_a_large_orthogonal_load() {
    let x = [1.,0.,0.];
    let z = [0.,0.,1.];
    let mut doc = fork(
        &[("A",[0.;3]), ("M",[0.,0.,0.8]), ("B",[0.,0.,2.]), ("C",[-0.003,0.004,2.002]), ("E",[0.02,0.03,2.01])],
        &[("A","M",0.5,0.05,x), ("M","B",0.5,0.05,x), ("B","C",0.5,0.249,z), ("B","E",0.12,0.01,z)],
        &[("B","global_z",1000.), ("C","global_y",-300.), ("E","global_x",1e-9)],
    );
    doc["model"]["supports"].as_array_mut().unwrap().push(json!({
        "id":"rest","node":"B","family":"nonlinear","restraints":[],"provenance":"invented",
        "nonlinear":{"behavior":"lift_off","dof":"UX","initial_state":"inactive","contact_when":"positive_reaction"}
    }));
    for force in [1e-9, 0., 1.] {
        doc["model"]["load_cases"][0]["primitive_loads"][2]["magnitude"]["value"] = json!(force);
        solve(&doc, &format!("two loaded tips Fx={force}"), |out, at| {
            // Why: Only the X force at E drives rotation about Y, including its 10 mm lever arm beyond B.
            let ei = 200e9 * std::f64::consts::PI * (0.5_f64.powi(4) - 0.4_f64.powi(4)) / 64.;
            let expected = force * 0.8 * (2.01 - 0.4) / ei;
            let theta = result(out, "M", "global_nodal_rotation_y", None, "rad", at);
            assert!((theta - expected).abs() <= 1e-12 + 1e-6 * expected, "{at} {theta}, expected {expected}");
            assert_eq!(theta > 0., force > 0., "{at} {theta}");
            seat(out, at, "rest", false, 0.);
        });
    }
}

#[test]
fn a_repeated_boundary_can_settle_with_both_tip_guides_undriven() {
    let x = [1.,0.,0.];
    let z = [0.,0.,1.];
    let mut doc = fork(
        &[("A",[0.;3]), ("B",[0.,10.,0.]), ("C",[0.,10.,0.005]), ("E",[0.03,10.01,0.02])],
        &[("A","B",0.12,0.01,z), ("B","C",0.5,0.249,x), ("B","E",0.5,0.05,z)],
        &[("B","global_y",0.00016)],
    );
    let supports = doc["model"]["supports"].as_array_mut().unwrap();
    for node in ["C","E"] {
        supports.push(json!({"id":format!("hold{node}"),"node":node,"family":"guide","restraints":["UZ"],"provenance":"invented"}));
    }
    supports.push(json!({"id":"rest","node":"B","family":"nonlinear","restraints":[],"provenance":"invented",
        "nonlinear":{"behavior":"one_way","dof":"UZ","initial_state":"active","active_when":"positive_reaction"}}));
    solve(&doc, "rest at zero thrust", |out, at| {
        let state = result(out, "rest", "nonlinear_support_active_set_state_code", None, "state_code", at);
        assert!(state == 0. || state == 1., "{at}");
        for id in ["root","rest","holdC","holdE"] {
            let reaction = result(out, id, "support_reaction_component_v2", Some("Fz"), "N", at);
            assert!(reaction.abs() <= 1e-4, "{at} {id} {reaction}");
        }
    });
}

#[test]
fn two_successive_offsets_transmit_the_full_moment_to_the_clamp() {
    let z = [0.,0.,1.];
    let f = 0.00016;
    let mut doc = fork(
        &[("A",[0.;3]), ("M",[2.,0.,0.]), ("N",[7.,0.,0.]), ("B",[10.,0.,0.]),
          ("C",[10.002,-0.003,0.004]), ("D",[10.302,-0.003,0.104])],
        &[("A","M",0.12,0.01,z), ("M","N",0.5,0.05,z), ("N","B",0.5,0.05,z),
          ("B","C",0.5,0.05,z), ("C","D",0.12,0.01,z)],
        &[("B","global_x",-f), ("M","global_x",-f), ("D","global_x",2.*f)],
    );
    doc["model"]["supports"].as_array_mut().unwrap().push(json!({
        "id":"rest","node":"B","family":"nonlinear","restraints":[],"provenance":"invented",
        "nonlinear":{"behavior":"lift_off","dof":"UX","initial_state":"active","contact_when":"negative_reaction"}
    }));
    for mode in [DenseScrutiny, SparseInteractive] {
        let value = run_linear_static_preview_value_with_mode(doc.clone(), mode).unwrap();
        let typed = run_linear_static_preview_with_mode(serde_json::from_value(doc.clone()).unwrap(), mode);
        for (entry, out) in [("value", value), ("typed", typed)] {
            let at = &format!("two offsets {mode:?} {entry}");
            if mode == SparseInteractive {
                assert_eq!(out.status.mechanics, "MODEL_INCOMPLETE", "{at}");
                assert!(out.results.is_empty(), "{at}");
                assert!(out.diagnostics.iter().any(|d| d.code == "NUMERICAL_INTEGRITY_UNRESOLVED"
                    && d.message.contains("nonpositive or cancellation-unresolved structural pivot")
                    && d.message.contains("global_dof: Some(19)")), "{at}");
                continue;
            }
            assert_eq!(out.status.mechanics, "MECHANICS_SOLVED", "{at}");
            for (axis, expected) in [("Mx",0.), ("My",-2.*f*0.104), ("Mz",-2.*f*0.003)] {
                let moment = result(&out, "root", "support_reaction_component_v2", Some(axis), "N*m", at);
                assert!((moment - expected).abs() <= 1e-4 + 1e-6 * expected.abs(), "{at} {axis} {moment}");
                if expected != 0. {
                    assert!(moment < 0., "{at} {axis} {moment}");
                }
            }
            // Why: Compatibility at B splits the load at M according to the stiffness on either side.
            let left = 0.01 * 0.11 / 2.;
            let right = 0.05 * 0.45 / 8.;
            seat(&out, at, "rest", true, -f * left / (left + right));
        }
    }
}

#[test]
fn two_arms_transmit_the_axial_pull_and_the_offset_couple() {
    let mut doc = request(0.00016, 0., "active", Form::Original);
    let model = &mut doc["model"];
    model["supports"].as_array_mut().unwrap().pop();
    model["nodes"][2]["position"] = json!({"x":10.,"y":0.,"z":0.3});
    model["pipe_segments"][1]["section"] = model["pipe_segments"][0]["section"].clone();
    model["pipe_segments"][0]["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
    model["pipe_segments"][1]["y_reference"] = json!({"x":1.,"y":0.,"z":0.});
    split_feed(model, &[("M0", 4.)]);
    let mut arm = model["pipe_segments"][0].clone();
    arm["id"] = json!("BE");
    arm["from"] = json!("B");
    arm["to"] = json!("E");
    model["nodes"].as_array_mut().unwrap().push(json!({
        "id":"E","position":{"x":10.,"y":-0.05,"z":0.},"provenance":"invented"
    }));
    model["pipe_segments"].as_array_mut().unwrap().push(arm);
    let loads = model["load_cases"][0]["primitive_loads"].as_array_mut().unwrap();
    loads.remove(0);
    loads[0]["target"]["node"] = json!("C");
    loads.push(json!({"id":"twist","category":"concentrated_moment","dimension":"moment",
        "direction":"rotation_x","target":{"type":"node","node":"C"},
        "magnitude":{"value":-0.001,"unit":"N*m"},"provenance":"invented"}));
    solve(&doc, "branch twist", |out, at| {
        seat(out, at, "rest", false, 0.);
        // Why: The unloaded side branch supplies no restraint. Both moments reach the clamp.
        for (component, expected) in [("Mx", 0.001), ("My", -0.3 * 0.00016)] {
            let got = result(out, "root", "support_reaction_component_v2", Some(component), "N*m", at);
            assert!((got - expected).abs() <= expected.abs() * 1e-6, "{at} {component} got {got}");
        }
    });
}

fn held_tip(fx: f64, initial: &str, one_way: bool, stations: &[(&str, f64)]) -> Value {
    let mut doc = request(fx, 1600., initial, Form::Original);
    let model = &mut doc["model"];
    model["nodes"][2]["position"] = json!({"x":10.002,"y":-0.003,"z":0.004});
    for pipe in model["pipe_segments"].as_array_mut().unwrap() {
        pipe["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
    }
    model["supports"][2] = if one_way {
        json!({"id":"tip","node":"C","family":"nonlinear","restraints":[],"provenance":"invented",
               "nonlinear":{"behavior":"one_way","dof":"UY","initial_state":initial,"active_when":"negative_reaction"}})
    } else {
        json!({"id":"tip","node":"C","family":"guide","restraints":["UY"],"provenance":"invented"})
    };
    split_feed(model, stations);
    doc
}

#[test]
fn a_held_tip_takes_the_transverse_load_without_bending_the_feed() {
    let ea = 200e9 * std::f64::consts::PI * 0.01 * 0.11;
    for stations in [&[][..], &[("M0", 4.)], &[("M0", 2.), ("M1", 7.)]] {
        for (fx, initial, one_way) in [
            (0.00016, "inactive", false), (0.00016, "inactive", true),
            (0.00016, "active", false), (0.00016, "active", true), (-0.00016, "inactive", false),
        ] {
            let doc = held_tip(fx, initial, one_way, stations);
            for mode in [DenseScrutiny, SparseInteractive] {
                let value = run_linear_static_preview_value_with_mode(doc.clone(), mode).unwrap();
                let typed = run_linear_static_preview_with_mode(serde_json::from_value(doc.clone()).unwrap(), mode);
                for (entry, out) in [("value", value), ("typed", typed)] {
                    let at = &format!("{stations:?} Fx={fx} {initial} one_way={one_way} {mode:?} {entry}");
                    if mode == SparseInteractive && (stations.is_empty() || one_way || initial == "active" || fx < 0.) {
                        assert_eq!(out.status.mechanics, "MODEL_INCOMPLETE", "{at}");
                        assert!(out.results.is_empty(), "{at}");
                        assert!(out.diagnostics.iter().any(|d| d.code == "NUMERICAL_INTEGRITY_UNRESOLVED"
                            && d.message.contains("nonpositive or cancellation-unresolved structural pivot")), "{at}");
                        continue;
                    }
                    assert_eq!(out.status.mechanics, "MECHANICS_SOLVED", "{at}");
                    check(&out, fx, None, at);
                    let tip = result(&out, "tip", "support_reaction_component_v2", Some("Fy"), "N", at);
                    assert!((tip + 1600.).abs() <= 1e-4 + 1e-6 * 1600., "{at} tip {tip}");
                    if one_way {
                        let state = result(&out, "tip", "nonlinear_support_active_set_state_code", None, "state_code", at);
                        assert_eq!(state, 1., "{at}");
                    }
                    // Why: A free axial pull stretches the feed uniformly. The unloaded arm translates with B.
                    for &(node, x) in stations.iter().chain(&[("C", 10.)]) {
                        let ux = result(&out, node, "global_nodal_displacement_x", None, "mm", at);
                        let target = 1000. * fx.max(0.) * x / ea;
                        assert!((ux - target).abs() <= target * 1e-6, "{at} {node} got {ux}, expected {target}");
                    }
                }
            }
        }
    }
}

#[test]
fn a_subdivision_keeps_its_guide_spring_or_change_of_section() {
    let fx = 0.00016;
    let ea = 200e9 * std::f64::consts::PI * 0.01 * 0.11;
    for variant in ["guide", "spring", "section", "transverse"] {
        let closes = matches!(variant, "section" | "transverse");
        let mut doc = held_tip(fx, "inactive", closes, &[("M0", 2.), ("M1", 7.)]);
        let model = &mut doc["model"];
        let mut middle_ea = ea;
        if variant == "section" {
            let section = &mut model["pipe_segments"][1]["section"];
            section["outside_diameter"]["value"] = json!(0.16);
            section["wall_thickness"]["value"] = json!(0.018);
            middle_ea = 200e9 * std::f64::consts::PI * 0.018 * (0.16 - 0.018);
        } else {
            let axis = if variant == "transverse" { "UZ" } else { "UX" };
            let mut support = json!({"id":"hold","node":"M0","family":"guide","restraints":[axis],"provenance":"invented"});
            if variant == "spring" {
                support["family"] = json!("spring");
                support["stiffness"] = json!({"dof":"UX","value":{"value":1e6,"unit":"N/m"}});
            }
            model["supports"].as_array_mut().unwrap().push(support);
        }
        // Why: The spring and the first two metres act in parallel. The last eight metres carry the whole pull.
        let first = match variant {
            "guide" => 0.,
            "spring" => fx / (ea / 2. + 1e6),
            _ => fx * 2. / ea,
        };
        let joint = first + fx * (5. / middle_ea + 3. / ea);
        let out = run_linear_static_preview_value_with_mode(doc.clone(), DenseScrutiny).unwrap();
        let typed = run_linear_static_preview_with_mode(serde_json::from_value(doc).unwrap(), DenseScrutiny);
        for (entry, out) in [("value", out), ("typed", typed)] {
            let at = &format!("{variant} {entry}");
            assert_eq!(out.status.mechanics, "MECHANICS_SOLVED", "{at}");
            seat(&out, at, "rest", false, 0.);
            for (id, expected) in [("M0", first), ("B", joint), ("C", joint)] {
                let ux = result(&out, id, "global_nodal_displacement_x", None, "mm", at);
                assert!((ux - 1000. * expected).abs() <= 1e-6 * 1000. * expected, "{at} {id} got {ux}");
            }
            if matches!(variant, "guide" | "spring") {
                let force = result(&out, "hold", "support_reaction_component_v2", Some("Fx"), "N", at);
                let expected = if variant == "guide" { -fx } else { -1e6 * first };
                assert!((force - expected).abs() <= 1e-6 * expected.abs(), "{at} got {force}");
            }
        }
    }
}

#[test]
fn a_free_transverse_load_bends_the_feed_beside_a_held_tip() {
    let ei = 200e9 * std::f64::consts::PI * (0.12_f64.powi(4) - 0.1_f64.powi(4)) / 64.;
    for (node, a) in [("M0", 2.), ("B", 10.)] {
        let mut doc = held_tip(0.00016, "inactive", false, &[("M0", 2.), ("M1", 7.)]);
        let model = &mut doc["model"];
        model["nodes"][4]["position"] = json!({"x":10.1,"y":0.15,"z":0.06});
        let loads = model["load_cases"][0]["primitive_loads"].as_array_mut().unwrap();
        let mut lateral = loads[0].clone();
        lateral["id"] = json!("out-of-plane");
        lateral["target"]["node"] = json!(node);
        lateral["direction"] = json!("global_z");
        lateral["magnitude"]["value"] = json!(3.1);
        loads.push(lateral);
        // Why: Bending about Y does not displace the guide in Y. The portion beyond the load follows its slope.
        solve(&doc, node, |out, at| {
            let z = result(out, "B", "global_nodal_displacement_z", None, "mm", at);
            let expected = 1000. * 3.1 * a * a * (30. - a) / (6. * ei);
            assert!((z - expected).abs() <= 1e-9 + 1e-6 * expected, "{at} B moved {z}, expected {expected}");
            let reaction = result(out, "root", "support_reaction_component_v2", Some("Fz"), "N", at);
            assert!((reaction + 3.1).abs() <= 1e-4 + 1e-6 * 3.1, "{at} root {reaction}");
        });
    }
}

#[test]
fn a_free_skew_tip_transmits_the_lever_arm_moment_to_the_split_run() {
    let mut doc = held_tip(0.00016, "inactive", true, &[("M0", 2.), ("M1", 7.)]);
    doc["model"]["supports"].as_array_mut().unwrap().pop();
    let value = run_linear_static_preview_value_with_mode(doc.clone(), DenseScrutiny).unwrap();
    let typed = run_linear_static_preview_with_mode(serde_json::from_value(doc).unwrap(), DenseScrutiny);
    for (entry, out) in [("value", value), ("typed", typed)] {
        assert_eq!(out.status.mechanics, "MECHANICS_SOLVED", "{entry}");
        tip_shear(&out, entry);
        seat(&out, entry, "rest", false, 0.);
        // Why: The vertical load has a torsional lever arm of 4 mm and a bending arm of 10.002 m about A.
        for (axis, expected) in [("Mx", 1600. * 0.004), ("My", 0.), ("Mz", -1600. * 10.002)] {
            let got = result(&out, "root", "support_reaction_component_v2", Some(axis), "N*m", entry);
            assert!((got - expected).abs() <= 1e-4 + 1e-6 * expected.abs(), "{entry} {axis} got {got}");
        }
    }
}

#[test]
fn an_open_gap_beside_the_rest_preserves_the_zero_load_and_both_real_load_senses() {
    for sign in [-1., 1.] {
        for fx in [0., 1e-12, -1e-12] {
            for initial in ["active", "inactive"] {
                let mut doc = request(fx, 1600., initial, Form::Original);
                let model = &mut doc["model"];
                split_feed(model, &[("M", 4.)]);
                model["pipe_segments"][2]["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
                if sign < 0. {
                    model["supports"][1]["nonlinear"]["active_when"] = json!("negative_reaction");
                    model["supports"][2]["nonlinear"]["closes_when"] = json!("negative_displacement");
                }
                solve(&doc, &format!("split signed gap {sign} {fx} {initial}"), |out, at| {
                    tip_shear(out, at);
                    seat(out, at, "gap", false, 0.);
                    let state = result(out, "rest", "nonlinear_support_active_set_state_code", None, "state_code", at);
                    let held = if fx == 0. { state == 1. } else { sign * fx < 0. };
                    let expected = if held { -fx } else { 0. };
                    seat(out, at, "rest", held, expected);
                    let force = result(out, "rest", "nonlinear_support_final_reaction", None, "N", at);
                    assert_eq!(force, expected, "{at}");
                    let stroke = result(out, "rest", "nonlinear_support_final_displacement", None, "mm", at);
                    let extension = 1000. * (fx + force) * 10. / (200e9 * std::f64::consts::PI * 0.01 * 0.11);
                    assert!((stroke - extension).abs() <= 1e-6 * extension.abs(), "{at} stroke {stroke}");
                });
            }
        }
    }
}

#[test]
fn alternating_sections_at_first_contact_keep_the_sparse_solution_and_dense_pivot_screen() {
    for initial in ["inactive", "active"] {
        let mut doc = request(0., 1600., initial, Form::Original);
        let model = &mut doc["model"];
        model["nodes"][2]["position"] = json!({"x":10.,"y":0.005,"z":0.});
        model["pipe_segments"][1]["y_reference"] = json!({"x":0.,"y":0.,"z":1.});
        split_feed(model, &[("M", 2.), ("N", 7.)]);
        let middle = &mut model["pipe_segments"][1]["section"];
        middle["outside_diameter"]["value"] = json!(0.145);
        middle["wall_thickness"]["value"] = json!(0.012);
        for mode in [SparseInteractive, DenseScrutiny] {
            let value = run_linear_static_preview_value_with_mode(doc.clone(), mode).unwrap();
            let typed = run_linear_static_preview_with_mode(serde_json::from_value(doc.clone()).unwrap(), mode);
            for (entry, out) in [("value", value), ("typed", typed)] {
                let at = &format!("alternating {initial} {mode:?} {entry}");
                if mode == DenseScrutiny {
                    assert_eq!(out.status.mechanics, "MODEL_INCOMPLETE", "{at}");
                    assert!(out.results.is_empty(), "{at}");
                    assert!(out.diagnostics.iter().any(|d| d.code == "NUMERICAL_INTEGRITY_UNRESOLVED"
                        && d.message.contains("nonpositive or cancellation-unresolved structural pivot")), "{at}");
                    continue;
                }
                assert_eq!(out.status.mechanics, "MECHANICS_SOLVED", "{at} {:?}", out.diagnostics);
                tip_shear(&out, at);
                seat(&out, at, "gap", false, 0.);
                let state = result(&out, "rest", "nonlinear_support_active_set_state_code", None, "state_code", at);
                seat(&out, at, "rest", state == 1., 0.);
                let stroke = result(&out, "rest", "nonlinear_support_final_displacement", None, "mm", at);
                assert!(stroke.abs() <= 1e-9, "{at} stroke {stroke}");
            }
        }
    }
}

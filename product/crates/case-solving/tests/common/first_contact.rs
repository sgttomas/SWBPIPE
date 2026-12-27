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

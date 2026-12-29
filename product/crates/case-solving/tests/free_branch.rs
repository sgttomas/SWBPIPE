//! A vertical branch on a horizontal line between two clamps.
//! Reference movements and reactions follow from releasing B, applying unit
//! actions at B, T1, T2 and C, and enforcing zero motion at B. On each shared
//! span integrate axial, torsional and bending products over EA, GJ and EI
//! respectively. Simpson's rule integrates the quadratic products exactly.
#![cfg(not(swbpipe_replay))]

use open_pipe_stress_product_physics::{
    run_linear_static_preview_value_with_mode, run_linear_static_preview_with_mode, MechanicsEnvelope,
    PreviewSolverMode::{self, DenseScrutiny, SparseInteractive},
};
use serde_json::{json, Value};

fn branch(extension: bool, gap: Option<&str>) -> Value {
    let node = |id, x, y, z| json!({"id":id,"position":{"x":x,"y":y,"z":z},"provenance":"invented"});
    let pipe = |from: &str, to: &str, vertical| {
        json!({
            "id":format!("{from}{to}"),"from":from,"to":to,"material":"steel","provenance":"invented",
            "section":{"outside_diameter":{"value":0.1683,"unit":"m"},"wall_thickness":{"value":0.00711,"unit":"m"}},
            "y_reference":(if vertical {json!({"x":1.,"y":0.,"z":0.})} else {json!({"x":0.,"y":0.,"z":1.})})
        })
    };
    let anchor = |id: &str| {
        json!({"id":format!("fix{id}"),"node":id,"family":"anchor",
        "restraints":["UX","UY","UZ","RX","RY","RZ"],"provenance":"invented"})
    };
    let mut nodes = vec![
        node("A", 0., 0., 0.),
        node("T1", 4.5, 0., 0.),
        node("T2", 5., 0.5, 0.),
        node("B", 5., 6., 0.),
        node("C", 4.5, 0., if extension { 2. } else { 0.005 }),
    ];
    let mut pipes = vec![
        pipe("A", "T1", false),
        pipe("T1", "T2", false),
        pipe("T2", "B", false),
        pipe("T1", "C", true),
    ];
    if extension {
        nodes.extend([node("D", 9., 6., 0.), node("E", 9., 6., 0.005)]);
        pipes.extend([pipe("B", "D", false), pipe("D", "E", true)]);
    }
    let mut supports = vec![anchor("A"), anchor("B")];
    if let Some(at) = gap {
        supports.push(
            json!({"id":"gap","node":at,"family":"nonlinear","restraints":[],"provenance":"invented",
            "nonlinear":{"behavior":"gap","dof":"UX","initial_state":"inactive","closes_when":"positive_displacement",
                "gap":{"value":0.05,"unit":"m"}}}),
        );
    }
    json!({"model":{
        "schema_version":"0.9.0","document_kind":"openpipestress.product_preview.model",
        "project":{"id":"branch","units":{"length":"m","force":"N","angle":"rad","pressure":"Pa","stress":"Pa","temperature":"degC"}},
        "analysis_status":{"mechanics":"not_run","rule_check":"not_run","professional_acceptance":"not_requested"},
        "nodes":nodes,"pipe_segments":pipes,"supports":supports,
        "materials":[{"id":"steel","elastic_modulus":{"value":2e11,"unit":"Pa"},
            "shear_modulus":{"value":2e11/2.6,"unit":"Pa"},"provenance":"invented"}],
        "load_cases":[{"id":"test","provenance":"invented","primitive_loads":[{"id":"P","category":"concentrated_force",
            "dimension":"force","target":{"type":"node","node":"T2"},"direction":"global_z",
            "magnitude":{"value":-1000.,"unit":"N"},"provenance":"invented"}]}]
    },"materials":[]})
}

fn exercise(request: Value, modes: &[PreviewSolverMode], check: impl Fn(&MechanicsEnvelope)) {
    for &mode in modes {
        let value = run_linear_static_preview_value_with_mode(request.clone(), mode).unwrap();
        let typed = run_linear_static_preview_with_mode(serde_json::from_value(request.clone()).unwrap(), mode);
        for (entry, out) in [("value", value), ("typed", typed)] {
            assert_eq!(
                out.status.mechanics, "MECHANICS_SOLVED",
                "{mode:?} {entry} {:?}",
                out.diagnostics
            );
            if request["model"]["supports"][2]["family"] == "nonlinear" {
                close(&out, "result:nonlinear-support:gap:state-code", "state_code", 0., 0.);
                close(&out, "result:nonlinear-support:gap:ux-reaction", "N", 0., 0.);
            }
            check(&out);
        }
    }
}

fn close(out: &MechanicsEnvelope, id: &str, unit: &str, expected: f64, tolerance: f64) {
    let row = out
        .results
        .iter()
        .find(|r| r.id == id)
        .unwrap_or_else(|| panic!("missing {id}"));
    assert_eq!(row.unit, unit);
    assert!(
        (row.value - expected).abs() <= tolerance,
        "{id} got {}, expected {expected}",
        row.value
    );
}

#[test]
fn free_branch_follows_the_joint_even_when_carrying_thrust() {
    for gap in [None, Some("C"), Some("T1")] {
        for (thrust, uz, ux, b) in [
            (0., -6.160276385455903, 0.009089892379558127, 453.3874670909446),
            (-100., -6.746462077392129, 0.009897448497012715, 487.4505593564244),
        ] {
            let mut doc = branch(false, gap);
            if thrust != 0. {
                let loads = doc["model"]["load_cases"][0]["primitive_loads"].as_array_mut().unwrap();
                let mut extra = loads[0].clone();
                extra["id"] = json!("extra");
                extra["target"]["node"] = json!("C");
                extra["magnitude"]["value"] = json!(thrust);
                loads.push(extra);
            }
            exercise(doc, &[SparseInteractive, DenseScrutiny], |out| {
                close(out, "result:disp:T2:uz", "mm", uz, 1e-9);
                close(out, "result:disp:C:ux", "mm", ux, 1e-9);
                close(out, "result:disp:T1:rz", "rad", 0., 1e-12);
                close(out, "result:support-action:4:test:4:fixB:Fz", "N", b, 1e-6);
                close(
                    out,
                    "result:support-action:4:test:4:fixA:Fz",
                    "N",
                    1000. - thrust - b,
                    1e-6,
                );
                close(out, "result:element-global-end:T1C:end_j:fz", "N", thrust, 1e-6);
                close(out, "result:element-global-end:T1C:end_j:fx", "N", 0., 1e-6);
            });
        }
    }
}

#[test]
fn the_unloaded_extension_beyond_the_clamp_does_not_move_the_line() {
    let check = |length: f64| move |out: &MechanicsEnvelope| {
        close(out, "result:disp:T2:uz", "mm", -6.160276385455903, 1e-9);
        close(out, "result:disp:C:ux", "mm", length * 3.635956951823251 / 2., 1e-9);
        close(out, "result:disp:E:ux", "mm", 0., 1e-9);
        close(out, "result:element-global-end:DE:end_j:fx", "N", 0., 1e-6);
        close(
            out,
            "result:support-action:4:test:4:fixB:Fz",
            "N",
            453.3874670909446,
            1e-6,
        );
    };
    for gap in [None, Some("T1"), Some("C"), Some("D")] {
        let mut doc = branch(true, gap);
        doc["model"]["nodes"][4]["position"]["z"] = json!(0.005);
        exercise(doc, &[SparseInteractive, DenseScrutiny], check(0.005));
    }
    exercise(branch(true, None), &[SparseInteractive, DenseScrutiny], check(2.));
    // Why: The preliminary dense solve with a gap stops before contact refinement on this extension.
    for gap in ["C", "D", "E"] {
        exercise(branch(true, Some(gap)), &[SparseInteractive], check(2.));
    }
}

#[test]
fn an_applied_small_torque_keeps_both_joint_and_relative_twist() {
    for torque in [-1e-6, 1e-6] {
        let mut doc = branch(false, Some("C"));
        doc["model"]["load_cases"][0]["primitive_loads"]
            .as_array_mut()
            .unwrap()
            .push(json!({
                "id":"torque","category":"concentrated_moment","dimension":"moment","direction":"rotation_z",
                "target":{"type":"node","node":"C"},"magnitude":{"value":torque,"unit":"N*m"},"provenance":"invented"
            }));
        exercise(doc, &[SparseInteractive, DenseScrutiny], |out| {
            close(out, "result:disp:T1:rz", "rad", torque * 2.4619794982515694e-7, 1e-20);
            close(out, "result:disp:C:rz", "rad", torque * 2.48971879380755e-7, 1e-20);
            close(out, "result:element-global-end:T1C:end_j:mz", "N*m", torque, 1e-14);
        });
    }
}

#[test]
fn a_ground_spring_on_the_tip_keeps_its_shear_and_moment() {
    let mut doc = branch(false, None);
    let k = 1e8;
    doc["model"]["supports"].as_array_mut().unwrap().push(json!({
        "id":"spring","node":"C","family":"spring","restraints":["UX"],"provenance":"invented",
        "stiffness":{"dof":"UX","value":{"value":k,"unit":"N/m"}}
    }));
    // Why: The spring sees the tip's free displacement plus the flexibility under a unit X load.
    let force = -9.089892379558127e-6 / (1. / k + 6.267335138391e-9);
    exercise(doc, &[SparseInteractive, DenseScrutiny], |out| {
        close(out, "result:element-global-end:T1C:end_j:fx", "N", force, 1e-6);
        close(
            out,
            "result:element-global-end:T1C:end_i:my",
            "N*m",
            -0.005 * force,
            1e-6,
        );
        close(out, "result:disp:T1:rz", "rad", force * 5.058545566578023e-10, 1e-12);
    });
}

#[test]
fn a_side_load_on_the_line_still_twists_the_joint_with_two_short_branches() {
    for gap in [None, Some("T1"), Some("C"), Some("D")] {
        let mut doc = branch(true, gap);
        let model = &mut doc["model"];
        model["nodes"][4]["position"]["z"] = json!(0.005);
        model["pressure_contract"] =
            json!({"version":"3.0.0","mode":"exact_pressure_v3","shear_model":"euler_bernoulli"});
        model["materials"][0].as_object_mut().unwrap().remove("shear_modulus");
        model["materials"][0]["constitutive_basis"] = json!("homogeneous_isotropic_E_nu_v1");
        model["materials"][0]["poisson_ratio"] = json!({"value":0.3,"unit":"1"});
        for pipe in model["pipe_segments"].as_array_mut().unwrap() {
            pipe["section"]["corrosion_allowance"] = json!({"value":0.,"unit":"m"});
            pipe["section"]["mill_tolerance"] = json!({"value":0.,"unit":"m"});
        }
        let case = &mut model["load_cases"][0];
        case["pressure_regions"] = json!([]);
        let loads = case["primitive_loads"].as_array_mut().unwrap();
        let mut extra = loads[0].clone();
        extra["id"] = json!("side");
        extra["direction"] = json!("global_x");
        extra["magnitude"]["value"] = json!(1.);
        loads.push(extra);
        exercise(doc, &[SparseInteractive, DenseScrutiny], |out| {
            close(out, "result:disp:T2:uz", "mm", -6.160276385455903, 1e-9);
            close(out, "result:disp:T1:rz", "rad", -9.430531779377945e-8, 1e-12);
            close(out, "result:disp:C:ux", "mm", 0.009095788539173418, 1e-9);
            close(out, "result:element-global-end:T1C:end_j:fx", "N", 0., 1e-6);
            close(out, "result:element-global-end:DE:end_j:fz", "N", 0., 1e-6);
        });
    }
}

#[test]
fn a_sticking_shoe_uses_the_held_motion_for_member_forces_and_stress() {
    for loaded in [false, true] {
        let mut doc = branch(true, None);
        let model = &mut doc["model"];
        model["supports"].as_array_mut().unwrap().push(json!({
            "id":"shoeT2","node":"T2","family":"nonlinear","restraints":[],"provenance":"invented",
            "nonlinear":{"behavior":"friction","dof":"UZ","initial_state":"sticking",
              "friction_coefficient":{"value":0.3,"unit":"1"},"normal_reaction":{"value":100000.,"unit":"N"}}
        }));
        if loaded {
            let loads = model["load_cases"][0]["primitive_loads"]
                .as_array_mut()
                .unwrap();
            let mut extra = loads[0].clone();
            extra["id"] = json!("extra");
            extra["target"]["node"] = json!("T1");
            extra["magnitude"]["value"] = json!(-500.);
            loads.push(extra);
        }
        for mode in [DenseScrutiny, SparseInteractive] {
            let value = run_linear_static_preview_value_with_mode(doc.clone(), mode).unwrap();
            let typed = run_linear_static_preview_with_mode(
                serde_json::from_value(doc.clone()).unwrap(),
                mode,
            );
            for out in [value, typed] {
                assert_eq!(
                    out.status.mechanics, "MECHANICS_SOLVED",
                    "{mode:?} {:?}",
                    out.diagnostics
                );
                close(
                    &out,
                    "result:nonlinear-support:shoeT2:state-code",
                    "state_code",
                    2.,
                    0.,
                );
                close(&out, "result:disp:T2:uz", "mm", 0., 0.);
                close(
                    &out,
                    "result:nonlinear-support:shoeT2:uz-reaction",
                    "N",
                    if loaded { 1475.7787 } else { 1000. },
                    1e-4,
                );
                // Why: With T2 held, only a load away from the shoe bends the line.
                for (anchor, member, end, reaction, stress) in [
                    ("fixA", "AT1", "end_i", 69.6179, 1339718.32),
                    ("fixB", "T2B", "end_j", -45.3967, 1195532.62),
                ] {
                    let target = if loaded { reaction } else { 0. };
                    close(
                        &out,
                        &format!("result:support-action:4:test:4:{anchor}:Fz"),
                        "N",
                        target,
                        1e-4,
                    );
                    close(
                        &out,
                        &format!("result:element-global-end:{member}:{end}:fz"),
                        "N",
                        target,
                        1e-4,
                    );
                    close(
                        &out,
                        &format!("result:elastic-maximum:4:test:3:{member}:nominal_section"),
                        "Pa",
                        if loaded { stress } else { 0. },
                        0.1,
                    );
                }
                if !loaded {
                    for row in &out.results {
                        if row.id.starts_with("result:disp:")
                            || row.id.starts_with("result:element-global-end:")
                            || matches!(row.unit.as_str(), "Pa" | "MPa")
                        {
                            assert_eq!(row.value, 0., "{mode:?} {}", row.id);
                        }
                    }
                }
            }
        }
    }
}

//! The saved O-1 line has one rest. Its reaction depends on the choice in each case.
pub mod support;
use support::*;
use swbpipe_case_solving::{PreviewSolverMode, solve_straight_model};

fn study() -> Model {
    let mut doc = json!(properties().records());
    let source = doc["project"]["source"].clone();
    let field = |value: Value| json!({"entered":{"value":value,"source":source}});
    let records = doc["records"].as_array_mut().unwrap();
    let section = records.iter_mut().find(|r| r["id"] == "section").unwrap();
    section["fields"]["mill_tolerance"] = field(q(0., "m"));
    let mut add = |kind: &str, id: &str, fields: Value| {
        let entered: serde_json::Map<_, _> = fields
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, v)| (key.clone(), field(v.clone())))
            .collect();
        records.push(json!({"id":id,"kind":kind,"fields":entered,"source":source}));
    };
    for (node, x, z) in [
        ("A", 0., 0.),
        ("B1", 0., 1.),
        ("B2", 0.3, 1.3),
        ("S", 1.3, 1.3),
        ("C", 1.8, 1.3),
    ] {
        add(
            "node",
            node,
            json!({"x":q(x,"m"),"y":q(0.,"m"),"z":q(z,"m")}),
        );
    }
    for (member, from, to) in [
        ("riser", "A", "B1"),
        ("turn", "B1", "B2"),
        ("run", "B2", "S"),
        ("cap", "S", "C"),
    ] {
        let mut span = json!({"from_node":from,"to_node":to,"material":"material","section":"section",
            "local_y_x":q(0.,"1"),"local_y_y":q(1.,"1"),"local_y_z":q(0.,"1")});
        if member == "turn" {
            span.as_object_mut().unwrap().extend(
                json!({
                    "geometry_source":"RT-A3 O-1","modifier_source":"RT-A3 O-1",
                    "radius":q(0.3,"m"),"angle":q(90.,"deg"),
                    "local_y_x":q(-1.,"1"),"local_y_y":q(0.,"1"),"local_y_z":q(1.,"1"),
                    "flexibility_in_plane":q(2.,"1"),"flexibility_out_of_plane":q(2.,"1")
                })
                .as_object()
                .unwrap()
                .clone(),
            );
            add("bend", member, span);
        } else {
            add("pipe", member, span);
        }
    }
    add(
        "support",
        "root",
        json!({"node":"A","family":"anchor","restraints":["UX","UY","UZ","RX","RY","RZ"]}),
    );
    add(
        "support",
        "rest",
        json!({"node":"S","family":"rest","sense":"positive","restraints":["UZ"]}),
    );
    add("end", "in", json!({"node":"A","kind":"closed"}));
    add("end", "out", json!({"node":"C","kind":"closed"}));
    add(
        "pressure_region",
        "inside",
        json!({"pressure":q(10.,"MPa"),"pressure_basis":"gauge",
        "members":["riser","turn","run","cap"],"terminals":["in","out"]}),
    );
    for (id, w) in [("light", 100.), ("heavy", 400.)] {
        add(
            "point_load",
            id,
            json!({"axes":"model","node":"S","force_z":q(-w,"N")}),
        );
    }
    for (id, load, include) in [
        ("O1-LIFT", "light", true),
        ("exclude", "light", false),
        ("O1-CONTACT", "heavy", true),
    ] {
        add(
            "case",
            id,
            json!({"category":"Invented static check","loads":[load],
            "pressure_regions":["inside"],"pressure_elongation":include}),
        );
    }
    let authored = Model::open(&doc.to_string()).unwrap();
    Model::open(authored.stored()).unwrap()
}

#[test]
fn pressure_lifts_the_lightly_loaded_pipe_only_when_the_case_includes_lengthening() {
    let model = study();
    let package: Value = serde_json::from_str(include_str!(
        "../../reference/validation/references/rt_a3_nonlinear/references.json"
    ))
    .unwrap();
    for mode in [
        PreviewSolverMode::SparseInteractive,
        PreviewSolverMode::DenseScrutiny,
    ] {
        let reply = solve_straight_model(&model, mode).unwrap();
        assert_eq!(reply.status.mechanics, "MECHANICS_SOLVED");
        for id in ["O1-LIFT", "O1-CONTACT", "exclude"] {
            let find = |kind: &str, unit: &str| {
                let mut rows = reply.results.iter().filter(|r| {
                    r.entity_ref == "rest"
                        && r.kind == kind
                        && r.basis_ref
                            .as_ref()
                            .is_some_and(|b| b.ref_type == "load_case" && b.ref_id == id)
                });
                let item = rows.next().unwrap();
                assert!(rows.next().is_none());
                assert_eq!(item.unit, unit);
                item.value
            };
            // Why: Without lengthening the vertical force at the rest goes entirely into the rest.
            let (state, force, lift) = if id == "exclude" {
                (1., 100., 0.)
            } else {
                let reference = package["cases"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|c| c["id"] == id)
                    .unwrap();
                let support = &reference["nonlinear_supports"]["support:REST"];
                let state = match support["state"].as_str().unwrap() {
                    "inactive" => 0.,
                    "active" => 1.,
                    other => panic!("unexpected O-1 state {other}"),
                };
                assert_eq!(support["reaction"]["unit"], "N");
                assert_eq!(support["separation"]["unit"], "m");
                (
                    state,
                    support["reaction"]["value"].as_f64().unwrap(),
                    support["separation"]["value"].as_f64().unwrap(),
                )
            };
            assert_eq!(
                find("nonlinear_support_active_set_state_code", "state_code"),
                state,
                "{id}"
            );
            assert!(
                (find("nonlinear_support_final_reaction", "N") - force).abs() <= 1e-4,
                "{id}"
            );
            assert!(
                (find("nonlinear_support_final_displacement", "mm") * 1e-3 - lift).abs() <= 1e-12,
                "{id}"
            );
        }
    }
}

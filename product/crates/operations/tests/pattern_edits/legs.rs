//! A generated leg shares the same section-weight and offset rules as a direct edit or split.
use super::*;
use beam::{get, q, text};
fn leg() -> Value {
    let mut input = from_named();
    input["arguments"]["run"]["legs"]
        .as_array_mut()
        .unwrap()
        .truncate(1);
    input
}
fn weighted(key: &str) -> Model {
    let mut d = empty().records().clone();
    let mut section = get(&mut d, "section").clone();
    section.id = "larger".into();
    q(&mut section, "outside_diameter", 400., "mm");
    let mut material = get(&mut d, "material").clone();
    material.id = "light".into();
    q(&mut material, "density", 2700., "kg/m^3");
    q(get(&mut d, "material"), "density", 7850., "kg/m^3");
    let p = get(&mut d, "AB");
    text(p, "bare_basis", key);
    q(p, "section_weight", 46.848, "kg/m");
    q(p, "entered_weight", 20., "kg/m");
    q(p, "conversion_gravity", 9.81, "m/s^2");
    text(p, "conversion_basis", "mass_per_length");
    d.records.extend([section, material]);
    Model::from_records(d).unwrap()
}
#[test]
fn a_different_section_invalidates_only_the_derived_weight() {
    changed_input("section", "larger");
}
#[test]
fn a_different_material_invalidates_only_the_derived_weight() {
    changed_input("material", "light");
}
fn changed_input(key: &str, id: &str) {
    let list = catalog();
    for actor in AUTHORS {
        let before = weighted("from_section");

        let mut edit = leg();
        edit["arguments"]["run"]["legs"][0][key] = json!(id);
        let (after, _) = checked(&list, before.clone(), actor, &edit);
        for name in ["CD", "DE"] {
            let p = after.get(name).unwrap();
            assert!(p.entered("section_weight").is_none(), "{key}");
            assert!(p.entered("conversion_basis").is_none());
            assert_eq!(p.text("bare_basis"), Some("from_section"));
            assert_eq!(p.quantity("entered_weight").unwrap().value, 20.);
        }
        assert_eq!(after.get("AB"), before.get("AB"));
    }
}
#[test]
fn changed_entered_weight_dimension_invalidates_its_conversion() {
    let list = catalog();
    for actor in AUTHORS {
        let mut edit = leg();
        edit["arguments"]["run"]["legs"][0]["properties"] =
            json!({"entered_weight":{"value":200,"unit":"N/m"}});
        let (after, _) = checked(&list, weighted("entered"), actor, &edit);
        assert!(after
            .get("CD")
            .unwrap()
            .entered("conversion_basis")
            .is_none());
        assert_eq!(
            after
                .get("CD")
                .unwrap()
                .quantity("entered_weight")
                .unwrap()
                .unit,
            "N/m"
        );
    }
}
#[test]
fn invalid_lump_and_partial_vectors_are_never_added() {
    let list = catalog();
    let mut accepted = Vec::new();
    for actor in AUTHORS {
        for (field, value, unit) in [
            ("component_weight", -50., "kg"),
            ("component_weight", 50., "kg"),
            ("offset_x", 1., "m"),
            ("centre_of_gravity_x", 1., "m"),
        ] {
            for mut input in [leg(), generated()] {
                input["arguments"]["run"]["legs"][0]["properties"] =
                    json!({(field):{"value":value,"unit":unit}});
                let mut e = Editor::new(&list, empty(), ()).unwrap();
                if e.apply(actor, "test", &input.to_string()).is_ok() {
                    accepted.push(field);
                } else {
                    reject(&list, empty(), actor, &input);
                }
            }
        }
    }
    assert!(accepted.is_empty(), "{accepted:?}");
}
fn body() -> Model {
    let mut d = empty().records().clone();
    let p = get(&mut d, "AB");
    q(p, "component_weight", 500., "kg");
    q(p, "added_weight", 9., "N/m");
    for (key, value) in [
        ("centre_of_gravity_x", 1.),
        ("centre_of_gravity_y", 0.),
        ("centre_of_gravity_z", 0.),
    ] {
        q(p, key, value, "m");
    }
    Model::from_records(d).unwrap()
}
#[test]
fn one_lump_follows_the_turned_leg_once() {
    let list = catalog();
    let mut edit = leg();
    let part = &mut edit["arguments"]["run"]["legs"][0];
    part["geometry"] = json!({"to":{"x":4,"y":3,"z":0,"unit":"m"}});
    part["local_y"] = json!({"x":0,"y":0,"z":1});
    part["parts"]
        .as_array_mut()
        .unwrap()
        .push(json!({"node":"F","pipe":"EF"}));
    for actor in AUTHORS {
        let (after, _) = checked(&list, body(), actor, &edit);
        let p = after.get("CD").unwrap();
        assert_eq!(p.quantity("component_weight").unwrap().value, 500.);
        for id in ["DE", "EF"] {
            let row = after.get(id).unwrap();
            assert!(row.entered("component_weight").is_none());
            assert!(row.entered("centre_of_gravity_x").is_none());
            assert_eq!(row.quantity("added_weight").unwrap().value, 9.);
        }
        assert_eq!(p.quantity("centre_of_gravity_y").unwrap().value, 1.);
        assert_eq!(p.quantity("centre_of_gravity_x").unwrap().value, 0.);
    }
}

#[test]
fn generated_divisions_match_a_real_split_for_explicit_and_copied_properties() {
    let list = catalog();
    for actor in AUTHORS {
        let draft = body();
        for mut divided in [leg(), generated()] {
            let legs = divided["arguments"]["run"]["legs"].as_array_mut().unwrap();
            legs.truncate(1);
            if legs[0].get("copy_from").is_none() {
                legs[0]["properties"] = json!({"added_weight":{"value":9,"unit":"N/m"},"component_weight":{"value":500,"unit":"kg"},"centre_of_gravity_x":{"value":1,"unit":"m"},"centre_of_gravity_y":{"value":0,"unit":"m"},"centre_of_gravity_z":{"value":0,"unit":"m"}});
            }
            let mut one = divided.clone();
            one["arguments"]["run"]["legs"][0]["parts"] = json!([{"node":"E","pipe":"CD"}]);
            let (before, _) = checked(&list, draft.clone(), actor, &one);
            let mut editor = Editor::new(&list, before, ()).unwrap();
            editor.apply(actor,"cut",&json!({"id":"cut","operation":"split_pipe_run","arguments":{"target":"CD","split":{"fraction":0.5,"new_node":"D","new_pipe":"DE"}}}).to_string()).unwrap();
            let (after, _) = checked(&list, draft.clone(), actor, &divided);
            for id in ["CD", "DE"] {
                let split = editor.model().get(id).unwrap();
                let pipe = after.get(id).unwrap();
                for key in [
                    "from_node",
                    "to_node",
                    "added_weight",
                    "component_weight",
                    "centre_of_gravity_x",
                    "centre_of_gravity_y",
                    "centre_of_gravity_z",
                ] {
                    assert_eq!(pipe.fields.get(key), split.fields.get(key), "{id}.{key}");
                }
            }
        }
    }
}

fn with_offset(offset: [f64; 3], reference: bool) -> Model {
    let mut d = body().records().clone();
    let p = get(&mut d, "AB");
    for (axis, n) in ["x", "y", "z"].into_iter().zip(offset) {
        let key = format!("offset_{axis}");
        q(p, &key, n, "mm");
        p.fields
            .get_mut(&key)
            .unwrap()
            .entered
            .as_mut()
            .unwrap()
            .source
            .note = Some("old".into());
        if !reference {
            p.fields.remove(&format!("local_y_{axis}"));
        }
    }
    Model::from_records(d).unwrap()
}

fn turn(x: f64, y: f64, z: f64) -> Value {
    let mut edit = leg();
    let first = &mut edit["arguments"]["run"]["legs"][0];
    first["geometry"] = json!({"to":{"x":x,"y":y,"z":z,"unit":"m"}});
    first["local_y"] = json!({"x":0,"y":1,"z":1});
    edit
}

#[test]
fn offsets_use_old_roll_only_for_inherited_vectors_on_a_real_turn() {
    let list = catalog();
    let old = with_offset([1., 2., 3.], true);
    for actor in AUTHORS {
        for (edit, expected) in [
            (turn(12., 0., 0.), [1., 2., 3.]),
            (turn(1., 0., 0.), [-1., 2., -3.]),
            (turn(4., 0., 2.), [-3., 2., 1.]),
        ] {
            let (after, _) = checked(&list, old.clone(), actor, &edit);
            assert_eq!(old.get("AB"), after.get("AB"));
            for id in ["CD", "DE"] {
                let pipe = after.get(id).unwrap();
                assert_eq!(weights::read(pipe, "offset_"), expected);
                for (key, changed) in [
                    ("offset_x", expected[0] != 1.),
                    ("offset_y", false),
                    ("offset_z", expected[2] != 3.),
                ] {
                    let a = &pipe.fields[key].entered.as_ref().unwrap().source;
                    assert_eq!(a.note.is_none(), changed);
                    assert_eq!(a.author, actor);
                    assert_eq!(pipe.quantity(key).unwrap().unit, "mm");
                }
            }
        }
        let mut edit = turn(4., 2., 0.);
        let reason = reject(&list, old.clone(), actor, &edit);
        assert!(
            reason.contains("offset") && reason.contains("local y"),
            "{reason}"
        );
        let absent = with_offset([1., 2., 3.], false);
        assert!(reject(&list, absent.clone(), actor, &edit).contains("offset"));
        for n in [0., 2.] {
            let (m, _) = checked(&list, with_offset([n, 0., 0.], false), actor, &edit);
            assert_eq!(weights::read(m.get("CD").unwrap(), "offset_"), [0., n, 0.]);
        }
        let mut first = absent.records().clone();
        get(&mut first, "AB").fields.remove("from_node");
        let (m, _) = checked(&list, Model::from_records(first).unwrap(), actor, &edit);
        assert_eq!(weights::read(m.get("CD").unwrap(), "offset_"), [1., 2., 3.]);
        edit["arguments"]["run"]["legs"][0]["properties"] =
            json!({"offset_x":{"value":1,"unit":"m"}});
        assert!(reject(&list, old.clone(), actor, &edit).contains("offset_y"));
        edit["arguments"]["run"]["legs"][0]["properties"] = json!({
        "offset_x":{"value":1,"unit":"m"},"offset_y":{"value":2,"unit":"m"},"offset_z":{"value":3,"unit":"m"},
        "centre_of_gravity_x":{"value":4,"unit":"m"},"centre_of_gravity_y":{"value":5,"unit":"m"},"centre_of_gravity_z":{"value":6,"unit":"m"}});
        let (after, _) = checked(&list, absent, actor, &edit);
        assert_eq!(
            weights::read(after.get("CD").unwrap(), "offset_"),
            [1., 2., 3.]
        );
        assert_eq!(
            weights::read(after.get("CD").unwrap(), "centre_of_gravity_"),
            [4., 5., 6.]
        );
    }
}

#[test]
fn an_unchanged_section_and_imported_weight_follow_ordinary_copy_sources() {
    let list = catalog();
    for actor in AUTHORS {
        let mut edit = leg();
        edit["arguments"]["run"]["legs"][0]["section"] = json!("section");
        let (made, _) = checked(&list, weighted("from_section"), actor, &edit);
        assert_eq!(
            made.get("CD")
                .unwrap()
                .quantity("section_weight")
                .unwrap()
                .value,
            46.848
        );
        let mut d = empty().records().clone();
        let p = get(&mut d, "AB");
        text(p, "bare_basis", "imported");
        q(p, "imported_weight", 13., "kg/m");
        let m = Model::from_records(d).unwrap();
        let (ordinary, _) = checked(&list, m.clone(), actor, &once());
        let (projected, _) = checked(&list, m.clone(), actor, &edit);
        assert_eq!(
            projected.get("CD").unwrap().fields["imported_weight"],
            ordinary.get("next").unwrap().fields["imported_weight"]
        );
        edit["arguments"]["run"]["legs"][0]["properties"] =
            json!({"imported_weight":{"value":1,"unit":"kg/m"}});
        assert!(reject(&list, m, actor, &edit).contains("imported_weight"));
    }
}

//! Explicit load inputs, case membership and all-or-nothing editing through the held document.
#[path = "support/editor.rs"]
mod fixture;
#[path = "support/requests.rs"]
mod requests;
use open_pipe_stress_canonical_json::model::{Author, Model};
use open_pipe_stress_operation_applier::editor::{Catalogue, Editor};
use requests::*;
use serde_json::{json, Value};

fn q(value: f64, unit: &str) -> Value {
    json!({"value":value,"unit":unit})
}
fn run(list: &Catalogue) -> Model {
    let mut editor = Editor::new(list, fixture::document(), ()).unwrap();
    let tip = create(
        "create_node",
        "tip",
        0,
        json!({"x":q(2000.,"mm"),"y":q(0.,"m"),"z":q(0.,"m")}),
    );
    let pipe = create(
        "connect_pipe_run",
        "p",
        0,
        json!({
        "from_node":"origin","to_node":"tip","material":"material","section":"section",
        "local_y_x":q(0.,"1"),"local_y_y":q(1.,"1"),"local_y_z":q(0.,"1")}),
    );
    let root = create(
        "create_support",
        "fixed",
        1,
        json!({"node":"origin","family":"anchor",
        "restraints":["UX","UY","UZ","RX","RY","RZ"]}),
    );
    apply(&mut editor, Author::Person, &json!([tip, pipe, root]));
    editor.model().clone()
}
fn add(kind: &str, id: &str, fields: Value) -> Value {
    let mut step = create("create_primitive_load", id, 0, fields);
    step["arguments"]["case"] = json!("case");
    step["arguments"]["record"] = json!(kind);
    step
}
fn edit(kind: &str, id: &str, fields: Value) -> Value {
    json!({"operation":"update_load","id":format!("edit-{id}"),
        "arguments":{"target":id,"record":kind,"values":fields}})
}
fn delete(kind: &str, id: &str) -> Value {
    json!({"operation":"delete_primitive_load","id":format!("delete-{id}"),
        "arguments":{"target":id,"record":kind,"case":"case"}})
}

fn distribution() -> Value {
    json!({"axes":"local","element":"p","start":q(500.,"mm"),"end":q(2.,"m"),"x":q(-3.,"kN/m"),"y":q(4.,"N/m")})
}

#[test]
fn each_action_changes_its_own_fields_and_one_membership_and_preserves_its_target() {
    let list = catalogue();
    let base = run(&list);
    for actor in AUTHORS {
        for (kind, inputs, changes, target) in [
            (
                "distributed_load",
                distribution(),
                json!({"x":q(3.,"kN/m"),"y":q(-0.,"N/m")}),
                "p",
            ),
            (
                "imposed_motion",
                json!({"support":"fixed","axes":"model","movement_y":q(2.,"mm"),"rotation_x":q(1.,"deg")}),
                json!({"movement_y":q(-0.1,"in"),"rotation_x":q(0.5,"rad")}),
                "fixed",
            ),
            (
                "temperature_load",
                json!({"elements":["p"],"temperature":q(212.,"degF")}),
                json!({"temperature":q(25.,"degC")}),
                "p",
            ),
            (
                "temperature_load",
                json!({"elements":["p","fitting"],"interval":q(-36.,"degF")}),
                json!({"interval":q(10.,"K")}),
                "p",
            ),
            (
                "occasional_load",
                json!({"element":"p","axes":"local","distance":q(2.,"m"),"moment_x":q(2.,"N*m"),"force_z":q(-2.,"kN")}),
                json!({"moment_x":q(-5.,"N*m"),"force_z":q(3.,"kN")}),
                "p",
            ),
            (
                "point_load",
                json!({"node":"origin","axes":"model","force_x":q(1.,"kN")}),
                json!({"force_y":q(12.,"N"),"eccentricity_x":q(1.,"m"),"eccentricity_y":q(-0.1,"m"),"eccentricity_z":q(40.,"mm")}),
                "origin",
            ),
        ] {
            let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
            let add = add(kind, "a", inputs.clone());
            let receipt = apply(&mut editor, actor, &add);
            assert_eq!(receipt[0].records.len(), 2);
            assert!(receipt[0].records[0].before.is_none());
            assert_eq!(
                receipt[0].records[0].after.as_ref().unwrap().position,
                Some(0)
            );
            let row = editor.model().get("a").unwrap();
            assert_eq!(row.kind, kind);
            assert_eq!(row.fields.len(), inputs.as_object().unwrap().len());
            assert_eq!(row.source.author, actor);
            assert_eq!(row.source.pending, actor == Author::Assistant);
            for (name, value) in inputs.as_object().unwrap() {
                assert_eq!(json!(row.entered(name)), *value);
                assert_eq!(
                    row.fields[name].entered.as_ref().unwrap().source.author,
                    actor
                );
            }
            let previous = row.clone();
            let case = editor.model().get("case").unwrap().clone();
            assert_eq!(case.list("loads").unwrap(), ["load", "a"]);
            assert_eq!(
                case.fields["loads"].entered.as_ref().unwrap().source.author,
                actor
            );
            let update = edit(kind, "a", changes.clone());
            let other = if actor == Author::Person {
                Author::Assistant
            } else {
                Author::Person
            };
            let change = apply(&mut editor, other, &update);
            assert_eq!(change[0].records.len(), 1);
            let row = editor.model().get("a").unwrap();
            assert_eq!(row.source, previous.source);
            for (key, value) in changes.as_object().unwrap() {
                let entry = row.fields[key].entered.as_ref().unwrap();
                assert_eq!(json!(entry.value), *value);
                assert_eq!(entry.source.author, other);
                assert_eq!(entry.source.pending, other == Author::Assistant);
            }
            for (key, field) in &previous.fields {
                if changes.get(key).is_none() {
                    assert_eq!(&row.fields[key], field);
                }
            }
            assert_eq!(editor.model().get("case"), Some(&case));
            assert_eq!(editor.model().get(target), base.get(target));
            let before = row.clone();
            let remove = delete(kind, "a");
            let result = apply(&mut editor, actor, &remove);
            assert_eq!(result[0].records[0].before.as_ref().unwrap().record, before);
            assert!(result[0].records[0].after.is_none());
            assert!(editor.model().get("a").is_none());
            assert_eq!(
                editor.model().get("case").unwrap().list("loads").unwrap(),
                ["load"]
            );
            let mut batch = Editor::new(&list, base.clone(), ()).unwrap();
            apply(&mut batch, actor, &json!([add, update, remove]));
            assert_eq!(batch.model().stored(), editor.model().stored());
        }
    }
}

#[test]
fn bad_inputs_leave_the_load_and_case_unchanged_alone_and_after_a_valid_first_edit() {
    let list = catalogue();
    let base = run(&list);
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
        let first = edit("point_load", "load", json!({"force_y":q(5.,"N")}));
        for (kind, fields) in [
            ("distributed_load", json!({"axes":"model","x":q(5.,"N/m")})),
            ("distributed_load", json!({"element":"p","y":q(5.,"N/m")})),
            (
                "distributed_load",
                json!({"element":"origin","axes":"model","z":q(5.,"N/m")}),
            ),
            ("distributed_load", json!({"element":"p","axes":"local"})),
            (
                "distributed_load",
                json!({"element":"p","axes":"model","z":q(5.,"N")}),
            ),
            (
                "distributed_load",
                json!({"element":"p","axes":"model","x":q(1e308,"kN/mm")}),
            ),
            (
                "imposed_motion",
                json!({"axes":"model","movement_x":q(1.,"m")}),
            ),
            (
                "imposed_motion",
                json!({"support":"fixed","rotation_y":q(1.,"rad")}),
            ),
            (
                "imposed_motion",
                json!({"support":"origin","axes":"model","rotation_y":q(1.,"rad")}),
            ),
            (
                "imposed_motion",
                json!({"support":"fixed","axes":"local","movement_x":q(1.,"m")}),
            ),
            ("imposed_motion", json!({"support":"fixed","axes":"model"})),
            (
                "imposed_motion",
                json!({"support":"fixed","axes":"model","rotation_z":q(5.,"m")}),
            ),
            (
                "imposed_motion",
                json!({"support":"fixed","axes":"model","movement_y":q(1e-322,"mm")}),
            ),
            ("temperature_load", json!({"temperature":q(10.,"K")})),
            (
                "temperature_load",
                json!({"elements":[],"temperature":q(10.,"K")}),
            ),
            (
                "temperature_load",
                json!({"elements":["fixed"],"temperature":q(10.,"K")}),
            ),
            ("temperature_load", json!({"elements":["p"]})),
            (
                "temperature_load",
                json!({"elements":["p"],"temperature":q(0.,"K")}),
            ),
            (
                "temperature_load",
                json!({"elements":["p"],"temperature":q(-300.,"degC")}),
            ),
            (
                "temperature_load",
                json!({"elements":["p"],"temperature":q(350.,"K"),"interval":q(60.,"K")}),
            ),
            (
                "temperature_load",
                json!({"elements":["p"],"interval":q(10.,"N")}),
            ),
            (
                "occasional_load",
                json!({"node":"end","axes":"local","force_y":q(4.,"N")}),
            ),
            (
                "occasional_load",
                json!({"element":"p","axes":"model","distance":q(2010.,"mm"),"moment_y":q(4.,"N*m")}),
            ),
            (
                "occasional_load",
                json!({"node":"end","axes":"model","force_y":q(4.,"N"),"eccentricity_x":q(2.,"m")}),
            ),
            (
                "point_load",
                json!({"node":"end","axes":"model","moment_z":q(2.,"N*m"),"source":true}),
            ),
        ] {
            let bad = add(kind, "bad", fields);
            reject(&mut editor, actor, &bad);
            reject(&mut editor, actor, &json!([first, bad]));
        }
        for name in ["record", "case"] {
            let mut step = add("distributed_load", "test", distribution());
            step["arguments"].as_object_mut().unwrap().remove(name);
            reject(&mut editor, actor, &step);
        }
        for bad in ["unknown", "p", " case", ""] {
            let mut step = add("distributed_load", "bad", distribution());
            step["arguments"]["case"] = json!(bad);
            reject(&mut editor, actor, &step);
        }
        for name in [
            "node", "element", "axes", "distance", "kept", "origin", "pending", "case",
        ] {
            let bad = edit("point_load", "load", json!({(name):"new"}));
            reject(&mut editor, actor, &bad);
        }
    }
}

#[test]
fn a_distributed_load_is_either_full_length_or_bounded_in_the_entered_units() {
    let list = catalogue();
    let base = run(&list);
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
        let whole = add(
            "distributed_load",
            "d",
            json!({"element":"p","axes":"local","z":q(-2.,"kN/m")}),
        );
        apply(&mut editor, actor, &whole);
        let initial = editor.model().stored().to_owned();
        let limit = |values| edit("distributed_load", "d", values);
        for values in [
            json!({"start":q(0.,"m")}),
            json!({"end":q(2.,"m")}),
            json!({"start":q(-0.001,"m"),"end":q(2.,"m")}),
            json!({"start":q(2.01,"m"),"end":q(2.1,"m")}),
            json!({"start":q(0.,"m"),"end":q(2001.,"mm")}),
            json!({"start":q(1.,"m"),"end":q(1000.,"mm")}),
            json!({"start":q(2.,"ft"),"end":q(300.,"mm")}),
            json!({"element":"fitting"}),
            json!({"axes":"model"}),
            json!({"x":q(1e308,"kN/mm")}),
        ] {
            reject(&mut editor, actor, &limit(values));
        }
        let update = limit(json!({"start":q(1.,"ft"),"end":q(2000.,"mm")}));
        apply(&mut editor, actor, &update);
        let values = editor.model().get("d").unwrap();
        assert_eq!(values.quantity("start").unwrap().unit, "ft");
        assert_eq!(values.quantity("end").unwrap().value, 2000.);
        let shorten = json!({"operation":"set_field","id":"move","arguments":{
            "target":"tip","record":"node","values":{"x":q(1500.,"mm")}}});
        let reason = reject(&mut editor, actor, &shorten);
        assert!(reason.contains("d.end is beyond the end of p"), "{reason}");
        reject(&mut editor, actor, &call("delete_pipe_run", "p"));
        let mut clear = limit(json!({}));
        clear["arguments"]["remove"] = json!(["start"]);
        reject(&mut editor, actor, &clear);
        clear["arguments"]["remove"] = json!(["start", "end"]);
        apply(&mut editor, actor, &clear);
        assert_eq!(editor.model().stored(), initial);
        apply(&mut editor, actor, &shorten);
        assert!(editor.model().get("d").unwrap().entered("start").is_none());
    }
}

#[test]
fn a_temperature_and_an_interval_are_distinct_answers_and_the_target_is_fixed() {
    let list = catalogue();
    let base = run(&list);
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
        let step = add(
            "temperature_load",
            "heat",
            json!({"elements":["p"],"temperature":q(32.,"degF")}),
        );
        apply(&mut editor, actor, &step);
        let mut update = edit(
            "temperature_load",
            "heat",
            json!({"interval":q(-18.,"degF")}),
        );
        reject(&mut editor, actor, &update);
        update["arguments"]["remove"] = json!(["temperature"]);
        apply(&mut editor, actor, &update);
        let heat = editor.model().get("heat").unwrap();
        assert!(heat.entered("temperature").is_none());
        assert_eq!(heat.quantity("interval").unwrap().value, -18.);
        for change in [
            edit("temperature_load", "heat", json!({"elements":["fitting"]})),
            edit("temperature_load", "heat", json!({"pressure":q(1.,"MPa")})),
            edit("point_load", "heat", json!({"force_x":q(1.,"N")})),
            delete("point_load", "heat"),
        ] {
            reject(&mut editor, actor, &change);
        }
    }
}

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

fn wind(values: Value) -> Value {
    let mut fields = json!({"axes":"model","uniform_pressure":q(1250.,"Pa"),"shape_factor":q(1.2,"1"),
        "direction_x":q(0.,"1"),"direction_y":q(-1.,"1"),"direction_z":q(0.,"1")});
    fields
        .as_object_mut()
        .unwrap()
        .extend(values.as_object().unwrap().clone());
    add("wind_load", "wind", fields)
}
fn extent(id: &str, start: f64, end: f64) -> Value {
    create(
        "create_wind_span",
        id,
        0,
        json!({"element":"p","start_fraction":q(start,"1"),"end_fraction":q(end,"1")}),
    )
}

#[test]
fn ordered_fractional_exposure_rechecks_referenced_spans_without_double_counting() {
    let list = catalogue();
    let base = run(&list);
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
        for (from, to) in [(-0.001, 0.5), (0.1, 1.001), (0.75, 0.25), (0.5, 0.5)] {
            let reason = reject(&mut editor, actor, &extent("invalid", from, to));
            assert!(reason.contains("0 <= start < end <= 1"), "{reason}");
        }
        for key in ["element", "start_fraction", "end_fraction"] {
            let mut bad = extent("bad", 0., 1.);
            bad["arguments"]["values"]
                .as_object_mut()
                .unwrap()
                .remove(key);
            reject(&mut editor, actor, &bad);
        }
        let entries = [
            extent("half", 0., 0.5),
            extent("top", 0.5, 1.),
            extent("across", 0.25, 0.75),
        ];
        apply(&mut editor, actor, &json!(entries));
        reject(&mut editor, actor, &call("delete_pipe_run", "p"));
        for bad in [
            json!({}),
            json!({"elements":["p","p"]}),
            json!({"elements":["not-here"]}),
            json!({"elements":["p"],"spans":["half"]}),
            json!({"spans":["half","across"]}),
            json!({"spans":["top","across"]}),
            json!({"spans":["p"]}),
            json!({"elements":["p"],"direction_y":q(0.,"1")}),
            json!({"elements":["p"],"axes":"local"}),
            json!({"elements":["p"],"uniform_pressure":q(1e308,"GPa")}),
        ] {
            reject(&mut editor, actor, &wind(bad));
        }
        for key in [
            "uniform_pressure",
            "shape_factor",
            "direction_x",
            "direction_y",
            "direction_z",
            "axes",
        ] {
            let mut bad = wind(json!({"elements":["p"]}));
            bad["arguments"]["values"]
                .as_object_mut()
                .unwrap()
                .remove(key);
            reject(&mut editor, actor, &bad);
        }
        let selected = wind(json!({"spans":["top","half"],"elements":["fitting"]}));
        apply(&mut editor, actor, &selected);
        let load = editor.model().get("wind").unwrap().clone();
        assert_eq!(load.list("spans").unwrap(), ["top", "half"]);
        assert_eq!(load.quantity("uniform_pressure").unwrap().value, 1250.);
        assert_eq!(load.quantity("direction_y").unwrap().value, -1.);
        assert_eq!(
            load.fields["spans"].entered.as_ref().unwrap().source.author,
            actor
        );
        let boundary = |to| {
            json!({"operation":"set_field","id":"adjust","arguments":{
            "record":"wind_span","target":"half","values":{"end_fraction":q(to,"1")}}})
        };
        let message = reject(&mut editor, actor, &boundary(0.51));
        assert!(message.contains("overlap"), "{message}");
        reject(
            &mut editor,
            actor,
            &json!([
                edit("wind_load", "wind", json!({"shape_factor":q(1.5,"1")})),
                boundary(0.75)
            ]),
        );
        apply(&mut editor, actor, &boundary(0.4));
        assert_eq!(editor.model().get("wind"), Some(&load));
        assert_eq!(
            editor
                .model()
                .get("half")
                .unwrap()
                .quantity("end_fraction")
                .unwrap()
                .value,
            0.4
        );
        reject(&mut editor, actor, &call("delete_wind_span", "top"));
        let whole = edit(
            "wind_load",
            "wind",
            json!({"elements":["p"],"spans":[],"uniform_pressure":q(1.,"kPa")}),
        );
        apply(&mut editor, actor, &whole);
        let row = editor.model().get("wind").unwrap();
        assert_eq!(row.list("elements").unwrap(), ["p"]);
        assert_eq!(row.quantity("uniform_pressure").unwrap().unit, "kPa");
        assert!(row.list("spans").unwrap().is_empty());
        apply(
            &mut editor,
            actor,
            &edit("wind_load", "wind", json!({"elements":[]})),
        );
        assert!(editor
            .model()
            .get("wind")
            .unwrap()
            .list("elements")
            .unwrap()
            .is_empty());
        apply(
            &mut editor,
            actor,
            &json!([
                delete("wind_load", "wind"),
                call("delete_wind_span", "half"),
                call("delete_wind_span", "top"),
                call("delete_wind_span", "across")
            ]),
        );
        assert!(editor.model().get("half").is_none());
    }
}

#[test]
fn explicit_weight_and_seismic_inputs_keep_their_separate_gravity_and_authorship() {
    let list = catalogue();
    let base = run(&list);
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
        let weight = add(
            "weight_load",
            "self",
            json!({"parts":["pipe","contents"],"elements":["p"],"gravity":q(9.8,"m/s^2")}),
        );
        let seismic = add(
            "seismic_load",
            "inertia",
            json!({"axes":"model","elements":["p"],"g_x":q(-0.2,"1"),"g_z":q(0.1,"1"),"gravity":q(9.81,"m/s^2")}),
        );
        apply(&mut editor, actor, &json!([weight, seismic]));
        let w = editor.model().get("self").unwrap().clone();
        let s = editor.model().get("inertia").unwrap().clone();
        assert_eq!(w.quantity("gravity").unwrap().value, 9.8);
        assert_eq!(s.quantity("gravity").unwrap().value, 9.81);
        assert_eq!(s.quantity("g_x").unwrap().value, -0.2);
        assert_eq!(w.list("parts").unwrap(), ["pipe", "contents"]);
        let up = json!({"id":"vertical","operation":"set_model_setting","arguments":{"target":"project","values":{"up":"-X"}}});
        let changes = apply(&mut editor, actor, &up);
        assert_eq!(changes[0].affected_loads, ["self"]);
        assert_eq!(editor.model().get("inertia"), Some(&s));
        assert_eq!(editor.model().get("self"), Some(&w));
        let mut switch = edit(
            "seismic_load",
            "inertia",
            json!({"acceleration_z":q(-1.,"m/s^2")}),
        );
        reject(&mut editor, actor, &switch);
        switch["arguments"]["remove"] = json!(["g_x", "g_z"]);
        reject(&mut editor, actor, &switch);
        switch["arguments"]["remove"] = json!(["g_x", "g_z", "gravity"]);
        apply(&mut editor, actor, &switch);
        let acceleration = editor.model().get("inertia").unwrap();
        assert_eq!(acceleration.quantity("acceleration_z").unwrap().value, -1.);
        assert!(acceleration.entered("gravity").is_none());
        assert_eq!(
            acceleration.fields["acceleration_z"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .author,
            actor
        );
        apply(
            &mut editor,
            actor,
            &edit(
                "weight_load",
                "self",
                json!({"parts":["components"],"elements":["fitting"]}),
            ),
        );
        let revised = editor.model().get("self").unwrap();
        assert_eq!(revised.list("parts").unwrap(), ["components"]);
        assert_eq!(revised.fields["gravity"], w.fields["gravity"]);
        let remove = json!([
            delete("weight_load", "self"),
            delete("seismic_load", "inertia")
        ]);
        apply(&mut editor, actor, &remove);
        assert_eq!(
            editor.model().get("case").unwrap().list("loads").unwrap(),
            ["load"]
        );
    }
}

#[test]
fn generation_inputs_do_not_infer_gravity_targets_or_a_second_source_of_wind_pressure() {
    let list = catalogue();
    let mut raw: Value = serde_json::from_str(run(&list).stored()).unwrap();
    let by = raw["project"]["source"].clone();
    raw["records"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"wind_profile","id":"profile","source":by,
        "fields":{"datum_elevation":{"entered":{"value":q(5.,"m"),"source":by}}}}));
    let base = Model::open(&raw.to_string()).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
        let uniform = wind(json!({"elements":["p"]}));
        apply(&mut editor, actor, &uniform);
        let mut switch = edit("wind_load", "wind", json!({"profile":"profile"}));
        reject(&mut editor, actor, &switch);
        switch["arguments"]["remove"] = json!(["uniform_pressure"]);
        apply(&mut editor, actor, &switch);
        let profile = editor.model().get("wind").unwrap().clone();
        assert_eq!(profile.text("profile"), Some("profile"));
        assert!(profile.quantity("uniform_pressure").is_none());
        let mut weight = add(
            "weight_load",
            "w",
            json!({"axes":"model","gravity":q(9.8,"m/s^2"),"elements":["p"],"parts":["pipe"]}),
        );
        let seismic = add(
            "seismic_load",
            "s",
            json!({"axes":"model","elements":["p"],"gravity":q(10.,"m/s^2"),"g_x":q(-1.,"1")}),
        );
        for step in [&weight, &seismic] {
            for name in step["arguments"]["values"].as_object().unwrap().keys() {
                let mut bad = step.clone();
                bad["arguments"]["values"]
                    .as_object_mut()
                    .unwrap()
                    .remove(name);
                if step == &weight && name == "axes" {
                    continue;
                }
                reject(&mut editor, actor, &bad);
            }
            for (key, bad) in [
                ("axes", json!("local")),
                ("elements", json!([])),
                ("gravity", q(0., "m/s^2")),
                ("gravity", q(-1., "m/s^2")),
                ("gravity", q(1., "N")),
            ] {
                let mut invalid = step.clone();
                invalid["arguments"]["values"][key] = bad;
                reject(&mut editor, actor, &invalid);
            }
        }
        for (key, value) in [
            ("parts", json!([])),
            ("parts", json!(["pipe", "pipe"])),
            ("direction_y", q(-1., "1")),
            ("direction_x", q(0., "1")),
            ("direction_z", q(1., "1")),
        ] {
            let mut invalid = weight.clone();
            invalid["arguments"]["values"][key] = value;
            reject(&mut editor, actor, &invalid);
        }
        for (factor, acceleration) in [(1e308, 10.), (5e-324, 0.1)] {
            let mut invalid = seismic.clone();
            invalid["arguments"]["values"]["gravity"] = q(acceleration, "m/s^2");
            invalid["arguments"]["values"]["g_x"] = q(factor, "1");
            let message = reject(&mut editor, actor, &invalid);
            assert!(message.contains("s.g_x"), "{message}");
            reject(&mut editor, actor, &json!([weight, invalid]));
        }
        weight["arguments"]["values"]["parts"] = json!(["pipe", "lining", "coating", "components"]);
        let mut explicit = seismic;
        explicit["arguments"]["values"]["g_x"] = q(0., "1");
        explicit["arguments"]["values"]["g_y"] = q(-1e80, "1");
        apply(&mut editor, actor, &json!([weight, explicit]));
        let change_up = json!({"id":"vertical","operation":"set_model_setting","arguments":{"target":"project","values":{"up":"+Y"}}});
        let after = apply(&mut editor, actor, &change_up);
        assert_eq!(after[0].affected_loads, ["w", "wind"]);
        assert_eq!(editor.model().get("wind"), Some(&profile));
        assert_eq!(
            editor
                .model()
                .get("s")
                .unwrap()
                .quantity("g_y")
                .unwrap()
                .value,
            -1e80
        );
    }
}

#[test]
fn the_load_kind_must_be_declared_and_an_opened_incomplete_wind_span_cannot_supply_a_bound() {
    let list = catalogue();
    let mut raw: Value = serde_json::from_str(run(&list).stored()).unwrap();
    raw["records"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["id"] == "wind-extent")
        .unwrap()["fields"]
        .as_object_mut()
        .unwrap()
        .remove("end_fraction");
    let base = Model::open(&raw.to_string()).unwrap();
    for author in AUTHORS {
        let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
        for kind in ["node", "case", "unrecognized", "point_load "] {
            reject(
                &mut editor,
                author,
                &add(
                    kind,
                    "wrong",
                    json!({"axes":"model","node":"tip","force_y":q(1.,"N")}),
                ),
            );
            reject(&mut editor, author, &delete(kind, "load"));
        }
        let step = wind(json!({"spans":["wind-extent"]}));
        let error = reject(&mut editor, author, &step);
        assert!(error.contains("wind-extent.end_fraction"), "{error}");
        let supply = json!({"id":"finish","operation":"set_field","arguments":{"record":"wind_span","target":"wind-extent","values":{"end_fraction":q(1.,"1")}}});
        apply(&mut editor, author, &json!([supply, step]));
        assert_eq!(
            editor.model().get("wind").unwrap().list("spans").unwrap(),
            ["wind-extent"]
        );
    }
}

#[test]
fn an_omitted_component_names_the_input_and_a_model_kind_outside_the_declaration_is_refused() {
    let list = catalogue();
    let base = run(&list);
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
        for (kind, target, what) in [
            (
                "point_load",
                json!({"axes":"model","node":"tip"}),
                "a force or moment",
            ),
            (
                "distributed_load",
                json!({"axes":"model","element":"p"}),
                "a distributed force",
            ),
            (
                "imposed_motion",
                json!({"axes":"model","support":"fixed"}),
                "a movement or rotation",
            ),
            (
                "seismic_load",
                json!({"axes":"model","elements":["p"]}),
                "an acceleration",
            ),
        ] {
            let reason = reject(&mut editor, actor, &add(kind, "missing", target));
            assert_eq!(reason, format!("Enter {what} for missing"));
        }
        let old = add(
            "pressure_load",
            "unsupported",
            json!({"elements":["p"],"pressure":q(10.,"kPa")}),
        );
        assert!(reject(&mut editor, actor, &old).contains("Record kind does not match"));
    }
}

#[test]
fn the_original_point_action_shape_accepts_removals_and_combined_edits() {
    let list = catalogue();
    let base = run(&list);
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
        let add = add(
            "point_load",
            "pt1",
            json!({"node":"tip","axes":"model",
            "force_x":q(5.,"kN"),"force_z":q(10.,"N"),
            "eccentricity_x":q(1.,"mm"),"eccentricity_y":q(2.,"mm"),"eccentricity_z":q(3.,"mm")}),
        );
        apply(&mut editor, actor, &add);
        for (fields, remove) in [
            (
                json!({}),
                json!(["eccentricity_x", "eccentricity_y", "eccentricity_z"]),
            ),
            (json!({"force_x":q(6.,"kN")}), json!(["force_z"])),
            (json!({}), json!([])),
        ] {
            let mut implicit = json!({"id":"revise","operation":"update_load","arguments":{"target":"pt1","values":fields,"remove":remove}});
            if remove.as_array().unwrap().is_empty() {
                reject(&mut editor, actor, &implicit);
                continue;
            }
            let mut explicit = implicit.clone();
            explicit["arguments"]["record"] = json!("point_load");
            let mut control = editor.clone();
            let full = apply(&mut control, actor, &explicit);
            for (name, id) in [("set_field", "node"), ("update_support", "fixed")] {
                let mut ambiguous = implicit.clone();
                ambiguous["operation"] = json!(name);
                ambiguous["arguments"]["target"] = json!(id);
                reject(&mut editor, actor, &ambiguous);
            }
            implicit["arguments"]["record"] = Value::Null;
            reject(&mut editor, actor, &implicit);
            implicit["arguments"]
                .as_object_mut()
                .unwrap()
                .remove("record");
            let mut invalid = implicit.clone();
            invalid["id"] = json!("later");
            reject(&mut editor, actor, &json!([implicit, invalid]));
            let result = apply(&mut editor, actor, &implicit);
            assert_eq!(json!(result), json!(full));
            assert_eq!(editor.model().stored(), control.model().stored());
            for name in remove.as_array().unwrap() {
                assert!(editor
                    .model()
                    .get("pt1")
                    .unwrap()
                    .entered(name.as_str().unwrap())
                    .is_none());
            }
        }
        assert_eq!(
            editor
                .model()
                .get("pt1")
                .unwrap()
                .quantity("force_x")
                .unwrap()
                .value,
            6.
        );
    }
}

#[test]
fn a_draft_direction_or_missing_axes_can_be_corrected_in_place_without_a_new_identity() {
    let list = catalogue();
    let mut raw: Value = serde_json::from_str(run(&list).stored()).unwrap();
    let by = raw["project"]["source"].clone();
    let field = |value: Value| json!({"entered":{"source":by,"value":value}});
    for (kind, id, values) in [
        (
            "seismic_load",
            "s",
            json!({"elements":["p"],"acceleration_x":q(1.,"m/s^2")}),
        ),
        (
            "weight_load",
            "w",
            json!({"elements":["p"],"gravity":q(10.,"m/s^2"),"parts":["pipe"],"direction_y":q(-1.,"1")}),
        ),
        (
            "wind_load",
            "air",
            json!({"elements":["p"],"shape_factor":q(1.,"1"),"uniform_pressure":q(1.,"kPa"),
            "direction_x":q(1.,"1"),"direction_y":q(0.,"1"),"direction_z":q(0.,"1")}),
        ),
        (
            "imposed_motion",
            "m",
            json!({"support":"fixed","movement_y":q(-1.,"in")}),
        ),
        (
            "temperature_load",
            "t",
            json!({"axes":"local","elements":["p"],"interval":q(-15.,"degC")}),
        ),
    ] {
        let fields: Value = values
            .as_object()
            .unwrap()
            .iter()
            .map(|(key, value)| (key.clone(), field(value.clone())))
            .collect();
        raw["records"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":kind,"id":id,"source":by,"fields":fields}));
    }
    let model = Model::open(&raw.to_string()).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, model.clone(), ()).unwrap();
        let mut clear = edit("weight_load", "w", json!({"axes":"model"}));
        clear["arguments"]["remove"] = json!(["direction_y"]);
        apply(&mut editor, actor, &clear);
        let revised = editor.model().get("w").unwrap();
        assert!(revised.entered("direction_y").is_none());
        assert_eq!(
            revised.fields["gravity"],
            model.get("w").unwrap().fields["gravity"]
        );
        for id in ["s", "air", "m", "t"] {
            let old = model.get(id).unwrap();
            let replacement = edit(&old.kind, id, json!({"axes":"model"}));
            let changes = apply(&mut editor, actor, &replacement);
            let next = editor.model().get(id).unwrap();
            assert_eq!(old.source, next.source);
            assert_eq!(next.text("axes"), Some("model"));
            assert_eq!(
                next.fields["axes"].entered.as_ref().unwrap().source.author,
                actor
            );
            assert_eq!(changes[0].records[0].before.as_ref().unwrap().record, *old);
            for (key, value) in &old.fields {
                if key != "axes" {
                    assert_eq!(&next.fields[key], value);
                }
            }
            reject(
                &mut editor,
                actor,
                &edit(&old.kind, id, json!({"axes":"local"})),
            );
        }
        let span = json!({"operation":"set_field","id":"label","arguments":{"target":"wind-extent","record":"wind_span",
            "values":{"name":"Lower half","tags":["original"],"notes":"Check exposure"}}});
        apply(&mut editor, actor, &span);
        let original = model.get("wind-extent").unwrap();
        let now = editor.model().get("wind-extent").unwrap();
        assert_eq!(now.text("name"), Some("Lower half"));
        assert_eq!(
            now.fields["start_fraction"],
            original.fields["start_fraction"]
        );
        assert_eq!(now.fields["end_fraction"], original.fields["end_fraction"]);
        for (op, id, kind) in [
            ("set_field", "tip", "node"),
            ("update_support", "fixed", "support"),
        ] {
            let mut request = json!({"id":"change","operation":op,"arguments":{"target":id,"values":{"notes":"Review input"},"remove":[]}});
            let message = reject(&mut editor, actor, &request);
            assert!(message.contains("requires a record kind"), "{message}");
            request["arguments"]["record"] = json!(kind);
            apply(&mut editor, actor, &request);
        }
    }
}

#[test]
fn checking_a_span_ignores_an_unrelated_wind_draft_with_no_exposure() {
    let list = catalogue();
    let mut data: Value = serde_json::from_str(run(&list).stored()).unwrap();
    let by = data["project"]["source"].clone();
    data["records"].as_array_mut().unwrap().push(json!({
        "kind":"wind_load","id":"unrelated","source":by,"fields":{}
    }));
    let model = Model::open(&data.to_string()).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, model.clone(), ()).unwrap();
        apply(&mut editor, actor, &extent("middle", 0.25, 0.75));
        let change = json!({"id":"adjust","operation":"set_field","arguments":{
            "target":"middle","record":"wind_span","values":{"end_fraction":q(0.9,"1")}}});
        apply(&mut editor, actor, &change);
        assert_eq!(editor.model().get("unrelated"), model.get("unrelated"));
        assert_eq!(
            editor
                .model()
                .get("middle")
                .unwrap()
                .quantity("end_fraction")
                .unwrap()
                .value,
            0.9
        );
    }
}

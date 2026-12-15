//! Retained physical input checks at the native editor boundary.
#[path = "support/editor.rs"]
mod fixture;
use open_pipe_stress_canonical_json::model::{Author, Model};
use open_pipe_stress_operation_applier::editor::{Catalogue, Editor};
use serde_json::{json, Value};
use std::path::Path;

const BOTH: [Author; 2] = [Author::Person, Author::Assistant];

fn catalogue() -> Catalogue {
    Catalogue::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("declarations")).unwrap()
}

fn q(n: f64, unit: &str) -> Value {
    json!({"value":n,"unit":unit})
}

fn example(catalogue: &Catalogue, name: &str) -> Value {
    json!({"id":"trial","operation":name,"arguments":catalogue.operation(name).unwrap().example})
}

fn create_support(family: &str, axes: Value) -> Value {
    json!({"id":"support","operation":"create_support","arguments":{"target":"device","position":0,
        "values":{"node":"end","family":family,"restraints":axes}}})
}

fn variable(family: &str) -> Value {
    let mut spec = create_support(family, json!([]));
    let v = &mut spec["arguments"]["values"];
    v["hanger_type"] = json!(family);
    v["source_reference"] = json!("invented spring");
    v["stiffness_axis"] = json!("UZ");
    v["spring_stiffness"] = q(14200., "N/m");
    v["travel"] = q(0.25, "m");
    for (key, n) in [
        ("installed_load", 250.),
        ("cold_load", 220.),
        ("hot_load", 190.),
    ] {
        v[key] = q(n, "N");
    }
    spec
}

fn constant() -> Value {
    let mut spec = create_support("constant_effort_support", json!(["UZ"]));
    let v = &mut spec["arguments"]["values"];
    v["hanger_type"] = json!("constant_effort_support");
    v["source_reference"] = json!("invented hanger");
    v["constant_load"] = q(200., "N");
    v["travel"] = q(0.05, "m");
    spec
}

fn bad_on(operations: &Catalogue, model: &Model, call: &Value) {
    let first = json!({"id":"before","operation":"rename_line","arguments":{"target":"line","values":{"name":"Earlier change"}}});
    let mut reasons = Vec::new();
    for actor in BOTH {
        let mut editor = Editor::new(operations, model.clone(), ()).unwrap();
        for wire in [call.to_string(), json!([first, call]).to_string()] {
            let preview = editor.check(actor, "input", &wire);
            assert!(preview.is_err(), "accepted {wire}");
            let reason = preview.unwrap_err();
            assert_eq!(editor.apply(actor, "input", &wire).unwrap_err(), reason);
            assert_eq!(editor.model().stored(), model.stored());
            reasons.push(reason);
        }
    }
    assert!(reasons.windows(2).all(|pair| pair[0] == pair[1]));
}

fn bad(list: &Catalogue, call: &Value) {
    bad_on(list, &fixture::document(), call)
}

fn good(list: &Catalogue, call: &Value) {
    for actor in BOTH {
        let mut editor = Editor::new(list, fixture::document(), ()).unwrap();
        let wire = call.to_string();
        let preview = editor.check(actor, "input", &wire).unwrap();
        assert_eq!(preview, editor.apply(actor, "input", &wire).unwrap());
        let reopened = Model::open(editor.model().stored()).unwrap();
        let target = call["arguments"]["target"].as_str().unwrap();
        for (key, value) in call["arguments"]["values"].as_object().unwrap() {
            let entry = reopened.get(target).unwrap().fields[key]
                .entered
                .as_ref()
                .unwrap();
            assert_eq!(json!(entry.value), *value);
            assert_eq!(entry.source.author, actor);
            assert_eq!(entry.source.pending, actor == Author::Assistant);
        }
    }
}

fn with(call: &Value, k: &str, v: Value) -> Value {
    let mut trial = call.clone();
    trial["arguments"]["values"][k] = v;
    trial
}

fn without(call: &Value, k: &str) -> Value {
    let mut trial = call.clone();
    trial["arguments"]["values"]
        .as_object_mut()
        .unwrap()
        .remove(k)
        .unwrap();
    trial
}

#[test]
fn constant_effort_requires_one_translational_axis_and_positive_force() {
    let ops = catalogue();
    let spec = constant();
    good(&ops, &spec);
    for axes in [json!([]), json!(["RY"]), json!(["UX", "UZ"])] {
        bad(&ops, &with(&spec, "restraints", axes));
    }
    for key in ["source_reference", "constant_load", "hanger_type", "travel"] {
        bad(&ops, &without(&spec, key));
    }
    for load in [0., -1., 1e308] {
        bad(&ops, &with(&spec, "constant_load", q(load, "kN")));
    }
    good(
        &ops,
        &with(&without(&spec, "travel"), "movement_limit", q(1., "in")),
    );
}

#[test]
fn a_named_hanger_has_an_acting_spring_and_positive_loads_and_travel() {
    let ops = catalogue();
    let trial = variable("variable_spring_hanger");
    good(&ops, &trial);
    for family in ["variable_spring_hanger", "spring_hanger"] {
        bad(&ops, &create_support(family, json!([])));
    }
    let other = variable("spring_hanger");
    bad(&ops, &other);
    good(&ops, &with(&other, "restraints", json!(["UZ"])));
    for key in [
        "stiffness_axis",
        "spring_stiffness",
        "installed_load",
        "cold_load",
        "hot_load",
        "travel",
        "source_reference",
        "hanger_type",
    ] {
        bad(&ops, &without(&trial, key));
    }
    for (key, unit) in [
        ("spring_stiffness", "N/m"),
        ("installed_load", "N"),
        ("cold_load", "N"),
        ("hot_load", "N"),
        ("travel", "m"),
        ("movement_limit", "mm"),
    ] {
        for value in [0., -0.25] {
            bad(&ops, &with(&trial, key, q(value, unit)));
        }
    }
}

#[test]
fn the_stated_support_law_requires_its_actual_inputs() {
    let ops = catalogue();
    for family in [
        "linear_spring",
        "constant_effort_support",
        "gap",
        "friction",
        "rest",
        "undefined",
        "snubber",
    ] {
        bad(&ops, &create_support(family, json!([])));
    }
    let spring = with(
        &create_support("linear_spring", json!(["UZ"])),
        "stiffness_axis",
        json!("UZ"),
    );
    bad(&ops, &spring);
    bad(&ops, &with(&spring, "spring_stiffness", q(-100., "N/m")));
    good(&ops, &with(&spring, "spring_stiffness", q(100., "N/m")));
    let gap = with(
        &create_support("gap", json!(["UX"])),
        "sense",
        json!("negative"),
    );
    bad(&ops, &with(&gap, "gap", q(-5., "mm")));
    good(&ops, &with(&gap, "gap", q(0., "mm")));
    let friction = with(
        &create_support("friction", json!(["UY"])),
        "reference_load",
        q(1300., "N"),
    );
    bad(&ops, &with(&friction, "friction_coefficient", q(-0.3, "1")));
    good(&ops, &with(&friction, "friction_coefficient", q(0.3, "1")));
    let snubber = with(
        &create_support("snubber", json!(["UX"])),
        "snubber_response",
        json!("elastic"),
    );
    bad(&ops, &snubber);
    bad(&ops, &with(&snubber, "snubber_stiffness", q(-100., "N/m")));
    good(&ops, &with(&snubber, "snubber_stiffness", q(100., "N/m")));
    good(&ops, &with(&snubber, "snubber_response", json!("rigid")));
}

#[test]
fn connections_use_the_actual_material_and_section_and_each_layer_is_nonnegative() {
    let ops = catalogue();
    let material = example(&ops, "create_material");
    for density in [0., -7850.] {
        bad(&ops, &with(&material, "density", q(density, "kg/m^3")));
    }
    good(&ops, &with(&material, "density", q(7850., "kg/m^3")));
    let pipe = example(&ops, "connect_pipe_run");
    for layer in ["insulation", "lining", "coating"] {
        for (property, unit) in [("thickness", "mm"), ("density", "kg/m^3")] {
            let key = format!("{layer}_{property}");
            bad(&ops, &with(&pipe, &key, q(-1., unit)));
            good(&ops, &with(&pipe, &key, q(0., unit)));
            good(&ops, &with(&pipe, &key, q(2., unit)));
        }
    }
    for values in [
        json!({}),
        json!({"elastic_modulus":q(-200.,"GPa"),"shear_modulus":q(-80.,"GPa")}),
        json!({"elastic_modulus":q(200.,"GPa"),"shear_modulus":q(75.,"GPa"),"density":q(0.,"kg/m^3")}),
    ] {
        let mut data: Value = serde_json::from_str(fixture::document().stored()).unwrap();
        let row = data["records"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|row| row["id"] == "material")
            .unwrap();
        row["fields"] = json!({});
        for (k, v) in values.as_object().unwrap() {
            row["fields"][k] = json!({"entered":{"value":v,"source":row["source"]}});
        }
        let model = Model::open(&data.to_string()).unwrap();
        bad_on(&ops, &model, &pipe);
    }
}

#[test]
fn local_axes_require_a_member_and_the_action_must_convert_to_a_finite_value() {
    let ops = catalogue();
    let load = example(&ops, "create_primitive_load");
    bad(&ops, &with(&load, "axes", json!("local")));
    for op in [load, example(&ops, "update_load")] {
        for (k, unit) in [("force_y", "kN"), ("moment_x", "kN*m")] {
            bad(&ops, &with(&op, k, q(1e308, unit)));
            good(&ops, &with(&op, k, q(1e80, unit)));
        }
    }
}

#[test]
fn inclined_supports_require_a_complete_nonzero_direction() {
    let ops = catalogue();
    let rest = with(
        &create_support("rest", json!([])),
        "sense",
        json!("negative"),
    );
    bad(&ops, &rest);
    let x = with(&rest, "direction_x", q(0., "1"));
    bad(&ops, &x);
    let y = with(&x, "direction_y", q(0., "1"));
    let zero = with(&y, "direction_z", q(0., "1"));
    bad(&ops, &zero);
    let inclined = with(
        &with(&zero, "direction_x", q(0.6, "1")),
        "direction_z",
        q(0.8, "1"),
    );
    good(&ops, &inclined);
    let spring = with(
        &without(&inclined, "sense"),
        "family",
        json!("linear_spring"),
    );
    good(&ops, &with(&spring, "spring_stiffness", q(4200., "N/m")));
    let spring = with(
        &create_support("linear_spring", json!(["UZ"])),
        "spring_stiffness",
        q(10., "N/m"),
    );
    bad(&ops, &spring);
    let rotary = create_support("linear_spring", json!(["RZ"]));
    bad(
        &ops,
        &with(&rotary, "rotational_stiffness", q(-5., "N*m/rad")),
    );
    good(
        &ops,
        &with(&rotary, "rotational_stiffness", q(5., "N*m/rad")),
    );
    let gap = with(
        &create_support("gap", json!(["UY"])),
        "sense",
        json!("both"),
    );
    bad(&ops, &gap);
    bad(
        &ops,
        &with(
            &create_support("snubber", json!(["UX"])),
            "snubber_response",
            json!("elastic"),
        ),
    );
    let rigid = with(
        &create_support("snubber", json!(["UX"])),
        "snubber_response",
        json!("rigid"),
    );
    bad(&ops, &with(&rigid, "snubber_stiffness", q(5., "N/m")));
}

#[test]
fn friction_requires_one_usable_normal_source() {
    let list = catalogue();
    let friction = with(
        &create_support("friction", json!(["UY"])),
        "friction_coefficient",
        q(0.3, "1"),
    );
    bad(&list, &friction);
    bad(&list, &with(&friction, "reference_load", q(-1., "N")));
    bad(&list, &with(&friction, "normal_support", json!("device")));
    let from_support = with(&friction, "normal_support", json!("support"));
    bad(&list, &from_support);
    bad(&list, &with(&from_support, "reference_load", q(35., "N")));
    for actor in BOTH {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let mut anchor = create_support("guide", json!(["UZ"]));
        anchor["arguments"]["target"] = json!("normal");
        editor.apply(actor, "build", &anchor.to_string()).unwrap();
        let call = with(&friction, "normal_support", json!("normal"));
        editor.apply(actor, "apply", &call.to_string()).unwrap();
        let row = editor.model().get("device").unwrap();
        assert_eq!(row.text("normal_support"), Some("normal"));
        assert!(row.entered("reference_load").is_none());
    }
}

#[test]
fn optional_section_properties_are_positive_and_a_nonzero_layer_cannot_disappear() {
    let list = catalogue();
    let section = example(&list, "create_section");
    for (key, unit) in [
        ("area", "m^2"),
        ("second_moment_y", "m^4"),
        ("second_moment_z", "m^4"),
        ("torsion_constant", "m^4"),
        ("modulus_y", "m^3"),
        ("modulus_z", "m^3"),
    ] {
        bad(&list, &with(&section, key, q(-1., unit)));
        bad(&list, &with(&section, key, q(0., unit)));
        good(&list, &with(&section, key, q(0.002, unit)));
    }
    let pipe = example(&list, "connect_pipe_run");
    bad(
        &list,
        &with(&pipe, "insulation_thickness", q(f64::from_bits(1), "mm")),
    );
}

#[test]
fn missing_inputs_name_the_actual_support_and_field() {
    let list = catalogue();
    let variable = variable("variable_spring_hanger");
    let linear = with(
        &create_support("linear_spring", json!(["UZ"])),
        "stiffness_axis",
        json!("UZ"),
    );
    let gap = with(
        &create_support("gap", json!(["UX"])),
        "sense",
        json!("positive"),
    );
    for author in BOTH {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        for (key, call) in [
            ("spring_stiffness", without(&variable, "spring_stiffness")),
            ("spring_stiffness", linear.clone()),
            (
                "friction_coefficient",
                create_support("friction", json!(["UY"])),
            ),
            ("gap", gap.clone()),
            ("stiffness_axis", without(&variable, "stiffness_axis")),
            ("snubber_response", create_support("snubber", json!(["UZ"]))),
        ] {
            let wire = call.to_string();
            let expected = format!("Missing device.{key}");
            assert_eq!(editor.check(author, "input", &wire).unwrap_err(), expected);
            assert_eq!(editor.apply(author, "input", &wire).unwrap_err(), expected);
            assert_eq!(editor.model().stored(), fixture::document().stored());
        }
    }
}

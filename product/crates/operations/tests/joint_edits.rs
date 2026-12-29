//! An invented expansion joint replacing a two metre pipe, built only by public editor calls.
#[path = "support/editor.rs"]
mod fixture;
#[path = "support/requests.rs"]
mod requests;
use open_pipe_stress_canonical_json::model::Author;
use open_pipe_stress_operation_applier::editor::{Catalogue, Editor};
use requests::*;
use serde_json::{json, Value};

fn q(value: f64, unit: &str) -> Value {
    json!({"value":value,"unit":unit})
}

fn edit(kind: &str, target: &str, values: Value) -> Value {
    json!({"id":format!("change-{target}"),"operation":"set_field","arguments":{"record":kind,"target":target,"values":values}})
}

fn attachment(kind: &str, id: &str, values: Value) -> Value {
    let mut request = create("create_joint_input", id, 0, values);
    request["arguments"]["record"] = json!(kind);
    request
}

fn remove(list: &Catalogue, kind: &str, id: &str) -> Value {
    let operation = if kind == "expansion_joint" {
        list.operation("delete_component")
    } else {
        list.operation("delete_joint_input")
    }
    .unwrap();
    let mut step = call(&operation.name, id);
    step["arguments"]["record"] = json!(kind);
    step
}

fn frame() -> Value {
    let mut axes = json!({});
    for i in ["x", "y", "z"] {
        for j in ["x", "y", "z"] {
            axes[format!("{i}{j}")] = q(if i == j { 1. } else { 0. }, "1");
        }
    }
    attachment("joint_axes", "local", axes)
}

fn rod() -> Value {
    attachment(
        "tie_rod",
        "rod",
        json!({
        "law":"bilateral_linear","source_reference":"Invented rod",
        "offset_i_x":q(0.,"in"),"offset_i_y":q(200.,"mm"),"offset_i_z":q(0.,"m"),
        "offset_j_x":q(0.,"mm"),"offset_j_y":q(0.2,"m"),"offset_j_z":q(0.,"m"),
        "stiffness":q(10000.,"N/m"),"reference_extension":q(-0.1,"mm")}),
    )
}

fn span() -> Value {
    create(
        "connect_pipe_run",
        "span",
        0,
        json!({"from_node":"origin","to_node":"end",
        "material":"material","section":"section","local_y_x":q(0.,"1"),
        "local_y_y":q(1.,"1"),"local_y_z":q(0.,"1")}),
    )
}

fn joint() -> Value {
    let mut values = json!({
        "from_node":"origin","to_node":"end","replaces_span":"span",
        "motion_basis":"symmetric_midpoint_small_rotation_v1",
        "end_i_axes":"spare-frame","end_j_axes":"spare-frame","joint_axes":"local",
        "source_reference":"Invented expansion joint","measurement_restraints":"Both ends supported",
        "basis_transform_reference":"Entered local directions","validity_statement":"Invented test of input handling",
        "temperature_applicability":"fixed_installed_parameters_v1","installed_reference_temperature":q(20.,"degC"),
        "reference_state":"stress_free","calibration":"constant_structural_elasticity_v1",
        "installed_geometry":"Two metres at installation","includes_pressure_dependent_tangent":false,
        "stiffness_representation":"scaled_work_coefficients_v1",
        "stiffness_source_reference":"Invented coupled matrix",
        "stiffness_measurement_restraints":"Fixed first end","stiffness_basis_transform_reference":"Local coordinates",
        "translation_scale":q(1000.,"mm"),"rotation_scale":q(1.,"rad"),
        "pressure_model":"unpressurized","hardware":"untied"
    });
    for coordinate in ["x", "y", "z"] {
        for key in ["end_i_offset", "end_j_offset", "reference_translation"] {
            values[format!("{key}_{coordinate}")] = q(0., "mm");
        }
        values[format!("reference_rotation_{coordinate}")] = q(0., "rad");
    }
    let axes = ["tx", "ty", "tz", "rx", "ry", "rz"];
    for (i, a) in axes.iter().enumerate() {
        for b in &axes[i..] {
            values[format!("work_{a}_{b}")] = q(if a == b { 1000. } else { 0. }, "N*m");
        }
    }
    values["work_tx_rz"] = q(-12.5, "N*m");
    let mut call = create("insert_component_symbol", "joint", 0, values);
    call["arguments"]["record"] = json!("expansion_joint");
    call
}

fn pressurized() -> Value {
    json!({"pressure_model":"constant_effective_area_reference_v1","thrust_basis":"internal_differential_zero_external_v1",
        "effective_area":q(0.025,"m^2"),"pressure_thrust_reference":"Invented pressure source"})
}

#[test]
fn a_joint_cannot_carry_from_its_own_replacement_span_while_being_created() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        apply(&mut editor, actor, &json!([frame(), span()]));
        let mut insert = joint();
        insert["arguments"]["carried"] = json!(["section"]);
        assert!(reject(&mut editor, actor, &insert).contains("No preceding row at origin"));
        let mut adjacent = span();
        adjacent["arguments"]["target"] = json!("neighbour");
        adjacent["arguments"]["values"]["to_node"] = json!("bend-start");
        adjacent["arguments"]["values"]["local_y_y"] = q(0., "1");
        adjacent["arguments"]["values"]["local_y_z"] = q(1., "1");
        adjacent["arguments"]["values"]["exposed_to_wind"] = json!(true);
        apply(&mut editor, actor, &adjacent);
        insert["arguments"]["carried"] = json!(["section", "exposed_to_wind"]);
        let receipt = apply(&mut editor, actor, &insert);
        for field in ["section", "exposed_to_wind"] {
            assert_eq!(
                receipt[0].entries[field].source.origin,
                open_pipe_stress_canonical_json::model::Origin::Carried {
                    record: "neighbour".into(),
                    field: field.into(),
                }
            );
        }
    }
}

#[test]
fn all_twenty_one_terms_frames_and_rod_inputs_survive_edits_and_reopening() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let initial = [frame(), rod(), span(), joint()];
        let changes = apply(&mut editor, actor, &json!(initial));
        for (step, receipt) in initial.iter().zip(changes) {
            let row = editor.model().get(&receipt.target).unwrap();
            let values = step["arguments"]["values"].as_object().unwrap();
            assert_eq!(values.len(), row.fields.len());
            for (name, value) in values {
                assert_eq!(json!(row.entered(name)), *value, "{name}");
                let source = &row.fields[name].entered.as_ref().unwrap().source;
                assert_eq!(source.author, actor);
                assert_eq!(source.pending, actor == Author::Assistant);
            }
        }
        let prior = editor.model().get("joint").unwrap().clone();
        assert_eq!(
            prior
                .fields
                .keys()
                .filter(|key| key.starts_with("work_"))
                .count(),
            21
        );
        let mut values = pressurized();
        values["hardware"] = json!("explicit_axial_rods_v1");
        values["rods"] = json!(["rod"]);
        values["work_tx_rz"] = q(-17.25, "N*m");
        let step = edit("expansion_joint", "joint", values);
        let revision = apply(&mut editor, actor, &step);
        assert_eq!(
            revision[0].records[0].before.as_ref().unwrap().record,
            prior
        );
        let after = editor.model().get("joint").unwrap();
        assert_eq!(after.quantity("work_tx_rz").unwrap().value, -17.25);
        assert_eq!(after.quantity("effective_area").unwrap().value, 0.025);
        assert_eq!(after.list("rods").unwrap(), ["rod"]);
        for (key, value) in &prior.fields {
            if key != "work_tx_rz" && key != "hardware" && key != "pressure_model" {
                assert_eq!(&after.fields[key], value, "{key}");
            }
        }
        for (kind, id) in [
            ("joint_axes", "local"),
            ("joint_axes", "spare-frame"),
            ("tie_rod", "rod"),
        ] {
            reject(&mut editor, actor, &remove(&list, kind, id));
        }
        reject(&mut editor, actor, &call("delete_pipe_run", "span"));
        apply(
            &mut editor,
            actor,
            &edit("tie_rod", "rod", json!({"stiffness":q(12500.,"N/m")})),
        );
        apply(
            &mut editor,
            actor,
            &edit(
                "joint_axes",
                "local",
                json!({"yy":q(-1.,"1"),"zz":q(-1.,"1")}),
            ),
        );
        assert_eq!(
            editor
                .model()
                .get("local")
                .unwrap()
                .quantity("yy")
                .unwrap()
                .value,
            -1.
        );
        apply(
            &mut editor,
            actor,
            &json!([
                remove(&list, "expansion_joint", "joint"),
                remove(&list, "tie_rod", "rod"),
                remove(&list, "joint_axes", "local"),
                call("delete_pipe_run", "span")
            ]),
        );
        assert_eq!(editor.model().stored(), fixture::document().stored());
    }
}

#[test]
fn a_connector_cannot_supply_missing_frames_coefficients_scales_or_sources() {
    let list = catalogue();
    let valid = joint();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        apply(&mut editor, actor, &json!([span(), frame(), rod()]));
        for name in valid["arguments"]["values"].as_object().unwrap().keys() {
            let mut missing = valid.clone();
            missing["arguments"]["values"]
                .as_object_mut()
                .unwrap()
                .remove(name);
            let error = reject(&mut editor, actor, &missing);
            if name == "rotation_scale" {
                assert!(error.contains("joint.rotation_scale"), "{error}");
            }
        }
        for (name, value) in [
            ("rotation_scale", q(2., "rad")),
            ("rotation_scale", q(1., "deg")),
            ("installed_reference_temperature", q(0., "K")),
            ("translation_scale", q(0., "mm")),
            ("translation_scale", q(1e-322, "mm")),
            ("movement_limit", q(-0.1, "m")),
            ("work_tx_tx", q(-1., "N*m")),
            ("work_tx_rz", q(1001., "N*m")),
            ("work_tx_rx", q(1e308, "kN*m")),
            ("work_ty_ty", q(500., "N/m")),
            ("includes_pressure_dependent_tangent", json!(true)),
            ("reference_translation_y", q(5., "mm")),
            ("reference_rotation_z", q(0.01, "rad")),
            ("end_j_offset_z", q(0.1, "m")),
            ("end_i_axes", json!("end")),
            ("joint_axes", json!("unknown")),
            ("to_node", json!("origin")),
            ("replaces_span", json!("pipe")),
            ("effective_area", q(1., "m^2")),
            ("pressure_thrust_reference", json!("Unused")),
            (
                "thrust_basis",
                json!("internal_differential_zero_external_v1"),
            ),
            (
                "pressure_model",
                json!("constant_effective_area_reference_v1"),
            ),
            ("hardware", json!("explicit_axial_rods_v1")),
            ("rods", json!(["rod"])),
            ("rods", json!([])),
        ] {
            let mut damaged = valid.clone();
            damaged["arguments"]["values"][name] = value;
            reject(&mut editor, actor, &damaged);
        }
        for axis in [
            "axial",
            "lateral_y",
            "lateral_z",
            "torsional",
            "angular_y",
            "angular_z",
        ] {
            let unit = if axis.starts_with("angular") || axis == "torsional" {
                "N*m/rad"
            } else {
                "N/m"
            };
            let mut old = valid.clone();
            old["arguments"]["values"][axis] = q(1.0, unit);
            assert!(reject(&mut editor, actor, &old).contains("scalar rate"));
        }
        let mut reversed = valid.clone();
        reversed["arguments"]["values"]["from_node"] = json!("end");
        reversed["arguments"]["values"]["to_node"] = json!("origin");
        reject(&mut editor, actor, &reversed);
        let turn = edit(
            "joint_axes",
            "local",
            json!({"xx":q(-1.,"1"),"yy":q(-1.,"1")}),
        );
        apply(&mut editor, actor, &json!([turn, reversed]));
        let mut other = valid.clone();
        other["arguments"]["target"] = json!("second");
        assert!(reject(&mut editor, actor, &other).contains("already replaced"));
    }
}

#[test]
fn a_joint_checks_changes_to_its_axes_rod_endpoints_and_reference_force() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        for (key, quantity) in [
            ("offset_i_x", q(1e-322, "mm")),
            ("stiffness", q(0., "N/m")),
            ("reference_extension", q(1e-322, "mm")),
        ] {
            let mut invalid = rod();
            invalid["arguments"]["values"][key] = quantity;
            reject(&mut editor, actor, &invalid);
        }
        for step in [frame(), rod()] {
            for key in step["arguments"]["values"].as_object().unwrap().keys() {
                let mut missing = step.clone();
                missing["arguments"]["values"]
                    .as_object_mut()
                    .unwrap()
                    .remove(key);
                reject(&mut editor, actor, &missing);
            }
        }
        let mut tied = joint();
        tied["arguments"]["values"]["hardware"] = json!("explicit_axial_rods_v1");
        tied["arguments"]["values"]["rods"] = json!(["rod"]);
        let mut bad = tied.clone();
        bad["arguments"]["values"]["rods"] = json!([]);
        reject(&mut editor, actor, &json!([span(), frame(), rod(), bad]));
        apply(&mut editor, actor, &json!([span(), frame(), rod(), tied]));
        let steady = editor.model().stored().to_owned();
        let mut aligned = editor.clone();
        let move_end = edit("node", "end", json!({"x":q(3.,"m")}));
        apply(&mut aligned, actor, &move_end);
        assert_eq!(
            aligned
                .model()
                .get("end")
                .unwrap()
                .quantity("x")
                .unwrap()
                .value,
            3.
        );
        for linked in ["joint", "local", "rod", "span"] {
            assert_eq!(aligned.model().get(linked), editor.model().get(linked));
        }
        for step in [
            edit("joint_axes", "spare-frame", json!({"xx":q(2.,"1")})),
            edit("joint_axes", "local", json!({"yx":q(0.1,"1")})),
            edit("node", "end", json!({"y":q(5.,"mm")})),
            edit("node", "origin", json!({"z":q(1.,"m")})),
            edit("tie_rod", "rod", json!({"offset_j_x":q(-2.,"m")})),
            edit("tie_rod", "rod", json!({"stiffness":q(-1.,"N/m")})),
            edit(
                "expansion_joint",
                "joint",
                json!({"reference_rotation_x":q(1.,"rad")}),
            ),
            edit("expansion_joint", "joint", json!({"hardware":"untied"})),
        ] {
            reject(&mut editor, actor, &step);
            let first = edit("material", "material", json!({"name":"New label"}));
            reject(&mut editor, actor, &json!([first, step]));
            assert_eq!(editor.model().stored(), steady);
        }
        for key in [
            "effective_area",
            "thrust_basis",
            "pressure_thrust_reference",
        ] {
            let mut partial = pressurized();
            partial.as_object_mut().unwrap().remove(key);
            reject(
                &mut editor,
                actor,
                &edit("expansion_joint", "joint", partial),
            );
        }
        let mut invalid = pressurized();
        invalid["effective_area"] = q(0., "m^2");
        reject(
            &mut editor,
            actor,
            &edit("expansion_joint", "joint", invalid),
        );
        let change = edit(
            "expansion_joint",
            "joint",
            json!({"reference_state":"prestressed","reference_rotation_x":q(0.1,"rad")}),
        );
        apply(&mut editor, actor, &change);
        let row = editor.model().get("joint").unwrap();
        assert_eq!(row.quantity("reference_rotation_x").unwrap().value, 0.1);
        assert_eq!(row.text("reference_state"), Some("prestressed"));
    }
}

#[test]
fn changing_a_linked_frame_checks_the_open_drafts_actual_end_and_axis_records() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut original = Editor::new(&list, fixture::document(), ()).unwrap();
        apply(&mut original, actor, &json!([span(), frame(), joint()]));
        for (target, key) in [
            ("origin", "x"),
            ("end", "z"),
            ("spare-frame", "zz"),
            ("local", "xx"),
            ("joint", "from_node"),
            ("joint", "to_node"),
        ] {
            let mut raw: Value = serde_json::from_str(original.model().stored()).unwrap();
            let records = raw["records"].as_array_mut().unwrap();
            for row in records {
                if row["id"] == target || (target == "joint" && row["id"] == "span") {
                    row["fields"].as_object_mut().unwrap().remove(key);
                }
            }
            let draft =
                open_pipe_stress_canonical_json::model::Model::open(&raw.to_string()).unwrap();
            let mut editor = Editor::new(&list, draft, ()).unwrap();
            let frame = if target == "local" {
                "spare-frame"
            } else {
                "local"
            };
            let error = reject(
                &mut editor,
                actor,
                &edit(
                    "joint_axes",
                    frame,
                    json!({"yy":q(-1.,"1"),"zz":q(-1.,"1")}),
                ),
            );
            assert!(error.contains(key), "{target}.{key}: {error}");
        }
    }
}

fn prestress(stiffness: f64, displacement: f64) -> Value {
    let mut fields =
        json!({"reference_state":"prestressed","reference_translation_x":q(displacement,"m")});
    let axes = ["tx", "ty", "tz", "rx", "ry", "rz"];
    for (index, first) in axes.iter().enumerate() {
        for second in &axes[index..] {
            fields[format!("work_{first}_{second}")] =
                q(if first == second { stiffness } else { 0. }, "N*m");
        }
    }
    fields
}

#[test]
fn an_unrepresentable_reference_force_blocks_the_whole_change_on_creation_and_edit() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        apply(&mut editor, actor, &json!([frame(), span()]));
        let mut existing = editor.clone();
        apply(&mut existing, actor, &joint());
        for (stiffness, displacement) in [(1e150, 1e200), (1e-160, 1e-160)] {
            let values = prestress(stiffness, displacement);
            let mut insert = joint();
            insert["arguments"]["values"]
                .as_object_mut()
                .unwrap()
                .extend(values.as_object().unwrap().clone());
            let update = edit("expansion_joint", "joint", values);
            for (state, step) in [(&mut editor, insert), (&mut existing, update)] {
                let reason = reject(state, actor, &step);
                assert!(
                    reason.contains("joint") && reason.contains("reference load"),
                    "{reason}"
                );
                let prior = edit("material", "material", json!({"name":"Another label"}));
                let reason = reject(state, actor, &json!([prior, step]));
                assert!(reason.contains("reference load"), "{reason}");
            }
        }
        let good = edit("expansion_joint", "joint", prestress(1000., 0.025));
        apply(&mut existing, actor, &good);
        let row = existing.model().get("joint").unwrap();
        assert_eq!(
            row.quantity("reference_translation_x").unwrap().value,
            0.025
        );
        assert_eq!(row.text("reference_state"), Some("prestressed"));
    }
}

#[test]
fn a_single_ended_import_or_unassigned_joint_does_not_block_a_node_move() {
    let list = catalogue();
    let mut data: Value = serde_json::from_str(fixture::document().stored()).unwrap();
    let by = data["project"]["source"].clone();
    let field = |value: &str| json!({"entered":{"source":by,"value":value}});
    for kind in [
        "cap",
        "unclassified",
        "olet",
        "instrument",
        "pipe",
        "bend",
        "expansion_joint",
    ] {
        let mut fields = json!({"from_node":field("end")});
        if kind == "olet" {
            fields["branch_node"] = field("origin");
        }
        if kind == "expansion_joint" || kind == "bend" {
            fields["to_node"] = field("origin");
        }
        data["records"]
            .as_array_mut()
            .unwrap()
            .push(json!({"kind":kind,"id":format!("draft-{kind}"),"source":by,"fields":fields}));
    }
    let original = open_pipe_stress_canonical_json::model::Model::open(&data.to_string()).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
        let step = edit("node", "end", json!({"x":q(3.,"m")}));
        apply(&mut editor, actor, &step);
        assert_eq!(
            editor
                .model()
                .get("end")
                .unwrap()
                .quantity("x")
                .unwrap()
                .value,
            3.
        );
        for row in &original.records().records {
            if row.id != "end" {
                assert_eq!(editor.model().get(&row.id), Some(row));
            }
        }
        let error = reject(
            &mut editor,
            actor,
            &edit("node", "end", json!({"x":q(0.,"m")})),
        );
        assert!(error.contains("chord"), "{error}");
    }
}

fn placed_joint() -> Value {
    let mut call = joint();
    let v = &mut call["arguments"]["values"];
    v["hardware"] = json!("explicit_axial_rods_v1");
    v["rods"] = json!(["rod"]);
    v["end_i_offset_z"] = q(50., "mm");
    v["end_j_offset_z"] = q(50., "mm");
    v["work_tx_ry"] = q(11.25, "N*m");
    v["work_tx_rx"] = q(1., "N*m");
    v["work_ty_tz"] = q(6.125, "N*m");
    v["work_ry_rz"] = q(-1., "N*m");
    call
}

fn run_transform(kind: &str) -> Value {
    let origin = json!({"x":0.,"y":0.,"z":0.,"unit":"m"});
    let movement = match kind {
        "rotate" => {
            json!({"kind":"rotate","origin":origin,"axis":{"x":0.,"y":0.,"z":1.},"angle":{"value":90.,"unit":"deg"}})
        }
        "mirror" => json!({"kind":"mirror","origin":origin,"normal":{"x":1.,"y":0.,"z":0.}}),
        _ => json!({"kind":"translate","translation":{"x":0.,"y":4.,"z":0.,"unit":"m"}}),
    };
    json!({"id":"orient","operation":"transform_pipe_run","arguments":{"target":"span","run":{
        "pipes":["span"],"mode":"in_place","transform":movement}}})
}

#[test]
fn rotation_and_reflection_move_the_actual_connector_frames_offsets_and_work_pairs() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let mut tie = rod();
        for key in ["offset_i_z", "offset_j_z"] {
            tie["arguments"]["values"][key] = q(0.25, "m");
        }
        apply(
            &mut editor,
            actor,
            &json!([frame(), tie, span(), placed_joint()]),
        );
        let original = editor.model().clone();
        for kind in ["rotate", "mirror", "translate"] {
            let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
            let receipt = apply(&mut editor, actor, &run_transform(kind));
            let joint = editor.model().get("joint").unwrap();
            let mirrored = kind == "mirror";
            assert_eq!(joint.text("replaces_span"), Some("span"));
            assert_eq!(joint.list("rods").unwrap(), ["rod"]);
            for key in ["end_i_offset_z", "end_j_offset_z"] {
                assert_eq!(
                    joint.quantity(key).unwrap().value,
                    if mirrored { -50. } else { 50. }
                );
            }
            for key in ["offset_i_z", "offset_j_z"] {
                assert_eq!(
                    editor
                        .model()
                        .get("rod")
                        .unwrap()
                        .quantity(key)
                        .unwrap()
                        .value,
                    if mirrored { -0.25 } else { 0.25 }
                );
            }
            for frame in ["local", "spare-frame"] {
                let axes = editor.model().get(frame).unwrap();
                let matrix = match kind {
                    "rotate" => [0., -1., 0., 1., 0., 0., 0., 0., 1.],
                    "mirror" => [-1., 0., 0., 0., 1., 0., 0., 0., -1.],
                    _ => [1., 0., 0., 0., 1., 0., 0., 0., 1.],
                };
                for (key, value) in ["xx", "xy", "xz", "yx", "yy", "yz", "zx", "zy", "zz"]
                    .into_iter()
                    .zip(matrix)
                {
                    assert!((axes.quantity(key).unwrap().value - value).abs() < 1e-14);
                }
                assert_eq!(
                    receipt[0]
                        .records
                        .iter()
                        .filter(|p| p.after.as_ref().unwrap().record.id == frame)
                        .count(),
                    usize::from(kind != "translate")
                );
            }
            for (key, expected) in [
                ("work_tx_rz", -12.5),
                ("work_tx_ry", -11.25),
                ("work_tx_rx", -1.),
                ("work_ty_tz", -6.125),
                ("work_ry_rz", 1.),
            ] {
                let prior = original.get("joint").unwrap().quantity(key).unwrap().value;
                assert_eq!(
                    joint.quantity(key).unwrap().value,
                    if mirrored { expected } else { prior }
                );
            }
            apply(
                &mut editor,
                actor,
                &edit(
                    "expansion_joint",
                    "joint",
                    json!({"work_ty_ty":q(1150.,"N*m")}),
                ),
            );
        }
    }
}

#[test]
fn a_shared_frame_isolated_on_a_turn_and_a_copy_each_leave_the_original_users_intact() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        apply(
            &mut editor,
            actor,
            &json!([frame(), rod(), span(), placed_joint()]),
        );
        let mut raw = json!(editor.model().records());
        let source = raw["project"]["source"].clone();
        let field = |v: Value| json!({"entered":{"value":v,"source":source}});
        raw["records"].as_array_mut().unwrap().push(json!({"kind":"expansion_joint","id":"draft",
            "source":source,"fields":{"joint_axes":field(json!("local")),"rods":field(json!(["rod"]))}}));
        let before = open_pipe_stress_canonical_json::model::Model::open(&raw.to_string()).unwrap();
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        let mut unchanged = run_transform("rotate");
        unchanged["arguments"]["run"]["transform"]["angle"] = q(0., "rad");
        apply(&mut editor, actor, &unchanged);
        assert_eq!(editor.model().stored(), before.stored());
        apply(&mut editor, actor, &run_transform("rotate"));
        assert_eq!(
            editor.model().get("joint").unwrap().text("joint_axes"),
            Some("span:local")
        );
        assert_eq!(editor.model().get("draft"), before.get("draft"));
        let retained = &editor.model().get("span:local").unwrap().fields["zz"];
        assert_eq!(retained, &before.get("local").unwrap().fields["zz"]);
        assert_eq!(editor.model().get("local"), before.get("local"));
        assert_eq!(editor.model().get("rod"), before.get("rod"));
        assert_eq!(
            editor.model().get("joint").unwrap().list("rods").unwrap(),
            ["rod"]
        );
        let mut copied = run_transform("mirror");
        let run = &mut copied["arguments"]["run"];
        run["mode"] = json!("copy");
        run["identities"] = json!({"origin":"start-2","end":"finish-2","span":"second"});
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        apply(&mut editor, actor, &copied);
        for id in ["joint", "draft", "local", "rod", "spare-frame", "span"] {
            assert_eq!(editor.model().get(id), before.get(id));
        }
        let joint = editor.model().get("second:joint").unwrap();
        assert_eq!(joint.text("replaces_span"), Some("second"));
        assert_eq!(joint.text("end_i_axes"), Some("second:spare-frame"));
        assert_eq!(joint.text("end_j_axes"), Some("second:spare-frame"));
        assert_eq!(joint.text("joint_axes"), Some("second:local"));
        assert_eq!(joint.list("rods").unwrap(), ["second:rod"]);
        assert_eq!(joint.text("to_node"), Some("finish-2"));
    }
}

#[test]
fn connector_prestress_stays_local_during_rotation_and_obeys_reflection_parity() {
    let list = catalogue();
    let mut input = placed_joint();
    let data = &mut input["arguments"]["values"];
    data["reference_state"] = json!("prestressed");
    for (axis, t, a) in [("x", 1., 0.002), ("y", -2., 0.003), ("z", 3., -0.004)] {
        data[format!("reference_translation_{axis}")] = q(t, "mm");
        data[format!("reference_rotation_{axis}")] = q(a, "rad");
    }
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        apply(&mut editor, actor, &json!([frame(), rod(), span(), input]));
        let base = editor.model().clone();
        for (kind, t, rotation) in [
            ("rotate", [1., -2., 3.], [0.002, 0.003, -0.004]),
            ("mirror", [1., -2., -3.], [-0.002, -0.003, -0.004]),
        ] {
            let mut ed = Editor::new(&list, base.clone(), ()).unwrap();
            apply(&mut ed, actor, &run_transform(kind));
            let joint = ed.model().get("joint").unwrap();
            for (i, axis) in ["x", "y", "z"].iter().enumerate() {
                assert_eq!(
                    joint
                        .quantity(&format!("reference_translation_{axis}"))
                        .unwrap()
                        .value,
                    t[i]
                );
                assert_eq!(
                    joint
                        .quantity(&format!("reference_rotation_{axis}"))
                        .unwrap()
                        .value,
                    rotation[i]
                );
            }
            assert_eq!(joint.text("reference_state"), Some("prestressed"));
            apply(
                &mut ed,
                actor,
                &edit(
                    "expansion_joint",
                    "joint",
                    json!({"work_tx_tx":q(1001.,"N*m")}),
                ),
            );
        }
    }
}

#[test]
fn rotating_around_the_span_itself_must_still_validate_the_transformed_connector() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let mut input = joint();
        input["arguments"]["values"]["work_ty_ty"] = q(2.5e-292, "N*m");
        apply(&mut editor, actor, &json!([frame(), span(), input]));
        let mut turn = run_transform("rotate");
        turn["arguments"]["run"]["transform"]["axis"] = json!({"x":1.,"y":0.,"z":0.});
        turn["arguments"]["run"]["transform"]["angle"] = q(37., "deg");
        let error = reject(&mut editor, actor, &turn);
        assert!(
            error.contains("joint") && error.contains("range"),
            "{error}"
        );
        let edit = edit(
            "expansion_joint",
            "joint",
            json!({"work_tx_tx":q(1001.,"N*m")}),
        );
        reject(&mut editor, actor, &json!([edit, turn]));
    }
}

#[test]
fn a_load_at_the_far_end_of_a_turned_joint_stays_at_that_end_when_the_length_rounds() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut ed = Editor::new(&list, fixture::document(), ()).unwrap();
        let near = edit("node", "end", json!({"x":q(0.2,"m")}));
        apply(&mut ed, actor, &near);
        let mut short = joint();
        short["arguments"]["values"]["installed_geometry"] = json!("0.2 m span");
        apply(&mut ed, actor, &json!([frame(), span(), short]));
        for (id, on, at) in [
            ("on-pipe", "span", q(0.2, "m")),
            ("on-joint", "joint", q(0.2, "m")),
            ("in-mm", "joint", q(200., "mm")),
            ("middle", "joint", q(0.05, "m")),
            ("beyond", "joint", q(0.3, "m")),
        ] {
            let values = json!({"element":on,"axes":"model","distance":at,"force_y":q(100.,"N")});
            let mut load = create("create_primitive_load", id, 0, values);
            load["arguments"]["case"] = json!("case");
            load["arguments"]["record"] = json!("point_load");
            apply(&mut ed, actor, &load);
        }
        for (id, start, end) in [
            ("over", 0.2, 0.23),
            ("across", 0.1, 0.23),
            ("whole", 0.05, 0.2),
        ] {
            let values = json!({"element":"joint","axes":"model","start":q(start,"m"),"end":q(end,"m"),"y":q(100.,"N/m")});
            let mut load = create("create_primitive_load", id, 0, values);
            load["arguments"]["case"] = json!("case");
            load["arguments"]["record"] = json!("distributed_load");
            apply(&mut ed, actor, &load);
        }
        let mut turn = run_transform("mirror");
        // Why: So far away the stored nodes keep fewer digits, and the mirrored span is a little shorter.
        turn["arguments"]["run"]["transform"]["origin"]["x"] = json!(5e6);
        apply(&mut ed, actor, &turn);
        let read = |id: &str, key: &str| ed.model().get(id).unwrap().quantity(key).unwrap().value;
        let length = read("origin", "x") - read("end", "x");
        assert!(length < 0.2 && length > 0.199_999);
        assert_eq!(read("on-pipe", "distance"), length);
        assert_eq!(read("on-joint", "distance"), length);
        assert!((read("in-mm", "distance") - 1000. * length).abs() < 1e-9);
        assert_eq!(read("middle", "distance"), 0.05);
        // Why: Nothing limits a load on a joint yet, so one that was beyond its end is left as entered.
        assert_eq!(read("beyond", "distance"), 0.3);
        for (id, start, end) in [
            ("over", 0.2, 0.23),
            ("across", 0.1, 0.23),
            ("whole", 0.05, length),
        ] {
            assert_eq!([read(id, "start"), read(id, "end")], [start, end], "{id}");
        }
    }
}

#[test]
fn the_joint_replacing_a_pipe_has_its_own_local_load_frame() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let mut part = joint();
        let values = &mut part["arguments"]["values"];
        values["local_y_x"] = q(1., "1");
        values["local_y_y"] = q(1e-10, "1");
        values["local_y_z"] = q(0., "1");
        let mut load = create(
            "create_primitive_load",
            "pull",
            0,
            json!({"element":"joint","axes":"local","distance":q(500.,"mm"),"force_y":q(0.1,"kN")}),
        );
        load["arguments"]["case"] = json!("case");
        load["arguments"]["record"] = json!("point_load");
        let far = json!({"y":q(1e7,"m")});
        apply(
            &mut editor,
            actor,
            &json!([
                edit("node", "origin", far.clone()),
                edit("node", "end", far),
                frame(),
                span(),
                part,
                load
            ]),
        );
        for kind in ["rotate", "mirror"] {
            let mut step = run_transform(kind);
            let motion = &mut step["arguments"]["run"]["transform"];
            if kind == "rotate" {
                motion["angle"] = q(std::f64::consts::FRAC_PI_2 - 2e-10, "rad");
            } else {
                motion["normal"]["y"] = json!(-1. + 2e-10);
            }
            let reason = reject(&mut editor, actor, &step);
            assert!(
                reason.contains("pull on joint") && reason.contains("local y"),
                "{reason}"
            );
        }
    }
}

#[test]
fn choosing_the_joint_itself_moves_its_replaced_span_and_copies_the_frame_once() {
    use open_pipe_stress_operation_applier::editor::{History, Travel};
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let mut tie = rod();
        for key in ["offset_i_z", "offset_j_z"] {
            tie["arguments"]["values"][key] = q(0.25, "m");
        }
        apply(
            &mut editor,
            actor,
            &json!([frame(), tie, span(), placed_joint()]),
        );
        let before = editor.model().clone();
        for include_span in [false, true] {
            for copying in [false, true] {
                let mut call = run_transform("mirror");
                call["arguments"]["target"] = json!("joint");
                let run = &mut call["arguments"]["run"];
                run["pipes"] = if include_span {
                    json!(["joint", "span"])
                } else {
                    json!(["joint"])
                };
                if copying {
                    run["mode"] = json!("copy");
                    run["identities"] = json!({"joint":"copy","origin":"A","end":"B"});
                    if include_span {
                        run["identities"]["span"] = json!("second");
                    }
                }
                let mut h = History::new(Editor::new(&list, before.clone(), ()).unwrap());
                h.apply(actor, "turn", &call.to_string()).unwrap();
                let after = h.model().clone();
                let joint = after.get(if copying { "copy" } else { "joint" }).unwrap();
                let span = joint.text("replaces_span").unwrap();
                let expected = match (copying, include_span) {
                    (false, _) => "span",
                    (true, true) => "second",
                    (true, false) => "copy:span",
                };
                assert_eq!(span, expected);
                assert_eq!(
                    after.get(span).unwrap().text("to_node"),
                    joint.text("to_node")
                );
                assert_eq!(
                    after
                        .get(joint.text("to_node").unwrap())
                        .unwrap()
                        .quantity("x")
                        .unwrap()
                        .value,
                    -2000.
                );
                for key in ["end_i_axes", "end_j_axes", "joint_axes"] {
                    let frame = after.get(joint.text(key).unwrap()).unwrap();
                    for (entry, value) in [("xx", -1.), ("yy", 1.), ("zz", -1.)] {
                        assert_eq!(frame.quantity(entry).unwrap().value, value);
                    }
                }
                for (key, value) in [
                    ("work_tx_ry", -11.25),
                    ("work_ty_tz", -6.125),
                    ("work_tx_rz", -12.5),
                    ("end_i_offset_z", -50.),
                    ("end_j_offset_z", -50.),
                ] {
                    assert_eq!(joint.quantity(key).unwrap().value, value);
                }
                let rods = joint.list("rods").unwrap();
                assert_eq!(rods.len(), 1);
                let rod = after.get(&rods[0]).unwrap();
                for key in ["offset_i_z", "offset_j_z"] {
                    assert_eq!(rod.quantity(key).unwrap().value, -0.25);
                }
                if copying {
                    for id in [
                        "span",
                        "joint",
                        "origin",
                        "end",
                        "local",
                        "rod",
                        "spare-frame",
                    ] {
                        assert_eq!(after.get(id), before.get(id));
                    }
                }
                h.travel(actor, "back", Travel::Undo).unwrap();
                assert_eq!(h.model().stored(), before.stored());
                h.travel(actor, "again", Travel::Redo).unwrap();
                assert_eq!(h.model().stored(), after.stored());
            }
        }
    }
}

#[test]
fn joined_repeat_copies_the_replaced_span_and_one_set_of_connector_inputs_per_placement() {
    use open_pipe_stress_operation_applier::editor::{History, Travel};
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        apply(
            &mut editor,
            actor,
            &json!([frame(), rod(), span(), placed_joint()]),
        );
        let before = editor.model().clone();
        let place = |id: &str, end: &str, mm: i32| {
            json!({"identities":{"joint":id,"end":end},
            "transform":{"kind":"translate","translation":{"x":mm,"y":0,"z":0,"unit":"mm"}}})
        };
        let wire =
            json!({"id":"repeat","operation":"repeat_pattern","arguments":{"target":"joint","run":{
            "range":["joint"],"placement":{"mode":"joined","start":"origin","end":"end"},
            "copies":[place("second","mid",2000),place("third","far",4000)]}}})
            .to_string();
        let mut h = History::new(editor);
        let preview = h.check(actor, "repeat", &wire).unwrap();
        assert_eq!(h.apply(actor, "repeat", &wire).unwrap(), preview);
        let after = h.model().clone();
        for (id, a, b, x) in [
            ("second", "end", "mid", 4000.),
            ("third", "mid", "far", 6000.),
        ] {
            let j = after.get(id).unwrap();
            let span = after.get(&format!("{id}:span")).unwrap();
            assert_eq!(j.text("replaces_span"), Some(span.id.as_str()));
            for r in [j, span] {
                assert_eq!(r.text("from_node"), Some(a));
                assert_eq!(r.text("to_node"), Some(b));
            }
            assert_eq!(after.get(b).unwrap().quantity("x").unwrap().value, x);
            assert_eq!(j.list("rods").unwrap(), [format!("{id}:rod")]);
            assert_eq!(j.text("end_i_axes"), j.text("end_j_axes"));
            assert_eq!(
                j.text("end_i_axes"),
                Some(format!("{id}:spare-frame").as_str())
            );
            assert_eq!(j.quantity("work_tx_ry").unwrap().value, 11.25);
        }
        h.travel(actor, "back", Travel::Undo).unwrap();
        assert_eq!(h.model().stored(), before.stored());
        h.travel(actor, "again", Travel::Redo).unwrap();
        assert_eq!(h.model().stored(), after.stored());
    }
}

//! Author individual elements and compare the actual stored inputs through the public editor.
#[path = "support/editor.rs"]
mod fixture;
#[path = "support/requests.rs"]
mod requests;

use open_pipe_stress_canonical_json::model::{Author, Origin};
use open_pipe_stress_operation_applier::editor::Editor;
use requests::*;
use serde_json::{json, Value};

fn q(value: f64, unit: &str) -> Value {
    json!({"value":value,"unit":unit})
}

fn insert(kind: &str, id: &str, values: Value) -> Value {
    let mut request = create("insert_component_symbol", id, 0, values);
    request["arguments"]["record"] = json!(kind);
    request
}

fn edit(kind: &str, id: &str, values: Value) -> Value {
    json!({"operation":"set_field","id":format!("edit-{id}"),"arguments":{"record":kind,"target":id,"values":values}})
}

fn delete(kind: &str, id: &str) -> Value {
    let mut step = call(&catalogue().operation("delete_component").unwrap().name, id);
    step["arguments"]["record"] = json!(kind);
    step
}

fn bend() -> Value {
    json!({"from_node":"origin","to_node":"end","geometry_source":"Invented elbow",
        "radius":q(1000.,"mm"),"angle":q(180.,"deg"),"modifier_source":"First selection",
        "flexibility_in_plane":q(1.25,"1"),"flexibility_out_of_plane":q(1.375,"1")})
}

fn branch() -> Value {
    json!({"from_node":"origin","to_node":"end","branch_node":"node","geometry_source":"Invented branch",
        "header_size":q(200.,"mm"),"run_size":q(0.1,"m"),"connection_type":"welded",
        "connection_angle":q(90.,"deg"),"reinforcement_area":q(0.,"m^2")})
}

fn body() -> Value {
    json!({"from_node":"origin","to_node":"end","geometry_source":"Invented body",
        "stiffness_behaviour_reference":"Entered rigid behaviour",
        "rigid_body_length":q(2.,"m"), "end_a_size":q(0.2,"m"),"end_b_size":q(0.1,"m"),
        "component_weight":q(45.,"kg"),
        "centre_of_gravity_x":q(1.,"m"),"centre_of_gravity_y":q(-15.,"mm"),"centre_of_gravity_z":q(2.,"in")})
}

fn factors(id: &str, target: &str, place: &str) -> Value {
    create(
        "create_intensification",
        id,
        1,
        json!({"element":target,"place":place,
        "in_plane":q(1.5,"1"),"out_of_plane":q(1.6,"1")}),
    )
}

fn assert_entered(editor: &Editor<()>, step: &Value, author: Author) {
    let args = &step["arguments"];
    let row = editor
        .model()
        .get(args["target"].as_str().unwrap())
        .unwrap();
    for (key, expected) in args["values"].as_object().unwrap() {
        let entry = row.fields[key].entered.as_ref().unwrap();
        assert_eq!(json!(entry.value), *expected, "{}.{}", row.id, key);
        assert_eq!(entry.source.author, author);
        assert_eq!(entry.source.pending, author == Author::Assistant);
        assert_eq!(
            entry.source.origin,
            if author == Author::Assistant {
                Origin::EnteredByAssistant {}
            } else {
                Origin::Entered {}
            }
        );
    }
}

#[test]
fn both_authors_place_then_change_k_paired_factors_and_a_separate_modifier_with_their_sources() {
    let list = catalogue();
    for who in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let mut valve = body();
        valve["stiffness_scale"] = q(2., "1");
        valve["modifier_source"] = json!("Entered scale");
        let create = [
            insert("bend", "curve", bend()),
            factors("at-end", "curve", "end"),
            insert("valve", "valve", valve),
        ];
        let receipt = apply(&mut editor, who, &json!(create));
        for (index, step) in create.iter().enumerate() {
            assert_entered(&editor, step, who);
            let actual = editor
                .model()
                .get(step["arguments"]["target"].as_str().unwrap())
                .unwrap();
            assert_eq!(actual.source.author, who);
            assert_eq!(actual.source.pending, who == Author::Assistant);
            assert_eq!(
                actual.fields.len(),
                step["arguments"]["values"].as_object().unwrap().len()
            );
            assert!(actual.kept.is_empty());
            assert_eq!(
                &receipt[index].records[0].after.as_ref().unwrap().record,
                actual
            );
            assert!(receipt[index].records[0].before.is_none());
        }
        let next = if who == Author::Person {
            Author::Assistant
        } else {
            Author::Person
        };
        let edits = [
            edit(
                "bend",
                "curve",
                json!({"flexibility_in_plane":q(2.5,"1"),"flexibility_out_of_plane":q(1.15,"1"),"modifier_source":"New bend factors"}),
            ),
            edit(
                "intensification",
                "at-end",
                json!({"in_plane":q(2.2,"1"),"out_of_plane":q(2.4,"1")}),
            ),
            edit(
                "valve",
                "valve",
                json!({"stiffness_scale":q(3.5,"1"),"modifier_source":"Revised scale"}),
            ),
        ];
        let before = editor.model().clone();
        let changes = apply(&mut editor, next, &json!(edits));
        for (index, step) in edits.iter().enumerate() {
            assert_entered(&editor, step, next);
            let record = &changes[index].records[0];
            let row = &record.before.as_ref().unwrap().record;
            assert_eq!(before.get(&row.id), Some(row));
            assert_eq!(
                editor.model().get(&row.id),
                Some(&record.after.as_ref().unwrap().record)
            );
            assert_eq!(row.source, editor.model().get(&row.id).unwrap().source);
        }
        let confirm = json!({"operation":"confirm_value","id":"conf","arguments":{"target":"curve","field":"flexibility_in_plane"}});
        let state = editor.model().stored().to_string();
        apply(&mut editor, Author::Assistant, &confirm);
        assert_eq!(editor.model().stored(), state);
        apply(&mut editor, Author::Person, &confirm);
        let curve = editor.model().get("curve").unwrap();
        let source = &curve.fields["flexibility_in_plane"]
            .entered
            .as_ref()
            .unwrap()
            .source;
        assert!(!source.pending);
        assert_eq!(source.author, next);
        assert_eq!(source.confirmation.is_some(), next == Author::Assistant);
        assert_eq!(
            curve.fields["flexibility_out_of_plane"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .pending,
            next == Author::Assistant
        );
    }
}

#[test]
fn a_component_cannot_drop_unknown_input_or_accept_an_ambiguous_kind() {
    let list = catalogue();
    let placement = insert("bend", "new-bend", bend());
    let remove = delete("bend", "fitting");
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        for name in [
            "modifiers",
            "bend_realization",
            "mechanics_interface",
            "kept",
            "source",
            "approval",
            "accepted_by",
            "origin",
            "pending",
            "confirmation",
            "bare_basis",
            "section_weight",
            "imported_weight",
        ] {
            let mut bad = placement.clone();
            bad["arguments"]["values"][name] = json!({"claimed":true});
            reject(&mut editor, actor, &bad);
            reject(&mut editor, actor, &json!([remove, bad]));
            let mut edit = edit("bend", "fitting", json!({"modifier_source":"Changed"}));
            edit["arguments"]["values"][name] = json!(true);
            reject(&mut editor, actor, &edit);
        }
        for request in [&placement, &remove] {
            let mut missing = request.clone();
            missing["arguments"]
                .as_object_mut()
                .unwrap()
                .remove("record");
            reject(&mut editor, actor, &missing);
            for kind in [
                "",
                "bend ",
                "node",
                "project",
                "pipe",
                "constraint",
                "assumption",
                "equipment_interface",
                "invalid",
            ] {
                let mut unsupported = request.clone();
                unsupported["arguments"]["record"] = json!(kind);
                reject(&mut editor, actor, &unsupported);
            }
            let mut case = request.clone();
            case["arguments"]["case"] = json!("case");
            reject(&mut editor, actor, &case);
        }
        for (key, value) in [
            ("from_node", json!("end")),
            ("to_node", json!("section")),
            ("to_node", json!("unknown")),
            ("angle", q(-0., "rad")),
            ("radius", q(0., "m")),
            ("angle", q(1., "N")),
            ("radius", q(1e-322, "mm")),
            ("flexibility_in_plane", q(0., "1")),
            ("flexibility_out_of_plane", q(-1., "1")),
            ("flexibility_out_of_plane", q(1., "mm")),
            ("modifier_source", json!(" ")),
            ("offset_x", q(1., "m")),
            ("local_y_z", q(1., "1")),
            ("entered_weight", q(-1., "kg/m")),
            ("lining_density", q(-1., "kg/m^3")),
            ("material", json!("pipe")),
            ("section", json!("node")),
        ] {
            let mut bad = placement.clone();
            bad["arguments"]["values"][key] = value;
            reject(&mut editor, actor, &bad);
        }
        for key in [
            "geometry_source",
            "modifier_source",
            "radius",
            "angle",
            "flexibility_in_plane",
            "flexibility_out_of_plane",
            "from_node",
            "to_node",
        ] {
            let mut incomplete = placement.clone();
            incomplete["arguments"]["values"]
                .as_object_mut()
                .unwrap()
                .remove(key);
            reject(&mut editor, actor, &incomplete);
        }
        let mut fixed = factors("pair", "fitting", "start");
        fixed["arguments"]["record"] = json!("intensification");
        reject(&mut editor, actor, &fixed);
    }
}

#[test]
fn branch_and_header_keep_separate_factors_and_a_common_geometry_source() {
    let list = catalogue();
    for actor in AUTHORS {
        for kind in ["tee", "branch"] {
            let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
            let place = insert(kind, "branch-1", branch());
            let header = factors("header-pair", "branch-1", "header");
            let mut side = factors("branch-pair", "branch-1", "branch");
            side["arguments"]["values"]["in_plane"] = q(2.25, "1");
            let update = edit(
                kind,
                "branch-1",
                json!({"branch_section":"bound-size","section":"section",
                "flexibility_factor":q(1.8,"1"),"modifier_source":"Entered branch factor"}),
            );
            let steps = [place, header, side, update];
            apply(&mut editor, actor, &json!(steps));
            for step in &steps {
                assert_entered(&editor, step, actor);
            }
            let original = editor.model().get("header-pair").unwrap().clone();
            let change = edit(
                "intensification",
                "branch-pair",
                json!({"in_plane":q(2.5,"1")}),
            );
            apply(&mut editor, actor, &change);
            assert_entered(&editor, &change, actor);
            assert_eq!(editor.model().get("header-pair"), Some(&original));
            for wrong in [
                json!({"branch_node":"end"}),
                json!({"branch_node":"origin"}),
                json!({"branch_node":"section"}),
                json!({"run_size":q(-1.,"mm")}),
                json!({"header_size":q(0.,"m")}),
                json!({"connection_angle":q(-30.,"deg")}),
                json!({"reinforcement_area":q(-1.,"m^2")}),
                json!({"branch_section":"material"}),
                json!({"flexibility_factor":q(0.,"1")}),
            ] {
                reject(&mut editor, actor, &edit(kind, "branch-1", wrong));
            }
            let mut missing = edit(kind, "branch-1", json!({}));
            missing["arguments"]["remove"] = json!(["modifier_source"]);
            reject(&mut editor, actor, &missing);
            let result = apply(&mut editor, actor, &delete(kind, "branch-1"));
            assert_eq!(result[0].records.len(), 3);
            assert_eq!(editor.model().stored(), fixture::document().stored());
        }
    }
}

#[test]
fn body_weight_centre_layout_and_reducer_eccentricity_are_independent() {
    let list = catalogue();
    for actor in AUTHORS {
        for kind in ["rigid", "valve", "flange", "reducer"] {
            let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
            let mut data = body();
            if kind == "reducer" {
                data["eccentric_offset_x"] = q(-1., "mm");
                data["eccentric_offset_y"] = q(0., "m");
                data["eccentric_offset_z"] = q(2., "mm");
                data["outlet_section"] = json!("bound-size");
                data["outlet_outside_diameter"] = q(0.1, "m");
                data["outlet_wall_thickness"] = q(4., "mm");
            }
            let place = insert(kind, "unit", data);
            apply(&mut editor, actor, &place);
            assert_entered(&editor, &place, actor);
            let previous = editor.model().get("unit").unwrap().clone();
            let set = edit(
                kind,
                "unit",
                json!({
                    "component_weight":q(450.,"N"),
                    "offset_x":q(20.,"mm"),"offset_y":q(0.,"m"),"offset_z":q(0.,"in"),
                    "linear_stiffness":q(2e5,"N/m"),"rotational_stiffness":q(31.,"N*m/rad"),
                    "stiffness_scale":q(1.2,"1"),"modifier_source":"Entered rates"
                }),
            );
            apply(&mut editor, actor, &set);
            assert_entered(&editor, &set, actor);
            let changed = editor.model().get("unit").unwrap();
            for key in [
                "centre_of_gravity_x",
                "centre_of_gravity_y",
                "centre_of_gravity_z",
                "eccentric_offset_x",
                "eccentric_offset_y",
                "eccentric_offset_z",
            ] {
                assert_eq!(previous.fields.get(key), changed.fields.get(key));
            }
            for wrong in [
                json!({"component_weight":q(-1.,"kg")}),
                json!({"component_weight":q(-1.,"N")}),
                json!({"end_a_size":q(0.,"mm")}),
                json!({"rigid_body_length":q(-0.,"m")}),
                json!({"end_b_size":q(0.,"in")}),
                json!({"linear_stiffness":q(0.,"N/m")}),
                json!({"rotational_stiffness":q(-1.,"N*m/rad")}),
                json!({"stiffness_scale":q(0.,"1")}),
                json!({"centre_of_gravity_x":q(1e-322,"mm")}),
            ] {
                reject(&mut editor, actor, &edit(kind, "unit", wrong));
            }
            for key in [
                "modifier_source",
                "centre_of_gravity_x",
                "component_weight",
                "offset_z",
                "geometry_source",
                "end_b_size",
            ] {
                let mut incomplete = edit(kind, "unit", json!({}));
                incomplete["arguments"]["remove"] = json!([key]);
                reject(&mut editor, actor, &incomplete);
            }
            if kind == "reducer" {
                for key in [
                    "eccentric_offset_y",
                    "outlet_wall_thickness",
                    "outlet_outside_diameter",
                ] {
                    let mut incomplete = edit(kind, "unit", json!({}));
                    incomplete["arguments"]["remove"] = json!([key]);
                    reject(&mut editor, actor, &incomplete);
                }
                reject(
                    &mut editor,
                    actor,
                    &edit(kind, "unit", json!({"outlet_wall_thickness":q(50.,"mm")})),
                );
                apply(&mut editor, actor, &insert("reducer", "other", body()));
            }
        }
    }
}

#[test]
fn a_station_needs_a_pair_and_a_valid_place_and_obeys_the_inclusive_pipe_ends() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        apply(
            &mut editor,
            actor,
            &edit(
                "node",
                "node",
                json!({"x":q(0.,"m"),"y":q(0.,"m"),"z":q(0.,"m")}),
            ),
        );
        for place in ["header", "branch", "along", "invalid"] {
            reject(&mut editor, actor, &factors("bad", "pipe", place));
        }
        let at = |value| {
            let mut step = factors("pair", "pipe", "along");
            step["arguments"]["values"]["distance"] = value;
            step
        };
        for value in [q(-0.01, "mm"), q(2.001, "m"), q(1., "N"), q(1e-322, "mm")] {
            reject(&mut editor, actor, &at(value));
        }
        for field in ["in_plane", "out_of_plane"] {
            let mut bad = at(q(0., "m"));
            bad["arguments"]["values"]
                .as_object_mut()
                .unwrap()
                .remove(field);
            reject(&mut editor, actor, &bad);
            bad["arguments"]["values"][field] = q(0., "1");
            reject(&mut editor, actor, &bad);
        }
        let mut bad = at(q(2., "m"));
        bad["arguments"]["values"]["place"] = json!("start");
        reject(&mut editor, actor, &bad);
        for value in [q(-0., "mm"), q(2000., "mm")] {
            let step = at(value);
            apply(&mut editor, actor, &step);
            assert_entered(&editor, &step, actor);
            let refusal = reject(&mut editor, actor, &call("delete_pipe_run", "pipe"));
            assert!(
                refusal.contains("Pipe pipe still carries intensification pair"),
                "{refusal}"
            );
            assert!(editor.model().get("pair").is_some());
            let mut wrong = edit("intensification", "pair", json!({"place":"end"}));
            reject(&mut editor, actor, &wrong);
            wrong["arguments"]["remove"] = json!(["distance"]);
            apply(&mut editor, actor, &wrong);
            assert!(editor
                .model()
                .get("pair")
                .unwrap()
                .entered("distance")
                .is_none());
            apply(&mut editor, actor, &call("delete_intensification", "pair"));
            assert!(editor.model().get("pair").is_none());
        }
    }
}

#[test]
fn deleting_an_imported_component_keeps_its_bytes_in_the_receipt_and_removes_only_its_factors() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let initial = editor.model().get("fitting").unwrap().clone();
        let label = edit(
            "bend",
            "fitting",
            json!({"modifier_source":"Revised factor","flexibility_out_of_plane":q(1.15,"1")}),
        );
        let modify = apply(&mut editor, actor, &label);
        let edited = editor.model().get("fitting").unwrap().clone();
        assert_eq!(edited.kept, initial.kept);
        assert_eq!(edited.source, initial.source);
        assert_eq!(
            modify[0].records[0].before.as_ref().unwrap().record,
            initial
        );
        let group = create(
            "create_line",
            "L",
            0,
            json!({"elements":["fitting","bound-pipe"]}),
        );
        let unrelated = factors("other", "bound-pipe", "end");
        let extra = factors("extra", "fitting", "end");
        apply(&mut editor, actor, &json!([group, extra, unrelated]));
        let mut attached = create(
            "create_primitive_load",
            "push",
            0,
            json!({"element":"fitting","axes":"model","distance":q(1.,"m"),"force_y":q(-4.,"N")}),
        );
        attached["arguments"]["case"] = json!("case");
        let deletion = delete("bend", "fitting");
        reject(&mut editor, actor, &json!([attached, deletion]));
        reject(&mut editor, actor, &delete("valve", "fitting"));
        let before = editor.model().clone();
        let changes = apply(&mut editor, actor, &deletion);
        let step = &changes[0];
        assert_eq!(step.records.len(), 4);
        assert_eq!(step.records[0].before.as_ref().unwrap().record, edited);
        for snap in &step.records {
            let prior = snap.before.as_ref().unwrap();
            assert_eq!(
                before.records().records[prior.position.unwrap()],
                prior.record
            );
            assert_eq!(
                snap.after.as_ref().map(|s| &s.record),
                editor.model().get(&prior.record.id)
            );
        }
        for id in ["fitting", "original-factors", "extra"] {
            assert!(editor.model().get(id).is_none());
        }
        assert_eq!(editor.model().get("other"), before.get("other"));
        assert_eq!(
            editor.model().get("L").unwrap().list("elements").unwrap(),
            ["bound-pipe"]
        );
        apply(&mut editor, actor, &insert("bend", "fitting", bend()));
        assert!(editor.model().get("fitting").unwrap().kept.is_empty());
    }
}

#[test]
fn required_branch_and_factor_inputs_are_never_filled_by_the_editor() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        for key in [
            "branch_node",
            "connection_type",
            "connection_angle",
            "run_size",
            "header_size",
            "geometry_source",
        ] {
            let mut fields = branch();
            fields.as_object_mut().unwrap().remove(key);
            reject(&mut editor, actor, &insert("tee", "new-tee", fields));
        }
        for key in ["element", "place", "in_plane", "out_of_plane"] {
            let mut step = factors("pair", "fitting", "end");
            step["arguments"]["values"]
                .as_object_mut()
                .unwrap()
                .remove(key);
            reject(&mut editor, actor, &step);
        }
    }
}

#[test]
fn a_component_weight_needs_a_complete_centre_and_a_partial_vector_is_never_a_position() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let mut body = body();
        for key in [
            "centre_of_gravity_x",
            "centre_of_gravity_y",
            "centre_of_gravity_z",
        ] {
            body.as_object_mut().unwrap().remove(key);
        }
        reject(&mut editor, actor, &insert("valve", "part", body));
        let mut elbow = bend();
        elbow["centre_of_gravity_x"] = q(1., "m");
        reject(&mut editor, actor, &insert("bend", "part", elbow.clone()));
        elbow["centre_of_gravity_y"] = q(0., "mm");
        elbow["centre_of_gravity_z"] = q(1., "in");
        let place = insert("bend", "part", elbow);
        apply(&mut editor, actor, &place);
        assert_entered(&editor, &place, actor);
        let change = edit("bend", "part", json!({"component_weight":q(1.2,"kg")}));
        apply(&mut editor, actor, &change);
        assert_entered(&editor, &change, actor);
    }
}

#[test]
fn a_bend_angle_and_radius_must_fit_the_entered_endpoints() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        for (radius, angle) in [(0.1, 720.), (0.1, 180.), (1., 720.), (1., 90.), (2., 180.)] {
            let mut values = bend();
            values["radius"] = q(radius, "m");
            values["angle"] = q(angle, "deg");
            let invalid = insert("bend", "impossible", values);
            reject(&mut editor, actor, &invalid);
            reject(
                &mut editor,
                actor,
                &json!([delete("bend", "fitting"), invalid]),
            );
        }
        let mut quarter = bend();
        quarter["angle"] = q(90., "deg");
        quarter["radius"] = q(2.0_f64.sqrt(), "m");
        apply(&mut editor, actor, &insert("bend", "quarter", quarter));
        reject(
            &mut editor,
            actor,
            &edit("node", "end", json!({"x":q(2001.,"mm")})),
        );
        reject(
            &mut editor,
            actor,
            &edit("bend", "quarter", json!({"angle":q(89.,"deg")})),
        );
        apply(
            &mut editor,
            actor,
            &edit(
                "bend",
                "quarter",
                json!({"angle":q(60.,"deg"),"radius":q(2000.,"mm")}),
            ),
        );
        assert_eq!(
            editor
                .model()
                .get("quarter")
                .unwrap()
                .quantity("radius")
                .unwrap()
                .value,
            2000.
        );
    }
}

#[test]
fn an_along_station_on_a_known_bend_uses_its_arc_instead_of_its_chord() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let at = |distance| {
            let mut pair = factors("on-arc", "fitting", "along");
            pair["arguments"]["values"]["distance"] = distance;
            pair
        };
        reject(&mut editor, actor, &at(q(100., "m")));
        let next = f64::from_bits(std::f64::consts::PI.to_bits() + 1);
        reject(&mut editor, actor, &at(q(next, "m")));
        let end = at(q(std::f64::consts::PI, "m"));
        apply(&mut editor, actor, &end);
        assert_entered(&editor, &end, actor);
        let shorter = edit(
            "bend",
            "fitting",
            json!({"radius":q(2.,"m"),"angle":q(60.,"deg")}),
        );
        let error = reject(&mut editor, actor, &shorter);
        assert!(error.contains("on-arc.distance"), "{error}");
        let step = edit(
            "intensification",
            "on-arc",
            json!({"distance":q(2050.,"mm")}),
        );
        apply(&mut editor, actor, &json!([step, shorter]));
        let mut action = create(
            "create_primitive_load",
            "pull",
            1,
            json!({
            "element":"fitting","distance":q(2.1,"m"),"axes":"model","force_x":q(1.,"kN")}),
        );
        action["arguments"]["case"] = json!("case");
        reject(&mut editor, actor, &action);
        action["arguments"]["values"]["distance"] = q(2.09, "m");
        apply(&mut editor, actor, &action);
        assert_entered(&editor, &action, actor);
    }
}

#[test]
fn a_stored_bend_needs_representable_lengths_before_it_can_locate_an_action() {
    let list = catalogue();
    for actor in AUTHORS {
        for (radius, angle, unit) in [
            (1e308, 180., "mm"),
            (1e308, 180., "m"),
            (0., 90., "m"),
            (1., -20., "mm"),
        ] {
            let mut original: Value = serde_json::from_str(fixture::document().stored()).unwrap();
            let bend = original["records"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|r| r["id"] == "fitting")
                .unwrap();
            bend["fields"]["radius"]["entered"]["value"] = q(radius, "m");
            bend["fields"]["angle"]["entered"]["value"] = q(angle, "deg");
            let model =
                open_pipe_stress_canonical_json::model::Model::open(&original.to_string()).unwrap();
            let mut editor = Editor::new(&list, model, ()).unwrap();
            let mut pair = factors("along", "fitting", "along");
            pair["arguments"]["values"]["distance"] = q(1., unit);
            reject(&mut editor, actor, &pair);
        }
    }
}

#[test]
fn a_rigid_member_keeps_its_station_and_a_changing_chord_must_fit_the_bend() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let mut station = factors("on-valve", "valve", "along");
        station["arguments"]["values"]["distance"] = q(100., "mm");
        apply(
            &mut editor,
            actor,
            &json!([insert("valve", "valve", body()), station]),
        );
        assert_entered(&editor, &station, actor);
        let turn = edit("node", "end", json!({"x":q(0.,"m"),"y":q(2.,"m")}));
        // Why: The station has a place, but the transverse centre of gravity needs a roll.
        let reason = reject(&mut editor, actor, &turn);
        assert!(
            reason.contains("valve") && reason.contains("local y"),
            "{reason}"
        );
        let aim = edit(
            "valve",
            "valve",
            json!({
                "local_y_x":q(0.,"1"),"local_y_y":q(0.,"1"),"local_y_z":q(1.,"1")
            }),
        );
        apply(&mut editor, actor, &aim);
        apply(&mut editor, actor, &turn);
        assert_entered(&editor, &station, actor);
        let rotate_bend = edit("node", "bend-end", json!({"x":q(0.,"m"),"y":q(6.,"m")}));
        apply(&mut editor, actor, &rotate_bend);
        assert_eq!(
            editor.model().get("fitting"),
            fixture::document().get("fitting")
        );
        reject(
            &mut editor,
            actor,
            &edit("node", "bend-start", json!({"y":q(2.,"m")})),
        );
    }
}

#[test]
fn changing_a_reducers_outlet_or_material_invalidates_only_the_derived_choice() {
    let list = catalogue();
    let mut setup = Editor::new(&list, fixture::document(), ()).unwrap();
    let mut inlet = body();
    inlet["outlet_section"] = json!("bound-size");
    inlet["section"] = json!("section");
    apply(
        &mut setup,
        Author::Person,
        &insert("reducer", "unit", inlet),
    );
    let mut raw: Value = serde_json::from_str(setup.model().stored()).unwrap();
    let by = raw["project"]["source"].clone();
    let row = raw["records"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|row| row["id"] == "unit")
        .unwrap();
    for (name, value) in [
        ("section_weight", q(10., "kg/m")),
        ("bare_basis", json!("from_section")),
        ("conversion_basis", json!("mass_per_length")),
        ("conversion_gravity", q(9.81, "m/s^2")),
    ] {
        row["fields"][name] = json!({"entered":{"value":value,"source":by}});
    }
    let original = open_pipe_stress_canonical_json::model::Model::open(&raw.to_string()).unwrap();
    let previous = original.get("unit").unwrap();
    for actor in AUTHORS {
        for values in [
            json!({"outlet_section":"section"}),
            json!({"material":"material"}),
            json!({"section":"bound-size"}),
            json!({"outlet_outside_diameter":q(180.,"mm"),"outlet_wall_thickness":q(8.,"mm")}),
        ] {
            let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
            let receipt = apply(&mut editor, actor, &edit("reducer", "unit", values));
            let after = editor.model().get("unit").unwrap();
            assert_eq!(
                &receipt[0].records[0].before.as_ref().unwrap().record,
                previous
            );
            assert!(after.entered("section_weight").is_none());
            assert!(after.entered("conversion_basis").is_none());
            for key in ["bare_basis", "conversion_gravity", "component_weight"] {
                assert_eq!(after.fields[key], previous.fields[key]);
            }
        }
        let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
        apply(
            &mut editor,
            actor,
            &edit("reducer", "unit", json!({"outlet_section":"bound-size"})),
        );
        assert_eq!(editor.model().stored(), original.stored());
    }
}

#[test]
fn matching_a_bend_respects_both_sweeps_and_the_carried_angle_tolerance() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, fixture::document(), ()).unwrap();
        let curve = |id: &str, radius, angle| {
            let mut data = bend();
            data["radius"] = q(radius, "m");
            data["angle"] = q(angle, "rad");
            insert("bend", id, data)
        };
        let small_radius = 1. / (0.5e-6_f64).sin();
        for (name, radius, angle) in [
            ("large-sweep", 2., 5. * std::f64::consts::PI / 3.),
            ("boundary", small_radius, 2e-6),
            ("near", 1. / (0.15_f64).sin(), 0.3 + 0.75e-6),
            ("relative", 1. / (1.25_f64).sin(), 2.5 - 2e-6),
        ] {
            let step = curve(name, radius, angle);
            apply(&mut editor, actor, &step);
            assert_entered(&editor, &step, actor);
        }
        reject(&mut editor, actor, &curve("outside", small_radius, 2.01e-6));
        reject(
            &mut editor,
            actor,
            &curve("full", 1e8, std::f64::consts::TAU),
        );
        let tip = create(
            "create_node",
            "tip",
            0,
            json!({"x":q(500.,"mm"),"y":q(0.,"m"),"z":q(0.,"m")}),
        );
        let mut short = curve("short", 0.25, std::f64::consts::PI);
        short["arguments"]["values"]["to_node"] = json!("tip");
        let mut at = factors("inside", "short", "along");
        at["arguments"]["values"]["distance"] = q(0.75, "m");
        apply(&mut editor, actor, &json!([tip, short, at]));
        assert_entered(&editor, &at, actor);
    }
}

#[test]
fn an_unfinished_bend_uses_no_invented_radius_or_angle() {
    let list = catalogue();
    for actor in AUTHORS {
        for missing in ["angle", "radius"] {
            let mut raw: Value = serde_json::from_str(fixture::document().stored()).unwrap();
            let fitting = raw["records"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .find(|r| r["id"] == "fitting")
                .unwrap();
            fitting["fields"].as_object_mut().unwrap().remove(missing);
            let original =
                open_pipe_stress_canonical_json::model::Model::open(&raw.to_string()).unwrap();
            let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
            apply(
                &mut editor,
                actor,
                &edit("node", "bend-end", json!({"x":q(3.,"m")})),
            );
            assert_eq!(editor.model().get("fitting"), original.get("fitting"));
        }
        let mut raw: Value = serde_json::from_str(fixture::document().stored()).unwrap();
        let fitting = raw["records"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|r| r["id"] == "fitting")
            .unwrap();
        fitting["fields"]["radius"]["entered"]["value"] = q(0., "m");
        let original =
            open_pipe_stress_canonical_json::model::Model::open(&raw.to_string()).unwrap();
        let mut editor = Editor::new(&list, original, ()).unwrap();
        let mut at = factors("zero", "fitting", "along");
        at["arguments"]["values"]["distance"] = q(0., "m");
        assert!(reject(&mut editor, actor, &at).contains("no usable arc length"));
    }
}

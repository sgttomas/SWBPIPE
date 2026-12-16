//! Verify new connections against real solves and tangent geometry in the stored coordinate units.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
use open_pipe_stress_canonical_json::model::{Author, Model};
use open_pipe_stress_operation_applier::editor::{Change, Editor};
use open_pipe_stress_product_physics::{solve_straight_model, PreviewSolverMode};
use requests::*;
use serde_json::{json, Value};

fn q(value: f64, unit: &str) -> Value {
    json!({"value":value,"unit":unit})
}
fn draw(reverse_in: bool, reverse_out: bool, marker: bool) -> Value {
    let model = Model::from_records(beam::properties()).unwrap();
    let mut raw: Value = serde_json::from_str(model.stored()).unwrap();
    let by = raw["project"]["source"].clone();
    let field = |value: Value| json!({"entered":{"source":by,"value":value}});
    let kept = |id: &str| {
        json!([{"id":format!("attribute-{id}"),"kind":"free_text","file":"invented.pcf","source_record":id,
        "key":"SERVICE","bytes":[0,255,13,10,9,32]}])
    };
    let rows = raw["records"].as_array_mut().unwrap();
    for (id, x, y) in [
        ("A", 0., 0.),
        ("C", 5000., 0.),
        ("B", 5000., 6.),
        ("other", 2000., 0.),
    ] {
        rows.push(json!({"kind":"node","id":id,"source":by,"fields":{
            "x":field(q(x,"mm")),"y":field(q(y,"m")),"z":field(q(0.,"in"))}}));
    }
    for (id, a, b, reverse) in [
        ("first", "A", "C", reverse_in),
        ("next", "C", "B", reverse_out),
    ] {
        let (from, to) = if reverse { (b, a) } else { (a, b) };
        rows.push(
            json!({"kind":"pipe","id":id,"source":by,"kept":kept(id),"fields":{
            "from_node":field(json!(from)),"to_node":field(json!(to)),"line":field(json!("L")),
            "local_y_x":field(q(0.,"1")),"local_y_y":field(q(0.,"1")),"local_y_z":field(q(1.,"1")),
            "material":field(json!("material")),"section":field(json!("section"))}}),
        );
    }
    rows.push(
        json!({"kind":"line","id":"L","source":by,"kept":kept("L"),"fields":{
        "elements":field(json!(["first","next"]))}}),
    );
    if marker {
        let source = json!({"author":"person","pending":false,"origin":{"kind":"imported","file":"invented.pcf","record":"elbow"}});
        rows.push(json!({"kind":"bend","id":"sweep","source":source,"kept":kept("sweep"),"fields":{
            "from_node":field(json!("C")),"name":field(json!("Original elbow")),"angle":field(q(90.,"deg"))}}));
    }
    raw
}
fn row<'a>(data: &'a mut Value, id: &str) -> &'a mut Value {
    data["records"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["id"] == id)
        .unwrap()
}
fn corner() -> Value {
    json!({"operation":"insert_bend_at_corner","id":"fillet","arguments":{"target":"sweep","corner":{
        "node":"C","incoming":"first","outgoing":"next","tangent_in":"T1","tangent_out":"T2","mode":"new",
        "radius":q(500.,"mm"),"geometry_source":"Invented shop radius",
        "flexibility_in_plane":q(1.3,"1"),"flexibility_out_of_plane":q(1.1,"1"),
        "modifier_source":"Entered factors"}}})
}
fn move_end(pipe: &str, end: &str, previous: &str, node: &str) -> Value {
    json!({"id":"join","operation":"reconnect_pipe_run","arguments":{"target":pipe,
        "connection":{"end":end,"previous":previous,"node":node}}})
}
fn restore(current: &Model, change: &Change) -> Model {
    let mut data = current.records().clone();
    for pair in &change.records {
        if let Some(after) = &pair.after {
            assert_eq!(current.get(&after.record.id), Some(&after.record));
            data.records.retain(|r| r.id != after.record.id);
        }
    }
    let mut previous: Vec<_> = change
        .records
        .iter()
        .filter_map(|pair| pair.before.as_ref())
        .collect();
    previous.sort_by_key(|item| item.position);
    for snapshot in previous {
        data.records
            .insert(snapshot.position.unwrap(), snapshot.record.clone());
    }
    Model::from_records(data).unwrap()
}

#[test]
fn a_reconnected_cantilever_solves_like_the_original_in_both_modes() {
    let list = catalogue();
    let correct = Model::from_records(beam::loaded(1000.)).unwrap();
    for actor in AUTHORS {
        for (end, field, destination) in [("to", "to_node", "tip"), ("from", "from_node", "root")] {
            let mut data = correct.records().clone();
            let mut extra = beam::row("node", "temporary");
            for (axis, v) in [("x", 1.), ("y", 0.), ("z", 0.)] {
                beam::q(&mut extra, axis, v, "m");
            }
            data.records.push(extra);
            beam::text(beam::get(&mut data, "pipe"), field, "temporary");
            let before = Model::from_records(data).unwrap();
            let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
            let request = move_end("pipe", end, "temporary", destination);
            let receipt = apply(&mut editor, actor, &request);
            assert_eq!(receipt[0].records.len(), 1);
            assert_eq!(
                restore(editor.model(), &receipt[0]).stored(),
                before.stored()
            );
            assert_eq!(receipt[0].entries[field].source.author, actor);
            assert_eq!(
                receipt[0].entries[field].source.pending,
                actor == Author::Assistant
            );
            assert_eq!(editor.model().get("tip-action"), correct.get("tip-action"));
            reject(&mut editor, actor, &request);
            apply(&mut editor, actor, &call("delete_node", "temporary"));
            let saved = Model::open(editor.model().stored()).unwrap();
            for mode in [
                PreviewSolverMode::SparseInteractive,
                PreviewSolverMode::DenseScrutiny,
            ] {
                let out =
                    serde_json::to_value(solve_straight_model(&saved, mode).unwrap()).unwrap();
                let reference =
                    serde_json::to_value(solve_straight_model(&correct, mode).unwrap()).unwrap();
                assert_eq!(out["status"]["mechanics"], "MECHANICS_SOLVED");
                assert_eq!(out["results"], reference["results"]);
                let root = out["results"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r["id"] == "result:support-action:4:case:6:anchor:Mz")
                    .unwrap();
                assert_eq!(root["unit"], "N*m");
                assert!((root["value"].as_f64().unwrap() + 2000.).abs() < 1e-8);
            }
        }
    }
}

#[test]
fn an_elbow_sits_on_both_tangents_in_either_leg_direction_and_preserves_imported_bytes() {
    let list = catalogue();
    for actor in AUTHORS {
        for incoming in [false, true] {
            for outgoing in [false, true] {
                for marker in [false, true] {
                    let model = Model::open(&draw(incoming, outgoing, marker).to_string()).unwrap();
                    let mut editor = Editor::new(&list, model.clone(), ()).unwrap();
                    let mut step = corner();
                    if marker {
                        step["arguments"]["corner"]["mode"] = json!("convert");
                    }
                    let changes = apply(&mut editor, actor, &step);
                    let after = editor.model();
                    assert!(after.get("C").is_none());
                    assert_eq!(
                        after.get("first").unwrap().text(if incoming {
                            "from_node"
                        } else {
                            "to_node"
                        }),
                        Some("T1")
                    );
                    assert_eq!(
                        after.get("next").unwrap().text(if outgoing {
                            "to_node"
                        } else {
                            "from_node"
                        }),
                        Some("T2")
                    );
                    assert_eq!(
                        after.get("L").unwrap().list("elements").unwrap(),
                        ["first", "sweep", "next"]
                    );
                    for (id, x, y) in [("T1", 4500., 0.), ("T2", 5000., 0.5)] {
                        let tangent = after.get(id).unwrap();
                        assert_eq!(tangent.source.author, actor);
                        assert_eq!(tangent.source.pending, actor == Author::Assistant);
                        for (key, value, unit) in [("x", x, "mm"), ("y", y, "m"), ("z", 0., "in")] {
                            let p = tangent.quantity(key).unwrap();
                            assert_eq!(p.unit, unit);
                            assert!((p.value - value).abs() < 1e-10);
                        }
                    }
                    let arc = after.get("sweep").unwrap();
                    assert_eq!(arc.text("from_node"), Some("T1"));
                    assert_eq!(arc.text("to_node"), Some("T2"));
                    assert_eq!(arc.text("modifier_source"), Some("Entered factors"));
                    assert_eq!(arc.quantity("radius").unwrap().unit, "mm");
                    assert_eq!(arc.quantity("radius").unwrap().value, 500.);
                    if marker {
                        assert_eq!(
                            arc.fields["angle"],
                            model.get("sweep").unwrap().fields["angle"]
                        );
                    } else {
                        assert_eq!(arc.quantity("angle").unwrap().unit, "rad");
                        assert!(
                            (arc.quantity("angle").unwrap().value - std::f64::consts::FRAC_PI_2)
                                .abs()
                                < 1e-12
                        );
                    }
                    assert_eq!(arc.quantity("flexibility_in_plane").unwrap().value, 1.3);
                    assert_eq!(arc.quantity("flexibility_out_of_plane").unwrap().value, 1.1);
                    assert_eq!(arc.text("material"), Some("material"));
                    assert_eq!(arc.text("section"), Some("section"));
                    assert_eq!(arc.text("line"), Some("L"));
                    assert_eq!(
                        arc.fields["radius"].entered.as_ref().unwrap().source.author,
                        actor
                    );
                    if marker {
                        let before = model.get("sweep").unwrap();
                        assert_eq!(arc.kept, before.kept);
                        assert_eq!(arc.source, before.source);
                        assert_eq!(arc.fields["name"], before.fields["name"]);
                    } else {
                        assert!(arc.kept.is_empty());
                        assert_eq!(arc.source.author, actor);
                    }
                    for id in ["first", "next", "L"] {
                        assert_eq!(after.get(id).unwrap().kept, model.get(id).unwrap().kept);
                    }
                    assert_eq!(changes[0].records.len(), 7);
                    assert_eq!(restore(after, &changes[0]).stored(), model.stored());
                }
            }
        }
    }
}

#[test]
fn reconnect_never_moves_a_node_attachment_or_the_choice_that_refers_to_it() {
    let list = catalogue();
    let mut data = beam::suspended("constant_effort_support");
    data.records
        .push(beam::behaviour("choice", "case", "hanger", "as_designed"));
    let before = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        let node = create(
            "create_node",
            "new-tip",
            0,
            json!({"x":q(3.,"m"),"y":q(0.,"mm"),"z":q(0.,"ft")}),
        );
        apply(
            &mut editor,
            actor,
            &json!([node, move_end("pipe", "to", "tip", "new-tip")]),
        );
        assert_eq!(
            editor.model().get("pipe").unwrap().text("to_node"),
            Some("new-tip")
        );
        for id in ["hanger", "choice", "tip-action", "tip", "root"] {
            assert_eq!(editor.model().get(id), before.get(id));
        }
        reject(&mut editor, actor, &call("delete_node", "tip"));
    }
}

#[test]
fn removing_a_corner_cannot_discard_a_support_or_the_load_on_a_trimmed_leg() {
    let list = catalogue();
    for (kind, link, id) in [
        ("support", "node", "C"),
        ("point_load", "element", "first"),
        ("wind_span", "element", "next"),
    ] {
        let mut raw = draw(false, false, false);
        let by = raw["project"]["source"].clone();
        raw["records"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":"attachment","kind":kind,"source":by,
            "fields":{(link):{"entered":{"value":id,"source":by}}}}));
        let original = Model::open(&raw.to_string()).unwrap();
        for actor in AUTHORS {
            let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
            assert!(reject(&mut editor, actor, &corner()).contains("attachment"));
            let earlier = json!({"id":"label","operation":"rename_node","arguments":{"target":"B","values":{"name":"End"}}});
            reject(&mut editor, actor, &json!([earlier, corner()]));
        }
    }
    let mut wrong = draw(false, false, false);
    row(&mut wrong, "next")["fields"]["section"]["entered"]["value"] = json!("missing");
    assert!(Model::open(&wrong.to_string()).is_err());
}

fn attach(data: &mut Value, kind: &str, id: &str, values: Value) {
    let source = data["project"]["source"].clone();
    let fields: Value = values
        .as_object()
        .unwrap()
        .iter()
        .map(|(key, value)| {
            (
                key.clone(),
                json!({"entered":{"source":source,"value":value}}),
            )
        })
        .collect();
    data["records"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":id,"kind":kind,"source":source,"fields":fields}));
}

#[test]
fn reconnect_checks_the_departing_end_existing_nodes_and_local_direction_before_writing() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut raw = draw(false, false, false);
        attach(
            &mut raw,
            "node",
            "upright",
            json!({"x":q(0.,"m"),"y":q(0.,"m"),"z":q(3000.,"mm")}),
        );
        let original = Model::open(&raw.to_string()).unwrap();
        let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
        let bad_axis = move_end("first", "to", "C", "upright");
        let initial = move_end("first", "to", "C", "other");
        for request in [
            bad_axis.clone(),
            move_end("first", "to", "C", "A"),
            move_end("first", "to", "B", "other"),
            move_end("first", "to", "C", "C"),
            move_end("first", "to", "C", "unknown"),
            move_end("first", "to", "C", "section"),
            move_end("first", "from", "A", ""),
            move_end("first", "from", " A", "other"),
            move_end("first", "to", "C", " B"),
            move_end("first", "bad", "C", "other"),
            move_end("A", "to", "C", "other"),
            move_end("unknown", "to", "C", "other"),
        ] {
            reject(&mut editor, actor, &request);
        }
        for axis in [
            json!([1, 2]),
            json!([0, 0, 0]),
            json!([1, 0, 0]),
            Value::Null,
        ] {
            let mut bad = initial.clone();
            bad["arguments"]["connection"]["local_y"] = axis;
            reject(&mut editor, actor, &bad);
        }
        let mut valid = bad_axis;
        valid["arguments"]["connection"]["local_y"] = json!([0., 1., 0.]);
        let actual = apply(&mut editor, actor, &valid);
        assert_eq!(actual[0].records.len(), 1);
        let first = editor.model().get("first").unwrap();
        assert_eq!(first.text("to_node"), Some("upright"));
        assert_eq!(first.quantity("local_y_y").unwrap().value, 1.);
        assert_eq!(first.quantity("local_y_z").unwrap().value, 0.);
        assert_eq!(first.kept, original.get("first").unwrap().kept);
        for key in ["A", "C", "next", "L", "upright"] {
            assert_eq!(editor.model().get(key), original.get(key));
        }
        assert_eq!(
            restore(editor.model(), &actual[0]).stored(),
            original.stored()
        );
    }
}

#[test]
fn reconnect_respects_spans_terminals_pressure_and_station_references() {
    let list = catalogue();
    let movement = move_end("first", "to", "C", "other");
    for (kind, fields, blocked) in [
        ("expansion_joint", json!({"replaces_span":"first"}), true),
        ("pressure_region", json!({"members":["first","next"]}), true),
        ("end", json!({"element":"first","node":"C"}), true),
        ("end", json!({"element":"first","node":"A"}), false),
        ("end", json!({"element":"next","node":"C"}), false),
        ("pressure_region", json!({"members":["next"]}), false),
        (
            "point_load",
            json!({"element":"first","distance":q(3.,"m"),"axes":"model","force_y":q(5.,"N")}),
            true,
        ),
        (
            "point_load",
            json!({"element":"first","distance":q(2000.,"mm"),"axes":"model","force_y":q(5.,"N")}),
            false,
        ),
        (
            "wind_span",
            json!({"element":"first","start_fraction":q(0.1,"1"),"end_fraction":q(0.8,"1")}),
            false,
        ),
    ] {
        let mut raw = draw(false, false, false);
        attach(&mut raw, kind, "attached", fields);
        let base = Model::open(&raw.to_string()).unwrap();
        for actor in AUTHORS {
            let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
            if blocked {
                let reason = reject(&mut editor, actor, &movement);
                assert!(reason.contains("attached"), "{kind}: {reason}");
                let earlier = json!({"id":"first-step","operation":"rename_node","arguments":{"target":"other","values":{"name":"New"}}});
                reject(&mut editor, actor, &json!([earlier, movement]));
            } else {
                let step = apply(&mut editor, actor, &movement);
                assert_eq!(editor.model().get("attached"), base.get("attached"));
                assert_eq!(restore(editor.model(), &step[0]).stored(), base.stored());
            }
        }
    }
}

#[test]
fn invalid_turn_inputs_leave_the_corner_and_both_legs_untouched() {
    let list = catalogue();
    let base = Model::open(&draw(false, false, false).to_string()).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, base.clone(), ()).unwrap();
        for (name, value) in [
            ("incoming", json!(" next")),
            ("incoming", json!("unknown")),
            ("incoming", json!("L")),
            ("outgoing", json!("unknown")),
            ("outgoing", json!("first")),
            ("node", json!("absent")),
            ("node", json!("other")),
            ("tangent_out", json!("A")),
            ("tangent_in", json!("T2")),
            ("tangent_in", json!("attribute-first")),
            ("tangent_in", json!("sweep")),
            ("tangent_out", json!("")),
            ("mode", json!("convert")),
            ("mode", json!("unrecognized")),
            ("radius", q(0., "mm")),
            ("radius", q(1e-19, "m")),
            ("radius", q(-1., "in")),
            ("radius", q(5., "m")),
            ("radius", q(5e-324, "mm")),
            ("radius", q(500., "kg")),
            ("geometry_source", json!(" ")),
            ("modifier_source", json!("")),
            ("flexibility_in_plane", q(0., "1")),
            ("flexibility_out_of_plane", q(1., "m")),
            ("origin", json!("entered")),
            ("kept", json!([])),
            ("angle", q(1., "rad")),
        ] {
            let mut bad = corner();
            bad["arguments"]["corner"][name] = value;
            let reason = reject(&mut editor, actor, &bad);
            if name.starts_with("flexibility_") {
                assert_eq!(
                    reason,
                    "Both flexibility factors must be positive and dimensionless"
                );
            }
            if name == "radius" && bad["arguments"]["corner"][name]["value"] == 0.0 {
                assert_eq!(reason, "Supply a positive bend radius");
            }
        }
        let mut duplicate = corner();
        duplicate["arguments"]["target"] = json!("A");
        reject(&mut editor, actor, &duplicate);
        for (key, value, detail) in [
            ("tangent_in", "C", "distinct unpadded corner identities"),
            ("tangent_out", " T2", "distinct unpadded corner identities"),
            ("geometry_source", " ", "geometry and modifier sources"),
            ("modifier_source", "", "geometry and modifier sources"),
        ] {
            let mut bad = corner();
            bad["arguments"]["corner"][key] = json!(value);
            let reason = reject(&mut editor, actor, &bad);
            assert!(reason.contains(detail), "{reason}");
        }
        let later = call("delete_node", "T1");
        reject(&mut editor, actor, &json!([corner(), later]));
    }
}

#[test]
fn a_corner_refuses_incompatible_inputs_short_legs_and_malformed_existing_markers() {
    let list = catalogue();
    for (key, bad) in [
        ("section", "different"),
        ("material", "different"),
        ("direction", "parallel"),
        ("angle", "straight"),
        ("angle", "reverse"),
        ("angle", "tiny"),
        ("angle", "zero"),
        ("angle", "short-second"),
        ("angle", "missing-far"),
        ("angle", "missing-position"),
        ("angle", "missing-corner"),
        ("angle", "disconnected"),
        ("marker", "wrong-end"),
        ("marker", "both-ends"),
        ("marker", "wrong-angle"),
    ] {
        let mut raw = draw(false, false, key == "marker");
        if key == "material" || key == "section" {
            let mut other = row(&mut raw, key).clone();
            other["id"] = json!(bad);
            raw["records"].as_array_mut().unwrap().push(other);
            row(&mut raw, "first")["fields"][key]["entered"]["value"] = json!(bad);
        }
        match bad {
            "parallel" => {
                row(&mut raw, "first")["fields"]["local_y_x"]["entered"]["value"] = q(1., "1");
                row(&mut raw, "first")["fields"]["local_y_z"]["entered"]["value"] = q(0., "1");
            }
            "straight" | "reverse" | "tiny" | "zero" => {
                row(&mut raw, "B")["fields"]["x"]["entered"]["value"] = q(
                    match bad {
                        "reverse" => 3.,
                        "zero" => 5.,
                        _ => 8.,
                    },
                    "m",
                );
                row(&mut raw, "B")["fields"]["y"]["entered"]["value"] =
                    q(if bad == "tiny" { 0.0001 } else { 0. }, "m");
            }
            "short-second" => row(&mut raw, "B")["fields"]["y"]["entered"]["value"] = q(0.5, "m"),
            "missing-far" => {
                row(&mut raw, "first")["fields"]
                    .as_object_mut()
                    .unwrap()
                    .remove("from_node");
            }
            "missing-position" => {
                row(&mut raw, "B")["fields"]
                    .as_object_mut()
                    .unwrap()
                    .remove("y");
            }
            "missing-corner" => {
                row(&mut raw, "C")["fields"]
                    .as_object_mut()
                    .unwrap()
                    .remove("z");
            }
            "disconnected" => {
                row(&mut raw, "next")["fields"]["from_node"]["entered"]["value"] = json!("other")
            }
            "wrong-end" => {
                row(&mut raw, "sweep")["fields"]["from_node"]["entered"]["value"] = json!("other")
            }
            "both-ends" => {
                let value = row(&mut raw, "first")["fields"]["from_node"].clone();
                row(&mut raw, "sweep")["fields"]["to_node"] = value;
            }
            "wrong-angle" => {
                row(&mut raw, "sweep")["fields"]["angle"]["entered"]["value"] = q(88., "deg")
            }
            _ => {}
        }
        let model = Model::open(&raw.to_string()).unwrap();
        for actor in AUTHORS {
            let mut editor = Editor::new(&list, model.clone(), ()).unwrap();
            let mut step = corner();
            if key == "marker" {
                step["arguments"]["corner"]["mode"] = json!("convert");
            }
            reject(&mut editor, actor, &step);
        }
    }
}

#[test]
fn implicit_membership_and_line_order_survive_corner_insertion() {
    let list = catalogue();
    for actor in AUTHORS {
        for (listed, linked, marker) in [
            (true, false, false),
            (true, false, true),
            (false, true, false),
            (false, false, false),
        ] {
            let mut data = draw(false, false, marker);
            if !linked {
                for leg in ["first", "next"] {
                    row(&mut data, leg)["fields"]
                        .as_object_mut()
                        .unwrap()
                        .remove("line");
                }
            }
            if !listed {
                row(&mut data, "L")["fields"]
                    .as_object_mut()
                    .unwrap()
                    .remove("elements");
            } else {
                row(&mut data, "L")["fields"]["elements"]["entered"]["value"] = if marker {
                    json!(["next", "sweep", "first"])
                } else {
                    json!(["next", "first"])
                };
            }
            let model = Model::open(&data.to_string()).unwrap();
            let mut editor = Editor::new(&list, model.clone(), ()).unwrap();
            let mut command = corner();
            if marker {
                command["arguments"]["corner"]["mode"] = json!("convert");
            }
            let changes = apply(&mut editor, actor, &command);
            let bend = editor.model().get("sweep").unwrap();
            assert_eq!(bend.text("line"), (listed || linked).then_some("L"));
            let line = editor.model().get("L").unwrap();
            if listed {
                assert_eq!(line.list("elements").unwrap(), ["next", "sweep", "first"]);
            } else {
                assert!(line.entered("elements").is_none());
            }
            if marker {
                assert_eq!(model.get("L"), Some(line));
            }
            assert_eq!(
                restore(editor.model(), &changes[0]).stored(),
                model.stored()
            );
        }
        let mut separate = draw(false, false, false);
        row(&mut separate, "next")["fields"]
            .as_object_mut()
            .unwrap()
            .remove("line");
        row(&mut separate, "L")["fields"]["elements"]["entered"]["value"] = json!(["first"]);
        let mut distant = draw(false, false, false);
        attach(
            &mut distant,
            "pipe",
            "third",
            json!({"from_node":"other","to_node":"B"}),
        );
        row(&mut distant, "L")["fields"]["elements"]["entered"]["value"] =
            json!(["first", "third", "next"]);
        for input in [distant, separate] {
            let mut editor =
                Editor::new(&list, Model::open(&input.to_string()).unwrap(), ()).unwrap();
            reject(&mut editor, actor, &corner());
        }
    }
}

#[test]
fn a_corner_refuses_to_guess_a_new_pressure_or_a_length_for_an_attachment() {
    let list = catalogue();
    for actor in AUTHORS {
        for (kind, values) in [
            ("expansion_joint", json!({"replaces_span":"next"})),
            ("pressure_region", json!({"members":["first"]})),
            ("temperature_load", json!({"elements":["next"]})),
            ("intensification", json!({"element":"next","place":"start"})),
        ] {
            let mut data = draw(false, false, false);
            attach(&mut data, kind, "depends", values);
            let mut editor =
                Editor::new(&list, Model::open(&data.to_string()).unwrap(), ()).unwrap();
            let failure = reject(&mut editor, actor, &corner());
            assert!(failure.contains("depends"), "{failure}");
        }
    }
}

#[test]
fn a_sixty_degree_turn_and_a_translated_three_dimensional_turn_match_the_geometric_offsets() {
    let list = catalogue();
    for actor in AUTHORS {
        for elev in [false, true] {
            let mut data = draw(false, false, false);
            let (s, c, t) = (3.0_f64.sqrt() / 2., 0.5, 0.5 / 3.0_f64.sqrt());
            row(&mut data, "A")["fields"]["z"]["entered"]["value"] = q(7., "m");
            row(&mut data, "C")["fields"]["z"]["entered"]["value"] = q(7., "m");
            row(&mut data, "B")["fields"]["x"]["entered"]["value"] = q(5. + 6. * c, "m");
            row(&mut data, "B")["fields"]["y"]["entered"]["value"] =
                q(if elev { 0. } else { 6. * s }, "m");
            row(&mut data, "B")["fields"]["z"]["entered"]["value"] =
                q(if elev { 7. + 6. * s } else { 7. }, "m");
            let original = Model::open(&data.to_string()).unwrap();
            let mut editor = Editor::new(&list, original.clone(), ()).unwrap();
            let receipt = apply(&mut editor, actor, &corner());
            let turn = editor.model().get("sweep").unwrap();
            assert!(
                (turn.quantity("angle").unwrap().value - std::f64::consts::FRAC_PI_3).abs() < 1e-12
            );
            for (node, point) in [
                ("T1", [5. - t, 0., 7.]),
                (
                    "T2",
                    [
                        5. + t * c,
                        if elev { 0. } else { t * s },
                        if elev { 7. + t * s } else { 7. },
                    ],
                ),
            ] {
                let row = editor.model().get(node).unwrap();
                for (key, value) in ["x", "y", "z"].into_iter().zip(point) {
                    let actual = row.quantity(key).unwrap();
                    let scale = match actual.unit.as_str() {
                        "mm" => 0.001,
                        "m" => 1.,
                        _ => panic!("unexpected tangent coordinate unit"),
                    };
                    assert!((actual.value * scale - value).abs() < 1e-12);
                }
            }
            assert_eq!(
                restore(editor.model(), &receipt[0]).stored(),
                original.stored()
            );
        }
    }
}

#[test]
fn corner_checks_the_outgoing_axis_and_retained_marker_before_replacing_a_joint() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut wrong = draw(false, false, false);
        row(&mut wrong, "next")["fields"]["local_y_y"]["entered"]["value"] = q(1., "1");
        row(&mut wrong, "next")["fields"]["local_y_z"]["entered"]["value"] = q(0., "1");
        let mut editor = Editor::new(&list, Model::open(&wrong.to_string()).unwrap(), ()).unwrap();
        assert!(reject(&mut editor, actor, &corner()).contains("next"));
        let mut convert = corner();
        convert["arguments"]["corner"]["mode"] = json!("convert");
        for field in ["offset_x", "angle"] {
            let mut raw = draw(false, false, true);
            let by = raw["project"]["source"].clone();
            row(&mut raw, "sweep")["fields"][field] = json!({"entered":{"source":by,"value":if field=="angle"{q(0.,"rad")}else{q(1.,"m")}}});
            let mut editor =
                Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
            reject(&mut editor, actor, &convert);
        }
        for (before, to) in [(" C", "other"), ("C", " other")] {
            let message = reject(&mut editor, actor, &move_end("first", "to", before, to));
            assert!(message.contains("original and destination"), "{message}");
        }
    }
}

#[test]
fn a_new_bends_agreed_properties_belong_to_the_insertion_and_appear_in_the_receipt() {
    let list = catalogue();
    let mut raw = draw(false, false, false);
    let imported = json!({"author":"person","pending":false,"origin":{"kind":"imported","file":"layout.pcf","record":"leg"}});
    for leg in ["first", "next"] {
        let fields = &mut row(&mut raw, leg)["fields"];
        fields["insulation_thickness"] =
            json!({"entered":{"source":imported,"value":q(12.5,"mm")}});
        for key in ["section", "material"] {
            fields[key]["entered"]["source"] = imported.clone();
        }
    }
    let before = Model::open(&raw.to_string()).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        let steps = apply(&mut editor, actor, &corner());
        let arc = editor.model().get("sweep").unwrap();
        for key in ["material", "section", "insulation_thickness"] {
            let v = arc.fields[key].entered.as_ref().unwrap();
            assert_eq!(v.source, arc.source);
            assert_eq!(v.source.pending, actor == Author::Assistant);
            assert_eq!(v.source.author, actor);
            assert_eq!(steps[0].entries.get(key), Some(v));
            for leg in ["first", "next"] {
                let original = &before.get(leg).unwrap().fields[key];
                assert_eq!(&editor.model().get(leg).unwrap().fields[key], original);
                assert_eq!(Some(&v.value), before.get(leg).unwrap().entered(key));
            }
        }
        assert_eq!(restore(editor.model(), &steps[0]).stored(), before.stored());
    }
}

#[test]
fn conversion_keeps_a_markers_own_source_and_cannot_silently_change_its_properties() {
    let list = catalogue();
    let mut operation = corner();
    operation["arguments"]["corner"]["mode"] = json!("convert");
    for actor in AUTHORS {
        let mut raw = draw(false, false, true);
        let prior = row(&mut raw, "sweep")["source"].clone();
        let fields = &mut row(&mut raw, "sweep")["fields"];
        fields["material"] = json!({"entered":{"value":"material","source":prior}});
        fields["insulation_density"] = json!({"entered":{"value":q(120.,"kg/m^3"),"source":prior}});
        let before = Model::open(&raw.to_string()).unwrap();
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        let step = apply(&mut editor, actor, &operation);
        let bend = editor.model().get("sweep").unwrap();
        for key in ["material", "insulation_density"] {
            assert_eq!(bend.fields[key], before.get("sweep").unwrap().fields[key]);
        }
        assert_eq!(
            bend.fields["section"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .author,
            actor
        );
        assert_eq!(restore(editor.model(), &step[0]).stored(), before.stored());
        attach(&mut raw, "material", "alt", json!({}));
        row(&mut raw, "sweep")["fields"]["material"]["entered"]["value"] = json!("alt");
        let mut editor = Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
        assert!(reject(&mut editor, actor, &operation).contains("material"));
        let rename = json!({"id":"rename","operation":"rename_node","arguments":{"target":"other","values":{"name":"Outlet"}}});
        reject(&mut editor, actor, &json!([rename, operation]));
    }
}

#[test]
fn reconnecting_an_outside_pipe_requires_an_explicit_terminal_at_the_region_node() {
    let list = catalogue();
    for actor in AUTHORS {
        for (joint, reversed) in [(false, false), (true, false), (true, true)] {
            let mut raw = draw(reversed, false, false);
            attach(
                &mut raw,
                "pipe",
                "outside",
                json!({"from_node":"A","to_node":"other"}),
            );
            let members = if joint {
                attach(
                    &mut raw,
                    "expansion_joint",
                    "j",
                    json!({"replaces_span":"first"}),
                );
                json!(["j"])
            } else {
                json!(["first", "next"])
            };
            attach(
                &mut raw,
                "end",
                "terminal",
                json!({"node":"A","element":"first"}),
            );
            attach(
                &mut raw,
                "pressure_region",
                "region",
                json!({"members":members,"terminals":["terminal"]}),
            );
            let command = move_end("outside", "to", "other", "C");
            let mut editor =
                Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
            let message = reject(&mut editor, actor, &command);
            assert!(
                message.contains("region") && message.contains("C"),
                "{message}"
            );
            row(&mut raw, "terminal")["fields"]["node"]["entered"]["value"] = json!("C");
            let before = Model::open(&raw.to_string()).unwrap();
            let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
            let changes = apply(&mut editor, actor, &command);
            assert_eq!(
                editor.model().get("outside").unwrap().text("to_node"),
                Some("C")
            );
            assert_eq!(editor.model().get("region"), before.get("region"));
            assert_eq!(
                restore(editor.model(), &changes[0]).stored(),
                before.stored()
            );
        }
    }
}

#[test]
fn completing_a_marker_invalidates_only_a_weight_whose_inputs_change() {
    let list = catalogue();
    let mut command = corner();
    command["arguments"]["corner"]["mode"] = json!("convert");
    for actor in AUTHORS {
        for omitted in ["section", "material", "neither"] {
            let mut raw = draw(false, false, true);
            let by = row(&mut raw, "sweep")["source"].clone();
            let field = |value: Value| json!({"entered":{"value":value,"source":by}});
            let fields = &mut row(&mut raw, "sweep")["fields"];
            for key in ["section", "material"] {
                if key != omitted {
                    fields[key] = field(json!(key));
                }
            }
            fields["section_weight"] = field(q(12.34, "N/m"));
            fields["bare_basis"] = field(json!("from_section"));
            fields["conversion_basis"] = field(json!("force_per_length"));
            fields["conversion_gravity"] = field(q(9.81, "m/s^2"));
            let before = Model::open(&raw.to_string()).unwrap();
            let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
            let changes = apply(&mut editor, actor, &command);
            let arc = editor.model().get("sweep").unwrap();
            for key in ["section_weight", "conversion_basis"] {
                assert_eq!(
                    arc.entered(key).is_some(),
                    omitted == "neither",
                    "{omitted} {key}"
                );
            }
            for key in ["bare_basis", "conversion_gravity"] {
                assert_eq!(arc.fields[key], before.get("sweep").unwrap().fields[key]);
            }
            for key in ["material", "section"] {
                assert_eq!(changes[0].entries.contains_key(key), key == omitted);
            }
            assert_eq!(
                restore(editor.model(), &changes[0]).stored(),
                before.stored()
            );
        }
    }
}

#[test]
fn terminals_may_be_linked_from_either_side_and_located_by_node_or_position() {
    let list = catalogue();
    for actor in AUTHORS {
        for named in [true, false] {
            for forward in [false, true] {
                for moving in [true, false] {
                    let mut raw = draw(false, false, false);
                    let at = if moving { "C" } else { "A" };
                    let mut end = if named {
                        json!({"node":at})
                    } else {
                        json!({"x":q(if moving{5.}else{0.},"m"),"y":q(0.,"ft"),"z":q(0.,"mm")})
                    };
                    if forward {
                        let by = raw["project"]["source"].clone();
                        row(&mut raw, "first")["fields"]["ends"] =
                            json!({"entered":{"source":by,"value":["nozzle"]}});
                    } else {
                        end["element"] = json!("first");
                    }
                    attach(&mut raw, "end", "nozzle", end);
                    let before = Model::open(&raw.to_string()).unwrap();
                    let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
                    let step = move_end("first", "to", "C", "other");
                    if moving {
                        assert!(reject(&mut editor, actor, &step).contains("nozzle"));
                        reject(&mut editor, actor, &corner());
                        let earlier = json!({"id":"rename","operation":"rename_node","arguments":{"target":"other","values":{"name":"test"}}});
                        reject(&mut editor, actor, &json!([earlier, step]));
                    } else {
                        let receipt = apply(&mut editor, actor, &step);
                        assert_eq!(editor.model().get("nozzle"), before.get("nozzle"));
                        assert_eq!(
                            restore(editor.model(), &receipt[0]).stored(),
                            before.stored()
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn marker_ownership_and_physically_equal_thicknesses_survive_conversion() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut raw = draw(false, false, true);
        let by = raw["project"]["source"].clone();
        let field = |v: Value| json!({"entered":{"source":by,"value":v}});
        for (id, t) in [
            ("first", q(50., "mm")),
            ("next", q(0.05, "m")),
            ("sweep", q(0.05, "m")),
        ] {
            row(&mut raw, id)["fields"]["insulation_thickness"] = field(t);
        }
        let mut step = corner();
        step["arguments"]["corner"]["mode"] = json!("convert");
        let before = Model::open(&raw.to_string()).unwrap();
        let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
        apply(&mut editor, actor, &step);
        assert_eq!(
            editor.model().get("sweep").unwrap().fields["insulation_thickness"],
            before.get("sweep").unwrap().fields["insulation_thickness"]
        );
        attach(&mut raw, "line", "other-line", json!({}));
        row(&mut raw, "sweep")["fields"]["line"] = field(json!("other-line"));
        let mut editor = Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
        assert!(reject(&mut editor, actor, &step).contains("line"));
        for leg in ["first", "next"] {
            row(&mut raw, leg)["fields"]
                .as_object_mut()
                .unwrap()
                .remove("line");
        }
        row(&mut raw, "L")["fields"]["elements"] = field(json!([]));
        row(&mut raw, "other-line")["fields"]["elements"] = field(json!(["sweep"]));
        let mut editor = Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
        assert!(reject(&mut editor, actor, &step).contains("line"));
    }
}

#[test]
fn near_reversals_use_the_available_leg_length_without_losing_the_radius() {
    let list = catalogue();
    for actor in AUTHORS {
        for delta in [0.0005_f64, 0.0001] {
            let mut raw = draw(false, false, false);
            row(&mut raw, "A")["fields"]["x"]["entered"]["value"] = q(-50000., "m");
            row(&mut raw, "C")["fields"]["x"]["entered"]["value"] = q(0., "m");
            row(&mut raw, "B")["fields"]["x"]["entered"]["value"] = q(-50000. * delta.cos(), "m");
            row(&mut raw, "B")["fields"]["y"]["entered"]["value"] = q(50000. * delta.sin(), "m");
            let mut step = corner();
            step["arguments"]["corner"]["radius"] = q(1., "m");
            let mut editor =
                Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
            apply(&mut editor, actor, &step);
            let tangent = editor.model().get("T1").unwrap();
            let distance = 1. / (0.5 * delta).tan();
            assert!((tangent.quantity("x").unwrap().value + distance).abs() < 2e-14 * distance);
            let sweep = editor
                .model()
                .get("sweep")
                .unwrap()
                .quantity("angle")
                .unwrap();
            assert!((sweep.value - (std::f64::consts::PI - delta)).abs() < 1e-14);
        }
    }
}

#[test]
fn a_trim_rechecks_each_terminal_and_the_same_quantity_from_all_three_records() {
    let list = catalogue();
    for actor in AUTHORS {
        for (leg, at) in [("first", "A"), ("next", "B")] {
            let mut raw = draw(false, false, false);
            attach(&mut raw, "end", "socket", json!({"element":leg,"node":at}));
            let mut editor =
                Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
            apply(&mut editor, actor, &corner());
            assert_eq!(editor.model().get("socket").unwrap().text("node"), Some(at));
            row(&mut raw, "socket")["fields"]["node"]["entered"]["value"] = json!("C");
            let mut editor =
                Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
            assert!(reject(&mut editor, actor, &corner()).contains("socket"));
        }
        for bad in ["first", "next", "sweep"] {
            let mut raw = draw(false, false, true);
            let by = raw["project"]["source"].clone();
            for leg in ["first", "next", "sweep"] {
                let value = if leg == bad {
                    q(1e308, "lb/in^3")
                } else {
                    q(12., "kg/m^3")
                };
                row(&mut raw, leg)["fields"]["coating_density"] =
                    json!({"entered":{"source":by,"value":value}});
            }
            let mut step = corner();
            step["arguments"]["corner"]["mode"] = json!("convert");
            let mut editor =
                Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
            let message = reject(&mut editor, actor, &step);
            assert!(
                message.contains(&format!("{bad}.coating_density")),
                "{message}"
            );
        }
        let mut raw = draw(false, false, false);
        attach(&mut raw, "end", "unknown", json!({"element":"first"}));
        let step = move_end("first", "to", "C", "other");
        let mut editor = Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
        assert!(reject(&mut editor, actor, &step).contains("unknown.x"));
        let by = raw["project"]["source"].clone();
        for key in ["x", "y", "z"] {
            row(&mut raw, "unknown")["fields"][key] =
                json!({"entered":{"source":by,"value":q(0.,"m")}});
        }
        row(&mut raw, "C")["fields"]
            .as_object_mut()
            .unwrap()
            .remove("z");
        let mut editor = Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
        assert!(reject(&mut editor, actor, &step).contains("C.z"));
    }
}

#[test]
fn converting_terminal_positions_does_not_detach_a_nozzle_or_hide_a_declared_region_end() {
    let list = catalogue();
    for actor in AUTHORS {
        for (x, unit, at, other_unit) in [
            (3., "ft", 0.9144, "m"),
            (914.4, "mm", 3., "ft"),
            (36., "in", 914.4, "mm"),
            (1., "ft", 12., "in"),
            (3., "in", 76.2, "mm"),
            (6., "in", 152.4, "mm"),
            (22., "ft", 6.7056, "m"),
        ] {
            let mut raw = draw(false, false, false);
            for id in ["C", "B"] {
                row(&mut raw, id)["fields"]["x"]["entered"]["value"] = q(x, unit);
            }
            attach(
                &mut raw,
                "end",
                "pos-C",
                json!({"element":"first","x":q(at,other_unit),"y":q(0.,"m"),"z":q(-0.,"in")}),
            );
            let before = Model::open(&raw.to_string()).unwrap();
            let mut editor = Editor::new(&list, before.clone(), ()).unwrap();
            for step in [move_end("first", "to", "C", "other"), corner()] {
                assert!(reject(&mut editor, actor, &step).contains("pos-C"));
            }
            attach(
                &mut raw,
                "pipe",
                "outside",
                json!({"from_node":"A","to_node":"other"}),
            );
            attach(
                &mut raw,
                "pressure_region",
                "region",
                json!({"members":["first"],"terminals":["pos-C"]}),
            );
            let command = move_end("outside", "to", "other", "C");
            let model = Model::open(&raw.to_string()).unwrap();
            let mut editor = Editor::new(&list, model.clone(), ()).unwrap();
            let receipt = apply(&mut editor, actor, &command);
            assert_eq!(editor.model().get("pos-C"), model.get("pos-C"));
            assert_eq!(
                restore(editor.model(), &receipt[0]).stored(),
                model.stored()
            );
            row(&mut raw, "pos-C")["fields"]["x"]["entered"]["value"] = q(at + 1e-9, other_unit);
            let mut editor =
                Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
            assert!(reject(&mut editor, actor, &command).contains("region"));
            row(&mut raw, "pos-C")["fields"]
                .as_object_mut()
                .unwrap()
                .remove("x");
            let mut editor =
                Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
            assert!(reject(&mut editor, actor, &command).contains("pos-C.x"));
        }
    }
}

#[test]
fn cross_unit_thickness_roundoff_does_not_hide_a_real_same_unit_difference() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut raw = draw(false, false, false);
        let by = raw["project"]["source"].clone();
        let thickness = |v, u| json!({"entered":{"source":by,"value":q(v,u)}});
        row(&mut raw, "first")["fields"]["insulation_thickness"] = thickness(3., "ft");
        row(&mut raw, "next")["fields"]["insulation_thickness"] = thickness(0.9144, "m");
        let mut editor = Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
        apply(&mut editor, actor, &corner());
        assert_eq!(
            editor
                .model()
                .get("sweep")
                .unwrap()
                .quantity("insulation_thickness")
                .unwrap()
                .unit,
            "ft"
        );
        row(&mut raw, "next")["fields"]["insulation_thickness"] =
            thickness(f64::from_bits(3.0_f64.to_bits() + 1), "ft");
        let mut editor = Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
        assert!(reject(&mut editor, actor, &corner()).contains("insulation_thickness"));
    }
}

#[test]
fn converting_a_marker_cannot_leave_its_own_terminal_at_the_old_corner() {
    let list = catalogue();
    for actor in AUTHORS {
        for named in [true, false] {
            let mut raw = draw(false, false, true);
            let mut socket = json!({"x":q(5.,"m"),"y":q(0.,"mm"),"z":q(0.,"ft")});
            if named {
                socket["element"] = json!("sweep");
            } else {
                let by = raw["project"]["source"].clone();
                row(&mut raw, "sweep")["fields"]["ends"] =
                    json!({"entered":{"value":["port"],"source":by}});
            }
            attach(&mut raw, "end", "port", socket);
            let before = Model::open(&raw.to_string()).unwrap();
            let mut editor = Editor::new(&list, before, ()).unwrap();
            let mut intent = corner();
            intent["arguments"]["corner"]["mode"] = json!("convert");
            assert!(reject(&mut editor, actor, &intent).contains("port"));
        }
    }
}

#[test]
fn an_outside_pipe_cannot_branch_into_an_extra_connection_on_a_region_member() {
    let list = catalogue();
    for actor in AUTHORS {
        for (kind, key) in [
            ("tee", "branch_node"),
            ("branch", "run_node"),
            ("olet", "branch_node"),
        ] {
            let mut raw = draw(false, false, false);
            attach(
                &mut raw,
                "pipe",
                "outside",
                json!({"from_node":"A","to_node":"other"}),
            );
            attach(
                &mut raw,
                kind,
                "three",
                json!({"from_node":"A","to_node":"B",key:"C"}),
            );
            attach(
                &mut raw,
                "pressure_region",
                "boundary",
                json!({"members":["three"]}),
            );
            let mut editor =
                Editor::new(&list, Model::open(&raw.to_string()).unwrap(), ()).unwrap();
            let msg = reject(&mut editor, actor, &move_end("outside", "to", "other", "C"));
            assert!(msg.contains("boundary"));
        }
    }
}

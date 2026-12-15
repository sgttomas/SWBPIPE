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
                    assert!(
                        (arc.quantity("angle").unwrap().value - std::f64::consts::FRAC_PI_2).abs()
                            < 1e-12
                    );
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

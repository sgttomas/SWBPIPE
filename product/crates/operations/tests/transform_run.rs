//! Follow actual attachments of a connected run and compare vectors with independent statics.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
#[path = "support/snapshots.rs"]
mod snapshots;
use beam::{get, list, q, row, set, text};
use open_pipe_stress_canonical_json::model::*;
use open_pipe_stress_operation_applier::editor::Editor;
use open_pipe_stress_product_physics::{solve_straight_model, PreviewSolverMode};
use requests::*;
use serde_json::{json, Value};
use snapshots::restore;
use std::collections::BTreeSet;

type Point = [f64; 3];

fn kept(id: &str) -> KeptAttribute {
    KeptAttribute {
        id: format!("source-{id}"),
        kind: AttributeKind::Numbered,
        file: "invented.pcf".into(),
        source_record: format!("part {id}"),
        key: "ATTRIBUTE3".into(),
        bytes: b"\tSERVICE \0\xff\r\n".to_vec(),
    }
}
fn vector(r: &mut Record, group: &str, values: Point, unit: &str) {
    for (axis, v) in ["x", "y", "z"].into_iter().zip(values) {
        let key = if group.is_empty() {
            axis.to_owned()
        } else {
            format!("{group}_{axis}")
        };
        q(r, &key, v, unit);
    }
}
fn node(id: &str, p: Point) -> Record {
    let mut n = row("node", id);
    q(&mut n, "x", 1000. * p[0], "mm");
    q(&mut n, "y", p[1], "m");
    q(&mut n, "z", p[2], "m");
    n
}
fn pipe(id: &str, start: &str, end: &str) -> Record {
    let mut p = row("pipe", id);
    text(&mut p, "from_node", start);
    text(&mut p, "to_node", end);
    text(&mut p, "line", "L");
    text(&mut p, "material", "material");
    text(&mut p, "section", "section");
    p.kept.push(kept(id));
    p
}
fn layout() -> Draft {
    let mut d = beam::properties();
    d.records.extend([
        node("A", [1., -2., 3.]),
        node("J", [11., -2., 3.]),
        node("B", [11., 0., 3.]),
        node("X", [12., 3., 5.]),
        pipe("run", "A", "J"),
        pipe("return", "J", "B"),
        pipe("outside", "J", "X"),
    ]);
    let mut line = row("line", "L");
    list(&mut line, "elements", &["run", "return", "outside"]);
    line.kept.push(kept("line"));
    let mut load = row("point_load", "pull");
    text(&mut load, "element", "run");
    text(&mut load, "axes", "model");
    q(&mut load, "distance", 7., "m");
    q(&mut load, "eccentricity_z", 250., "mm");
    q(&mut load, "force_x", 0., "kN");
    q(&mut load, "force_y", 1., "kN");
    vector(&mut load, "moment", [35., 60., -100.], "N*m");
    let mut support = row("support", "guide");
    text(&mut support, "node", "J");
    text(&mut support, "family", "guide");
    list(&mut support, "restraints", &["UY"]);
    vector(&mut support, "direction", [0., 1., 0.], "1");
    support.kept.push(kept("guide"));
    let mut case = row("case", "C");
    list(&mut case, "loads", &["pull"]);
    list(&mut case, "pressure_regions", &[]);
    d.records.extend([line, load, support, case]);
    d
}
fn turn() -> Value {
    json!({"kind":"rotate","origin":{"x":1,"y":-2,"z":3,"unit":"m"},"axis":{"x":0,"y":0,"z":2},
        "angle":{"value":90,"unit":"deg"}})
}
fn mirror() -> Value {
    json!({"kind":"mirror","origin":{"x":1000,"y":0,"z":0,"unit":"mm"},"normal":{"x":2,"y":0,"z":0}})
}
fn offset(x: f64, y: f64, z: f64, unit: &str) -> Value {
    json!({"kind":"translate","translation":{"x":x,"y":y,"z":z,"unit":unit}})
}
fn request(transform: Value) -> Value {
    json!({"id":"move","operation":"transform_pipe_run","arguments":{"target":"run","run":{
        "mode":"in_place","pipes":["run","return"],"transform":transform}}})
}
fn copy_run(transform: Value, prefix: &str) -> Value {
    let mut input = request(transform);
    input["id"] = json!(prefix);
    input["arguments"]["run"]["mode"] = json!("copy");
    for id in ["run", "return", "A", "J", "B"] {
        input["arguments"]["run"]["identities"][id] = json!(format!("{prefix}-{id}"));
    }
    input
}
fn changed(before: &Model, actor: Author, step: &Value) -> Model {
    let ops = catalogue();
    let mut edit = Editor::new(&ops, before.clone(), ()).unwrap();
    let changes = apply(&mut edit, actor, step);
    let mut state = edit.model().clone();
    for change in changes.iter().rev() {
        assert_eq!(change.operation, "transform_pipe_run");
        assert_eq!(
            change.records[0].before.as_ref().unwrap().record.id,
            change.target
        );
        let mut ids = BTreeSet::new();
        for difference in &change.records {
            let written = difference.after.as_ref().unwrap();
            assert!(ids.insert(written.record.id.clone()));
            assert_eq!(
                state.records().records[written.position.unwrap()],
                written.record
            );
            if let Some(original) = &difference.before {
                assert_eq!(written.record.kept, original.record.kept);
                assert_eq!(written.record.source, original.record.source);
            } else {
                assert!(written.record.kept.is_empty());
                assert_eq!(written.record.source.author, actor);
                assert_eq!(written.record.source.pending, actor == Author::Assistant);
            }
        }
        state = restore(&state, change);
    }
    assert_eq!(before.stored(), state.stored());
    edit.model().clone()
}
fn num(r: &Record, key: &str, unit: &str) -> f64 {
    let value = r
        .quantity(key)
        .unwrap_or_else(|| panic!("Missing {}.{key}", r.id));
    assert_eq!(value.unit, unit);
    value.value
}
fn coordinates(model: &Model, id: &str) -> Point {
    let n = model.get(id).unwrap();
    [
        num(n, "x", "mm") / 1000.,
        num(n, "y", "m"),
        num(n, "z", "m"),
    ]
}
fn close(a: f64, b: f64) {
    assert!(
        (a - b).abs() <= 2e-12 * b.abs().max(1.),
        "observed {a}, expected {b}"
    );
}
fn same(point: Point, want: Point) {
    for (a, b) in point.into_iter().zip(want) {
        close(a, b);
    }
}
fn components(r: &Record, prefix: &str, unit: &str) -> Point {
    ["x", "y", "z"].map(|k| {
        let key = if prefix.is_empty() {
            k.to_owned()
        } else {
            format!("{prefix}_{k}")
        };
        if r.entered(&key).is_none() {
            0.
        } else {
            num(r, &key, unit)
        }
    })
}
fn resultant(model: &Model, action: &str) -> (Point, Point, Point) {
    let load = model.get(action).unwrap();
    let member = model.get(load.text("element").unwrap()).unwrap();
    let a = coordinates(model, member.text("from_node").unwrap());
    let b = coordinates(model, member.text("to_node").unwrap());
    let span: Point = std::array::from_fn(|i| b[i] - a[i]);
    let length = (span[0] * span[0] + span[1] * span[1] + span[2] * span[2]).sqrt();
    let offset = components(load, "eccentricity", "mm");
    let r: Point =
        std::array::from_fn(|i| span[i] * num(load, "distance", "m") / length + offset[i] / 1000.);
    let f = components(load, "force", "kN").map(|x| x * 1000.);
    let m = components(load, "moment", "N*m");
    let moment = [
        m[0] + r[1] * f[2] - r[2] * f[1],
        m[1] + r[2] * f[0] - r[0] * f[2],
        m[2] + r[0] * f[1] - r[1] * f[0],
    ];
    (std::array::from_fn(|i| a[i] + r[i]), f, moment)
}

#[test]
fn rotate_about_an_offset_pivot_without_separating_the_unselected_branch() {
    let before = Model::from_records(layout()).unwrap();
    let (p, f, m) = resultant(&before, "pull");
    same(p, [8., -2., 3.25]);
    same(f, [0., 1000., 0.]);
    same(m, [-215., 60., 6900.]);
    for actor in AUTHORS {
        let after = changed(&before, actor, &request(turn()));
        assert_eq!(
            after.records().records.len(),
            before.records().records.len()
        );
        assert_eq!(after.get("A"), before.get("A"));
        assert_eq!(after.get("X"), before.get("X"));
        for id in ["run", "return", "outside", "C", "L"] {
            assert_eq!(after.get(id), before.get(id));
        }
        same(coordinates(&after, "J"), [1., 8., 3.]);
        same(coordinates(&after, "B"), [-1., 8., 3.]);
        assert_eq!(after.get("guide").unwrap().text("node"), Some("J"));
        assert_eq!(after.get("outside").unwrap().text("from_node"), Some("J"));
        let guide = after.get("guide").unwrap();
        same(components(guide, "direction", "1"), [-1., 0., 0.]);
        assert_eq!(guide.list("restraints").unwrap(), ["UX"]);
        let (point, force, moment) = resultant(&after, "pull");
        same(point, [1., 5., 3.25]);
        same(force, [-1000., 0., 0.]);
        same(moment, [-60., -215., 6900.]);
        for (id, key) in [
            ("J", "x"),
            ("B", "y"),
            ("guide", "direction_x"),
            ("guide", "restraints"),
            ("pull", "force_x"),
            ("pull", "moment_y"),
        ] {
            let entry = after.get(id).unwrap().fields[key].entered.as_ref().unwrap();
            assert_eq!(entry.source.author, actor);
            assert_eq!(entry.source.pending, actor == Author::Assistant);
        }
    }
}

#[test]
fn reflection_treats_forces_as_vectors_and_moments_as_axial_vectors() {
    let before = Model::from_records(layout()).unwrap();
    for actor in AUTHORS {
        let after = changed(&before, actor, &request(mirror()));
        assert_eq!(coordinates(&after, "J"), [-9., -2., 3.]);
        assert_eq!(coordinates(&after, "B"), [-9., 0., 3.]);
        assert_eq!(after.get("outside"), before.get("outside"));
        assert_eq!(after.get("guide"), before.get("guide"));
        let (point, force, moment) = resultant(&after, "pull");
        same(point, [-6., -2., 3.25]);
        same(force, [0., 1000., 0.]);
        same(moment, [-215., -60., -6900.]);
        let again = changed(&after, actor, &request(mirror()));
        assert_eq!(coordinates(&again, "J"), coordinates(&before, "J"));
        same(resultant(&again, "pull").2, [-215., 60., 6900.]);
    }
}

#[test]
fn a_translation_changes_only_the_selected_positions_in_their_original_units() {
    let before = Model::from_records(layout()).unwrap();
    for actor in AUTHORS {
        let after = changed(&before, actor, &request(offset(1., -2., 3., "in")));
        same(coordinates(&after, "J"), [11.0254, -2.0508, 3.0762]);
        same(coordinates(&after, "B"), [11.0254, -0.0508, 3.0762]);
        for id in ["outside", "pull", "X", "guide", "C"] {
            assert_eq!(after.get(id), before.get(id));
        }
        same(resultant(&after, "pull").2, [-215., 60., 6900.]);
        let direct = changed(&before, actor, &request(offset(125., 500., -1000., "mm")));
        assert_eq!(coordinates(&direct, "A"), [1.125, -1.5, 2.]);
        assert_eq!(coordinates(&direct, "J"), [11.125, -1.5, 2.]);
    }
}

#[test]
fn multiple_copies_relink_each_attachment_once_and_get_no_original_attributes() {
    let before = Model::from_records(layout()).unwrap();
    for actor in AUTHORS {
        let after = changed(
            &before,
            actor,
            &json!([copy_run(turn(), "r"), copy_run(mirror(), "m")]),
        );
        for r in &before.records().records {
            if r.kind != "line" && r.kind != "case" {
                assert_eq!(after.get(&r.id), Some(r));
            }
        }
        assert_eq!(
            after.get("L").unwrap().list("elements").unwrap(),
            ["run", "return", "outside", "r-run", "r-return", "m-run", "m-return"]
        );
        assert_eq!(
            after.get("C").unwrap().list("loads").unwrap(),
            ["pull", "r-run:pull", "m-run:pull"]
        );
        for prefix in ["r", "m"] {
            let item = |id: &str| after.get(&format!("{prefix}-{id}")).unwrap();
            assert_eq!(item("run").text("to_node"), Some(item("J").id.as_str()));
            assert_eq!(
                item("return").text("from_node"),
                Some(item("J").id.as_str())
            );
            assert_eq!(item("run:guide").text("node"), Some(item("J").id.as_str()));
            assert_eq!(
                item("run:pull").text("element"),
                Some(item("run").id.as_str())
            );
            assert!(item("run").kept.is_empty() && item("run:guide").kept.is_empty());
            assert_eq!(
                item("run").fields["section"]
                    .entered
                    .as_ref()
                    .unwrap()
                    .source
                    .author,
                actor
            );
        }
        same(resultant(&after, "r-run:pull").2, [-60., -215., 6900.]);
        same(resultant(&after, "m-run:pull").2, [-215., -60., -6900.]);
        assert_eq!(
            after.records().records.len(),
            before.records().records.len() + 14
        );
    }
}

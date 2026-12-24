//! Follow actual attachments of a connected run and compare vectors with independent statics.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
#[path = "support/snapshots.rs"]
mod snapshots;
use beam::{get, list, q, row, text};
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
        assert_eq!(request(Value::Null)["operation"], change.operation.as_str());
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

fn rotate_at_origin(angle: f64) -> Value {
    let mut op = turn();
    op["origin"] = json!({"x":0.,"y":0.,"z":0.,"unit":"m"});
    op["angle"]["value"] = json!(angle);
    op
}
fn single(pipe: &str, operation: Value) -> Value {
    let mut input = request(operation);
    input["arguments"]["target"] = json!(pipe);
    input["arguments"]["run"]["pipes"] = json!([pipe]);
    input
}
#[test]
fn rotating_and_mirroring_a_tip_force_changes_the_real_reaction_in_both_solvers() {
    let before = Model::from_records(beam::loaded(1000.)).unwrap();
    let mut flip = mirror();
    flip["origin"]["x"] = json!(0.);
    for actor in AUTHORS {
        for (movement, reaction, moment, tip) in [
            (
                rotate_at_origin(90.),
                [1000., 0., 400.],
                [800., 0., -2000.],
                [-0.49364720160324205, 0., -0.19745888064129685],
            ),
            (
                flip.clone(),
                [0., -1000., 400.],
                [0., 800., 2000.],
                [0., 0.49364720160324205, -0.19745888064129685],
            ),
        ] {
            let after = changed(&before, actor, &single("pipe", movement));
            assert_eq!(after.get("anchor"), before.get("anchor"));
            assert_eq!(after.get("tip-action").unwrap().text("node"), Some("tip"));
            for mode in [
                PreviewSolverMode::DenseScrutiny,
                PreviewSolverMode::SparseInteractive,
            ] {
                let solved =
                    serde_json::to_value(solve_straight_model(&after, mode).unwrap()).unwrap();
                assert_eq!(solved["status"]["mechanics"], "MECHANICS_SOLVED");
                let reading = |id: &str, unit: &str| {
                    let value = solved["results"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|r| r["id"] == id)
                        .unwrap();
                    assert_eq!(value["unit"], unit);
                    value["value"].as_f64().unwrap()
                };
                for (i, c) in ["x", "y", "z"].into_iter().enumerate() {
                    close(
                        reading(&format!("result:support-action:4:case:6:anchor:F{c}"), "N"),
                        reaction[i],
                    );
                    close(
                        reading(
                            &format!("result:support-action:4:case:6:anchor:M{c}"),
                            "N*m",
                        ),
                        moment[i],
                    );
                    close(reading(&format!("result:disp:tip:u{c}"), "mm"), tip[i]);
                }
            }
        }
    }
}

#[test]
fn general_rotations_and_repeated_turns_agree_with_an_independent_planar_reference() {
    let mut data = layout();
    get(&mut data, "guide").fields.remove("restraints");
    let before = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        for steps in [1, 4] {
            let mut commands = Vec::new();
            for i in 0..steps {
                let mut angle = turn();
                angle["angle"] = json!({"value":17.,"unit":"deg"});
                let mut call = request(angle);
                call["id"] = json!(format!("rotate-{i}"));
                commands.push(call);
            }
            let after = changed(&before, actor, &json!(commands));
            let angle = (17. * f64::from(steps)).to_radians();
            let (s, c) = angle.sin_cos();
            let expected = [1. + 10. * c - 2. * s, -2. + 10. * s + 2. * c, 3.];
            let b = coordinates(&after, "B");
            let bound = 64.
                * f64::EPSILON
                * expected[0]
                    .hypot(expected[1])
                    .hypot(expected[2])
                    .max(130f64.sqrt());
            for i in 0..3 {
                assert!((b[i] - expected[i]).abs() <= bound);
            }
            same(
                components(after.get("guide").unwrap(), "direction", "1"),
                [-s, c, 0.],
            );
            let (at, force, moment) = resultant(&after, "pull");
            same(at, [1. + 7. * c, -2. + 7. * s, 3.25]);
            same(force, [-1000. * s, 1000. * c, 0.]);
            same(moment, [-215. * c - 60. * s, -215. * s + 60. * c, 6900.]);
        }
    }
}

#[test]
fn imposed_motion_and_local_actions_follow_their_frames_including_handedness() {
    let mut d = layout();
    let p = get(&mut d, "run");
    vector(p, "local_y", [0., 1., 0.], "1");
    vector(p, "offset", [1., 2., 3.], "mm");
    vector(p, "centre_of_gravity", [2., 3., 4.], "in");
    text(p, "added_weight_axis", "-X");
    let mut imposed = row("imposed_motion", "motion");
    text(&mut imposed, "support", "guide");
    text(&mut imposed, "axes", "model");
    vector(&mut imposed, "movement", [1., 2., 3.], "mm");
    vector(&mut imposed, "rotation", [4., 5., 6.], "deg");
    let mut local = row("occasional_load", "local");
    text(&mut local, "element", "run");
    q(&mut local, "distance", 2., "m");
    text(&mut local, "axes", "local");
    vector(&mut local, "force", [1., 2., 3.], "N");
    vector(&mut local, "moment", [4., 5., 6.], "N*m");
    vector(&mut local, "eccentricity", [10., 20., 30.], "mm");
    let mut uniform = row("distributed_load", "uniform");
    text(&mut uniform, "axes", "local");
    text(&mut uniform, "element", "run");
    vector(&mut uniform, "", [2., 3., 4.], "N/m");
    let mut external = uniform.clone();
    external.id = "body".into();
    text(&mut external, "axes", "model");
    let mut end = node("port", [11., -2., 3.]);
    end.kind = "end".into();
    text(&mut end, "element", "run");
    text(&mut end, "node", "J");
    list(
        get(&mut d, "C"),
        "loads",
        &["pull", "motion", "local", "uniform", "body"],
    );
    d.records.extend([imposed, local, uniform, external, end]);
    let before = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let turned = changed(&before, actor, &request(turn()));
        for id in ["local", "uniform", "C"] {
            assert_eq!(turned.get(id), before.get(id));
        }
        same(coordinates(&turned, "port"), coordinates(&turned, "J"));
        let member = turned.get("run").unwrap();
        same(components(member, "local_y", "1"), [-1., 0., 0.]);
        same(components(member, "offset", "mm"), [-2., 1., 3.]);
        same(components(member, "centre_of_gravity", "in"), [-3., 2., 4.]);
        assert_eq!(member.text("added_weight_axis"), Some("-Y"));
        same(
            components(turned.get("motion").unwrap(), "movement", "mm"),
            [-2., 1., 3.],
        );
        same(
            components(turned.get("motion").unwrap(), "rotation", "deg"),
            [-5., 4., 6.],
        );
        same(
            components(turned.get("body").unwrap(), "", "N/m"),
            [-3., 2., 4.],
        );
        let reflected = changed(&before, actor, &request(mirror()));
        assert_eq!(
            reflected.get("run").unwrap().text("added_weight_axis"),
            Some("+X")
        );
        let reflected_pipe = reflected.get("run").unwrap();
        same(components(reflected_pipe, "offset", "mm"), [-1., 2., 3.]);
        same(
            components(reflected_pipe, "centre_of_gravity", "in"),
            [-2., 3., 4.],
        );
        same(components(reflected_pipe, "local_y", "1"), [0., 1., 0.]);
        let held = reflected.get("local").unwrap();
        same(components(held, "force", "N"), [1., 2., -3.]);
        same(components(held, "moment", "N*m"), [-4., -5., 6.]);
        same(components(held, "eccentricity", "mm"), [10., 20., -30.]);
        same(
            components(reflected.get("uniform").unwrap(), "", "N/m"),
            [2., 3., -4.],
        );
        same(
            components(reflected.get("body").unwrap(), "", "N/m"),
            [-2., 3., 4.],
        );
        same(
            components(reflected.get("motion").unwrap(), "movement", "mm"),
            [-1., 2., 3.],
        );
        same(
            components(reflected.get("motion").unwrap(), "rotation", "deg"),
            [4., -5., -6.],
        );
    }
}

fn inertial_and_wind() -> Draft {
    let mut d = layout();
    for (id, element) in [("left-span", "return"), ("fixed-span", "outside")] {
        let mut span = row("wind_span", id);
        text(&mut span, "element", element);
        q(&mut span, "start_fraction", 0.1, "1");
        q(&mut span, "end_fraction", 0.75, "1");
        d.records.push(span);
    }
    let mut wind = row("wind_load", "wind");
    text(&mut wind, "axes", "model");
    vector(&mut wind, "direction", [2., 3., 4.], "1");
    q(&mut wind, "shape_factor", 1.2, "1");
    q(&mut wind, "uniform_pressure", 3., "kPa");
    list(&mut wind, "spans", &["left-span", "fixed-span"]);
    let mut quake = row("seismic_load", "quake");
    list(&mut quake, "elements", &["run", "return", "outside"]);
    text(&mut quake, "axes", "model");
    q(&mut quake, "acceleration_x", 2., "m/s^2");
    q(&mut quake, "acceleration_y", 0.3, "m/s^2");
    let mut gravity = row("seismic_load", "g-load");
    list(&mut gravity, "elements", &["return"]);
    text(&mut gravity, "axes", "model");
    q(&mut gravity, "gravity", 9.81, "m/s^2");
    vector(&mut gravity, "g", [0.25, 0.5, 0.75], "1");
    let mut fixed = wind.clone();
    fixed.id = "fixed".into();
    fixed.fields.remove("spans");
    list(&mut fixed, "elements", &["outside"]);
    let mut thermal = row("temperature_load", "thermal");
    q(&mut thermal, "temperature", 100., "degC");
    list(&mut thermal, "elements", &["return", "outside"]);
    let mut weight = row("weight_load", "gravity");
    list(&mut weight, "elements", &["run"]);
    q(&mut weight, "gravity", 9.81, "m/s^2");
    list(&mut weight, "parts", &["pipe"]);
    let case = get(&mut d, "C");
    list(
        case,
        "loads",
        &[
            "pull", "wind", "quake", "g-load", "fixed", "thermal", "gravity",
        ],
    );
    list(case, "resisted_loads", &["quake", "wind"]);
    case.fields.get_mut("resisted_loads").unwrap().offered =
        Some(Datum::List(vec!["quake".into()]));
    d.records
        .extend([wind, quake, gravity, fixed, thermal, weight]);
    d
}

#[test]
fn moving_a_subset_partitions_shared_directional_actions_without_reorienting_the_rest() {
    let model = Model::from_records(inertial_and_wind()).unwrap();
    for actor in AUTHORS {
        let moved = changed(&model, actor, &request(turn()));
        let fixed = moved.get("wind").unwrap();
        assert_eq!(fixed.list("spans").unwrap(), ["fixed-span"]);
        same(components(fixed, "direction", "1"), [2., 3., 4.]);
        let wind = moved.get("run:wind").unwrap();
        assert_eq!(wind.list("spans").unwrap(), ["left-span"]);
        same(components(wind, "direction", "1"), [-3., 2., 4.]);
        assert_eq!(number_of(&moved, "wind_load"), 3);
        let quake = moved.get("run:quake").unwrap();
        assert_eq!(quake.list("elements").unwrap(), ["run", "return"]);
        close(num(quake, "acceleration_x", "m/s^2"), -0.3);
        close(num(quake, "acceleration_y", "m/s^2"), 2.);
        let fixed = moved.get("quake").unwrap();
        assert_eq!(fixed.list("elements").unwrap(), ["outside"]);
        assert_eq!(num(fixed, "acceleration_x", "m/s^2"), 2.);
        assert_eq!(num(fixed, "acceleration_y", "m/s^2"), 0.3);
        same(
            components(moved.get("g-load").unwrap(), "g", "1"),
            [-0.5, 0.25, 0.75],
        );
        let case = moved.get("C").unwrap();
        assert_eq!(
            case.list("loads").unwrap(),
            [
                "pull",
                "wind",
                "quake",
                "g-load",
                "fixed",
                "thermal",
                "gravity",
                "run:wind",
                "run:quake"
            ]
        );
        assert_eq!(
            case.list("resisted_loads").unwrap(),
            ["quake", "wind", "run:quake", "run:wind"]
        );
        assert_eq!(
            case.fields["resisted_loads"].offered,
            Some(Datum::List(vec!["quake".into(), "run:quake".into()]))
        );
        for id in ["fixed", "left-span", "fixed-span", "thermal", "gravity"] {
            assert_eq!(moved.get(id), model.get(id));
        }
        let shift = changed(&model, actor, &request(offset(0.25, 0., 0., "m")));
        assert_eq!(shift.records().records.len(), model.records().records.len());
        for id in ["quake", "wind", "C"] {
            assert_eq!(shift.get(id), model.get(id));
        }
        let copy = changed(&model, actor, &copy_run(turn(), "copy"));
        for id in ["wind", "quake", "g-load", "gravity", "thermal", "fixed"] {
            assert_eq!(copy.get(id), model.get(id));
        }
        assert!(copy.get("copy-run:fixed").is_none());
        assert_eq!(
            copy.get("copy-run:thermal")
                .unwrap()
                .list("elements")
                .unwrap(),
            ["copy-return"]
        );
        assert_eq!(
            copy.get("copy-run:gravity")
                .unwrap()
                .list("elements")
                .unwrap(),
            ["copy-run"]
        );
        assert_eq!(
            copy.get("copy-run:wind").unwrap().list("spans").unwrap(),
            ["copy-run:left-span"]
        );
        assert_eq!(
            copy.get("copy-run:left-span").unwrap().text("element"),
            Some("copy-return")
        );
    }
}

fn number_of(m: &Model, kind: &str) -> usize {
    m.records()
        .records
        .iter()
        .filter(|r| r.kind == kind)
        .count()
}

#[test]
fn copies_keep_actual_links_distinct_from_labels_and_reattribute_new_values() {
    let mut d = layout();
    let mut a = row("end", "end-a");
    text(&mut a, "node", "A");
    text(&mut a, "element", "run");
    let mut b = row("end", "end-b");
    text(&mut b, "node", "B");
    let mut region = row("pressure_region", "pressurised");
    list(&mut region, "terminals", &["end-a", "end-b"]);
    list(&mut region, "members", &["run", "return"]);
    let mut pressure = row("pressure_load", "working");
    list(&mut pressure, "regions", &["pressurised"]);
    q(&mut pressure, "pressure", 1., "MPa");
    list(get(&mut d, "C"), "loads", &["pull", "working"]);
    list(get(&mut d, "C"), "pressure_regions", &["pressurised"]);
    list(get(&mut d, "return"), "ends", &["end-b"]);
    let mut operating = row("operating_values", "hot-run");
    text(&mut operating, "condition", "hot");
    text(&mut operating, "element", "return");
    q(&mut operating, "pressure", 14., "psi");
    let mut test = row("test_values", "proof");
    text(&mut test, "reuse_pressure", "hot-run");
    text(&mut test, "case", "C");
    text(&mut test, "element", "return");
    let mut choice = row("support_choice", "setting");
    text(&mut choice, "support", "guide");
    text(&mut choice, "case", "C");
    let mut friction = row("support", "slide");
    text(&mut friction, "node", "A");
    text(&mut friction, "normal_support", "guide");
    text(&mut friction, "family", "friction");
    let mut pair = row("intensification", "pair");
    text(&mut pair, "place", "along");
    text(&mut pair, "element", "run");
    q(&mut pair, "distance", 7., "m");
    let src = Origin::Imported {
        file: "road.pcf".into(),
        record: "selection".into(),
    };
    let original = get(&mut d, "run");
    text(original, "name", "return");
    list(original, "tags", &["run", "A"]);
    list(original, "ends", &["end-a"]);
    original.source.origin = src.clone();
    original
        .fields
        .get_mut("section")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source
        .origin = src;
    let library = Origin::Library {
        file: "lib".into(),
        version: "1".into(),
        content_sha256: "a".repeat(64),
        record: "steel".into(),
    };
    original
        .fields
        .get_mut("material")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source
        .origin = library.clone();
    text(get(&mut d, "A"), "number", "109");
    text(get(&mut d, "A"), "source_frame", "file");
    d.records.extend([
        a,
        b,
        pressure,
        region,
        row("condition", "hot"),
        test,
        operating,
        choice,
        friction,
        pair,
        row("import_frame", "file"),
        row("node", "c-run:pair"),
    ]);
    let original = Model::from_records(d.clone()).unwrap();
    for actor in AUTHORS {
        let after = changed(&original, actor, &copy_run(offset(5., 0., 0., "m"), "c"));
        let pipe = after.get("c-run").unwrap();
        assert_eq!(pipe.text("name"), Some("return"));
        assert_eq!(pipe.list("tags").unwrap(), ["run", "A"]);
        assert_eq!(pipe.list("ends").unwrap(), ["c-run:end-a"]);
        assert_eq!(pipe.kept, vec![]);
        let manual = if actor == Author::Person {
            Origin::Entered {}
        } else {
            Origin::EnteredByAssistant {}
        };
        assert_eq!(pipe.source.origin, manual);
        assert_eq!(
            pipe.fields["section"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .origin,
            manual
        );
        assert_eq!(
            pipe.fields["material"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .origin,
            library
        );
        assert!(after.get("c-A").unwrap().entered("number").is_none());
        assert!(after.get("c-A").unwrap().entered("source_frame").is_none());
        let check = |id: &str, key: &str| after.get(id).unwrap().list(key).unwrap().to_vec();
        assert_eq!(
            check("C", "pressure_regions"),
            ["pressurised", "c-run:pressurised"]
        );
        assert_eq!(check("c-run:working", "regions"), ["c-run:pressurised"]);
        assert_eq!(check("c-run:pressurised", "members"), ["c-run", "c-return"]);
        assert_eq!(
            check("c-run:pressurised", "terminals"),
            ["c-run:end-a", "c-run:end-b"]
        );
        for (record, key, want) in [
            ("end-a", "node", "c-A"),
            ("end-b", "node", "c-B"),
            ("end-a", "element", "c-run"),
            ("pair:", "element", "c-run"),
            ("hot-run", "element", "c-return"),
            ("hot-run", "condition", "hot"),
            ("proof", "reuse_pressure", "c-run:hot-run"),
            ("proof", "case", "C"),
            ("setting", "support", "c-run:guide"),
            ("slide", "normal_support", "c-run:guide"),
        ] {
            assert_eq!(
                after.get(&format!("c-run:{record}")).unwrap().text(key),
                Some(want)
            );
        }
        assert!(after.get("c-run:pair").unwrap().kind == "node");
    }
    list(get(&mut d, "pressurised"), "members", &["run", "outside"]);
    let original = Model::from_records(d).unwrap();
    let ops = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&ops, original.clone(), ()).unwrap();
        assert!(reject(&mut editor, actor, &copy_run(turn(), "x")).contains("pressurised"));
    }
}

fn refuses(before: &Model, command: &Value, part: &str) {
    let ops = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&ops, before.clone(), ()).unwrap();
        let error = reject(&mut editor, actor, command);
        assert!(error.contains(part), "{error} expected {part}");
        let first = before
            .records()
            .records
            .iter()
            .find(|r| r.kind == "node")
            .unwrap();
        let earlier = json!({"id":"rename","operation":"rename_node","arguments":{"target":first.id,"values":{"name":"New beginning"}}});
        let other = reject(&mut editor, actor, &json!([earlier, command]));
        assert_eq!(error, other);
    }
}

#[test]
fn input_names_and_topology_are_checked_before_any_coordinate_is_published() {
    let before = Model::from_records(layout()).unwrap();
    for (key, value, why) in [
        ("pipes", json!([]), "first pipe"),
        ("pipes", json!(["return", "run"]), "first pipe"),
        ("pipes", json!(["run", "run"]), "repeated"),
        ("pipes", json!(["run", " return"]), "padded"),
        ("pipes", json!(["run", "missing"]), "Unknown pipe"),
        ("pipes", json!(["run", "A"]), "Unknown pipe"),
        ("mode", json!("copy"), "identities"),
        ("identities", json!({}), "identities"),
        ("mode", json!("unknown"), "Batch"),
        ("kept", json!([]), "Batch"),
        ("origin", json!({"kind":"imported"}), "Batch"),
        ("accept", json!(true), "Batch"),
    ] {
        let mut operation = request(turn());
        operation["arguments"]["run"][key] = value;
        refuses(&before, &operation, why);
    }
    for (name, value, why) in [
        ("A", "B", "already in use"),
        ("run", "source-return", "already in use"),
        ("J", "c-B", "distinct"),
        ("B", " ", "unpadded"),
        ("missing", "extra", "exactly once"),
        (" A", "a", "unpadded"),
    ] {
        let mut operation = copy_run(turn(), "c");
        operation["arguments"]["run"]["identities"][name] = json!(value);
        refuses(&before, &operation, why);
    }
    let mut missing = copy_run(mirror(), "m");
    missing["arguments"]["run"]["identities"]
        .as_object_mut()
        .unwrap()
        .remove("return");
    refuses(&before, &missing, "exactly once");
    let mut incomplete = layout();
    get(&mut incomplete, "B").fields.remove("z");
    refuses(
        &Model::from_records(incomplete).unwrap(),
        &request(turn()),
        "B.z",
    );
    refuses(&before, &request(offset(1., 5., 2., "m")), "chord");
    let mut d = layout();
    let mut load = row("point_load", "fixed");
    text(&mut load, "element", "outside");
    q(&mut load, "distance", 5., "m");
    d.records.push(load);
    refuses(
        &Model::from_records(d).unwrap(),
        &request(offset(0., 4., 0., "m")),
        "fixed.distance",
    );
    let mut d = layout();
    vector(get(&mut d, "outside"), "local_y", [11., -5., 2.], "1");
    refuses(
        &Model::from_records(d).unwrap(),
        &request(turn()),
        "local y",
    );
}

#[test]
fn malformed_or_unrepresentable_motions_and_directions_are_atomic() {
    let before = Model::from_records(layout()).unwrap();
    for (path, value, why) in [
        ("kind", json!("dilate"), "Unsupported"),
        ("origin", json!({"x":1,"y":0,"z":0,"unit":"N"}), "unit"),
        ("axis", json!({"x":0,"y":0,"z":0}), "Degenerate"),
        ("axis", json!({"x":1e308,"y":0,"z":0}), "Degenerate"),
        ("axis", json!([1, 0, 0]), "object"),
        ("angle", json!({"value":5e-324,"unit":"deg"}), "underflows"),
        ("angle", json!({"value":18,"unit":"N"}), "unit"),
        ("kept", json!([]), "fields"),
    ] {
        let mut bad = turn();
        bad[path] = value;
        refuses(&before, &request(bad), why);
    }
    refuses(
        &before,
        &request(offset(f64::from_bits(1), 0., 0., "mm")),
        "nonzero",
    );
    refuses(&before, &request(offset(f64::MAX, 0., 0., "m")), "unit");
    refuses(
        &before,
        &request(rotate_at_origin(17.)),
        "signed model axis",
    );
    let mut d = layout();
    let mut endpoint = row("end", "incomplete");
    text(&mut endpoint, "element", "run");
    q(&mut endpoint, "y", 1., "m");
    d.records.push(endpoint);
    refuses(
        &Model::from_records(d).unwrap(),
        &request(turn()),
        "incomplete.x",
    );
}

#[test]
fn planar_restraints_and_signed_axes_follow_the_representable_directions() {
    let mut d = layout();
    let support = get(&mut d, "guide");
    list(support, "restraints", &["UY", "UZ", "RY", "RZ"]);
    for (id, axis, sense) in [
        ("up", "UY", "positive"),
        ("down", "UY", "negative"),
        ("both", "UY", "both"),
        ("plain", "UX", "positive"),
    ] {
        let mut support = row("support", id);
        text(&mut support, "node", "B");
        text(&mut support, "family", "rest");
        text(&mut support, "sense", sense);
        list(&mut support, "restraints", &[axis]);
        d.records.push(support);
    }
    let mut spring = row("support", "spring");
    text(&mut spring, "node", "A");
    text(&mut spring, "family", "linear_spring");
    text(&mut spring, "stiffness_axis", "UX");
    q(&mut spring, "spring_stiffness", 17., "N/m");
    list(&mut spring, "restraints", &["UX", "RZ"]);
    d.records.push(spring);
    text(get(&mut d, "run"), "added_weight_axis", "+Y");
    text(get(&mut d, "return"), "added_weight_axis", "-Y");
    let before = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let moved = changed(&before, actor, &request(turn()));
        let guide = moved.get("guide").unwrap();
        assert_eq!(guide.list("restraints").unwrap(), ["UX", "UZ", "RX", "RZ"]);
        for (id, want) in [("up", "negative"), ("down", "positive"), ("both", "both")] {
            let support = moved.get(id).unwrap();
            assert_eq!(support.text("sense"), Some(want));
            assert_eq!(support.list("restraints").unwrap(), ["UX"]);
        }
        assert_eq!(moved.get("plain").unwrap().text("sense"), Some("positive"));
        assert_eq!(
            moved.get("spring").unwrap().text("stiffness_axis"),
            Some("UY")
        );
        assert_eq!(
            moved.get("spring").unwrap().list("restraints").unwrap(),
            ["UY", "RZ"]
        );
        assert_eq!(
            moved.get("run").unwrap().text("added_weight_axis"),
            Some("-X")
        );
        assert_eq!(
            moved.get("return").unwrap().text("added_weight_axis"),
            Some("+X")
        );
        let mirror = changed(&before, actor, &request(mirror()));
        assert_eq!(
            mirror.get("guide").unwrap().list("restraints"),
            before.get("guide").unwrap().list("restraints")
        );
        assert_eq!(mirror.get("plain").unwrap().text("sense"), Some("negative"));
    }
}

#[test]
fn a_zero_or_uniform_environment_and_material_labels_are_not_duplicated() {
    let before = Model::from_records(inertial_and_wind()).unwrap();
    let ops = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&ops, before.clone(), ()).unwrap();
        let move_by_zero = request(offset(0., 0., 0., "m"));
        apply(&mut editor, actor, &move_by_zero);
        assert_eq!(editor.model().stored(), before.stored());
        let mut single = copy_run(turn(), "clone");
        single["arguments"]["run"]["identities"]["A"] = json!("clone-run:pull");
        let copied = changed(&before, actor, &single);
        assert_eq!(copied.get("clone-run:pull").unwrap().kind, "node");
        assert_eq!(
            copied.get("clone-run:pull:").unwrap().text("element"),
            Some("clone-run")
        );
        let bad = json!({"id":"forge","operation":"set_field","arguments":{"record":"pipe","target":"clone-run","values":{"kept":[]}}});
        reject(&mut editor, actor, &json!([single, bad]));
    }
}

#[test]
fn a_copy_takes_the_selected_ports_and_leaves_external_terminations_with_their_members() {
    let mut d = layout();
    let mut port = node("pipe-port", [1., -2., 3.]);
    port.kind = "end".into();
    list(get(&mut d, "run"), "ends", &["pipe-port"]);
    let mut named = row("end", "fixed-port");
    text(&mut named, "node", "J");
    text(&mut named, "element", "outside");
    let mut remote = node("located", [11., -2., 3.]);
    remote.kind = "end".into();
    list(get(&mut d, "outside"), "ends", &["located"]);
    let mut implicit = row("end", "region-port");
    vector(&mut implicit, "", [11., 0., 3.], "m");
    let mut region = row("pressure_region", "area");
    list(&mut region, "members", &["run", "return"]);
    list(&mut region, "terminals", &["region-port"]);
    let mut unselected = row("pressure_region", "fixed-area");
    list(&mut unselected, "members", &["outside"]);
    let mut choice = row("support_choice", "offered");
    text(&mut choice, "case", "C");
    text(&mut choice, "support", "guide");
    choice.fields.insert(
        "behaviour".into(),
        Field {
            entered: None,
            offered: Some(Datum::Text("as_designed".into())),
        },
    );
    d.records
        .extend([port, named, remote, implicit, region, unselected, choice]);
    let before = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let copied = changed(&before, actor, &copy_run(offset(1., 2., 3., "m"), "copy"));
        assert!(copied.get("copy-run:fixed-port").is_none());
        assert!(copied.get("copy-run:located").is_none());
        assert!(copied.get("copy-run:fixed-area").is_none());
        assert_eq!(coordinates(&copied, "copy-run:pipe-port"), [2., 0., 6.]);
        assert_eq!(
            copied.get("copy-run").unwrap().list("ends").unwrap(),
            ["copy-run:pipe-port"]
        );
        assert_eq!(
            copied
                .get("copy-run:area")
                .unwrap()
                .list("terminals")
                .unwrap(),
            ["copy-run:region-port"]
        );
        assert_eq!(
            num(copied.get("copy-run:region-port").unwrap(), "z", "m"),
            6.
        );
        assert_eq!(
            copied.get("copy-run:offered").unwrap().fields["behaviour"],
            before.get("offered").unwrap().fields["behaviour"]
        );
        let moved = changed(&before, actor, &request(turn()));
        same(coordinates(&moved, "located"), [1., 8., 3.]);
        let end = moved.get("region-port").unwrap();
        same(components(end, "", "m"), [-1., 8., 3.]);
        assert_eq!(moved.get("fixed-port").unwrap().text("node"), Some("J"));
    }
}

#[test]
fn the_target_entries_are_the_changed_pipe_values_and_copied_notes_keep_their_text() {
    let mut d = layout();
    let first = get(&mut d, "run");
    vector(first, "local_y", [0., 1., 0.], "1");
    first
        .fields
        .get_mut("section")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source
        .note = Some("Selected section series".into());
    let before = Model::from_records(d).unwrap();
    let ops = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&ops, before.clone(), ()).unwrap();
        let applied = apply(&mut editor, actor, &request(turn()));
        let first = editor.model().get("run").unwrap();
        let entries = &applied[0].entries;
        assert_eq!(entries.len(), 2);
        for key in ["local_y_x", "local_y_y"] {
            assert_eq!(entries[key], *first.fields[key].entered.as_ref().unwrap());
        }
        let copied = changed(&before, actor, &copy_run(turn(), "c"));
        let section = &copied.get("c-run").unwrap().fields["section"];
        assert_eq!(
            section.entered.as_ref().unwrap().source.note.as_deref(),
            Some("Selected section series")
        );
    }
}

#[test]
fn a_passive_restraint_cannot_reverse_an_active_positive_force_silently() {
    let mut d = layout();
    let mut hanger = row("support", "constant");
    text(&mut hanger, "node", "J");
    text(&mut hanger, "family", "constant_effort_support");
    list(&mut hanger, "restraints", &["UY"]);
    q(&mut hanger, "constant_load", 2300., "N");
    d.records.push(hanger);
    refuses(
        &Model::from_records(d).unwrap(),
        &request(turn()),
        "constant",
    );
}

#[test]
fn an_action_at_the_far_end_stays_at_the_end_after_a_general_rigid_turn() {
    let mut d = layout();
    d.records.retain(|r| r.kind != "support");
    q(get(&mut d, "pull"), "distance", 10., "m");
    let mut pair = row("intensification", "at-tip");
    text(&mut pair, "element", "run");
    text(&mut pair, "place", "along");
    q(&mut pair, "distance", 10000., "mm");
    let mut band = row("distributed_load", "to-tip");
    text(&mut band, "element", "run");
    text(&mut band, "axes", "model");
    q(&mut band, "x", 5., "N/m");
    q(&mut band, "start", 0., "mm");
    q(&mut band, "end", 10., "m");
    d.records.extend([pair, band]);
    let before = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        for degrees in [
            1., 3., 7., 17., 29., 36., 45., 59., 72., 87., 118., 145., 173.,
        ] {
            let after = changed(&before, actor, &request(rotate_at_origin(degrees)));
            let a = coordinates(&after, "A");
            let b = coordinates(&after, "J");
            let actual = (b[0] - a[0]).hypot(b[1] - a[1]);
            close(num(after.get("pull").unwrap(), "distance", "m"), actual);
            close(
                num(after.get("at-tip").unwrap(), "distance", "mm"),
                actual * 1000.,
            );
            close(num(after.get("to-tip").unwrap(), "end", "m"), actual);
        }
    }
}

#[test]
fn an_axis_aligned_move_does_not_round_the_unchanged_coordinates_around_a_remote_pivot() {
    let model = Model::from_records(layout()).unwrap();
    for actor in AUTHORS {
        let mut at = mirror();
        at["origin"]["y"] = json!(1e90);
        let reflected = changed(&model, actor, &request(at));
        assert_eq!(coordinates(&reflected, "B"), [-9., 0., 3.]);
        assert_eq!(coordinates(&reflected, "J"), [-9., -2., 3.]);
        let mut rotation = turn();
        rotation["origin"]["z"] = json!(1e90);
        let moved = changed(&model, actor, &request(rotation.clone()));
        assert_eq!(coordinates(&moved, "J")[2], 3.);
        rotation["angle"]["value"] = json!(0.);
        let original = changed(&model, actor, &request(rotation));
        assert_eq!(original.stored(), model.stored());
    }
}

#[test]
fn finite_inputs_that_overflow_when_combined_or_converted_leave_no_changes() {
    let mut base = layout();
    base.records.retain(|r| r.kind != "support");
    let mut d = base.clone();
    q(get(&mut d, "pull"), "force_x", 0., "N");
    q(get(&mut d, "pull"), "force_y", f64::MAX, "kN");
    refuses(&Model::from_records(d).unwrap(), &request(turn()), "unit");
    let mut d = base.clone();
    q(get(&mut d, "pull"), "force_x", 1e307, "kN");
    q(get(&mut d, "pull"), "force_y", 0., "N");
    refuses(&Model::from_records(d).unwrap(), &request(turn()), "unit");
    let mut d = base.clone();
    let mut gale = row("wind_load", "wind");
    list(&mut gale, "elements", &["run"]);
    vector(&mut gale, "direction", [f64::MAX, f64::MAX, 0.], "1");
    d.records.push(gale);
    refuses(
        &Model::from_records(d).unwrap(),
        &request(rotate_at_origin(45.)),
        "unit",
    );
    let mut d = base.clone();
    let mut joint = row("expansion_joint", "draft");
    text(&mut joint, "replaces_span", "run");
    q(&mut joint, "end_i_offset_x", 0., "mm");
    q(&mut joint, "end_i_offset_y", 1e307, "m");
    d.records.push(joint);
    let draft = Model::from_records(d).unwrap();
    refuses(&draft, &request(mirror()), "unit");
    for actor in AUTHORS {
        assert_eq!(
            changed(&draft, actor, &request(offset(1., 0., 0., "m"))).get("draft"),
            draft.get("draft")
        );
    }
    let before = Model::from_records(base.clone()).unwrap();
    refuses(&before, &request(offset(1e151, 0., 0., "m")), "chord");
    let mut enormous = mirror();
    enormous["origin"]["x"] = json!(1e307);
    enormous["origin"]["unit"] = json!("m");
    refuses(&before, &request(enormous.clone()), "unit");
    let mut d = base;
    vector(get(&mut d, "A"), "", [1000., -2000., 3000.], "mm");
    refuses(&Model::from_records(d).unwrap(), &request(enormous), "unit");
}

#[test]
fn all_three_axes_of_a_declared_joint_frame_are_required_before_moving_it() {
    for missing in ["xx", "yx", "zx"] {
        let mut d = layout();
        let mut frame = row("joint_axes", "incomplete");
        for name in ["xx", "yx", "zx"] {
            if name != missing {
                q(&mut frame, name, 1., "1");
            }
        }
        let mut joint = row("expansion_joint", "coupling");
        text(&mut joint, "replaces_span", "return");
        text(&mut joint, "joint_axes", "incomplete");
        d.records.extend([frame, joint]);
        refuses(&Model::from_records(d).unwrap(), &request(turn()), missing);
    }
}

#[test]
fn an_oblique_rotation_cannot_be_recorded_as_a_different_named_axis() {
    for key in ["stiffness_axis", "plane", "weight"] {
        let mut d = layout();
        let support = get(&mut d, "guide");
        match key {
            "stiffness_axis" => text(support, "stiffness_axis", "UX"),
            "plane" => list(support, "restraints", &["UY", "UZ"]),
            _ => text(get(&mut d, "run"), "added_weight_axis", "-X"),
        }
        refuses(
            &Model::from_records(d).unwrap(),
            &request(rotate_at_origin(35.)),
            "axis",
        );
    }
}

#[test]
fn always_check_the_station_on_the_original_and_the_transformed_pipe() {
    let mut d = layout();
    q(get(&mut d, "pull"), "distance", 10.5, "m");
    refuses(
        &Model::from_records(d).unwrap(),
        &request(turn()),
        "beyond the original",
    );
    for original in [true, false] {
        let mut d = layout();
        q(get(&mut d, "pull"), "distance", 1000., "mm");
        q(get(&mut d, "J"), "y", 8., "m");
        let x = if original { 1e307 } else { 1. };
        q(get(&mut d, "A"), "x", x * 0.3048, "m");
        q(get(&mut d, "J"), "x", x, "ft");
        let amount = if original { 0. } else { 2e306 };
        refuses(
            &Model::from_records(d).unwrap(),
            &single("run", offset(amount, 1., 0., "m")),
            "unit",
        );
    }
}

#[test]
fn a_partial_region_can_follow_an_in_place_move_and_ambiguous_copy_links_are_rejected() {
    let mut d = layout();
    let mut area = row("pressure_region", "boundary");
    list(&mut area, "members", &["return", "outside"]);
    let mut attached = row("end", "attached");
    text(&mut attached, "node", "J");
    let mut outside = row("end", "outside-port");
    text(&mut outside, "node", "X");
    let mut positioned = node("external", [12., 3., 5.]);
    positioned.kind = "end".into();
    text(&mut positioned, "element", "outside");
    d.records.extend([area, attached, outside, positioned]);
    let before = Model::from_records(d.clone()).unwrap();
    for actor in AUTHORS {
        let moved = changed(&before, actor, &request(turn()));
        for id in ["boundary", "outside-port", "external", "attached"] {
            assert_eq!(moved.get(id), before.get(id));
        }
        let mut all = d.clone();
        list(get(&mut all, "boundary"), "members", &["return"]);
        let copied = changed(
            &Model::from_records(all.clone()).unwrap(),
            actor,
            &copy_run(turn(), "new"),
        );
        assert_eq!(
            copied.get("new-run:attached").unwrap().text("node"),
            Some("new-J")
        );
        assert!(copied.get("new-run:outside-port").is_none());
        list(get(&mut all, "run"), "ends", &["external"]);
        refuses(
            &Model::from_records(all).unwrap(),
            &copy_run(turn(), "invalid"),
            "external belongs",
        );
    }
    get(&mut d, "external").fields.remove("z");
    refuses(
        &Model::from_records(d).unwrap(),
        &request(turn()),
        "external.z",
    );
}

#[test]
fn zero_angle_and_named_directions_at_the_rotation_precision_limit_are_reproducible() {
    let mut d = layout();
    text(get(&mut d, "run"), "added_weight_axis", "+Z");
    text(get(&mut d, "guide"), "sense", "positive");
    let before = Model::from_records(d).unwrap();
    let angle = 64. * f64::EPSILON;
    for actor in AUTHORS {
        let unchanged = changed(&before, actor, &request(rotate_at_origin(0.)));
        assert_eq!(unchanged.stored(), before.stored());
        let mut step = rotate_at_origin(90.);
        step["angle"] = json!({"value":angle,"unit":"rad"});
        let moved = changed(&before, actor, &request(step.clone()));
        assert_eq!(
            moved.get("guide").unwrap().list("restraints").unwrap(),
            ["UY"]
        );
        assert_eq!(
            moved.get("run").unwrap().text("added_weight_axis"),
            Some("+Z")
        );
        step["angle"]["value"] = json!(f64::from_bits(angle.to_bits() + 1));
        refuses(&before, &request(step), "axis");
        let turned = changed(&before, actor, &request(turn()));
        assert_eq!(turned.get("guide").unwrap().text("sense"), Some("positive"));
        let mut quarter = turn();
        quarter["axis"] = json!({"x":1.,"y":0.,"z":0.});
        let turned = changed(&before, actor, &request(quarter));
        assert_eq!(
            turned.get("run").unwrap().text("added_weight_axis"),
            Some("-Y")
        );
        assert_eq!(
            turned.get("guide").unwrap().list("restraints").unwrap(),
            ["UZ"]
        );
    }
}

#[test]
fn reflecting_seismic_and_wind_directions_uses_the_model_frame_for_both_authors() {
    let original = Model::from_records(inertial_and_wind()).unwrap();
    for actor in AUTHORS {
        let after = changed(&original, actor, &request(mirror()));
        same(
            components(after.get("g-load").unwrap(), "g", "1"),
            [-0.25, 0.5, 0.75],
        );
        same(
            components(after.get("run:wind").unwrap(), "direction", "1"),
            [-2., 3., 4.],
        );
        same(
            components(after.get("run:quake").unwrap(), "acceleration", "m/s^2"),
            [-2., 0.3, 0.],
        );
        assert_eq!(after.get("fixed"), original.get("fixed"));
        let mut turned = turn();
        turned["angle"] = json!({"value":1.,"unit":"rad"});
        let mut layout = layout();
        layout.records.retain(|r| r.kind != "support");
        let m = Model::from_records(layout).unwrap();
        let turned = changed(&m, actor, &request(turned));
        let p = coordinates(&turned, "J");
        same(p, [1. + 10. * 1f64.cos(), -2. + 10. * 1f64.sin(), 3.]);
    }
}

#[test]
fn an_axis_mirror_in_the_recorded_unit_is_exact_and_rotational_sense_is_axial() {
    let mut d = layout();
    vector(get(&mut d, "A"), "", [1., 0., 0.], "in");
    vector(get(&mut d, "J"), "", [10., 0., 0.], "in");
    vector(get(&mut d, "B"), "", [10., 2., 0.], "in");
    q(get(&mut d, "pull"), "distance", 3., "in");
    let mut input = mirror();
    input["origin"] = json!({"x":2.,"y":0.,"z":0.,"unit":"in"});
    for axis in ["RX", "RY"] {
        let mut restraint = row("support", axis);
        text(&mut restraint, "node", "A");
        text(&mut restraint, "family", "gap");
        text(&mut restraint, "sense", "positive");
        list(&mut restraint, "restraints", &[axis]);
        d.records.push(restraint);
    }
    let before = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let after = changed(&before, actor, &request(input.clone()));
        assert_eq!(components(after.get("A").unwrap(), "", "in"), [3., 0., 0.]);
        assert_eq!(components(after.get("J").unwrap(), "", "in"), [-6., 0., 0.]);
        assert_eq!(after.get("RX").unwrap().text("sense"), Some("positive"));
        assert_eq!(after.get("RY").unwrap().text("sense"), Some("negative"));
    }
}

#[test]
fn an_exact_interior_station_survives_roundoff_and_a_clipped_station_keeps_its_clearance() {
    let mut d = layout();
    vector(get(&mut d, "A"), "", [0., 0., 0.], "m");
    vector(get(&mut d, "J"), "", [0.2, 0., 0.], "m");
    let new_length = 500.2_f64 - 500.;
    let inside = f64::from_bits(0.2_f64.to_bits() - 1);
    assert!(new_length < inside);
    q(get(&mut d, "pull"), "distance", inside, "m");
    let mut other = get(&mut d, "pull").clone();
    other.id = "stays".into();
    q(&mut other, "distance", new_length, "m");
    d.records.push(other);
    let original = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let after = changed(&original, actor, &single("run", offset(500., 0., 0., "m")));
        let distance = num(after.get("pull").unwrap(), "distance", "m");
        assert_eq!(new_length - distance, 0.2 - inside);
        assert_eq!(after.get("stays"), original.get("stays"));
    }
}

#[test]
fn dividing_a_shared_exposure_changes_only_the_direction_and_membership_attributions() {
    let ops = catalogue();
    for (writer, mover) in [
        (Author::Person, Author::Assistant),
        (Author::Assistant, Author::Person),
    ] {
        let original = Model::from_records(inertial_and_wind()).unwrap();
        let mut editor = Editor::new(&ops, original, ()).unwrap();
        let factor = json!({"id":"factor","operation":"update_load","arguments":{"record":"wind_load","target":"wind",
            "values":{"shape_factor":{"value":0.9,"unit":"1"}}}});
        apply(&mut editor, writer, &factor);
        let note = json!({"id":"note","operation":"set_source_note","arguments":{"target":"wind","field":"shape_factor","note":"Existing input"}});
        apply(&mut editor, writer, &note);
        let before = editor.model().clone();
        let after = changed(&before, mover, &request(turn()));
        let prior = before.get("wind").unwrap();
        for id in ["wind", "run:wind"] {
            let part = after.get(id).unwrap();
            for key in ["shape_factor", "uniform_pressure", "axes", "direction_z"] {
                assert_eq!(part.fields[key], prior.fields[key], "{id}.{key}");
            }
            let author = &part.fields["spans"].entered.as_ref().unwrap().source;
            assert_eq!(author.author, mover);
            assert_eq!(author.pending, mover == Author::Assistant);
        }
        let turn = after.get("run:wind").unwrap();
        let source = &turn.fields["direction_x"].entered.as_ref().unwrap().source;
        assert_eq!(source.author, mover);
        assert_eq!(source.pending, mover == Author::Assistant);
        let earthquake = after.get("run:quake").unwrap();
        assert_eq!(
            earthquake.fields["axes"],
            before.get("quake").unwrap().fields["axes"]
        );
        assert_eq!(earthquake.source.author, mover);
    }
}

#[test]
fn copying_a_run_does_not_confirm_an_assistants_pending_value() {
    let ops = catalogue();
    let mut data = layout();
    vector(get(&mut data, "pull"), "eccentricity", [0., 0., 250.], "mm");
    let original = Model::from_records(data).unwrap();
    let mut editor = Editor::new(&ops, original, ()).unwrap();
    let force = json!({"id":"force","operation":"update_load","arguments":{"target":"pull","values":{"force_z":{"value":12.,"unit":"N"}}}});
    apply(&mut editor, Author::Assistant, &force);
    let before = editor.model().clone();
    let prior = &before.get("pull").unwrap().fields["force_z"];
    assert!(prior.entered.as_ref().unwrap().source.pending);
    for actor in AUTHORS {
        let after = changed(&before, actor, &copy_run(offset(0., 1., 2., "m"), "c"));
        assert_eq!(&after.get("c-run:pull").unwrap().fields["force_z"], prior);
        assert_eq!(&after.get("pull").unwrap().fields["force_z"], prior);
        let mut ed = Editor::new(&ops, after, ()).unwrap();
        let confirm = json!({"id":"ok","operation":"confirm_value","arguments":{"target":"c-run:pull","field":"force_z"}});
        apply(&mut ed, Author::Person, &confirm);
        assert!(
            !ed.model().get("c-run:pull").unwrap().fields["force_z"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .pending
        );
        assert_eq!(&ed.model().get("pull").unwrap().fields["force_z"], prior);
    }
}

fn about_x(degrees: f64) -> Value {
    let mut rotation = rotate_at_origin(degrees);
    rotation["axis"] = json!({"x":1.,"y":0.,"z":0.});
    rotation
}

#[test]
fn an_unsigned_spring_preload_cannot_reverse_into_a_wrong_sign_solution() {
    let flip = json!({"kind":"mirror","origin":{"x":0.,"y":0.,"z":0.,"unit":"m"},"normal":{"x":0.,"y":0.,"z":1.}});
    for family in ["spring_hanger", "variable_spring_hanger"] {
        for axes in [vec![], vec!["UZ"]] {
            let mut d = beam::suspended(family);
            list(get(&mut d, "hanger"), "restraints", &axes);
            d.records
                .push(beam::behaviour("design", "case", "hanger", "as_designed"));
            let before = Model::from_records(d).unwrap();
            refuses(&before, &single("pipe", about_x(90.)), "hanger");
            refuses(&before, &single("pipe", flip.clone()), "hanger");
            for actor in AUTHORS {
                let rotated = changed(&before, actor, &single("pipe", about_x(-90.)));
                assert_eq!(
                    rotated.get("hanger").unwrap().text("stiffness_axis"),
                    Some("UY")
                );
                for mode in [
                    PreviewSolverMode::SparseInteractive,
                    PreviewSolverMode::DenseScrutiny,
                ] {
                    let reading = |model: &Model, dof: &str| {
                        let result =
                            serde_json::to_value(solve_straight_model(model, mode).unwrap())
                                .unwrap();
                        assert_eq!(result["status"]["mechanics"], "MECHANICS_SOLVED");
                        let id = format!("result:support-action:4:case:6:hanger:{dof}");
                        result["results"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|v| v["id"] == id)
                            .unwrap()["value"]
                            .as_f64()
                            .unwrap()
                    };
                    let supported = reading(&before, "Fz");
                    assert!(supported > 220. && supported < 222.);
                    close(reading(&rotated, "Fy"), supported);
                }
            }
        }
    }
    for family in [
        "constant_effort_support",
        "spring_hanger",
        "variable_spring_hanger",
    ] {
        let mut d = beam::suspended(family);
        vector(get(&mut d, "hanger"), "direction", [0., 0., 1.], "1");
        let before = Model::from_records(d).unwrap();
        for actor in AUTHORS {
            let moved = changed(&before, actor, &single("pipe", about_x(90.)));
            same(
                components(moved.get("hanger").unwrap(), "direction", "1"),
                [0., -1., 0.],
            );
        }
    }
}

#[test]
fn unilateral_restraints_require_a_single_representable_sense_after_transform() {
    for family in ["rest", "gap"] {
        for (sense, reverse) in [("positive", "negative"), ("negative", "positive")] {
            let mut d = layout();
            d.records.retain(|r| r.id != "guide");
            let mut one = row("support", "one-way");
            text(&mut one, "family", family);
            text(&mut one, "sense", sense);
            text(&mut one, "node", "J");
            q(&mut one, "gap", 0.125, "in");
            list(&mut one, "restraints", &["UX", "UY"]);
            d.records.push(one);
            let before = Model::from_records(d.clone()).unwrap();
            for actor in AUTHORS {
                let flipped = changed(&before, actor, &request(rotate_at_origin(180.)));
                assert_eq!(flipped.get("one-way").unwrap().text("sense"), Some(reverse));
            }
            for motion in [turn(), mirror(), rotate_at_origin(35.)] {
                refuses(&before, &request(motion), "axis");
            }
            for restrictions in [vec!["UX", "UY", "UZ"], vec!["UY", "RZ"]] {
                list(get(&mut d, "one-way"), "restraints", &restrictions);
                let before = Model::from_records(d.clone()).unwrap();
                refuses(&before, &request(rotate_at_origin(180.)), "axis");
            }
        }
    }
}

#[test]
fn mixed_pressure_region_terminals_only_follow_the_nodes_that_move() {
    let mut d = layout();
    let mut region = row("pressure_region", "reg");
    list(&mut region, "members", &["run", "outside"]);
    list(&mut region, "terminals", &["port-a", "port-x"]);
    let mut a = node("port-a", [1., -2., 3.]);
    let mut x = node("port-x", [12., 3., 5.]);
    a.kind = "end".into();
    x.kind = "end".into();
    d.records.extend([region, a, x]);
    let original = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let moved = changed(&original, actor, &single("run", offset(0., 5., 0., "m")));
        assert_eq!(coordinates(&moved, "port-a"), coordinates(&moved, "A"));
        assert_eq!(moved.get("port-x"), original.get("port-x"));
        assert_eq!(moved.get("reg"), original.get("reg"));
    }
}

#[test]
fn a_turn_keeps_a_short_distributed_interval_ordered_and_editable() {
    let ops = catalogue();
    let end = 10f64;
    let prior = f64::from_bits(end.to_bits() - 1);
    for (angle, start, finish) in [
        (10., prior, end),
        (124., f64::from_bits(end.to_bits() - 2), prior),
    ] {
        let mut d = layout();
        d.records.retain(|v| v.kind != "support");
        vector(get(&mut d, "A"), "", [1., -2., 3.], "m");
        vector(get(&mut d, "J"), "", [11., -2., 3.], "m");
        let mut patch = row("distributed_load", "narrow");
        text(&mut patch, "element", "run");
        text(&mut patch, "axes", "model");
        q(&mut patch, "start", start, "m");
        q(&mut patch, "end", finish, "m");
        q(&mut patch, "x", 10., "N/m");
        d.records.push(patch);
        let before = Model::from_records(d).unwrap();
        for actor in AUTHORS {
            let after = changed(&before, actor, &single("run", rotate_at_origin(angle)));
            let patch = after.get("narrow").unwrap();
            let a = num(patch, "start", "m");
            let b = num(patch, "end", "m");
            assert!(a < b, "{angle} produced [{a}, {b}]");
            assert_eq!(b - a, finish - start);
            let mut ed = Editor::new(&ops, after, ()).unwrap();
            let edit = json!({"id":"adjust","operation":"update_load","arguments":{"record":"distributed_load","target":"narrow","values":{"x":{"value":12.,"unit":"N/m"}}}});
            apply(&mut ed, actor, &edit);
        }
    }
}

#[test]
fn a_fixed_weight_axis_does_not_appear_in_the_steps_entered_values() {
    let ops = catalogue();
    let mut d = layout();
    text(get(&mut d, "run"), "added_weight_axis", "+Z");
    let before = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let mut editor = Editor::new(&ops, before.clone(), ()).unwrap();
        for angle in [0., 90.] {
            let changes = apply(&mut editor, actor, &request(rotate_at_origin(angle)));
            assert!(changes[0].entries.is_empty());
            assert_eq!(
                editor.model().get("run").unwrap().fields["added_weight_axis"],
                before.get("run").unwrap().fields["added_weight_axis"]
            );
        }
    }
}

#[test]
fn a_mixed_pair_of_coordinate_units_does_not_set_the_basis_for_the_third_axis() {
    let mut d = layout();
    for (name, y) in [("A", -2000.), ("J", -2000.), ("B", 0.)] {
        q(get(&mut d, name), "y", y, "mm");
    }
    let before = Model::from_records(d).unwrap();
    let mut angle = rotate_at_origin(90.);
    angle["axis"] = json!({"x":0.,"y":1.,"z":0.});
    for actor in AUTHORS {
        let moved = changed(&before, actor, &request(angle.clone()));
        for (key, want) in [("A", -1.), ("J", -11.), ("B", -11.)] {
            let new = moved.get(key).unwrap();
            close(num(new, "x", "mm"), 3000.);
            close(num(new, "z", "m"), want);
            assert_eq!(new.fields["y"], before.get(key).unwrap().fields["y"]);
        }
    }
}

#[test]
fn partitioning_a_mixed_wind_action_does_not_assert_a_new_empty_exposure() {
    let mut d = inertial_and_wind();
    list(get(&mut d, "wind"), "elements", &["run"]);
    list(get(&mut d, "wind"), "spans", &["fixed-span"]);
    let before = Model::from_records(d).unwrap();
    let ops = catalogue();
    for actor in AUTHORS {
        let moved = changed(&before, actor, &request(turn()));
        assert_eq!(
            moved.get("wind").unwrap().list("spans").unwrap(),
            ["fixed-span"]
        );
        assert!(moved.get("wind").unwrap().list("elements").is_none());
        assert_eq!(
            moved.get("run:wind").unwrap().list("elements").unwrap(),
            ["run"]
        );
        assert!(moved.get("run:wind").unwrap().list("spans").is_none());
        let mut ed = Editor::new(&ops, moved, ()).unwrap();
        let clear = json!({"id":"clear","operation":"update_load","arguments":{"target":"wind","record":"wind_load","values":{},"remove":["spans"]}});
        assert!(reject(&mut ed, actor, &clear).contains("exposure"));
        let explicit = json!({"id":"empty","operation":"update_load","arguments":{"target":"wind","record":"wind_load","values":{"elements":[]},"remove":["spans"]}});
        apply(&mut ed, actor, &explicit);
        assert_eq!(
            ed.model().get("wind").unwrap().list("elements"),
            Some(&[][..])
        );
    }
}

#[test]
fn a_branch_connection_cannot_collapse_when_an_incident_run_moves() {
    for kind in ["tee", "branch", "olet"] {
        let mut d = layout();
        let mut fitting = row(kind, "fitting");
        text(&mut fitting, "from_node", "X");
        text(&mut fitting, "to_node", "Y");
        text(&mut fitting, "branch_node", "J");
        d.records.extend([node("Y", [20., 3., 5.]), fitting]);
        let original = Model::from_records(d.clone()).unwrap();
        for actor in AUTHORS {
            let moved = changed(&original, actor, &single("run", offset(1., 0., 0., "m")));
            assert_eq!(moved.get("fitting"), original.get("fitting"));
        }
        refuses(
            &original,
            &single("run", offset(9., 5., 2., "m")),
            "fitting",
        );
        if kind != "tee" {
            d.records.push(node("offshoot", [10., 40., 30.]));
            text(get(&mut d, "fitting"), "branch_node", "offshoot");
            text(get(&mut d, "fitting"), "run_node", "J");
            refuses(
                &Model::from_records(d).unwrap(),
                &single("run", offset(-1., 42., 27., "m")),
                "fitting",
            );
        }
    }
}

#[test]
fn a_rigid_edit_keeps_a_genuine_empty_exposure_answer_and_refuses_empty_intervals() {
    let mut d = inertial_and_wind();
    list(get(&mut d, "wind"), "elements", &[]);
    let original = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let after = changed(&original, actor, &request(turn()));
        for id in ["wind", "run:wind"] {
            assert_eq!(
                after.get(id).unwrap().fields["elements"],
                original.get("wind").unwrap().fields["elements"]
            );
        }
    }
    for (start, end) in [(3000., 3.), (10000., 10.)] {
        let mut d = layout();
        let mut band = row("distributed_load", "empty");
        text(&mut band, "element", "run");
        q(&mut band, "start", start, "mm");
        q(&mut band, "end", end, "m");
        d.records.push(band);
        refuses(
            &Model::from_records(d).unwrap(),
            &request(turn()),
            "start before its end",
        );
    }
}

#[test]
fn moving_an_incident_run_checks_resolved_connections_and_leaves_unanswered_drafts_alone() {
    let mut d = layout();
    let mut other = row("branch", "other");
    text(&mut other, "from_node", "J");
    text(&mut other, "to_node", "X");
    text(&mut other, "branch_node", "untagged");
    text(&mut other, "run_node", "unknown");
    let mut joint = row("expansion_joint", "partial");
    text(&mut joint, "replaces_span", "run");
    text(&mut joint, "from_node", "J");
    d.records.extend([
        other,
        joint,
        row("node", "unknown"),
        row("node", "untagged"),
    ]);
    for side in [false, true] {
        if side {
            vector(get(&mut d, "untagged"), "", [1., 7., 3.], "m");
        }
        let before = Model::from_records(d.clone()).unwrap();
        for actor in AUTHORS {
            let after = changed(&before, actor, &request(offset(0., 5., 0., "m")));
            for id in ["unknown", "untagged", "partial", "other"] {
                assert_eq!(after.get(id), before.get(id));
            }
        }
        refuses(
            &before,
            &request(turn()),
            "leave branch other facing the old way",
        );
    }
    q(get(&mut d, "untagged"), "z", f64::from_bits(1), "mm");
    refuses(
        &Model::from_records(d).unwrap(),
        &request(turn()),
        "untagged.z",
    );
    let mut d = layout();
    get(&mut d, "guide").fields.remove("direction_z");
    refuses(
        &Model::from_records(d).unwrap(),
        &request(turn()),
        "complete nonzero direction",
    );
}

#[test]
fn the_editor_rechecks_unchanged_fittings_at_a_moved_auxiliary_node() {
    for link in ["centre", "tangent"] {
        let mut d = layout();
        let mut fitting = row("bend", "span");
        text(&mut fitting, "from_node", "X");
        text(&mut fitting, "to_node", "remote");
        text(&mut fitting, link, "J");
        q(&mut fitting, "radius", 1., "m");
        q(&mut fitting, "angle", 180., "deg");
        let mut point = row("point_load", "original-action");
        text(&mut point, "element", "span");
        q(&mut point, "distance", 4., "m");
        d.records
            .extend([node("remote", [14., 3., 5.]), fitting, point]);
        refuses(
            &Model::from_records(d).unwrap(),
            &request(turn()),
            "original-action.distance",
        );
    }
}

#[test]
fn a_transform_does_not_revalidate_disconnected_draft_geometry() {
    let mut d = layout();
    let mut isolated = pipe("unrelated", "left", "right");
    isolated.fields.remove("line");
    d.records.extend([
        node("left", [100., 0., 0.]),
        node("right", [100., 0., 0.]),
        isolated,
    ]);
    let before = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let after = changed(&before, actor, &request(turn()));
        assert_eq!(after.get("unrelated"), before.get("unrelated"));
        assert_eq!(after.get("left"), before.get("left"));
        assert_eq!(after.get("right"), before.get("right"));
    }
}

#[test]
fn a_rotation_cannot_reenter_the_component_along_its_axis_or_drop_its_pending_mark() {
    let ops = catalogue();
    for (writer, mover) in [
        (Author::Person, Author::Assistant),
        (Author::Assistant, Author::Person),
    ] {
        let mut d = inertial_and_wind();
        vector(get(&mut d, "pull"), "eccentricity", [0., 0., 250.], "mm");
        let mut editor = Editor::new(&ops, Model::from_records(d).unwrap(), ()).unwrap();
        let force = json!({"id":"f","operation":"update_load","arguments":{"target":"pull",
            "values":{"force_z":{"value":-400.,"unit":"N"},"moment_z":{"value":7.,"unit":"N*m"}}}});
        let seismic = json!({"id":"s","operation":"update_load","arguments":{"target":"quake","record":"seismic_load",
            "values":{"acceleration_z":{"value":0.75,"unit":"m/s^2"}}}});
        let note = json!({"id":"note","operation":"set_source_note","arguments":{"target":"pull","field":"force_z","note":"Axial datum"}});
        apply(&mut editor, writer, &json!([force, seismic, note]));
        let before = editor.model().clone();
        for (motion, prefix) in [(request(turn()), ""), (copy_run(turn(), "c"), "c-run:")] {
            let moved = changed(&before, mover, &motion);
            let pull = moved.get(&format!("{prefix}pull")).unwrap();
            let quake = moved
                .get(if prefix.is_empty() {
                    "run:quake"
                } else {
                    "c-run:quake"
                })
                .unwrap();
            for (prior, after, key) in [
                ("pull", pull, "force_z"),
                ("pull", pull, "moment_z"),
                ("quake", quake, "acceleration_z"),
            ] {
                let existing = &before.get(prior).unwrap().fields[key];
                assert_eq!(after.entered(key), before.get(prior).unwrap().entered(key));
                if prefix.is_empty() || writer == Author::Assistant {
                    assert_eq!(&after.fields[key], existing);
                }
            }
            assert_eq!(
                pull.fields["force_x"]
                    .entered
                    .as_ref()
                    .unwrap()
                    .source
                    .author,
                mover
            );
        }
    }
}

#[test]
fn a_wide_interval_keeps_its_unchanged_imported_start_when_its_end_rounds_down() {
    let mut d = layout();
    d.records.retain(|r| r.kind != "support");
    vector(get(&mut d, "A"), "", [1., -2., 3.], "m");
    vector(get(&mut d, "J"), "", [11., -2., 3.], "m");
    let mut band = row("distributed_load", "range");
    text(&mut band, "element", "run");
    text(&mut band, "axes", "model");
    q(&mut band, "x", 100., "N/m");
    q(&mut band, "start", 6., "m");
    q(&mut band, "end", 10., "m");
    band.fields
        .get_mut("start")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source
        .origin = Origin::Imported {
        file: "line.pcf".into(),
        record: "3".into(),
    };
    d.records.push(band);
    let original = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let moved = changed(&original, actor, &single("run", rotate_at_origin(10.)));
        assert_eq!(
            moved.get("range").unwrap().fields["start"],
            original.get("range").unwrap().fields["start"]
        );
    }
}

#[test]
fn a_neighbouring_pressure_region_keeps_its_position_only_port_at_the_shared_node() {
    let mut d = layout();
    let mut region = row("pressure_region", "neighbour");
    list(&mut region, "members", &["outside"]);
    list(&mut region, "terminals", &["port-j", "port-x"]);
    let mut j = node("port-j", [11., -2., 3.]);
    let mut x = node("port-x", [12., 3., 5.]);
    j.kind = "end".into();
    x.kind = "end".into();
    d.records.extend([
        region,
        j,
        x,
        node("K", [0., 0., 0.]),
        pipe("branch", "K", "X"),
    ]);
    get(&mut d, "branch").fields.remove("line");
    let ops = catalogue();
    for replaced in [false, true] {
        let mut data = d.clone();
        if replaced {
            let mut joint = row("expansion_joint", "expansion");
            text(&mut joint, "replaces_span", "outside");
            data.records.push(joint);
            list(get(&mut data, "neighbour"), "members", &["expansion"]);
        }
        let original = Model::from_records(data).unwrap();
        let connect = json!({"id":"join","operation":"reconnect_pipe_run","arguments":{
        "target":"branch","connection":{"end":"to","previous":"X","node":"J"}}});
        for actor in AUTHORS {
            for movement in [offset(0., 5., 0., "m"), turn()] {
                if replaced && movement == turn() {
                    let step = single("run", movement);
                    refuses(&original, &step, "leave expansion joint expansion facing");
                    continue;
                }
                let after = changed(&original, actor, &single("run", movement));
                assert_eq!(coordinates(&after, "port-j"), coordinates(&after, "J"));
                assert_eq!(after.get("port-x"), original.get("port-x"));
                assert_eq!(after.get("neighbour"), original.get("neighbour"));
                let mut editor = Editor::new(&ops, after, ()).unwrap();
                apply(&mut editor, actor, &connect);
                assert_eq!(
                    editor.model().get("branch").unwrap().text("to_node"),
                    Some("J")
                );
            }
            let copy = changed(&original, actor, &copy_run(turn(), "c"));
            assert_eq!(copy.get("port-j"), original.get("port-j"));
            assert!(copy.get("c-run:port-j").is_none());
        }
    }
}

#[test]
fn a_copy_keeps_a_pending_assistant_value_without_claiming_a_new_layout_carry() {
    use open_pipe_stress_operation_applier::editor::Sources;
    let mut d = layout();
    q(get(&mut d, "outside"), "insulation_thickness", 50., "mm");
    let original = Model::from_records(d).unwrap();
    let ops = catalogue();
    let key = "insulation_thickness";
    for writer in AUTHORS {
        let mut inputs = Sources::default();
        inputs.layout(&["outside", "run"]).unwrap();
        let mut editor = Editor::new(&ops, original.clone(), ())
            .unwrap()
            .with_sources(inputs);
        apply(
            &mut editor,
            writer,
            &json!({"id":"above","operation":"carry_from_above",
            "arguments":{"target":"run","field":key}}),
        );
        apply(
            &mut editor,
            writer,
            &json!({"id":"note","operation":"set_source_note",
            "arguments":{"target":"run","field":key,"note":"Insulated run"}}),
        );
        let before = editor.model().clone();
        let prior = &before.get("run").unwrap().fields[key];
        assert!(matches!(
            prior.entered.as_ref().unwrap().source.origin,
            Origin::Carried { .. }
        ));
        for copier in AUTHORS {
            let after = changed(&before, copier, &copy_run(turn(), "c"));
            assert_eq!(&after.get("run").unwrap().fields[key], prior);
            let copy = after.get("c-run").unwrap();
            assert_eq!(num(copy, key, "mm"), 50.);
            let by = &copy.fields[key].entered.as_ref().unwrap().source;
            let pending = writer == Author::Assistant || copier == Author::Assistant;
            assert_eq!(by.pending, pending);
            assert_eq!(
                by.author,
                if pending {
                    Author::Assistant
                } else {
                    Author::Person
                }
            );
            assert_eq!(
                by.origin,
                if pending {
                    Origin::EnteredByAssistant {}
                } else {
                    Origin::Entered {}
                }
            );
            assert_eq!(by.note.as_deref(), Some("Insulated run"));
            assert_eq!(by.confirmation, None);
        }
    }
}

#[test]
fn stating_a_sense_cannot_permit_an_unsigned_constant_load_to_reverse() {
    let ops = catalogue();
    let original = Model::from_records(layout()).unwrap();
    let mirror = json!({"kind":"mirror","origin":{"x":0,"y":0,"z":0,"unit":"m"},
        "normal":{"x":0,"y":0,"z":1}});
    for (actor, sense) in [
        (Author::Person, "positive"),
        (Author::Assistant, "negative"),
    ] {
        let mut editor = Editor::new(&ops, original.clone(), ()).unwrap();
        let support = create(
            "create_support",
            "h1",
            0,
            json!({"node":"J","family":"constant_effort_support",
            "hanger_type":"constant_effort_support","source_reference":"Invented hanger","restraints":["UZ"],"sense":sense,"travel":{"value":0.25,"unit":"m"},
            "constant_load":{"value":125.,"unit":"N"}}),
        );
        apply(&mut editor, actor, &support);
        for motion in [about_x(90.), mirror.clone()] {
            refuses(editor.model(), &request(motion.clone()), "constant effort");
            refuses(editor.model(), &copy_run(motion, "c"), "constant effort");
        }
        let moved = changed(editor.model(), actor, &request(about_x(-90.)));
        let h = moved.get("h1").unwrap();
        assert_eq!(h.list("restraints").unwrap(), ["UY"]);
        assert_eq!(h.text("sense"), Some(sense));
        assert_eq!(num(h, "constant_load", "N"), 125.);
    }
}

#[test]
fn the_first_axis_of_a_vector_keeps_its_units_note_and_pending_mark_on_a_roll() {
    let mut d = layout();
    vector(get(&mut d, "run"), "offset", [3., -2., 4.], "mm");
    let source = &mut get(&mut d, "run")
        .fields
        .get_mut("offset_x")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source;
    source.author = Author::Assistant;
    source.pending = true;
    source.origin = Origin::Proposed {
        proposal: "offset".to_owned(),
    };
    source.note = Some("Axial offset".to_owned());
    let before = Model::from_records(d).unwrap();
    let ops = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&ops, before.clone(), ()).unwrap();
        let receipt = apply(&mut editor, actor, &request(about_x(90.)));
        assert!(!receipt[0].entries.contains_key("offset_x"));
        let current = editor.model().get("run").unwrap();
        assert_eq!(
            current.fields["offset_x"],
            before.get("run").unwrap().fields["offset_x"]
        );
        same(components(current, "offset", "mm"), [3., -4., -2.]);
    }
}

#[test]
fn a_one_step_interval_in_different_units_stays_distinct_and_editable() {
    let ops = catalogue();
    for (angle, start, unit, end, other) in [
        (10., 10000_f64, "mm", 10., "m"),
        (124., 10000., "mm", 10., "m"),
        (72., 10., "m", 10000., "mm"),
        (10., 0.125 / 0.0254, "in", 0.125, "m"),
        (26., 0.125 / 0.0254, "in", 0.125, "m"),
        (7., 0.125 / 0.3048, "ft", 0.125, "m"),
        (77., 0.375 / 0.0254, "in", 0.375, "m"),
        (175., 0.375 / 0.0254, "in", 0.375, "m"),
        (253., 2. / 0.0254, "in", 2., "m"),
        (343., 2. / 0.0254, "in", 2., "m"),
        (309., 1. / 0.0254, "in", 1., "m"),
    ] {
        let mut d = layout();
        d.records.retain(|v| v.kind != "support" && v.id != "pull");
        list(get(&mut d, "C"), "loads", &["edge"]);
        let si = |v: f64, u: &str| match u {
            "mm" => v * 0.001,
            "in" => v * 0.0254,
            "ft" => v * 0.3048,
            "m" => v,
            _ => panic!("Unexpected unit {u}"),
        };
        vector(get(&mut d, "A"), "", [1., -2., 3.], "m");
        vector(get(&mut d, "J"), "", [1. + si(end, other), -2., 3.], "m");
        let mut band = row("distributed_load", "edge");
        text(&mut band, "element", "run");
        text(&mut band, "axes", "model");
        q(
            &mut band,
            "start",
            f64::from_bits(start.to_bits() - 1),
            unit,
        );
        q(&mut band, "end", end, other);
        q(&mut band, "x", 10., "N/m");
        d.records.push(band);
        let original = Model::from_records(d).unwrap();
        let edit = json!({"id":"change","operation":"update_load","arguments":{"target":"edge","record":"distributed_load",
            "values":{"x":{"value":12.,"unit":"N/m"}}}});
        for actor in AUTHORS {
            let mut editor = Editor::new(&ops, original.clone(), ()).unwrap();
            apply(&mut editor, actor, &edit);
            let after = changed(&original, actor, &single("run", rotate_at_origin(angle)));
            let new = after.get("edge").unwrap();
            let width = si(num(new, "end", other), other) - si(num(new, "start", unit), unit);
            assert!(
                width > 0. && width <= 8. * f64::EPSILON * si(end, other),
                "width {width}"
            );
            let mut editor = Editor::new(&ops, after, ()).unwrap();
            apply(&mut editor, actor, &edit);
        }
    }
}

#[test]
fn an_unrepresentable_translation_cannot_leave_a_load_start_before_its_member() {
    let mut d = layout();
    d.records.retain(|r| r.id != "pull");
    list(get(&mut d, "C"), "loads", &["band"]);
    q(get(&mut d, "J"), "y", -1.5, "m");
    let mut band = row("distributed_load", "band");
    text(&mut band, "element", "run");
    text(&mut band, "axes", "model");
    q(&mut band, "x", 10., "N/m");
    q(&mut band, "start", 6., "m");
    q(&mut band, "end", 10., "m");
    d.records.push(band);
    let original = Model::from_records(d).unwrap();
    refuses(
        &original,
        &single("run", offset(1e20, 0., 0., "m")),
        "precedes the start",
    );
}

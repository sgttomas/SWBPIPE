//! Partition an invented run and compare stored locations and the resultant at its root.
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

fn split() -> Value {
    json!({"operation":"split_pipe_run","id":"split","arguments":{"target":"pipe",
        "split":{"fraction":0.4,"new_node":"join","new_pipe":"tail"}}})
}
fn file_attribute(id: &str) -> KeptAttribute {
    KeptAttribute {
        id: id.into(),
        kind: AttributeKind::FreeText,
        file: "invented.pcf".into(),
        source_record: "row 12".into(),
        key: "WALL".into(),
        bytes: b" WALL  7.500 \tmm\r\n\xff\0".to_vec(),
    }
}
fn geometry() -> Draft {
    let mut data = beam::geometry(beam::properties());
    q(get(&mut data, "tip"), "x", 10000., "mm");
    let pipe = get(&mut data, "pipe");
    text(pipe, "line", "L");
    text(pipe, "number", "01");
    pipe.kept.push(file_attribute("raw"));
    let mut line = row("line", "L");
    list(&mut line, "elements", &["pipe"]);
    line.kept.push(file_attribute("drawing"));
    data.records.push(line);
    data
}
fn force(id: &str, kind: &str, distance: f64, unit: &str) -> Record {
    let mut load = row(kind, id);
    text(&mut load, "element", "pipe");
    q(&mut load, "distance", distance, unit);
    text(&mut load, "axes", "model");
    q(&mut load, "force_y", 1., "kN");
    load
}
fn loaded() -> Draft {
    let mut data = geometry();
    let mut case = row("case", "case");
    list(&mut case, "loads", &["pull"]);
    data.records
        .extend([force("pull", "point_load", 7., "m"), case]);
    data
}
fn number(r: &Record, key: &str, unit: &str) -> f64 {
    let q = r.quantity(key).unwrap();
    assert_eq!(q.unit, unit);
    q.value
}
fn close(a: f64, b: f64) {
    assert!(
        (a - b).abs() <= 2e-13 * b.abs().max(1.),
        "observed {a} expected {b}"
    );
}
fn revised(before: &Model, actor: Author) -> Model {
    let ops = catalogue();
    let mut editor = Editor::new(&ops, before.clone(), ()).unwrap();
    let step = apply(&mut editor, actor, &split());
    let after = editor.model();
    let change = &step[0];
    assert_eq!(change.target, "pipe");
    assert_eq!(change.id, "split");
    assert_eq!(change.operation, "split_pipe_run");
    assert_eq!(change.records[0].before.as_ref().unwrap().record.id, "pipe");
    let mut ids = BTreeSet::new();
    for pair in &change.records {
        let end = pair.after.as_ref().unwrap();
        assert!(ids.insert(end.record.id.clone()));
        assert_eq!(after.records().records[end.position.unwrap()], end.record);
        if let Some(old) = &pair.before {
            assert_eq!(old.record.id, end.record.id);
            assert_eq!(before.records().records[old.position.unwrap()], old.record);
            assert_ne!(old.record, end.record);
        } else {
            assert!(before.get(&end.record.id).is_none());
        }
    }
    for key in change.entries.keys() {
        let stored = after.get("pipe").unwrap().fields[key]
            .entered
            .as_ref()
            .unwrap();
        assert_eq!(&change.entries[key], stored);
    }
    assert_eq!(restore(after, change).stored(), before.stored());
    after.clone()
}

#[test]
fn a_ten_metre_pipe_keeps_one_transverse_action_and_seven_kilonewton_metres() {
    let mut data = loaded();
    let pipe = get(&mut data, "pipe");
    pipe.source.origin = Origin::Imported {
        file: "invented.pcf".into(),
        record: "row 12".into(),
    };
    pipe.fields
        .get_mut("material")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source = pipe.source.clone();
    let model = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let after = revised(&model, actor);
        let (first, tail, node) = (
            after.get("pipe").unwrap(),
            after.get("tail").unwrap(),
            after.get("join").unwrap(),
        );
        assert_eq!(
            (first.text("from_node"), first.text("to_node")),
            (Some("root"), Some("join"))
        );
        assert_eq!(
            (tail.text("from_node"), tail.text("to_node")),
            (Some("join"), Some("tip"))
        );
        assert_eq!(after.get("tip"), model.get("tip"));
        assert_eq!(after.get("root"), model.get("root"));
        assert_eq!(after.get("anchor"), model.get("anchor"));
        assert_eq!(number(node, "x", "mm"), 4000.);
        assert_eq!(number(node, "y", "in"), 0.);
        assert_eq!(number(node, "z", "m"), 0.);
        assert!(node.kept.is_empty());
        assert_eq!(first.kept, model.get("pipe").unwrap().kept);
        assert_eq!(first.source, model.get("pipe").unwrap().source);
        assert_eq!(tail.kept, vec![file_attribute("tail:raw")]);
        assert_eq!(tail.fields["material"], first.fields["material"]);
        assert_eq!(tail.text("number"), None);
        assert_eq!(first.text("number"), Some("01"));
        assert_eq!(tail.text("line"), Some("L"));
        assert_eq!(
            after.get("L").unwrap().list("elements").unwrap(),
            ["pipe", "tail"]
        );
        assert_eq!(after.get("L").unwrap().kept, model.get("L").unwrap().kept);
        assert_eq!(after.get("case"), model.get("case"));
        let actions: Vec<_> = after
            .records()
            .records
            .iter()
            .filter(|r| r.kind == "point_load")
            .collect();
        assert_eq!(actions.len(), 1);
        let action = actions[0];
        assert_eq!(action.id, "pull");
        assert_eq!(action.text("element"), Some("tail"));
        assert_eq!(number(action, "distance", "m"), 3.);
        assert_eq!(
            action.fields["force_y"],
            model.get("pull").unwrap().fields["force_y"]
        );
        let station = number(node, "x", "mm") / 1000. + number(action, "distance", "m");
        assert_eq!(station * number(action, "force_y", "kN") * 1000., 7000.);
        for entry in [
            &node.source,
            &tail.source,
            &first.fields["to_node"].entered.as_ref().unwrap().source,
            &tail.fields["from_node"].entered.as_ref().unwrap().source,
            &action.fields["element"].entered.as_ref().unwrap().source,
            &action.fields["distance"].entered.as_ref().unwrap().source,
        ] {
            assert_eq!(entry.author, actor);
            assert_eq!(entry.pending, actor == Author::Assistant);
        }
    }
}

#[test]
fn two_straight_members_keep_the_static_reaction_and_tip_displacement() {
    let before = Model::from_records(beam::loaded(1000.)).unwrap();
    for actor in AUTHORS {
        let after = revised(&before, actor);
        assert_eq!(after.get("tip-action"), before.get("tip-action"));
        for mode in [
            PreviewSolverMode::SparseInteractive,
            PreviewSolverMode::DenseScrutiny,
        ] {
            let result =
                |m: &Model| serde_json::to_value(solve_straight_model(m, mode).unwrap()).unwrap();
            let original = result(&before);
            let divided = result(&after);
            assert_eq!(divided["status"]["mechanics"], "MECHANICS_SOLVED");
            let mut checked = BTreeSet::new();
            for value in original["results"].as_array().unwrap() {
                let id = value["id"].as_str().unwrap();
                if id.contains(":6:anchor:") || id.starts_with("result:disp:tip:") {
                    let new = divided["results"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|r| r["id"] == id)
                        .unwrap();
                    assert_eq!(value["unit"], new["unit"]);
                    close(
                        new["value"].as_f64().unwrap(),
                        value["value"].as_f64().unwrap(),
                    );
                    if id.ends_with(":6:anchor:Mz") {
                        close(new["value"].as_f64().unwrap(), -2000.);
                    }
                    assert!(checked.insert(id));
                }
            }
            assert!(checked.len() >= 12, "{checked:?}");
            for key in [
                "result:disp:tip:uy",
                "result:disp:tip:uz",
                "result:support-action:4:case:6:anchor:Mz",
                "result:support-action:4:case:6:anchor:My",
            ] {
                assert!(checked.contains(key), "{key}");
            }
        }
    }
}

#[test]
fn stations_remain_on_one_side_in_the_entered_units_and_end_factors_follow_the_outer_end() {
    let mut data = geometry();
    for (id, kind, value, unit) in [
        ("before", "point_load", 500., "mm"),
        ("at", "occasional_load", 4., "m"),
        ("after", "occasional_load", 8000., "mm"),
        ("at-root", "point_load", 0., "in"),
        ("at-far-end", "point_load", 10., "m"),
    ] {
        let mut action = force(id, kind, value, unit);
        q(&mut action, "moment_z", 125., "N*m");
        for (axis, v) in [("x", 12.), ("y", -18.), ("z", 3.)] {
            q(&mut action, &format!("eccentricity_{axis}"), v, "mm");
        }
        data.records.push(action);
    }
    for (id, place, m) in [
        ("a", "start", None),
        ("b", "end", None),
        ("inside", "along", Some(2.)),
        ("far", "along", Some(8.)),
    ] {
        let mut pair = row("intensification", id);
        text(&mut pair, "element", "pipe");
        text(&mut pair, "place", place);
        if let Some(d) = m {
            q(&mut pair, "distance", d, "m");
        }
        q(&mut pair, "in_plane", 1.2, "1");
        q(&mut pair, "out_of_plane", 1.4, "1");
        data.records.push(pair);
    }
    let model = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let after = revised(&model, actor);
        assert_eq!(
            after.records().records.len(),
            model.records().records.len() + 2
        );
        for id in ["before", "at", "at-root", "a", "inside"] {
            assert_eq!(after.get(id), model.get(id));
        }
        for (id, value, unit) in [
            ("after", 4000., "mm"),
            ("at-far-end", 6., "m"),
            ("far", 4., "m"),
        ] {
            let item = after.get(id).unwrap();
            assert_eq!(item.text("element"), Some("tail"));
            assert_eq!(number(item, "distance", unit), value);
            for (key, field) in &model.get(id).unwrap().fields {
                if key != "distance" && key != "element" {
                    assert_eq!(&item.fields[key], field);
                }
            }
        }
        assert_eq!(after.get("b").unwrap().text("element"), Some("tail"));
    }
}

fn band(id: &str, range: Option<(f64, f64)>) -> Record {
    let mut row = row("distributed_load", id);
    text(&mut row, "element", "pipe");
    text(&mut row, "axes", "local");
    set(&mut row, "occasional", Datum::Flag(true));
    q(&mut row, "y", 150., "N/m");
    if let Some((a, b)) = range {
        q(&mut row, "start", 1000. * a, "mm");
        q(&mut row, "end", b, "m");
    }
    row
}

#[test]
fn distributed_segments_preserve_every_resultant_and_their_case_and_snubber_lists() {
    let mut data = geometry();
    let areas = [
        ("left", Some((1., 3.))),
        ("up-to", Some((1., 4.))),
        ("from", Some((4., 7.))),
        ("right", Some((8., 9.))),
        ("crossing", Some((2., 9.))),
        ("entire", None),
    ];
    let mut ids = Vec::new();
    for (id, range) in areas {
        data.records.push(band(id, range));
        ids.push(id);
    }
    for name in ["one", "two"] {
        let mut case = row("case", name);
        list(&mut case, "loads", &ids);
        list(&mut case, "resisted_loads", &["entire", "crossing", "from"]);
        case.fields.get_mut("resisted_loads").unwrap().offered =
            Some(Datum::List(vec!["crossing".into(), "right".into()]));
        data.records.push(case);
    }
    let before = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let after = revised(&before, actor);
        for name in ["one", "two"] {
            let case = after.get(name).unwrap();
            assert_eq!(
                case.list("loads").unwrap(),
                [
                    "left",
                    "up-to",
                    "from",
                    "right",
                    "crossing",
                    "tail:crossing",
                    "entire",
                    "tail:entire"
                ]
            );
            assert_eq!(
                case.list("resisted_loads").unwrap(),
                ["entire", "tail:entire", "crossing", "tail:crossing", "from"]
            );
            assert_eq!(
                case.fields["resisted_loads"].offered,
                Some(Datum::List(vec![
                    "crossing".into(),
                    "tail:crossing".into(),
                    "right".into()
                ]))
            );
            assert_eq!(
                case.fields["loads"].entered.as_ref().unwrap().source.author,
                actor
            );
        }
        for (id, range) in areas {
            let (a, b) = range.unwrap_or((0., 10.));
            let mut force = 0.;
            let mut moment = 0.;
            for r in after
                .records()
                .records
                .iter()
                .filter(|r| r.id == id || r.id == format!("tail:{id}"))
            {
                let (start, length) = match r.text("element").unwrap() {
                    "pipe" => (0., 4.),
                    "tail" => (4., 6.),
                    _ => unreachable!(),
                };
                let (s, e) = if range.is_some() {
                    (
                        start + number(r, "start", "mm") / 1000.,
                        start + number(r, "end", "m"),
                    )
                } else {
                    assert!(r.entered("start").is_none() && r.entered("end").is_none());
                    (start, start + length)
                };
                assert!(s >= a && s < e && e <= b);
                assert_eq!(r.fields["y"], before.get(id).unwrap().fields["y"]);
                assert_eq!(r.text("axes"), Some("local"));
                let f = number(r, "y", "N/m") * (e - s);
                force += f;
                moment += f * (s + e) / 2.;
            }
            assert_eq!(force, 150. * (b - a));
            assert_eq!(moment, 75. * (b * b - a * a));
        }
        assert_eq!(after.get("left"), before.get("left"));
        assert_eq!(after.get("up-to"), before.get("up-to"));
        assert_eq!(number(after.get("from").unwrap(), "start", "mm"), 0.);
        assert_eq!(number(after.get("crossing").unwrap(), "end", "m"), 4.);
        assert_eq!(number(after.get("tail:crossing").unwrap(), "end", "m"), 5.);
    }
}

fn exposure(id: &str, lo: f64, hi: f64) -> Record {
    let mut r = row("wind_span", id);
    text(&mut r, "element", "pipe");
    q(&mut r, "start_fraction", lo, "1");
    q(&mut r, "end_fraction", hi, "1");
    r
}

#[test]
fn partial_and_whole_wind_exposures_and_element_lists_retain_the_original_lengths() {
    let mut data = geometry();
    let areas = [("l", 0.1, 0.2), ("m", 0.3, 0.7), ("r", 0.8, 0.9)];
    for (id, a, b) in areas {
        data.records.push(exposure(id, a, b));
    }
    for id in ["upstream", "crosswind"] {
        let mut load = row("wind_load", id);
        list(&mut load, "spans", &["l", "m", "r"]);
        data.records.push(load);
    }
    for kind in [
        "weight_load",
        "seismic_load",
        "temperature_load",
        "pressure_load",
        "wind_load",
    ] {
        let mut load = row(kind, kind);
        list(&mut load, "elements", &["pipe"]);
        data.records.push(load);
    }
    let before = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let after = revised(&before, actor);
        for kind in [
            "weight_load",
            "seismic_load",
            "temperature_load",
            "pressure_load",
            "wind_load",
        ] {
            let element = after.get(kind).unwrap();
            assert_eq!(element.list("elements").unwrap(), ["pipe", "tail"]);
        }
        for id in ["upstream", "crosswind"] {
            assert_eq!(
                after.get(id).unwrap().list("spans").unwrap(),
                ["l", "m", "tail:m", "r"]
            );
        }
        for (id, start, end, m0, m1) in [
            ("l", 0.25, 0.5, 1., 2.),
            ("m", 0.75, 1., 3., 4.),
            ("tail:m", 0., 0.5, 4., 7.),
            ("r", 2. / 3., 5. / 6., 8., 9.),
        ] {
            let piece = after.get(id).unwrap();
            let f = number(piece, "start_fraction", "1");
            let g = number(piece, "end_fraction", "1");
            close(f, start);
            close(g, end);
            let (x, l) = match piece.text("element").unwrap() {
                "pipe" => (0., 4.),
                "tail" => (4., 6.),
                _ => unreachable!(),
            };
            close(x + l * f, m0);
            close(x + l * g, m1);
        }
    }
}

#[test]
fn operating_and_test_assignments_keep_same_element_reuse_even_if_the_consumer_comes_first() {
    let mut data = geometry();
    let mut operating = row("operating_values", "run");
    text(&mut operating, "element", "pipe");
    text(&mut operating, "condition", "hot");
    q(&mut operating, "temperature", 125., "degC");
    q(&mut operating, "pressure", 2.25, "bar");
    q(&mut operating, "contents_density", 930., "kg/m^3");
    let mut test = row("test_values", "trial");
    text(&mut test, "case", "hydro");
    text(&mut test, "element", "pipe");
    let links = ["reuse_pressure", "reuse_contents", "reuse_temperature"];
    for key in links {
        text(&mut test, key, "run");
    }
    data.records.extend([
        test,
        operating,
        row("condition", "hot"),
        row("case", "hydro"),
        row("node", "tail:run"),
    ]);
    let before = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let after = revised(&before, actor);
        for id in ["trial", "run", "hydro", "hot", "tail:run"] {
            assert_eq!(after.get(id), before.get(id));
        }
        let assignment = after.get("tail:run:").unwrap();
        assert_eq!(assignment.text("condition"), Some("hot"));
        assert_eq!(assignment.text("element"), Some("tail"));
        assert_eq!(assignment.source.author, actor);
        for key in ["temperature", "pressure", "contents_density"] {
            assert_eq!(
                assignment.fields[key],
                before.get("run").unwrap().fields[key]
            );
        }
        let values = after.get("tail:trial").unwrap();
        assert_eq!(values.text("case"), Some("hydro"));
        assert_eq!(values.text("element"), Some("tail"));
        for key in links {
            assert_eq!(values.text(key), Some(assignment.id.as_str()));
            assert_eq!(
                values.fields[key].entered.as_ref().unwrap().source.author,
                actor
            );
        }
    }
}

fn terminal(id: &str, node: &str, link: bool) -> Record {
    let mut r = row("end", id);
    text(&mut r, "node", node);
    if link {
        text(&mut r, "element", "pipe");
    }
    r
}

#[test]
fn pressure_terminals_keep_their_locations_and_a_lumped_weight_is_never_doubled() {
    let mut data = geometry();
    let pipe = get(&mut data, "pipe");
    list(pipe, "ends", &["outlet", "inlet", "by-position"]);
    q(pipe, "component_weight", 55., "kg");
    q(pipe, "added_weight", -15., "N/m");
    q(pipe, "entered_weight", 0.75, "kg/m");
    for (axis, v) in [("x", 3.), ("y", 0.5), ("z", -0.5)] {
        q(pipe, &format!("centre_of_gravity_{axis}"), v, "m");
    }
    let mut region = row("pressure_region", "region");
    list(&mut region, "members", &["pipe"]);
    list(&mut region, "terminals", &["outlet", "inlet"]);
    let mut by_position = row("end", "by-position");
    for (key, value) in [("x", 10.), ("y", 0.), ("z", 0.)] {
        q(&mut by_position, key, value, "m");
    }
    let mut inlet = terminal("inlet", "root", true);
    inlet.fields.remove("node");
    for key in ["x", "y", "z"] {
        q(&mut inlet, key, 0., "m");
    }
    data.records.extend([
        region,
        terminal("outlet", "tip", true),
        inlet,
        by_position,
        terminal("unlisted", "tip", true),
        terminal("other", "tip", false),
    ]);
    let before = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let after = revised(&before, actor);
        let first = after.get("pipe").unwrap();
        let second = after.get("tail").unwrap();
        assert_eq!(first.list("ends").unwrap(), ["inlet"]);
        assert_eq!(second.list("ends").unwrap(), ["outlet", "by-position"]);
        for name in ["other", "inlet", "by-position"] {
            assert_eq!(after.get(name), before.get(name));
        }
        for name in ["outlet", "unlisted"] {
            let end = after.get(name).unwrap();
            assert_eq!(end.text("node"), Some("tip"));
            assert_eq!(end.text("element"), Some("tail"));
        }
        let region = after.get("region").unwrap();
        assert_eq!(region.list("members").unwrap(), ["pipe", "tail"]);
        assert_eq!(
            region.fields["terminals"],
            before.get("region").unwrap().fields["terminals"]
        );
        for key in [
            "component_weight",
            "centre_of_gravity_x",
            "centre_of_gravity_y",
            "centre_of_gravity_z",
        ] {
            assert_eq!(first.fields[key], before.get("pipe").unwrap().fields[key]);
            assert!(second.entered(key).is_none());
        }
        for key in ["added_weight", "entered_weight"] {
            assert_eq!(first.fields[key], second.fields[key]);
        }
    }
}

fn rollback(before: &Model, step: &Value, part: &str) {
    let ops = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&ops, before.clone(), ()).unwrap();
        let msg = reject(&mut editor, actor, step);
        assert!(msg.contains(part), "{msg} expected {part}");
        let prior = json!({"id":"rename","operation":"rename_node","arguments":{"target":"root","values":{"name":"base"}}});
        let second = reject(&mut editor, actor, &json!([prior, step]));
        assert_eq!(msg, second);
    }
}

#[test]
fn both_actors_must_use_a_real_cut_new_identities_and_no_synthetic_import() {
    let before = Model::from_records(loaded()).unwrap();
    for (key, value, part) in [
        ("fraction", json!(0.), "strictly"),
        ("fraction", json!(1.), "strictly"),
        ("fraction", json!(1.5), "strictly"),
        ("fraction", json!(-0.01), "strictly"),
        ("fraction", json!(1e-300), "chord"),
        ("fraction", json!(0.9999999999999999), "chord"),
        ("new_node", json!("root"), "already in use"),
        ("new_node", json!("raw"), "already in use"),
        ("new_pipe", json!("drawing"), "already in use"),
        ("new_pipe", json!("L"), "already in use"),
        ("new_node", json!("pipe"), "distinct"),
        ("new_node", json!("tail"), "distinct"),
        ("new_pipe", json!("  "), "distinct"),
        ("new_node", json!(" join "), "distinct"),
        ("new_pipe", json!({"id":"fake","kept":[]}), "Batch"),
        ("origin", json!("imported"), "Batch"),
        ("kept", json!([]), "Batch"),
        ("file", json!("invented.pcf"), "Batch"),
        ("approval", json!(true), "Batch"),
    ] {
        let mut v = split();
        v["arguments"]["split"][key] = value;
        rollback(&before, &v, part);
    }
    for wrong in ["tip", "absent"] {
        let mut v = split();
        v["arguments"]["target"] = json!(wrong);
        rollback(&before, &v, "Unknown pipe");
    }
    let ops = catalogue();
    for actor in AUTHORS {
        let mut editor = Editor::new(&ops, before.clone(), ()).unwrap();
        for key in ["pipe", "tail"] {
            let attempted = json!({"id":"change","operation":"set_field","arguments":{"target":key,
                "record":"pipe","values":{"kept":[]}}});
            reject(&mut editor, actor, &json!([split(), attempted]));
        }
        let later = call("delete_node", "join");
        reject(&mut editor, actor, &json!([split(), later]));
        for value in ["NaN", "1e999", "-0.0", "null", "1.00000000000000000000001"] {
            let wire = split().to_string().replace("0.4", value);
            assert!(editor.check(actor, "bad", &wire).is_err());
            assert!(editor.apply(actor, "bad", &wire).is_err());
            assert_eq!(editor.model().stored(), before.stored());
        }
    }
}

#[test]
fn an_impossible_partition_is_refused_before_any_piece_is_published() {
    for problem in [
        "replaced",
        "incomplete",
        "wrong-end",
        "other-owner",
        "unplaced",
        "missing-place",
        "branch",
        "orphan",
        "start",
        "end",
        "inverted",
        "invalid-force",
        "extreme",
        "wind",
        "second-child",
    ] {
        let mut data = geometry();
        let expected = match problem {
            "replaced" => {
                let mut j = row("expansion_joint", "joint");
                text(&mut j, "replaces_span", "pipe");
                data.records.push(j);
                "Joint joint"
            }
            "incomplete" => {
                get(&mut data, "tip").fields.remove("z");
                "tip.z"
            }
            "wrong-end" => {
                data.records.extend([
                    row("node", "elsewhere"),
                    terminal("lost", "elsewhere", true),
                ]);
                "Locate end lost"
            }
            "other-owner" => {
                let mut e = terminal("foreign", "tip", false);
                text(&mut e, "element", "other");
                get(&mut data, "pipe").fields.remove("number");
                list(get(&mut data, "pipe"), "ends", &["foreign"]);
                data.records.extend([row("pipe", "other"), e]);
                "different element"
            }
            "unplaced" => {
                let mut e = row("end", "lost");
                text(&mut e, "element", "pipe");
                data.records.push(e);
                "lost.x"
            }
            "missing-place" | "branch" => {
                let mut e = row("intensification", "pair");
                text(&mut e, "element", "pipe");
                if problem == "branch" {
                    text(&mut e, "place", "branch");
                }
                data.records.push(e);
                "pair"
            }
            "orphan" => {
                let mut action = force("orphan", "point_load", 0., "m");
                action.fields.remove("distance");
                data.records.push(action);
                "orphan.distance"
            }
            "start" | "end" => {
                let mut load = band("patch", Some((0., 3.)));
                load.fields.remove(problem);
                data.records.push(load);
                "patch"
            }
            "inverted" => {
                data.records.push(band("patch", Some((9., 8.))));
                "patch"
            }
            "invalid-force" => {
                data.records.push(force("f", "point_load", -0.01, "m"));
                "f.distance"
            }
            "extreme" => {
                data.records.push(force("f", "point_load", 10.001, "m"));
                "f.distance"
            }
            "wind" => {
                data.records.push(exposure("wrong", 0.3, 1.1));
                "wrong"
            }
            _ => {
                data.records.push(band("patch", Some((3., 11.))));
                "tail:patch"
            }
        };
        rollback(&Model::from_records(data).unwrap(), &split(), expected);
    }
}

#[test]
fn the_cut_is_applied_once_per_request_and_a_second_cut_keeps_the_same_physical_load() {
    let before = Model::from_records(loaded()).unwrap();
    let ops = catalogue();
    for actor in AUTHORS {
        let mut other = split();
        other["id"] = json!("second");
        other["arguments"] =
            json!({"target":"tail","split":{"new_node":"J2","new_pipe":"T2","fraction":0.25}});
        let mut editor = Editor::new(&ops, before.clone(), ()).unwrap();
        reject(&mut editor, actor, &json!([other, split()]));
        let changes = apply(&mut editor, actor, &json!([split(), other]));
        let after = editor.model();
        assert_eq!(
            after.get("L").unwrap().list("elements").unwrap(),
            ["pipe", "tail", "T2"]
        );
        assert_eq!(number(after.get("J2").unwrap(), "x", "mm"), 5500.);
        assert_eq!(after.get("pull").unwrap().text("element"), Some("T2"));
        assert_eq!(number(after.get("pull").unwrap(), "distance", "m"), 1.5);
        assert_eq!(
            after.get("T2").unwrap().kept,
            vec![file_attribute("T2:tail:raw")]
        );
        let first = restore(after, &changes[1]);
        assert_eq!(restore(&first, &changes[0]).stored(), before.stored());
    }
}

#[test]
fn a_cut_handles_nearby_actions_wind_boundaries_and_unrelated_unfinished_records() {
    let mut data = geometry();
    data.records.extend([
        exposure("initial", 0., 0.4),
        exposure("final", 0.4, 1.),
        force("near", "point_load", 4.5, "m"),
        band("near-left", Some((3.5, 4.125))),
        band("near-right", Some((4.25, 4.5))),
        row("pipe", "draft"),
    ]);
    let mut other = row("distributed_load", "unrelated");
    text(&mut other, "element", "draft");
    data.records.push(other);
    let before = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let after = revised(&before, actor);
        assert_eq!(after.get("unrelated"), before.get("unrelated"));
        assert_eq!(after.get("near").unwrap().text("element"), Some("tail"));
        assert_eq!(number(after.get("near").unwrap(), "distance", "m"), 0.5);
        assert_eq!(
            number(after.get("tail:near-left").unwrap(), "end", "m"),
            0.125
        );
        assert_eq!(
            number(after.get("near-right").unwrap(), "start", "mm"),
            250.
        );
        for (id, side) in [("initial", "pipe"), ("final", "tail")] {
            let span = after.get(id).unwrap();
            assert_eq!(span.text("element"), Some(side));
            assert_eq!(number(span, "start_fraction", "1"), 0.);
            assert_eq!(number(span, "end_fraction", "1"), 1.);
            assert!(after.get(&format!("tail:{id}")).is_none());
        }
    }
}

#[test]
fn an_unresolved_boundary_is_never_silently_replaced_by_a_full_span() {
    for key in ["start", "end", "start_fraction", "end_fraction"] {
        let mut data = geometry();
        let mut load = if key.ends_with("fraction") {
            exposure("bounded", 0.2, 0.6)
        } else {
            band("bounded", Some((1., 7.)))
        };
        load.fields.remove(key);
        data.records.push(load);
        rollback(
            &Model::from_records(data).unwrap(),
            &split(),
            &format!("bounded.{key}"),
        );
    }
    let mut data = geometry();
    let pipe = get(&mut data, "pipe");
    list(pipe, "ends", &["neither"]);
    data.records.extend([
        row("node", "different"),
        terminal("neither", "different", false),
    ]);
    rollback(
        &Model::from_records(data).unwrap(),
        &split(),
        "Locate end neither",
    );
    let mut data = geometry();
    q(get(&mut data, "tip"), "x", 5e-321, "mm");
    q(get(&mut data, "tip"), "z", 1., "m");
    rollback(&Model::from_records(data).unwrap(), &split(), "join.x");
}

#[test]
fn a_sloping_pipe_keeps_exact_dyadic_coordinates_in_its_mixed_input_units() {
    let mut data = geometry();
    for (axis, value, unit) in [("x", 1250., "mm"), ("y", -5., "in"), ("z", 7., "m")] {
        q(get(&mut data, "root"), axis, value, unit);
    }
    for (axis, value, unit) in [("x", 5250., "mm"), ("y", 7., "in"), ("z", -9., "m")] {
        q(get(&mut data, "tip"), axis, value, unit);
    }
    let ops = catalogue();
    let mut cut = split();
    cut["arguments"]["split"]["fraction"] = json!(0.25);
    for actor in AUTHORS {
        let before = Model::from_records(data.clone()).unwrap();
        let mut editor = Editor::new(&ops, before.clone(), ()).unwrap();
        let changes = apply(&mut editor, actor, &cut);
        let join = editor.model().get("join").unwrap();
        assert_eq!(number(join, "x", "mm"), 2250.);
        assert_eq!(number(join, "y", "in"), -2.);
        assert_eq!(number(join, "z", "m"), 3.);
        assert_eq!(
            restore(editor.model(), &changes[0]).stored(),
            before.stored()
        );
        let mut mixed = data.clone();
        q(get(&mut mixed, "tip"), "x", 5.25, "m");
        q(get(&mut mixed, "tip"), "z", -9000., "mm");
        let mut editor = Editor::new(&ops, Model::from_records(mixed).unwrap(), ()).unwrap();
        apply(&mut editor, actor, &cut);
        assert_eq!(editor.model().get("join").unwrap(), join);
    }
}

#[test]
fn a_position_only_terminal_can_be_in_different_units_from_its_outer_node() {
    let mut data = geometry();
    q(get(&mut data, "tip"), "x", 3., "ft");
    let mut end = row("end", "port");
    text(&mut end, "element", "pipe");
    q(&mut end, "x", 0.9144, "m");
    q(&mut end, "y", 0., "mm");
    q(&mut end, "z", -0., "in");
    data.records.push(end);
    list(get(&mut data, "pipe"), "ends", &["port"]);
    let before = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let after = revised(&before, actor);
        assert_eq!(after.get("pipe").unwrap().list("ends"), Some(&[][..]));
        assert_eq!(after.get("tail").unwrap().list("ends").unwrap(), ["port"]);
        assert_eq!(after.get("port").unwrap().text("element"), Some("tail"));
        for key in ["x", "y", "z"] {
            assert_eq!(
                after.get("port").unwrap().fields[key],
                before.get("port").unwrap().fields[key]
            );
        }
    }
}

#[test]
fn a_station_just_inside_a_sloped_pipes_far_end_stays_inside_in_mixed_units() {
    let ops = catalogue();
    let end = 0.803_218_525_682_768_4_f64;
    let station = f64::from_bits(end.to_bits() - 1);
    assert_eq!(station, 0.803_218_525_682_768_3);
    let make = |at| {
        let mut data = geometry();
        for (key, x) in [("x", 10.), ("y", 30.), ("z", 0.)] {
            q(get(&mut data, "root"), key, 0., "in");
            q(get(&mut data, "tip"), key, x, "in");
        }
        data.records.extend([
            force("p", "point_load", at, "m"),
            band("patch", Some((0.1, at))),
        ]);
        Model::from_records(data).unwrap()
    };
    for actor in AUTHORS {
        for fraction in [0.7_f64, 0.8] {
            let mut step = split();
            step["arguments"]["split"]["fraction"] = json!(fraction);
            for at in [station, end] {
                let original = make(at);
                let mut editor = Editor::new(&ops, original.clone(), ()).unwrap();
                let actual = apply(&mut editor, actor, &step);
                let model = editor.model();
                let new = number(model.get("p").unwrap(), "distance", "m");
                let remaining = (10. - 10. * fraction).hypot(30. - 30. * fraction) * 0.0254;
                close(new, remaining - (end - at));
                if at == station {
                    assert!(new < remaining);
                }
                assert_eq!(number(model.get("tail:patch").unwrap(), "end", "m"), new);
                close(fraction * end + new, at);
                assert_eq!(restore(model, &actual[0]).stored(), original.stored());
            }
            let outside = make(f64::from_bits(end.to_bits() + 1));
            let mut editor = Editor::new(&ops, outside, ()).unwrap();
            assert!(reject(&mut editor, actor, &step).contains("beyond"));
        }
    }
}

#[test]
fn a_new_cut_boundary_never_inherits_the_original_end_note_or_confirmation() {
    for actor in AUTHORS {
        let mut data = geometry();
        let mut old = beam::source();
        if actor == Author::Assistant {
            old.origin = Origin::Imported {
                file: "invented.pcf".into(),
                record: "original".into(),
            };
        } else {
            old.author = Author::Assistant;
            old.pending = true;
            old.origin = Origin::EnteredByAssistant {};
        }
        data.records
            .extend([band("area", Some((0., 8.))), exposure("wind", 0., 1.)]);
        for (id, begin, end) in [
            ("area", "start", "end"),
            ("wind", "start_fraction", "end_fraction"),
        ] {
            for key in [begin, end] {
                let value = get(&mut data, id)
                    .fields
                    .get_mut(key)
                    .unwrap()
                    .entered
                    .as_mut()
                    .unwrap();
                value.source = old.clone();
                value.source.note = Some(format!("Original {key}"));
            }
        }
        let original = Model::from_records(data).unwrap();
        let after = revised(&original, actor);
        for (id, field) in [
            ("tail:area", "start"),
            ("area", "end"),
            ("tail:wind", "start_fraction"),
            ("wind", "end_fraction"),
        ] {
            let entry = after.get(id).unwrap().fields[field]
                .entered
                .as_ref()
                .unwrap();
            assert_eq!(entry.source.author, actor, "{id}.{field}");
            assert_eq!(entry.source.pending, actor == Author::Assistant);
            assert_eq!(entry.source.note, None);
            assert_eq!(entry.source.confirmation, None);
            assert_eq!(
                entry.source.origin,
                if actor == Author::Assistant {
                    Origin::EnteredByAssistant {}
                } else {
                    Origin::Entered {}
                }
            );
        }
        for (id, key) in [("area", "start"), ("wind", "start_fraction")] {
            assert_eq!(
                after.get(id).unwrap().fields[key],
                original.get(id).unwrap().fields[key]
            );
        }
        assert_eq!(
            after.get("tail:wind").unwrap().fields["end_fraction"],
            original.get("wind").unwrap().fields["end_fraction"]
        );
    }
}

#[test]
fn equal_cross_unit_stations_do_not_invent_a_sliver_or_an_extra_action() {
    let ops = catalogue();
    for actor in AUTHORS {
        for (span, unit, fraction, at) in [(10., "ft", 0.3, 914.4), (1., "m", 0.7, 700.)] {
            let mut data = geometry();
            for (id, x) in [("root", 0.), ("tip", span)] {
                q(get(&mut data, id), "x", x, unit);
            }
            let mut first = band("up-to", Some((0.1, 0.5)));
            q(&mut first, "end", at, "mm");
            let mut second = band("after", Some((0.5, 0.95)));
            q(&mut second, "start", at, "mm");
            let mut case = row("case", "actions");
            list(&mut case, "loads", &["up-to", "after", "at"]);
            data.records
                .extend([first, second, force("at", "point_load", at, "mm"), case]);
            let before = Model::from_records(data).unwrap();
            let mut editor = Editor::new(&ops, before.clone(), ()).unwrap();
            let mut command = split();
            command["arguments"]["split"]["fraction"] = json!(fraction);
            let steps = apply(&mut editor, actor, &command);
            let after = editor.model();
            assert_eq!(after.get("actions"), before.get("actions"));
            assert_eq!(
                after.records().records.len(),
                before.records().records.len() + 2
            );
            assert_eq!(after.get("at").unwrap().text("element"), Some("pipe"));
            assert_eq!(after.get("up-to").unwrap().text("element"), Some("pipe"));
            assert_eq!(after.get("after").unwrap().text("element"), Some("tail"));
            assert_eq!(number(after.get("after").unwrap(), "start", "mm"), 0.);
            assert_eq!(restore(after, &steps[0]).stored(), before.stored());
        }
        let mut data = geometry();
        q(get(&mut data, "root"), "x", 0., "m");
        q(get(&mut data, "tip"), "x", 10., "m");
        let x = f64::from_bits(4f64.to_bits() + 1);
        data.records.push(force("beyond", "point_load", x, "m"));
        let after = revised(&Model::from_records(data).unwrap(), actor);
        assert_eq!(after.get("beyond").unwrap().text("element"), Some("tail"));
        assert_eq!(
            number(after.get("beyond").unwrap(), "distance", "m"),
            x - 4.
        );
    }
}

#[test]
fn a_mixed_unit_tip_load_and_a_distributed_draft_survive_without_new_answers() {
    let ops = catalogue();
    for actor in AUTHORS {
        for (start, unit, end, other, length, scale) in [
            (0., "ft", 3., "ft", 914.4, "mm"),
            (0., "ft", 12., "ft", 3657.6, "mm"),
            (1000., "mm", 1.01, "m", 0.01, "m"),
        ] {
            let mut data = geometry();
            q(get(&mut data, "root"), "x", start, unit);
            q(get(&mut data, "tip"), "x", end, other);
            let mut draft = band("draft", Some((0., 1.)));
            q(&mut draft, "end", length, scale);
            draft.fields.remove("axes");
            draft.fields.remove("y");
            let mut pair = row("intensification", "tip-pair");
            text(&mut pair, "element", "pipe");
            text(&mut pair, "place", "along");
            q(&mut pair, "distance", length, scale);
            data.records
                .extend([force("pull", "point_load", length, scale), draft, pair]);
            let before = Model::from_records(data).unwrap();
            let mut editor = Editor::new(&ops, before.clone(), ()).unwrap();
            let mut command = split();
            command["arguments"]["split"]["fraction"] = json!(0.7);
            let steps = apply(&mut editor, actor, &command);
            let after = editor.model();
            for (id, key) in [
                ("pull", "distance"),
                ("tail:draft", "end"),
                ("tip-pair", "distance"),
            ] {
                let item = after.get(id).unwrap();
                assert_eq!(item.text("element"), Some("tail"));
                close(number(item, key, scale), length * 0.3);
            }
            for id in ["draft", "tail:draft"] {
                let item = after.get(id).unwrap();
                assert!(item.entered("axes").is_none());
                assert!(item.entered("y").is_none());
            }
            assert_eq!(restore(after, &steps[0]).stored(), before.stored());
        }
    }
}

#[test]
fn a_shallow_slope_remains_splittable_far_from_the_drawing_origin() {
    let ops = catalogue();
    for actor in AUTHORS {
        for (offset, run, rise, unit, elevation) in [
            (50., 0.2, 0.002, "m", "m"),
            (500., 0.5, 0.01, "m", "m"),
            (1000., 3., 1., "ft", "in"),
            (-2500., 1.25, 0.3, "m", "m"),
            (5000., 5., 0.01, "m", "m"),
        ] {
            let mut d = geometry();
            q(get(&mut d, "root"), "x", offset, unit);
            q(get(&mut d, "root"), "z", 0., elevation);
            q(get(&mut d, "tip"), "x", offset + run, unit);
            q(get(&mut d, "tip"), "z", rise, elevation);
            let before = Model::from_records(d).unwrap();
            for fraction in [0.1, 0.25, 0.5, 0.75, 0.9] {
                let mut command = split();
                command["arguments"]["split"]["fraction"] = json!(fraction);
                let mut editor = Editor::new(&ops, before.clone(), ()).unwrap();
                let receipt = apply(&mut editor, actor, &command);
                let after = editor.model();
                let join = after.get("join").unwrap();
                assert_eq!(
                    number(join, "x", unit),
                    offset + ((offset + run) - offset) * fraction
                );
                assert_eq!(number(join, "z", elevation), rise * fraction);
                assert_eq!(
                    after.get("tail").unwrap().kept,
                    vec![file_attribute("tail:raw")]
                );
                assert_eq!(restore(after, &receipt[0]).stored(), before.stored());
            }
        }
    }
}

#[test]
fn an_already_valid_boundary_stays_byte_identical_when_the_cut_rounds_up() {
    let mut data = geometry();
    q(get(&mut data, "root"), "x", 0., "ft");
    q(get(&mut data, "tip"), "x", 10., "ft");
    let mut area = band("area", Some((0.1, 1.)));
    q(&mut area, "end", 914.4, "mm");
    data.records
        .extend([area, force("point", "point_load", 914.4, "mm")]);
    for (id, key) in [("area", "end"), ("point", "distance")] {
        let old = &mut get(&mut data, id)
            .fields
            .get_mut(key)
            .unwrap()
            .entered
            .as_mut()
            .unwrap()
            .source;
        old.origin = Origin::Imported {
            file: "station.pcf".into(),
            record: id.into(),
        };
        old.note = Some("From file".into());
    }
    let model = Model::from_records(data).unwrap();
    let ops = catalogue();
    for actor in AUTHORS {
        let mut ed = Editor::new(&ops, model.clone(), ()).unwrap();
        let mut step = split();
        step["arguments"]["split"]["fraction"] = json!(0.3);
        let changes = apply(&mut ed, actor, &step);
        assert_eq!(ed.model().get("point"), model.get("point"));
        assert_eq!(ed.model().get("area"), model.get("area"));
        assert_eq!(restore(ed.model(), &changes[0]).stored(), model.stored());
    }
}

#[test]
fn a_different_end_unit_alone_can_produce_roundoff_at_a_cut() {
    let ops = catalogue();
    for (end, unit, fraction, cut, bound) in
        [(3., "ft", 0.5, 0.4572, 0.8), (100., "in", 0.7, 1.778, 2.1)]
    {
        let mut data = geometry();
        q(get(&mut data, "root"), "x", 0., "m");
        q(get(&mut data, "tip"), "x", end, unit);
        let mut load = band("after", Some((0., bound)));
        q(&mut load, "start", cut, "m");
        data.records.push(load);
        let before = Model::from_records(data).unwrap();
        for actor in AUTHORS {
            let mut editor = Editor::new(&ops, before.clone(), ()).unwrap();
            let mut step = split();
            step["arguments"]["split"]["fraction"] = json!(fraction);
            apply(&mut editor, actor, &step);
            let action = editor.model().get("after").unwrap();
            assert_eq!(action.text("element"), Some("tail"));
            assert_eq!(number(action, "start", "m"), 0.);
            assert!(editor.model().get("tail:after").is_none());
        }
    }
}

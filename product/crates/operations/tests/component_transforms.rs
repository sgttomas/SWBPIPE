//! Compare the stored model with independent turns, including a join at one named node.
#[path = "support/beside.rs"]
mod beside;
use beside::*;
use open_pipe_stress_canonical_json::model::{
    definition::MODEL, AttributeKind, Author, Confirmation, Datum, Draft, KeptAttribute, Model,
    Origin,
};
use open_pipe_stress_operation_applier::editor::{Editor, History, Travel};
use open_pipe_stress_product_physics::{solve_straight_model, PreviewSolverMode};
use serde_json::{json, Value};
use std::collections::BTreeSet;

fn copy(selection: &[&str], nodes: &[&str], motion: Value) -> Value {
    let mut step = turn(selection, motion);
    let run = &mut step["arguments"]["run"];
    run["mode"] = json!("copy");
    for name in selection.iter().chain(nodes) {
        run["identities"][name] = json!(format!("{name}2"));
    }
    step
}

fn exercise(before: &Model, actor: Author, step: &Value) -> Model {
    let mut history = History::new(Editor::new(&OPERATIONS, before.clone(), ()).unwrap());
    let wire = step.to_string();
    let preview = history.check(actor, "move", &wire).unwrap();
    assert_eq!(history.model().stored(), before.stored());
    let receipt = history.apply(actor, "move", &wire).unwrap();
    assert_eq!(preview, receipt);
    assert_eq!(receipt.len(), 1);
    assert_eq!(receipt[0].author, actor);
    assert_eq!(receipt[0].request, "move");
    assert_eq!(history.steps().count(), 1);
    let after = history.model().clone();
    history.travel(actor, "back", Travel::Undo).unwrap();
    assert_eq!(history.model().stored(), before.stored());
    history.travel(actor, "again", Travel::Redo).unwrap();
    assert_eq!(history.model().stored(), after.stored());
    after
}

fn stored(model: &Model, id: &str, group: &str) -> Point {
    let row = model.get(id).unwrap();
    ["x", "y", "z"].map(|axis| {
        let key = format!("{group}_{axis}");
        row.quantity(key.trim_start_matches('_')).unwrap().value
    })
}

fn near(found: Point, hand: Point) {
    let scale = hand.into_iter().fold(0_f64, f64::hypot);
    for (a, b) in found.into_iter().zip(hand) {
        assert!(
            (a - b).abs() <= 64. * f64::EPSILON * scale,
            "{found:?} versus {hand:?}"
        );
    }
}

type Map = fn(Point) -> Point;

fn motions() -> [(Value, Map, f64); 4] {
    [
        (rotate([0.; 3], Z, 90.), |[x, y, z]| [-y, x, z], 1.),
        (rotate([0.; 3], [1.; 3], 120.), |[x, y, z]| [z, x, y], 1.),
        (mirror(X), |[x, y, z]| [-x, y, z], -1.),
        (mirror([1., 1., 0.]), |[x, y, z]| [-y, -x, z], -1.),
    ]
}

fn fitting(kind: &str) -> (Draft, Vec<&'static str>) {
    let mut d = inline(kind);
    let mut nodes = vec!["F", "G"];
    if ["tee", "branch", "olet"].contains(&kind) {
        nodes.push("S");
        if kind != "tee" {
            nodes.push("H");
            d.records.push(node("H", [2.3, 0., 0.]));
            text(get(&mut d, "part"), "run_node", "H");
        }
    }
    let mut end = row("end", "port");
    text(&mut end, "node", "G");
    vector(&mut end, "", [2.6, 0., 0.], "m");
    let part = get(&mut d, "part");
    if kind == "cap" {
        text(part, "closed_end", "port");
        part.fields.remove("from_node");
        part.fields.remove("to_node");
        nodes = vec!["G"];
    } else {
        list(part, "ends", &["port"]);
        if kind == "instrument" {
            part.fields.remove("from_node");
            nodes = vec!["G"];
        }
    }
    vector(part, "offset", [2., -4., 5.], "mm");
    vector(part, "centre_of_gravity", [0.1, 0.2, -0.3], "m");
    if kind == "reducer" {
        vector(part, "eccentric_offset", [0., 25., -8.], "mm");
    }
    let mut load = row("point_load", "thrust");
    text(&mut load, "element", "part");
    text(&mut load, "axes", "model");
    vector(&mut load, "force", [60., -40., 30.], "N");
    vector(&mut load, "moment", [1., -2., -5.], "N*m");
    vector(&mut load, "eccentricity", [2., -8., 6.], "mm");
    let mut weight = row("point_load", "weight");
    text(&mut weight, "node", "G");
    text(&mut weight, "axes", "model");
    set(&mut weight, "is_weight", Datum::Flag(true));
    vector(&mut weight, "force", [0., 0., -700.], "N");
    vector(&mut weight, "eccentricity", [0.1, 0.05, 0.], "m");
    let mut stop = row("support", "stop");
    text(&mut stop, "node", nodes.last().unwrap());
    vector(&mut stop, "direction", X, "1");
    list(get(&mut d, "case"), "loads", &["pull", "thrust", "weight"]);
    d.records.extend([load, weight, end, stop]);
    (d, nodes)
}

#[test]
fn every_kind_moves_its_nodes_vectors_attachments_and_physical_actions_once() {
    let kinds = [
        "tee",
        "branch",
        "reducer",
        "valve",
        "flange",
        "rigid",
        "olet",
        "instrument",
        "cap",
        "unclassified",
    ];
    // Why: The bend and connector have dedicated arc and work-matrix tests.
    let covered: BTreeSet<_> = kinds
        .into_iter()
        .chain(["pipe", "bend", "expansion_joint"])
        .collect();
    assert_eq!(
        covered,
        MODEL.types["element_ref"]
            .of
            .iter()
            .map(String::as_str)
            .collect()
    );
    for kind in kinds {
        let (d, nodes) = fitting(kind);
        let before = Model::from_records(d).unwrap();
        for (motion, map, parity) in motions() {
            for actor in AUTHORS {
                for copying in [false, true] {
                    let step = if copying {
                        copy(&["part"], &nodes, motion.clone())
                    } else {
                        turn(&["part"], motion.clone())
                    };
                    let after = exercise(&before, actor, &step);
                    let name = |id: &str| {
                        if !copying {
                            id.to_string()
                        } else if id == "part" || nodes.contains(&id) {
                            format!("{id}2")
                        } else {
                            format!("part2:{id}")
                        }
                    };
                    for id in &nodes {
                        near(stored(&after, &name(id), ""), map(stored(&before, id, "")));
                    }
                    for (id, key) in [
                        ("part", "local_y"),
                        ("part", "offset"),
                        ("part", "centre_of_gravity"),
                        ("port", ""),
                        ("stop", "direction"),
                        ("thrust", "force"),
                        ("thrust", "eccentricity"),
                        ("weight", "eccentricity"),
                    ] {
                        near(
                            stored(&after, &name(id), key),
                            map(stored(&before, id, key)),
                        );
                    }
                    if kind == "reducer" {
                        near(
                            stored(&after, &name("part"), "eccentric_offset"),
                            map([0., 25., -8.]),
                        );
                    }
                    near(
                        stored(&after, &name("thrust"), "moment"),
                        map([1., -2., -5.]).map(|v| parity * v),
                    );
                    assert_eq!(stored(&after, &name("weight"), "force"), [0., 0., -700.]);
                    let link = |id: &str, key: &str, expected: &str| {
                        assert_eq!(
                            after.get(&name(id)).unwrap().text(key),
                            Some(name(expected).as_str()),
                            "{kind}.{key}"
                        );
                    };
                    link("thrust", "element", "part");
                    link("weight", "node", "G");
                    link("stop", "node", nodes.last().unwrap());
                    link("port", "node", "G");
                    if kind == "cap" {
                        link("part", "closed_end", "port");
                    } else {
                        assert_eq!(
                            after.get(&name("part")).unwrap().list("ends").unwrap(),
                            [name("port")]
                        );
                    }
                    for key in ["from_node", "to_node", "branch_node", "run_node"] {
                        if let Some(id) = before.get("part").unwrap().text(key) {
                            link("part", key, id);
                        }
                    }
                    let loads = after.get("case").unwrap().list("loads").unwrap();
                    assert_eq!(loads.iter().filter(|id| **id == name("thrust")).count(), 1);
                    assert_eq!(loads.iter().filter(|id| **id == name("weight")).count(), 1);
                    for id in ["first", "next", "side"] {
                        assert_eq!(before.get(id), after.get(id));
                    }
                    if copying {
                        for row in &before.records().records {
                            if row.kind != "case" {
                                assert_eq!(Some(row), after.get(&row.id));
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_copy_keeps_notes_and_pending_values_but_enters_changed_offsets_anew() {
    let (mut d, nodes) = fitting("reducer");
    let part = get(&mut d, "part");
    text(part, "number", "42");
    part.kept.push(KeptAttribute {
        id: "original".into(),
        kind: AttributeKind::FreeText,
        file: "line.pcf".into(),
        source_record: "item".into(),
        key: "SHOP".into(),
        bytes: vec![0, 255, 9],
    });
    let origin = Origin::Library {
        file: "parts.json".into(),
        version: "one".into(),
        content_sha256: "a".repeat(64),
        record: "red".into(),
    };
    for (key, source) in [
        ("eccentric_offset_y", origin.clone()),
        ("eccentric_offset_z", origin.clone()),
        (
            "centre_of_gravity_z",
            Origin::Proposed {
                proposal: "accepted".into(),
            },
        ),
    ] {
        let src = &mut part
            .fields
            .get_mut(key)
            .unwrap()
            .entered
            .as_mut()
            .unwrap()
            .source;
        src.origin = source;
        src.note = Some(key.into());
    }
    let src = &mut part
        .fields
        .get_mut("offset_z")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source;
    src.author = Author::Assistant;
    src.pending = true;
    src.origin = Origin::EnteredByAssistant {};
    let src = &mut part
        .fields
        .get_mut("local_y_z")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source;
    src.author = Author::Assistant;
    src.origin = Origin::EnteredByAssistant {};
    src.confirmation = Some(Confirmation {
        by: Author::Person,
        change: "review".into(),
    });
    let before = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        let after = exercise(&before, actor, &copy(&["part"], &nodes, mirror(Y)));
        let part = after.get("part2").unwrap();
        assert!(part.kept.is_empty() && !part.fields.contains_key("number"));
        assert_eq!(after.get("part"), before.get("part"));
        let source = |key: &str| &part.fields[key].entered.as_ref().unwrap().source;
        assert_eq!(source("eccentric_offset_z").origin, origin);
        assert_eq!(
            source("eccentric_offset_z").note.as_deref(),
            Some("eccentric_offset_z")
        );
        assert_eq!(
            source("centre_of_gravity_z").origin,
            Origin::Proposed {
                proposal: "accepted".into()
            }
        );
        assert!(source("offset_z").pending);
        assert_eq!(source("offset_z").author, Author::Assistant);
        assert!(source("local_y_z").confirmation.is_none());
        assert_eq!(source("local_y_z").author, actor);
        assert_eq!(source("eccentric_offset_y").author, actor);
        assert_eq!(source("eccentric_offset_y").note, None);
        assert_eq!(
            source("eccentric_offset_y").pending,
            actor == Author::Assistant
        );
        assert_eq!(part.quantity("eccentric_offset_y").unwrap().value, -25.);
    }
}

#[test]
fn only_the_named_endpoint_joins_and_its_existing_attachments_stay() {
    let mut d = inline("valve");
    let mut region = row("pressure_region", "live");
    let mut port = row("end", "terminal");
    text(&mut port, "element", "next");
    text(&mut port, "node", "G");
    list(&mut region, "members", &["next"]);
    list(&mut region, "terminals", &["terminal"]);
    let mut guide = row("support", "guide");
    text(&mut guide, "node", "G");
    list(&mut guide, "restraints", &["UY"]);
    let mut load = row("point_load", "at-start");
    text(&mut load, "node", "F");
    text(&mut load, "axes", "model");
    vector(&mut load, "force", Y, "N");
    text(get(&mut d, "pull"), "node", "G");
    list(get(&mut d, "case"), "loads", &["pull", "at-start"]);
    list(get(&mut d, "case"), "pressure_regions", &["live"]);
    d.records
        .extend([guide, load, region, port, node("coincident", [2.6, 0., 0.])]);
    let before = Model::from_records(d).unwrap();
    let apart = copy(&["part"], &["F", "G"], shift([0.6, 0., 0.]));
    let mut joined = apart.clone();
    let run = &mut joined["arguments"]["run"];
    run["identities"]["F"] = json!("G");
    run["join"] = json!({"source":"F","target":"G"});
    for actor in AUTHORS {
        let separate = exercise(&before, actor, &apart);
        assert_eq!(separate.get("part2").unwrap().text("from_node"), Some("F2"));
        assert_eq!(stored(&separate, "F2", ""), stored(&before, "G", ""));
        let after = exercise(&before, actor, &joined);
        assert!(after.get("F2").is_none());
        assert_eq!(after.get("part2").unwrap().text("from_node"), Some("G"));
        assert_eq!(after.get("part2:at-start").unwrap().text("node"), Some("G"));
        assert_eq!(after.get("part2:pull").unwrap().text("node"), Some("G2"));
        assert_eq!(after.get("part2:guide").unwrap().text("node"), Some("G2"));
        for name in [
            "coincident",
            "G",
            "part",
            "guide",
            "pull",
            "live",
            "terminal",
            "next",
        ] {
            assert_eq!(after.get(name), before.get(name));
        }
        assert_eq!(
            after.get("case").unwrap().list("pressure_regions").unwrap(),
            ["live"]
        );
        assert!(after.get("part2:terminal").is_none());
        let mut h = History::new(Editor::new(&OPERATIONS, before.clone(), ()).unwrap());
        let receipt = h.apply(actor, "copy", &joined.to_string()).unwrap();
        let records = &receipt[0].records;
        assert!(records
            .iter()
            .filter_map(|c| c.after.as_ref())
            .any(|s| s.record.id == "part2" && s.record.text("from_node") == Some("G")));
        h.travel(actor, "back", Travel::Undo).unwrap();
        let rename = json!({"id":"edit","operation":"rename_node","arguments":{"target":"coincident","values":{"name":"Other"}}});
        h.apply(actor, "other", &rename.to_string()).unwrap();
        h.travel(actor, "restore", Travel::RedoStep(1)).unwrap();
        assert_eq!(h.model().get("part2"), after.get("part2"));
        assert_eq!(
            h.model().get("coincident").unwrap().text("name"),
            Some("Other")
        );
        let dependent = json!({"id":"name","operation":"rename_node","arguments":{"target":"G2","values":{"name":"Depends on copy"}}});
        h.apply(actor, "label", &dependent.to_string()).unwrap();
        let last = h.model().clone();
        assert!(h.travel(actor, "cannot", Travel::UndoStep(1)).is_err());
        assert_eq!(h.model().stored(), last.stored());
    }
    let mut wrong = joined.clone();
    wrong["arguments"]["run"]["join"]["target"] = json!("coincident");
    assert!(refused(&before, &wrong).unwrap().contains("Join"));
    let mut missed = joined.clone();
    missed["arguments"]["run"]["transform"] = shift([0.61, 0., 0.]);
    assert!(refused(&before, &missed)
        .unwrap()
        .contains("does not reach"));
    let mut collision = joined.clone();
    collision["arguments"]["run"]
        .as_object_mut()
        .unwrap()
        .remove("join");
    assert!(refused(&before, &collision)
        .unwrap()
        .contains("already in use"));
    let mut interior = copy(&["first", "part"], &["A", "F", "G"], shift([0.6, 0., 0.]));
    interior["arguments"]["run"]["join"] = json!({"source":"F","target":"G"});
    interior["arguments"]["run"]["identities"]["F"] = json!("G");
    assert!(refused(&before, &interior).unwrap().contains("Join"));
}

#[test]
fn an_unrepresentable_added_weight_axis_names_its_pipe() {
    let mut d = loaded("B");
    let mut span = pipe("feed", "A", "B");
    text(&mut span, "added_weight_axis", "-X");
    q(&mut span, "added_weight", 10., "N/m");
    d.records.extend([node("A", [0.; 3]), node("B", X), span]);
    let before = Model::from_records(d).unwrap();
    for motion in [rotate([0.; 3], Z, 35.), mirror([1., 2., 0.])] {
        for step in [
            turn(&["feed"], motion.clone()),
            copy(&["feed"], &["A", "B"], motion),
        ] {
            let reason = refused(&before, &step).unwrap();
            assert!(reason.contains("feed") && reason.contains("-X"), "{reason}");
        }
    }
    for actor in AUTHORS {
        let after = exercise(&before, actor, &turn(&["feed"], mirror(X)));
        assert_eq!(
            after.get("feed").unwrap().text("added_weight_axis"),
            Some("+X")
        );
    }
}

#[test]
fn an_unrepresentable_guide_refuses_the_whole_turn_by_name() {
    let mut d = inline("tee");
    let mut guide = row("support", "skew-guide");
    text(&mut guide, "node", "S");
    text(&mut guide, "family", "guide");
    list(&mut guide, "restraints", &["UY"]);
    d.records.push(guide);
    let before = Model::from_records(d).unwrap();
    for motion in [rotate([0.; 3], [1.; 3], 60.), mirror([1., 2., 2.])] {
        for step in [
            turn(&["part"], motion.clone()),
            copy(&["part"], &["F", "G", "S"], motion),
        ] {
            let reason = refused(&before, &step).unwrap();
            assert!(
                reason.contains("skew-guide") && reason.contains("UY"),
                "{reason}"
            );
        }
    }
}

fn readings(model: &Model, mode: PreviewSolverMode, node: &str) -> [Point; 3] {
    let answer = serde_json::to_value(solve_straight_model(model, mode).unwrap()).unwrap();
    assert_eq!(
        answer["status"]["mechanics"], "MECHANICS_SOLVED",
        "{}",
        answer["diagnostics"]
    );
    let read = |prefix: &str| {
        ["x", "y", "z"].map(|axis| {
            let id = format!("{prefix}{axis}");
            answer["results"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["id"] == id)
                .unwrap()["value"]
                .as_f64()
                .unwrap()
        })
    };
    [
        read(&format!("result:disp:{node}:u")),
        read("result:support-action:4:case:6:anchor:F"),
        read("result:support-action:4:case:6:anchor:M"),
    ]
}

fn body(kind: &str) -> Model {
    let mut d = beam::loaded(1000.);
    let r = get(&mut d, "pipe");
    r.kind = kind.into();
    set(r, "use_pipe_section", Datum::Flag(true));
    text(r, "geometry_source", "Invented geometry");
    text(r, "modifier_source", "Invented scale");
    text(r, "stiffness_behaviour_reference", "Invented stiffness");
    q(r, "stiffness_scale", 9., "1");
    q(r, "component_weight", 80., "N");
    q(r, "rigid_body_length", 2., "m");
    q(r, "end_a_size", 0.2, "m");
    q(r, "end_b_size", 0.2, "m");
    vector(r, "centre_of_gravity", [-1., 0.25, -0.5], "m");
    Model::from_records(d).unwrap()
}

#[test]
fn both_solvers_turn_the_displacement_force_and_axial_moment_of_each_admitted_fitting() {
    for (model, selection, node) in [
        (body("valve"), vec!["pipe"], "tip"),
        (body("flange"), vec!["pipe"], "tip"),
        (elbow(), vec!["first", "elbow", "next"], "B"),
    ] {
        for mode in [
            PreviewSolverMode::DenseScrutiny,
            PreviewSolverMode::SparseInteractive,
        ] {
            let old = readings(&model, mode, node);
            for (motion, map, parity) in motions() {
                let step = turn(&selection, motion);
                for actor in AUTHORS {
                    let after = exercise(&model, actor, &step);
                    let new = readings(&after, mode, node);
                    for (i, found) in new.into_iter().enumerate() {
                        let hand = map(old[i]).map(|v| if i == 2 { v * parity } else { v });
                        for (a, b) in found.into_iter().zip(hand) {
                            assert!(
                                (a - b).abs() <= 1e-8 * b.abs().max(1.),
                                "{step}: {found:?} versus {hand:?}"
                            );
                        }
                    }
                }
            }
        }
    }
}

fn branch_run() -> Model {
    let mut d = loaded("E");
    for (id, p) in [
        ("A", [1., 2., 3.]),
        ("B", [3., 2., 3.]),
        ("C", [5., 2., 3.]),
        ("D", [4., 4., 3.]),
        ("E", [4., 6., 3.]),
        ("F", [9., 2., 3.]),
        ("G", [11., 2., 3.]),
        ("other", [12., 0., 5.]),
    ] {
        d.records.push(node(id, p));
    }
    let mut tee = pipe("T", "B", "C");
    tee.kind = "tee".into();
    text(&mut tee, "branch_node", "D");
    let mut body = pipe("R", "C", "F");
    body.kind = "reducer".into();
    vector(&mut body, "local_y", Y, "1");
    vector(&mut body, "eccentric_offset", [0., 0.125, -0.25], "m");
    let mut force = row("point_load", "force");
    text(&mut force, "element", "R");
    text(&mut force, "axes", "model");
    q(&mut force, "distance", 1.5, "m");
    vector(&mut force, "eccentricity", [0.25, -0.5, 0.75], "m");
    let mut weight = force.clone();
    weight.id = "weight".into();
    set(&mut weight, "is_weight", Datum::Flag(true));
    vector(&mut weight, "force", [0., -8., 0.], "N");
    vector(&mut force, "force", [2., 3., -4.], "N");
    vector(&mut force, "moment", [5., -6., 7.], "N*m");
    list(get(&mut d, "case"), "loads", &["pull", "force", "weight"]);
    d.records.extend([
        pipe("AB", "A", "B"),
        tee,
        pipe("DE", "D", "E"),
        body,
        pipe("FG", "F", "G"),
        force,
        weight,
    ]);
    Model::from_records(d).unwrap()
}

fn root_moment(model: &Model, action: &str, root: &str) -> Point {
    let load = model.get(action).unwrap();
    let body = model.get(load.text("element").unwrap()).unwrap();
    let from = stored(model, body.text("from_node").unwrap(), "");
    let to = stored(model, body.text("to_node").unwrap(), "");
    let at = stored(model, root, "");
    let offset = stored(model, action, "eccentricity");
    let station = load.quantity("distance").unwrap().value;
    let [a, b, c] =
        [0, 1, 2].map(|i| from[i] + (to[i] - from[i]) * station / 4. + offset[i] - at[i]);
    let [x, y, z] = stored(model, action, "force");
    let couple = if load.quantity("moment_x").is_some() {
        stored(model, action, "moment")
    } else {
        [0.; 3]
    };
    let moment = [b * z - c * y, c * x - a * z, a * y - b * x];
    [0, 1, 2].map(|i| moment[i] + couple[i])
}

#[test]
fn a_connected_tee_and_reducer_keep_both_moment_arms_about_the_moved_root() {
    let before = branch_run();
    let members = ["AB", "T", "DE", "R"];
    let pivot = [1., 2., 3.];
    let shift = copy(
        &members,
        &["A", "B", "C", "D", "E", "F"],
        shift([8., -4., 2.]),
    );
    let reflected = turn(&members, through(mirror(X), pivot));
    let quarter = turn(&members, rotate(pivot, Z, 90.));
    let skew = turn(&members, rotate(pivot, [1.; 3], 60.));
    for (step, d, f, moment, weight, exact) in [
        (
            shift,
            [12., 0., 5.],
            [17., -2., 5.],
            [4.75, 18.5, 25.25],
            [6., 0., -46.],
            true,
        ),
        (
            reflected,
            [-2., 4., 3.],
            [-7., 2., 3.],
            [4.75, -18.5, -25.25],
            [6., 0., 46.],
            true,
        ),
        (
            quarter,
            [-1., 5., 3.],
            [1., 10., 3.],
            [-18.5, 4.75, 25.25],
            [6., 0., -4.],
            false,
        ),
        (
            skew,
            [7. / 3., 16. / 3., 10. / 3.],
            [19. / 3., 22. / 3., 1. / 3.],
            [83. / 6., 85. / 12., 331. / 12.],
            [-14., 0., -36.],
            false,
        ),
    ] {
        let copied = step["arguments"]["run"]["mode"] == "copy";
        for actor in AUTHORS {
            let after = exercise(&before, actor, &step);
            let [tee, side, body, branch, out, root, load, gravity] = if copied {
                [
                    "T2",
                    "DE2",
                    "R2",
                    "D2",
                    "F2",
                    "A2",
                    "AB2:force",
                    "AB2:weight",
                ]
            } else {
                ["T", "DE", "R", "D", "F", "A", "force", "weight"]
            };
            assert_eq!(after.get(tee).unwrap().text("branch_node"), Some(branch));
            assert_eq!(after.get(side).unwrap().text("from_node"), Some(branch));
            assert_eq!(
                after.get(body).unwrap().text("from_node"),
                after.get(tee).unwrap().text("to_node")
            );
            assert_eq!(after.get("FG"), before.get("FG"));
            assert_eq!(after.get("G"), before.get("G"));
            assert_eq!(after.get("other"), before.get("other"));
            for (id, hand) in [(branch, d), (out, f)] {
                let point = stored(&after, id, "");
                if exact {
                    assert_eq!(point, hand);
                } else {
                    near(point, hand);
                }
            }
            near(root_moment(&after, load, root), moment);
            near(root_moment(&after, gravity, root), weight);
        }
    }
    for (chosen, left) in [
        (vec!["DE"], "tee T"),
        (vec!["T", "DE"], "reducer R"),
        (vec!["R"], "tee T"),
    ] {
        for motion in [rotate(pivot, Z, 90.), mirror(Y)] {
            assert!(refused(&before, &turn(&chosen, motion))
                .unwrap()
                .contains(left));
        }
    }
}

#[test]
fn a_cap_without_a_chord_keeps_its_local_action_on_a_shift_a_copy_and_a_self_join() {
    let mut d = inline("cap");
    let cap = get(&mut d, "part");
    for key in [
        "from_node",
        "to_node",
        "local_y_x",
        "local_y_y",
        "local_y_z",
    ] {
        cap.fields.remove(key);
    }
    text(cap, "closed_end", "port");
    let mut port = row("end", "port");
    text(&mut port, "node", "G");
    d.records.push(port);
    let model = Model::from_records(d).unwrap();
    let create_load = OPERATIONS.operation("create_primitive_load").unwrap();
    let mut load = create(
        &create_load.name,
        "P",
        0,
        json!({
            "element":"part","axes":"local","distance":{"value":0,"unit":"m"},
            "force_y":{"value":100,"unit":"N"}
        }),
    );
    load["arguments"]["case"] = json!("case");
    load["arguments"]["record"] = json!("point_load");
    let move_by = shift([2., 0., 0.]);
    let mut joined = copy(&["part"], &["G"], shift([0.; 3]));
    joined["arguments"]["run"]["join"] = json!({"source":"G","target":"G"});
    joined["arguments"]["run"]["identities"]["G"] = json!("G");
    for actor in AUTHORS {
        let mut editor = Editor::new(&OPERATIONS, model.clone(), ()).unwrap();
        apply(&mut editor, actor, &load);
        let before = Model::open(editor.model().stored()).unwrap();
        for (step, member, end, node, action, x) in [
            (
                turn(&["part"], move_by.clone()),
                "part",
                "port",
                "G",
                "P",
                4.6,
            ),
            (
                copy(&["part"], &["G"], move_by.clone()),
                "part2",
                "part2:port",
                "G2",
                "part2:P",
                4.6,
            ),
            (joined.clone(), "part2", "part2:port", "G", "part2:P", 2.6),
        ] {
            let after = exercise(&before, actor, &step);
            assert_eq!(after.get(member).unwrap().text("closed_end"), Some(end));
            assert_eq!(after.get(end).unwrap().text("node"), Some(node));
            assert_eq!(stored(&after, node, ""), [x, 0., 0.]);
            let p = after.get(action).unwrap();
            assert_eq!(p.text("element"), Some(member));
            assert_eq!(p.text("axes"), Some("local"));
            assert_eq!(p.quantity("distance").unwrap().value, 0.);
            assert_eq!(p.quantity("force_y").unwrap().value, 100.);
            let loads = after.get("case").unwrap().list("loads").unwrap();
            assert_eq!(loads.iter().filter(|name| *name == action).count(), 1);
            if member == "part2" {
                for id in ["G", "part", "port", "P"] {
                    assert_eq!(after.get(id), before.get(id));
                }
            }
        }
    }
}

#[test]
fn a_pressure_terminal_can_be_the_only_connection_of_an_unclassified_part() {
    let mut d = inline("unclassified");
    let part = get(&mut d, "part");
    part.fields.remove("from_node");
    part.fields.remove("to_node");
    let mut terminal = row("end", "port");
    text(&mut terminal, "node", "G");
    let mut region = row("pressure_region", "region");
    list(&mut region, "members", &["part"]);
    list(&mut region, "terminals", &["port"]);
    list(get(&mut d, "case"), "pressure_regions", &["region"]);
    d.records.extend([terminal, region]);
    let before = Model::from_records(d).unwrap();
    let reason = refused(&before, &turn(&["next"], mirror(X))).unwrap();
    assert!(reason.contains("unclassified part"), "{reason}");
    for actor in AUTHORS {
        let after = exercise(&before, actor, &turn(&["next", "part"], mirror(X)));
        assert_eq!(stored(&after, "G", ""), [-2.6, 0., 0.]);
        assert_eq!(after.get("port"), before.get("port"));
        let copied = exercise(&before, actor, &copy(&["part"], &["G"], mirror(X)));
        assert_eq!(copied.get("part2:port").unwrap().text("node"), Some("G2"));
        let region = copied.get("part2:region").unwrap();
        assert_eq!(region.list("members").unwrap(), ["part2"]);
        assert_eq!(region.list("terminals").unwrap(), ["part2:port"]);
        assert_eq!(
            copied
                .get("case")
                .unwrap()
                .list("pressure_regions")
                .unwrap(),
            ["region", "part2:region"]
        );
    }
}

#[test]
fn a_skew_mirror_cannot_invent_a_missing_component_of_an_offset() {
    for name in ["centre_of_gravity", "offset", "eccentric_offset"] {
        let (mut d, nodes) = fitting("reducer");
        let key = format!("{name}_x");
        get(&mut d, "part").fields.remove(&key);
        let before = Model::from_records(d).unwrap();
        for step in [
            turn(&["part"], mirror([1., 2., 2.])),
            copy(&["part"], &nodes, mirror([1., 2., 2.])),
        ] {
            let reason = refused(&before, &step).unwrap();
            assert!(reason.contains("part") && reason.contains(&key), "{reason}");
        }
    }
}

// Why: The planner's pipe-only projection omits fittings. The solver's public generator takes their static input.
fn gravity(model: &Model, member: &str, axis: &str, sign: f64) -> Model {
    use open_pipe_stress_product_physics::self_weight::{
        generate_self_weight_operations, SelfWeightGravity, SelfWeightRequest,
    };
    let input = model.straight_static_input().unwrap()["model"].take();
    let hash = open_pipe_stress_operation_applier::sha256_hex(
        &open_pipe_stress_canonical_json::canonical_json(&input),
    );
    let plan = generate_self_weight_operations(
        &serde_json::from_value(input).unwrap(),
        &SelfWeightRequest {
            case_id: "generated".into(),
            label: "Body weight".into(),
            pipe_refs: vec![member.into()],
            gravity: SelfWeightGravity {
                value: sign * 9.81,
                unit: "m/s^2".into(),
                axis: format!("global_{axis}"),
            },
            provenance: "Invented weight".into(),
            source_model_hash: format!("sha256:{hash}"),
        },
    )
    .unwrap();
    assert!(plan.warnings.is_empty());
    let mut d = model.records().clone();
    let mut loads = get(&mut d, "case").list("loads").unwrap().to_vec();
    assert!(plan.changes.len() > 1);
    for change in plan.changes.iter().skip(1) {
        let load: Value = serde_json::from_str(&change.after).unwrap();
        let id = load["id"].as_str().unwrap();
        let direction = load["direction"].as_str().unwrap();
        let (kind, axis) = direction.split_once('_').unwrap();
        let mut action = if member == "elbow" {
            assert_eq!(load["target"]["pipe"], member);
            let mut r = row("distributed_load", id);
            text(&mut r, "element", member);
            r
        } else {
            assert_eq!(load["target"]["node"], "tip");
            let mut r = row("point_load", id);
            text(&mut r, "node", "tip");
            r
        };
        let key = match (member, kind) {
            ("elbow", "global") => axis.to_string(),
            (_, "global") => format!("force_{axis}"),
            (_, "rotation") => format!("moment_{axis}"),
            _ => panic!("unexpected direction {direction}"),
        };
        let magnitude = &load["magnitude"];
        q(
            &mut action,
            &key,
            magnitude["value"].as_f64().unwrap(),
            magnitude["unit"].as_str().unwrap(),
        );
        text(&mut action, "axes", "model");
        set(&mut action, "is_weight", Datum::Flag(true));
        loads.push(id.to_owned());
        d.records.push(action);
    }
    set(get(&mut d, "case"), "loads", Datum::List(loads));
    Model::from_records(d).unwrap()
}

#[test]
fn generated_weight_follows_the_signed_gravity_axis_when_the_whole_model_turns() {
    let mut bend = elbow().records().clone();
    q(get(&mut bend, "material"), "density", 7800., "kg/m^3");
    for id in ["first", "elbow", "next"] {
        let member = get(&mut bend, id);
        text(member, "bare_basis", "from_section");
        text(member, "conversion_basis", "mass_per_length");
        q(member, "conversion_gravity", 9.81, "m/s^2");
    }
    for (model, selection, member, tip) in [
        (body("valve"), vec!["pipe"], "pipe", "tip"),
        (body("flange"), vec!["pipe"], "pipe", "tip"),
        (
            Model::from_records(bend).unwrap(),
            vec!["first", "elbow", "next"],
            "elbow",
            "B",
        ),
    ] {
        let solve = |m: &Model| readings(m, PreviewSolverMode::SparseInteractive, tip);
        let original = solve(&gravity(&model, member, "z", -1.));
        let dry = solve(&model);
        assert!((original[1][2] - dry[1][2]).abs() > 1.);
        for (motion, up, axis, sign) in [
            (rotate([0.; 3], Y, 90.), "+X", "x", -1.),
            (mirror(Z), "-Z", "z", 1.),
        ] {
            let after = turned(&model, &turn(&selection, motion));
            let mut d = after.records().clone();
            text(&mut d.project, "up", up);
            let result = solve(&gravity(
                &Model::from_records(d).unwrap(),
                member,
                axis,
                sign,
            ));
            for (i, [x, y, z]) in original.into_iter().enumerate() {
                let hand = if up == "+X" {
                    [z, y, -x]
                } else if i == 2 {
                    [-x, -y, z]
                } else {
                    [x, y, -z]
                };
                for (a, b) in result[i].into_iter().zip(hand) {
                    assert!(
                        (a - b).abs() <= 1e-8 * b.abs().max(1.),
                        "{member} {up} {:?} versus {hand:?}",
                        result[i]
                    );
                }
            }
        }
    }
}

fn joined_copy(motion: Value, node: &str, target: &str) -> Value {
    let mut step = copy(&["first"], &["A", "F"], motion);
    let run = &mut step["arguments"]["run"];
    run["join"] = json!({"source":node,"target":target});
    run["identities"][node] = json!(target);
    step
}

#[test]
fn copy_join_accepts_a_half_turn_and_the_positioned_end_lands_on_the_named_node() {
    let mut d = inline("valve");
    let mut end = row("end", "port");
    text(&mut end, "element", "first");
    text(&mut end, "node", "A");
    vector(&mut end, "", [0.; 3], "mm");
    d.records.push(end);
    let before = Model::from_records(d).unwrap();
    let motion = rotate(X, Z, 180.);
    let apart = turned(&before, &copy(&["first"], &["A", "F"], motion.clone()));
    let error = stored(&apart, "A2", "")[1];
    assert!(error != 0. && error.abs() <= 64. * f64::EPSILON * 2.);
    let step = joined_copy(motion, "A", "F");
    for actor in AUTHORS {
        let after = exercise(&before, actor, &step);
        assert_eq!(after.get("F"), before.get("F"));
        assert_eq!(after.get("first2").unwrap().text("from_node"), Some("F"));
        assert_eq!(after.get("first2:port").unwrap().text("node"), Some("F"));
        assert_eq!(stored(&after, "first2:port", ""), [2000., 0., 0.]);
        assert_eq!(after.get("first2:anchor").unwrap().text("node"), Some("F"));
    }
}

#[test]
fn copy_join_carries_a_named_nonspan_connection_of_a_pipe_or_bend_with_its_load() {
    for (kind, id, from, to) in [("pipe", "first", "A", "F"), ("bend", "elbow", "T1", "T2")] {
        let mut d = if kind == "bend" {
            elbow().records().clone()
        } else {
            inline("valve")
        };
        let mut end = row("end", "port");
        text(&mut end, "node", "B");
        if kind == "pipe" {
            text(&mut end, "element", id);
        } else {
            list(get(&mut d, id), "ends", &["port"]);
        }
        d.records.push(end);
        let before = Model::from_records(d).unwrap();
        if kind == "pipe" {
            let shifted = turned(&before, &turn(&[id], shift(X)));
            for original in ["B", "port", "pull"] {
                assert_eq!(shifted.get(original), before.get(original));
            }
            let reason = refused(&before, &turn(&[id, "part"], shift(X))).unwrap();
            assert!(reason.contains("end port of pipe first behind"), "{reason}");
        }
        let short = copy(&[id], &[from, to], shift(Z));
        let full = copy(&[id], &[from, to, "B"], shift(Z));
        for actor in AUTHORS {
            let after = exercise(&before, actor, &full);
            let port = after.get(&format!("{id}2:port")).unwrap();
            assert_eq!(port.text("node"), Some("B2"));
            assert_eq!(
                after.get(&format!("{id}2:pull")).unwrap().text("node"),
                Some("B2")
            );
            assert_eq!(stored(&after, "B2", "")[2], 1.);
            for original in ["B", "pull", "port", id] {
                assert_eq!(before.get(original), after.get(original));
            }
        }
        let reason = refused(&before, &short).unwrap();
        assert!(reason.contains("B"), "{reason}");
    }
}

fn destination(point: Point, unit: &str) -> Model {
    let mut d = inline("valve");
    vector(get(&mut d, "F"), "", X, "m");
    let mut c = row("node", "C");
    vector(&mut c, "", point, unit);
    d.records.push(c);
    Model::from_records(d).unwrap()
}

#[test]
fn copy_join_checks_the_actual_error_with_no_search_for_a_nearby_node() {
    for motion in [
        rotate([0.; 3], Z, 90.),
        rotate([0.; 3], [1.; 3], 120.),
        mirror([1., -1., 0.]),
        mirror([1e150, -1e150, 0.]),
    ] {
        for (point, unit) in [(Y, "m"), ([0., 1000., 0.], "mm")] {
            let before = destination(point, unit);
            let step = joined_copy(motion.clone(), "F", "C");
            for actor in AUTHORS {
                let after = exercise(&before, actor, &step);
                assert_eq!(after.get("first2").unwrap().text("to_node"), Some("C"));
                for item in &before.records().records {
                    assert_eq!(after.get(&item.id), Some(item));
                }
            }
        }
    }
    let origin = [0.; 3];
    let angle = rotate(origin, X, 90.);
    let mut converted = shift([1000., 0., 0.]);
    converted["translation"]["unit"] = json!("mm");
    for (motion, node) in [(angle, "F"), (converted, "A")] {
        for (n, allowed) in [(63., true), (64., true), (65., false)] {
            let model = destination([1., n * f64::EPSILON, 0.], "m");
            let step = joined_copy(motion.clone(), node, "C");
            assert_eq!(refused(&model, &step).is_none(), allowed, "{step}, {n}");
        }
    }
    for x in [0., 1e-100] {
        let before = destination([x, 0., 0.], "m");
        let step = joined_copy(rotate(origin, Z, 90.), "A", "C");
        assert_eq!(refused(&before, &step).is_none(), x == 0.);
    }
}

#[test]
fn copy_join_never_rounds_an_unconverted_translation_or_mirror_to_the_target() {
    for (a, delta, decimal) in [(0.1, 0.2, 0.3), (1.1, 2.2, 3.3)] {
        let mut d = inline("valve");
        q(get(&mut d, "A"), "x", a, "m");
        d.records.extend([
            node("C", [decimal, 0., 0.]),
            node("exact", [a + delta, 0., 0.]),
        ]);
        let model = Model::from_records(d).unwrap();
        let motion = shift([delta, 0., 0.]);
        let bad = joined_copy(motion.clone(), "A", "C");
        let reason = refused(&model, &bad).unwrap();
        assert!(
            reason.contains("does not reach C") && reason.contains(&(a + delta).to_string()),
            "{reason}"
        );
        assert_eq!(refused(&model, &joined_copy(motion, "A", "exact")), None);
    }
    let rounded = destination([-1., f64::EPSILON, 0.], "m");
    assert!(refused(&rounded, &joined_copy(mirror(X), "F", "C")).is_some());
}

#[test]
fn copy_join_does_not_assign_every_region_terminal_to_every_member() {
    for kinds in [["pipe", "valve"], ["valve", "flange"]] {
        let mut d = inline(kinds[1]);
        get(&mut d, "first").kind = kinds[0].into();
        let mut zone = row("pressure_region", "zone");
        list(&mut zone, "members", &["first", "part"]);
        list(&mut zone, "terminals", &["left", "right"]);
        d.records.push(zone);
        for (id, node) in [("left", "A"), ("right", "G")] {
            let mut end = row("end", id);
            text(&mut end, "node", node);
            d.records.push(end);
        }
        let before = Model::from_records(d).unwrap();
        for (source, target, dx, port) in [("A", "G", 2.6, "left"), ("G", "A", -2.6, "right")] {
            let mut step = copy(&["first", "part"], &["A", "F", "G"], shift([dx, 0., 0.]));
            let run = &mut step["arguments"]["run"];
            run["identities"][source] = json!(target);
            run["join"] = json!({"source":source,"target":target});
            for actor in AUTHORS {
                let after = exercise(&before, actor, &step);
                assert_eq!(
                    after.get(&format!("first2:{port}")).unwrap().text("node"),
                    Some(target)
                );
                assert_eq!(after.get("first2").unwrap().text("to_node"), Some("F2"));
                assert_eq!(after.get("part2").unwrap().text("from_node"), Some("F2"));
                assert_eq!(after.get("zone"), before.get("zone"));
            }
        }
    }
}

#[test]
fn copy_join_cannot_recruit_an_external_node_from_a_fully_placed_region() {
    let mut d = inline("valve");
    let mut end = row("end", "port");
    text(&mut end, "node", "H");
    let mut zone = row("pressure_region", "zone");
    let selection = ["first", "part", "next"];
    list(&mut zone, "members", &selection);
    list(&mut zone, "terminals", &["port"]);
    d.records.extend([end, zone, node("H", [4., 2., 0.])]);
    let before = Model::from_records(d).unwrap();
    for step in [
        turn(&selection, rotate([0.; 3], Z, 90.)),
        copy(&selection, &["A", "F", "G", "B"], shift(Z)),
    ] {
        let reason = refused(&before, &step).unwrap();
        assert!(reason.contains("port"), "{reason}");
    }
}

#[test]
fn copy_join_never_hides_contact_on_a_fixed_axis_or_plane_through_a_region() {
    let mut d = inline("unclassified");
    let part = get(&mut d, "part");
    part.fields.remove("from_node");
    part.fields.remove("to_node");
    vector(part, "local_y", Y, "1");
    get(&mut d, "next").kind = "valve".into();
    let mut end = row("end", "port");
    text(&mut end, "node", "G");
    let mut zone = row("pressure_region", "zone");
    list(&mut zone, "members", &["part"]);
    list(&mut zone, "terminals", &["port"]);
    d.records.extend([end, zone]);
    let before = Model::from_records(d).unwrap();
    let mut interior = copy(&["part", "next"], &["G", "B"], shift([2.4, 0., 0.]));
    interior["arguments"]["run"]["join"] = json!({"source":"G","target":"B"});
    interior["arguments"]["run"]["identities"]["G"] = json!("B");
    assert!(refused(&before, &interior)
        .unwrap()
        .contains("Join one end"));
    for motion in [rotate([0.; 3], X, 90.), mirror(Z)] {
        let reason = refused(&before, &turn(&["part"], motion.clone())).unwrap();
        assert!(reason.contains("valve next"), "{reason}");
        assert_eq!(refused(&before, &turn(&["part", "next"], motion)), None);
    }
}

#[test]
fn a_region_terminal_on_the_axis_or_plane_meets_a_valve_by_position_alone() {
    let mut d = inline("unclassified");
    let part = get(&mut d, "part");
    part.fields.remove("from_node");
    part.fields.remove("to_node");
    vector(part, "local_y", [0., 1., 1.], "1");
    get(&mut d, "next").kind = "valve".into();
    let mut end = row("end", "port");
    vector(&mut end, "", [2600., 0., 0.], "mm");
    let mut zone = row("pressure_region", "zone");
    list(&mut zone, "members", &["part"]);
    list(&mut zone, "terminals", &["port"]);
    d.records.extend([end, zone]);
    let before = Model::from_records(d.clone()).unwrap();
    q(get(&mut d, "port"), "x", 2601., "mm");
    let apart = Model::from_records(d).unwrap();
    for (motion, expected) in [
        (rotate([0.; 3], X, 90.), [0., -1., 1.]),
        (mirror(Z), [0., 1., -1.]),
    ] {
        for (chosen, left) in [("part", "valve next"), ("next", "unclassified part")] {
            let reason = refused(&before, &turn(&[chosen], motion.clone())).unwrap();
            assert!(reason.contains(left), "{reason}");
        }
        for actor in AUTHORS {
            for (model, step) in [
                (&before, turn(&["part", "next"], motion.clone())),
                (&apart, turn(&["part"], motion.clone())),
            ] {
                let after = exercise(model, actor, &step);
                near(stored(&after, "part", "local_y"), expected);
                assert_eq!(after.get("port"), model.get("port"));
            }
        }
    }
}

#[test]
fn copy_join_and_turn_refuse_an_incomplete_pipe_offset_without_inventing_an_axis() {
    for name in ["offset", "centre_of_gravity"] {
        let mut d = inline("valve");
        let r = get(&mut d, "first");
        q(r, &format!("{name}_x"), 2., "mm");
        q(r, &format!("{name}_z"), 5., "mm");
        let before = Model::from_records(d).unwrap();
        for motion in [mirror([1., 2., 2.]), rotate([0.; 3], [1.; 3], 60.)] {
            for step in [
                turn(&["first"], motion.clone()),
                copy(&["first"], &["A", "F"], motion.clone()),
            ] {
                let reason = refused(&before, &step).unwrap();
                assert!(reason.contains(&format!("first.{name}_y")), "{reason}");
            }
        }
    }
}

#[test]
fn reflected_actions_keep_their_scale_near_the_binary64_limit() {
    let mut d = inline("valve");
    let mut load = row("point_load", "large");
    text(&mut load, "element", "first");
    text(&mut load, "axes", "model");
    vector(&mut load, "force", [f64::MAX, -f64::MAX, 0.], "N");
    d.records.push(load);
    let model = Model::from_records(d).unwrap();
    let step = copy(&["first"], &["A", "F"], mirror([1., -1., 0.]));
    for actor in AUTHORS {
        let after = exercise(&model, actor, &step);
        assert_eq!(
            stored(&after, "first2:large", "force"),
            [-f64::MAX, f64::MAX, 0.]
        );
    }
}

#[test]
fn a_join_uses_the_pivot_scale_only_for_a_rotation() {
    let pivot = [0., 0., 4.];
    for (n, allowed) in [(255., true), (257., false)] {
        let before = destination([0., 1., n * f64::EPSILON], "m");
        let step = joined_copy(rotate(pivot, Z, 90.), "F", "C");
        assert_eq!(refused(&before, &step).is_none(), allowed);
        let mut converted = through(mirror([1., -1., 0.]), [0., 0., 4000.]);
        converted["origin"]["unit"] = json!("mm");
        let step = joined_copy(converted, "F", "C");
        assert!(refused(&before, &step).is_some());
    }
}

#[path = "component_transforms/mirror_copy.rs"]
mod mirror_copy;

#[test]
fn repeating_a_fitting_preserves_the_ordinary_reflection_and_all_attachments() {
    for kind in [
        "tee",
        "branch",
        "reducer",
        "valve",
        "flange",
        "rigid",
        "olet",
        "instrument",
        "cap",
        "unclassified",
    ] {
        let (data, nodes) = fitting(kind);
        let before = Model::from_records(data).unwrap();
        let motion = mirror(Y);
        let direct = copy(&["part"], &nodes, motion.clone());
        let order = json!({"id":"pattern","operation":"repeat_pattern","arguments":{"target":"part","run":{
            "range":["part"],"placement":{"mode":"apart"},"copies":[{
                "identities":direct["arguments"]["run"]["identities"],"transform":motion}]}}});
        for actor in AUTHORS {
            let expected = exercise(&before, actor, &direct);
            let repeated = exercise(&before, actor, &order);
            assert_eq!(repeated.stored(), expected.stored(), "{kind}");
            assert_eq!(stored(&repeated, "part2:weight", "force"), [0., 0., -700.]);
            assert_eq!(stored(&repeated, "part2:thrust", "moment"), [-1., -2., 5.]);
            if kind == "reducer" {
                assert_eq!(
                    stored(&repeated, "part2", "eccentric_offset"),
                    [0., -25., -8.]
                );
            }
        }
    }
}

#[test]
fn joined_branch_uses_only_the_requested_ends_and_keeps_the_other_branch() {
    let (data, _) = fitting("tee");
    let before = Model::from_records(data).unwrap();
    for actor in AUTHORS {
        let order = json!({"id":"pattern","operation":"repeat_pattern","arguments":{"target":"part","run":{
            "range":["part"],"placement":{"mode":"joined","start":"F","end":"S"},
            "copies":[{"identities":{"part":"second","S":"far","G":"through"},"transform":shift([0.3,1.,0.])}]}}});
        let after = exercise(&before, actor, &order);
        let tee = after.get("second").unwrap();
        assert_eq!(tee.text("from_node"), Some("S"));
        assert_eq!(tee.text("to_node"), Some("through"));
        assert_eq!(tee.text("branch_node"), Some("far"));
        assert_eq!(after.get("side"), before.get("side"));
        assert_eq!(
            after.get("second:port").unwrap().text("node"),
            Some("through")
        );
        let mut bad = order.clone();
        bad["arguments"]["run"]["placement"]
            .as_object_mut()
            .unwrap()
            .remove("end");
        assert!(refused(&before, &bad).is_some());
        let mut unrelated = order;
        unrelated["arguments"]["run"]["placement"]["end"] = json!("E");
        unrelated["arguments"]["run"]["copies"][0]["identities"]["E"] = json!("unrelated");
        assert!(refused(&before, &unrelated).is_some());
    }
}

#[test]
fn joined_repeat_keeps_the_bend_between_its_tangents_and_refuses_an_interior_end() {
    let before = elbow();
    let order = json!({"id":"repeat","operation":"repeat_pattern","arguments":{"target":"first","run":{
        "range":["first","elbow","next"],"placement":{"mode":"joined","start":"A","end":"B"},
        "copies":[{"identities":{"first":"incoming","elbow":"arc","next":"outgoing","T1":"in","T2":"out","B":"far"},
        "transform":shift([5.,6.,0.])}]}}});
    for actor in AUTHORS {
        let m = exercise(&before, actor, &order);
        for (id, a, b) in [
            ("incoming", "B", "in"),
            ("arc", "in", "out"),
            ("outgoing", "out", "far"),
        ] {
            let part = m.get(id).unwrap();
            assert_eq!(part.text("from_node"), Some(a));
            assert_eq!(part.text("to_node"), Some(b));
        }
        assert_eq!(stored(&m, "far", ""), [10., 12., 0.]);
        assert_eq!(
            m.get("arc").unwrap().quantity("radius"),
            before.get("elbow").unwrap().quantity("radius")
        );
        assert_eq!(m.get("incoming:pull").unwrap().text("node"), Some("far"));
    }
    let mut bad = order;
    bad["arguments"]["run"]["placement"]["end"] = json!("T1");
    bad["arguments"]["run"]["copies"][0]["transform"] = shift([4.5, 0., 0.]);
    assert!(refused(&before, &bad).unwrap().contains("T1"));
}

const WORK_AXES: [&str; 6] = ["tx", "ty", "tz", "rx", "ry", "rz"];

fn add_repeat_joint(d: &mut Draft) {
    let mut span = pipe("span", "F", "G");
    vector(&mut span, "local_y", Y, "1");
    let mut rod = row("tie_rod", "rod");
    text(&mut rod, "law", "bilateral_linear");
    text(&mut rod, "source_reference", "Invented tie");
    q(&mut rod, "stiffness", 7000., "N/m");
    q(&mut rod, "reference_extension", 0.1, "mm");
    for key in ["offset_i", "offset_j"] {
        vector(&mut rod, key, [0., 0.18, 0.13], "m");
    }
    d.records.extend([span, rod]);
    for (id, columns) in [("ends", [X, Z, [0., -1., 0.]]), ("local", [X, Y, Z])] {
        let mut frame = row("joint_axes", id);
        for (col, values) in ['x', 'y', 'z'].into_iter().zip(columns) {
            for (axis, value) in ['x', 'y', 'z'].into_iter().zip(values) {
                q(&mut frame, &format!("{axis}{col}"), value, "1");
            }
        }
        d.records.push(frame);
    }
    let joint = get(d, "part");
    for (key, value) in [
        ("replaces_span", "span"),
        ("end_i_axes", "ends"),
        ("end_j_axes", "ends"),
        ("joint_axes", "local"),
        ("motion_basis", "symmetric_midpoint_small_rotation_v1"),
        ("source_reference", "Invented joint"),
        ("measurement_restraints", "Ends held"),
        ("basis_transform_reference", "Local frame"),
        ("validity_statement", "Invented input"),
        ("temperature_applicability", "fixed_installed_parameters_v1"),
        ("reference_state", "stress_free"),
        ("calibration", "constant_structural_elasticity_v1"),
        ("installed_geometry", "600 mm"),
        ("stiffness_representation", "scaled_work_coefficients_v1"),
        ("stiffness_source_reference", "Invented matrix"),
        ("stiffness_measurement_restraints", "Ends held"),
        ("stiffness_basis_transform_reference", "Local frame"),
        ("pressure_model", "unpressurized"),
        ("hardware", "explicit_axial_rods_v1"),
    ] {
        text(joint, key, value);
    }
    list(joint, "rods", &["rod"]);
    set(
        joint,
        "includes_pressure_dependent_tangent",
        Datum::Flag(false),
    );
    q(joint, "installed_reference_temperature", 20., "degC");
    q(joint, "translation_scale", 1., "m");
    q(joint, "rotation_scale", 1., "rad");
    for key in ["end_i_offset", "end_j_offset"] {
        vector(joint, key, [0., 20., 40.], "mm");
    }
    vector(joint, "reference_translation", [0.; 3], "mm");
    vector(joint, "reference_rotation", [0.; 3], "rad");
    for (i, a) in WORK_AXES.iter().enumerate() {
        for (j, b) in WORK_AXES.iter().enumerate().skip(i) {
            let value = if i == j {
                5000.
            } else {
                (1 + i * 6 + j) as f64
            };
            q(joint, &format!("work_{a}_{b}"), value, "N*m");
        }
    }
}

fn check_repeat_joint(
    before: &Model,
    after: &Model,
    name: &impl Fn(&str) -> String,
    map: Map,
    parity: f64,
) {
    let joint = after.get(&name("part")).unwrap();
    for (field, id) in [
        ("joint_axes", "local"),
        ("end_i_axes", "ends"),
        ("end_j_axes", "ends"),
        ("replaces_span", "span"),
    ] {
        assert_eq!(joint.text(field), Some(name(id).as_str()));
    }
    assert_eq!(joint.list("rods").unwrap(), [name("rod")]);
    let span = after.get(&name("span")).unwrap();
    assert_eq!(span.text("from_node"), Some(name("F").as_str()));
    assert_eq!(span.text("to_node"), Some(name("G").as_str()));
    near(stored(after, &span.id, "local_y"), map(Y));
    // Why: After reflection the third column must flip to restore a right-handed frame.
    for id in ["ends", "local"] {
        for col in ['x', 'y', 'z'] {
            let column = |model: &Model, id: &str| {
                ['x', 'y', 'z'].map(|axis| {
                    model
                        .get(id)
                        .unwrap()
                        .quantity(&format!("{axis}{col}"))
                        .unwrap()
                        .value
                })
            };
            let sign = if col == 'z' { parity } else { 1. };
            near(
                column(after, &name(id)),
                map(column(before, id)).map(|v| sign * v),
            );
        }
    }
    for (id, key) in [
        ("part", "end_i_offset"),
        ("part", "end_j_offset"),
        ("rod", "offset_i"),
        ("rod", "offset_j"),
    ] {
        let [x, y, z] = stored(before, id, key);
        assert_eq!(stored(after, &name(id), key), [x, y, parity * z]);
    }
    for key in ["reference_translation", "reference_rotation"] {
        assert_eq!(stored(after, &joint.id, key), [0.; 3]);
    }
    for key in ["stiffness", "reference_extension"] {
        assert_eq!(
            after.get(&name("rod")).unwrap().quantity(key),
            before.get("rod").unwrap().quantity(key)
        );
    }
    let signs = [1., 1., parity, parity, parity, 1.];
    for (i, a) in WORK_AXES.iter().enumerate() {
        for (j, b) in WORK_AXES.iter().enumerate().skip(i) {
            let key = format!("work_{a}_{b}");
            let input = before.get("part").unwrap().quantity(&key).unwrap();
            assert_eq!(
                joint.quantity(&key).unwrap().value,
                signs[i] * signs[j] * input.value,
                "{key}"
            );
        }
    }
}

fn repeat_fixture(kind: &str) -> (Model, Vec<&'static str>) {
    let (mut d, mut nodes) = fitting(kind);
    let part = get(&mut d, "part");
    text(part, "number", "37");
    q(part, "component_weight", 31., "kg");
    let source = &mut part
        .fields
        .get_mut("component_weight")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source;
    source.note = Some("Off-axis mass".into());
    source.origin = Origin::Library {
        file: "parts.json".into(),
        version: "one".into(),
        content_sha256: "a".repeat(64),
        record: "mass".into(),
    };
    if kind == "bend" {
        // Why: The chord from F to G is 0.6 m. Its midpoint is 0.4 m from the centre and 0.225 m from the tangent intersection.
        q(part, "radius", 0.5, "m");
        text(part, "geometry_source", "Invented radius");
        text(part, "modifier_source", "Invented factors");
        text(part, "centre", "O");
        text(part, "tangent", "T");
        vector(part, "local_y", Y, "1");
        d.records
            .extend([node("O", [2.3, -0.4, 0.]), node("T", [2.3, 0.225, 0.])]);
        nodes.extend(["O", "T"]);
    } else if kind == "expansion_joint" {
        add_repeat_joint(&mut d);
    }
    let pending = &mut get(&mut d, "weight")
        .fields
        .get_mut("force_z")
        .unwrap()
        .entered
        .as_mut()
        .unwrap()
        .source;
    pending.author = Author::Assistant;
    pending.origin = Origin::EnteredByAssistant {};
    pending.pending = true;
    (Model::from_records(d).unwrap(), nodes)
}

fn repeated(before: &Model, actor: Author, order: &Value) -> (Model, Value) {
    use open_pipe_stress_canonical_json::binary64::engineering::Canonical;
    let canonical = |v: &Value| Canonical::parse(&v.to_string()).unwrap();
    let mut h = History::new(Editor::new(&OPERATIONS, before.clone(), ()).unwrap());
    let wire = order.to_string();
    let preview = h.check(actor, "pattern", &wire).unwrap();
    assert_eq!(h.steps().count(), 0);
    assert_eq!(h.model().stored(), before.stored());
    let receipt = h.apply(actor, "pattern", &wire).unwrap();
    assert_eq!(receipt, preview);
    let [change] = receipt.as_slice() else {
        panic!("expected one repeat")
    };
    let repeat = OPERATIONS.operation("repeat_pattern").unwrap();
    assert_eq!(change.operation, repeat.name);
    assert_eq!(change.author, actor);
    assert_eq!(change.request, "pattern");
    assert_eq!(change.target, "part");
    let edit = change.expansion.as_ref().unwrap();
    let run = &order["arguments"]["run"];
    assert_eq!(canonical(&json!(edit.values)), canonical(run));
    assert_eq!(h.steps().count(), 1);
    let step = h.steps().next().unwrap();
    assert!(step.applied);
    assert_eq!(step.author, actor);
    assert_eq!(step.request, "pattern");
    assert_eq!(step.changes.len(), 1);
    assert_eq!(canonical(&json!(step.changes[0].values)), canonical(run));
    let copies = run["copies"].as_array().unwrap();
    assert_eq!(edit.operations.len(), copies.len());
    let transform = OPERATIONS.operation("transform_pipe_run").unwrap();
    for (op, placement) in edit.operations.iter().zip(copies) {
        assert_eq!(op.change.operation, transform.name);
        assert_eq!(op.change.author, actor);
        assert_eq!(op.change.request, "pattern");
        assert_eq!(op.change.target, "part");
        let copy = placement["identities"]["part"].as_str().unwrap();
        let made = op
            .change
            .records
            .iter()
            .find(|r| r.after.as_ref().is_some_and(|a| a.record.id == copy))
            .unwrap();
        assert!(made.before.is_none());
        assert_eq!(
            &made.after.as_ref().unwrap().record,
            h.model().get(copy).unwrap()
        );
        let resolved = &json!(op.arguments)["run"];
        assert_eq!(resolved["mode"], "copy");
        assert_eq!(resolved["pipes"], run["range"]);
        assert_eq!(
            canonical(&resolved["transform"]),
            canonical(&placement["transform"])
        );
        let mut identities = placement["identities"].clone();
        if run["placement"]["mode"] == "joined" {
            // Why: The tee shares F with S. Only the resolved transform names that existing node.
            identities["F"] = json!("S");
            assert_eq!(resolved["join"], json!({"source":"F","target":"S"}));
        } else {
            assert!(resolved.get("join").is_none());
        }
        assert_eq!(resolved["identities"], identities);
    }
    let after = h.model().clone();
    assert_eq!(
        h.travel(actor, "back", Travel::Undo).unwrap().changes,
        receipt
    );
    assert_eq!(h.model().stored(), before.stored());
    assert_eq!(
        h.travel(actor, "again", Travel::Redo).unwrap().changes,
        receipt
    );
    assert_eq!(h.model().stored(), after.stored());
    (after, json!(edit.selection))
}

fn check_repeat_inputs(
    before: &Model,
    after: &Model,
    nodes: &[&str],
    name: &impl Fn(&str) -> String,
    actor: Author,
    map: Map,
    parity: f64,
) {
    let kind = before.get("part").unwrap().kind.as_str();
    let part = after.get(&name("part")).unwrap();
    if kind != "cap" {
        assert_eq!(part.list("ends").unwrap(), [name("port")]);
    }
    let original = before.get("part").unwrap();
    assert_eq!(
        part.quantity("component_weight"),
        original.quantity("component_weight")
    );
    let mass = &part.fields["component_weight"]
        .entered
        .as_ref()
        .unwrap()
        .source;
    let prior = &original.fields["component_weight"]
        .entered
        .as_ref()
        .unwrap()
        .source;
    assert_eq!(mass.origin, prior.origin);
    assert_eq!(mass.note, prior.note);
    let changed = &part.fields["offset_x"].entered.as_ref().unwrap().source;
    assert_eq!(
        changed.origin,
        match actor {
            Author::Person => Origin::Entered {},
            Author::Assistant => Origin::EnteredByAssistant {},
        }
    );
    assert_eq!(changed, &part.source);
    assert!(changed.note.is_none() && changed.confirmation.is_none());
    let mut vectors = vec![
        ("weight", "force"),
        ("part", "local_y"),
        ("part", "offset"),
        ("part", "centre_of_gravity"),
        ("port", ""),
        ("stop", "direction"),
        ("thrust", "force"),
        ("thrust", "moment"),
        ("thrust", "eccentricity"),
        ("weight", "eccentricity"),
    ];
    vectors.extend(nodes.iter().map(|id| (*id, "")));
    if kind == "reducer" {
        vectors.push(("part", "eccentric_offset"));
    }
    for (id, key) in vectors {
        let sign = if key == "moment" { parity } else { 1. };
        let wanted = if (id, key) == ("weight", "force") {
            [0., 0., -700.]
        } else {
            map(stored(before, id, key)).map(|v| sign * v)
        };
        let actual = stored(after, &name(id), key);
        if parity < 0. || (id, key) == ("weight", "force") {
            assert_eq!(actual, wanted, "{kind} {id}.{key}");
        } else {
            near(actual, wanted);
        }
    }
    let fixed = after.get(&name("weight")).unwrap();
    assert_eq!(
        fixed.fields["force_z"],
        before.get("weight").unwrap().fields["force_z"]
    );
    for id in ["weight", "thrust"] {
        assert_eq!(after.get(&name(id)).unwrap().text("axes"), Some("model"));
    }
    assert_eq!(fixed.entered("is_weight"), Some(&Datum::Flag(true)));
}

#[test]
fn apart_repeats_place_each_element_from_the_original_in_one_step() {
    for kind in &MODEL.types["element_ref"].of {
        let (before, nodes) = repeat_fixture(kind);
        let copies: Vec<_> = motions()
            .into_iter()
            .enumerate()
            .map(|(i, (motion, _, _))| {
                let mut ids = json!({"part":format!("part{i}")});
                for id in &nodes {
                    ids[id] = json!(format!("{id}{i}"));
                }
                json!({"identities":ids,"transform":motion})
            })
            .collect();
        let order = json!({"id":"pattern","operation":"repeat_pattern","arguments":{"target":"part","run":{
            "range":["part"],"placement":{"mode":"apart"},"copies":copies}}});
        for actor in AUTHORS {
            let (after, selection) = repeated(&before, actor, &order);
            assert_eq!(selection, json!([{"kind":"record","record":"part"}]));
            for prior in &before.records().records {
                if prior.id != "case" {
                    assert_eq!(after.get(&prior.id), Some(prior));
                }
            }
            let mut loads = before.get("case").unwrap().list("loads").unwrap().to_vec();
            let mut expected: BTreeSet<_> = before
                .records()
                .records
                .iter()
                .map(|r| r.id.clone())
                .collect();
            for (i, (_, map, parity)) in motions().into_iter().enumerate() {
                let name = |id: &str| {
                    if id == "part" || nodes.contains(&id) {
                        format!("{id}{i}")
                    } else {
                        format!("part{i}:{id}")
                    }
                };
                let mut attached = vec!["part", "thrust", "weight", "stop", "port"];
                if kind == "expansion_joint" {
                    attached.extend(["rod", "span", "ends", "local"]);
                    check_repeat_joint(&before, &after, &name, map, parity);
                }
                for id in attached.into_iter().chain(nodes.iter().copied()) {
                    let from = before.get(id).unwrap();
                    let to = after.get(&name(id)).unwrap();
                    assert!(expected.insert(to.id.clone()));
                    assert_eq!(to.kind, from.kind);
                    assert_eq!(to.source.author, actor);
                    assert_eq!(to.source.pending, actor == Author::Assistant);
                    assert!(!to.fields.contains_key("number"));
                    for key in from.fields.keys() {
                        if let Some(input) = from.quantity(key) {
                            assert_eq!(
                                to.quantity(key).unwrap().unit,
                                input.unit,
                                "{kind} {id}.{key}"
                            );
                        }
                    }
                    if from.kind == "bend" {
                        assert_eq!(to.quantity("radius"), from.quantity("radius"));
                    }
                    for key in [
                        "node",
                        "element",
                        "from_node",
                        "to_node",
                        "branch_node",
                        "run_node",
                        "closed_end",
                        "centre",
                        "tangent",
                    ] {
                        if let Some(old) = from.text(key) {
                            assert_eq!(to.text(key), Some(name(old).as_str()), "{kind} {id}.{key}");
                        }
                    }
                }
                check_repeat_inputs(&before, &after, &nodes, &name, actor, map, parity);
                loads.extend([name("thrust"), name("weight")]);
            }
            assert_eq!(after.get("case").unwrap().list("loads").unwrap(), loads);
            assert_eq!(after.records().records.len(), expected.len());
        }
    }
}

#[test]
fn only_a_named_tee_join_omits_the_duplicated_start_load() {
    let (mut d, _) = fitting("tee");
    for (id, at, value) in [("start", "F", 20.), ("held", "S", 60.)] {
        let mut load = row("point_load", id);
        text(&mut load, "node", at);
        text(&mut load, "axes", "model");
        vector(&mut load, "force", [0., value, 0.], "N");
        d.records.push(load);
    }
    list(
        get(&mut d, "case"),
        "loads",
        &["pull", "thrust", "weight", "start", "held"],
    );
    let before = Model::from_records(d).unwrap();
    for actor in AUTHORS {
        for joined in [false, true] {
            let mut ids = json!({"part":"second","G":"through","S":"far"});
            let placement = if joined {
                json!({"mode":"joined","start":"F","end":"S"})
            } else {
                ids["F"] = json!("apart");
                json!({"mode":"apart"})
            };
            let order = json!({"id":"pattern","operation":"repeat_pattern","arguments":{"target":"part","run":{
                "range":["part"],"placement":placement,"copies":[{"identities":ids,"transform":shift([0.3,1.,0.])}]}}});
            let (after, selection) = repeated(&before, actor, &order);
            let start = if joined { "S" } else { "apart" };
            assert_eq!(after.get("second").unwrap().text("from_node"), Some(start));
            assert_eq!(stored(&after, start, ""), stored(&before, "S", ""));
            assert_eq!(after.get("held"), before.get("held"));
            let mut loads = vec![
                "pull",
                "thrust",
                "weight",
                "start",
                "held",
                "second:thrust",
                "second:weight",
            ];
            if !joined {
                loads.push("second:start");
            }
            loads.push("second:held");
            assert_eq!(after.get("case").unwrap().list("loads").unwrap(), loads);
            assert_eq!(after.get("second:held").unwrap().text("node"), Some("far"));
            assert_eq!(after.get("second:stop").unwrap().text("node"), Some("far"));
            assert_eq!(selection.as_array().unwrap().len(), 1 + usize::from(joined));
            if joined {
                assert!(after.get("second:start").is_none() && after.get("apart").is_none());
                let omission = &selection[1];
                assert_eq!(omission["kind"], "omitted");
                assert_eq!(omission["record"], "start");
                assert_eq!(omission["retained"], "held");
                assert_eq!(
                    omission["omitted_values"]["force_y"]["value"].as_f64(),
                    Some(20.)
                );
                assert_eq!(
                    omission["retained_values"]["force_y"]["value"].as_f64(),
                    Some(60.)
                );
            } else {
                assert_eq!(
                    after.get("second:start").unwrap().text("node"),
                    Some("apart")
                );
                assert_eq!(stored(&after, "second:start", "force"), [0., 20., 0.]);
            }
        }
    }
}

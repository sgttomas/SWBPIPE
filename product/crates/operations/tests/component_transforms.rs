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

//! An in-place rotation or mirror is refused where a turned pipe meets a component left out.
//! Each named case once went through and left a direction, a load or an end wrong without a word.
#[path = "support/beside.rs"]
mod beside;
use beside::*;
use open_pipe_stress_canonical_json::model::definition::{Form, MODEL};
use open_pipe_stress_canonical_json::model::{Datum, Draft, Model, Record};
use open_pipe_stress_product_physics::{solve_straight_model, PreviewSolverMode};
use serde_json::{json, Value};

type Case = (&'static str, Draft, Vec<&'static str>, Value);

fn bare(kind: &str) -> Draft {
    let mut d = inline(kind);
    for key in ["local_y_x", "local_y_y", "local_y_z"] {
        get(&mut d, "part").fields.remove(key);
    }
    d.records.push(node("H", [2.6, 1., 0.]));
    d
}

fn aimed(kind: &str, y: Point) -> Draft {
    let mut d = bare(kind);
    vector(get(&mut d, "part"), "local_y", y, "1");
    d
}

fn with(mut d: Draft, rows: impl IntoIterator<Item = Record>) -> Draft {
    d.records.extend(rows);
    d
}

fn open(mut d: Draft) -> Draft {
    d.records.retain(|r| r.id != "next" && r.id != "B");
    text(get(&mut d, "pull"), "node", "A");
    d
}

fn moved(mut d: Draft, places: &[(&str, Point)]) -> Draft {
    for (id, at) in places {
        vector(get(&mut d, id), "", *at, "m");
    }
    d
}

fn joint(ends: &[(&str, &str)]) -> Draft {
    let mut d = bare("expansion_joint");
    let part = get(&mut d, "part");
    part.fields.remove("from_node");
    part.fields.remove("to_node");
    text(part, "replaces_span", "span");
    for (key, id) in ends {
        text(part, key, id);
    }
    d.records.push(pipe("span", "F", "G"));
    d
}

fn push(on: &str, id: &str, axes: &str) -> Record {
    let mut load = row("point_load", "push");
    text(&mut load, on, id);
    text(&mut load, "axes", axes);
    if on == "element" {
        q(&mut load, "distance", 0.1, "m");
    }
    vector(&mut load, "force", [100., 0., 0.], "N");
    load
}

fn weight(axes: &str, arm: Point) -> Record {
    let mut load = push("element", "part", axes);
    set(&mut load, "is_weight", Datum::Flag(true));
    vector(&mut load, "eccentricity", arm, "m");
    load
}

fn end(id: &str, on: Option<&str>, at: Option<&str>) -> Record {
    let mut end = row("end", id);
    if let Some(on) = on {
        text(&mut end, "element", on);
    }
    match at {
        Some(at) => text(&mut end, "node", at),
        None => vector(&mut end, "", [2.3, 0.4, 0.], "m"),
    }
    end
}

fn region(members: &[&str]) -> Record {
    let mut region = row("pressure_region", "region");
    list(&mut region, "members", members);
    list(&mut region, "terminals", &["outlet"]);
    region
}

fn listing(mut d: Draft, id: &str, end: &str) -> Draft {
    list(get(&mut d, id), "ends", &[end]);
    d
}

fn guide(at: &str) -> Record {
    let mut guide = row("support", "guide");
    text(&mut guide, "node", at);
    text(&mut guide, "family", "guide");
    list(&mut guide, "restraints", &["UY"]);
    guide
}

fn row_of(kinds: [&str; 3]) -> Draft {
    let mut d = loaded("B");
    let at = [
        ("A", 0.),
        ("N0", 2.),
        ("N1", 2.2),
        ("N2", 2.8),
        ("N3", 3.),
        ("B", 5.),
    ];
    d.records.extend(at.map(|(id, x)| node(id, [x, 0., 0.])));
    d.records
        .extend([pipe("first", "A", "N0"), pipe("next", "N3", "B")]);
    for (i, kind) in kinds.into_iter().enumerate() {
        let mut part = pipe(
            &format!("part{i}"),
            &format!("N{i}"),
            &format!("N{}", i + 1),
        );
        part.kind = kind.into();
        vector(&mut part, "local_y", Z, "1");
        d.records.push(part);
    }
    d
}

fn frame() -> Record {
    let mut frame = row("joint_axes", "frame");
    for i in ["x", "y", "z"] {
        for j in ["x", "y", "z"] {
            q(&mut frame, &format!("{i}{j}"), f64::from(i == j), "1");
        }
    }
    frame
}

fn directions_and_loads() -> Vec<Case> {
    let both = || vec!["first", "next"];
    let bend = || elbow().records().clone();
    let across = || rotate([0.; 3], X, 90.);
    let mut wind = row("wind_load", "shared");
    text(&mut wind, "axes", "model");
    vector(&mut wind, "direction", Y, "1");
    let mut zone = row("wind_span", "zone");
    text(&mut zone, "element", "elbow");
    let mut exposed = wind.clone();
    list(&mut wind, "elements", &["first", "elbow", "next"]);
    list(&mut exposed, "spans", &["zone"]);
    let mut shaken = row("seismic_load", "shared");
    text(&mut shaken, "axes", "model");
    list(&mut shaken, "elements", &["first", "elbow", "next"]);
    vector(&mut shaken, "acceleration", Y, "m/s^2");
    let mut rod = row("tie_rod", "rod");
    vector(&mut rod, "offset_i", [0., 0., 0.12], "m");
    let mut rods = joint(&[]);
    list(get(&mut rods, "part"), "rods", &["rod"]);
    let mut centred = bend();
    text(get(&mut centred, "elbow"), "centre", "O");
    let marks = [
        node("O", [4.5, 0.5, 0.]),
        node("U", [4.5, 0.5, 2.]),
        pipe("spoke", "O", "U"),
    ];
    let centred = with(centred, marks);
    let mut couple = weight("model", [0.; 3]);
    q(&mut couple, "moment_y", 100., "N*m");
    let mut balanced = bare("valve");
    vector(
        get(&mut balanced, "part"),
        "centre_of_gravity",
        [0.2, 0., 0.],
        "m",
    );
    let plane = |z: f64| through(mirror(Y), [0., 0.5, z]);
    let far = [("A", 0.), ("F", 2.), ("G", 2.6), ("B", 5.)].map(|(id, x)| (id, [x, 1e5, 1e5]));
    let near_axis = [1000., 5e-9, 0.];
    vec![
        (
            "the bend of the issue about Y",
            bend(),
            both(),
            rotate([0.; 3], Y, 90.),
        ),
        (
            "the bend of the issue in plan",
            bend(),
            both(),
            rotate([0.; 3], Z, 90.),
        ),
        (
            "the bend of the issue in a mirror",
            bend(),
            both(),
            mirror(X),
        ),
        (
            "a wind load shared with a bend",
            with(bend(), [wind]),
            both(),
            across(),
        ),
        (
            "a wind load on part of a bend",
            with(bend(), [zone, exposed]),
            both(),
            across(),
        ),
        (
            "an earthquake load shared with a bend",
            with(bend(), [shaken]),
            both(),
            across(),
        ),
        ("the rods of a joint", with(rods, [rod]), both(), mirror(Z)),
        (
            "a joint without its own ends",
            with(joint(&[]), []),
            both(),
            rotate([0.; 3], Y, 90.),
        ),
        (
            "the centre node of a bend",
            centred.clone(),
            both(),
            across(),
        ),
        (
            "a centre node that another pipe carries off",
            centred,
            vec!["spoke"],
            rotate([0.; 3], Z, 90.),
        ),
        (
            "a row of components on the axis",
            row_of(["flange", "valve", "flange"]),
            both(),
            across(),
        ),
        (
            "a row off the axis",
            row_of(["flange", "valve", "flange"]),
            both(),
            rotate([2.8, 0.4, 0.], Z, 60.),
        ),
        (
            "a bend after a flange",
            row_of(["flange", "bend", "flange"]),
            both(),
            rotate([0., 0., 1.], X, -90.),
        ),
        (
            "one side of a valve",
            balanced.clone(),
            vec!["next"],
            through(mirror(Y), Y),
        ),
        (
            "a plane stated near by",
            balanced.clone(),
            vec!["next"],
            plane(0.),
        ),
        (
            "a plane stated far away",
            balanced,
            vec!["next"],
            plane(1e14),
        ),
        (
            "a couple with parts left out",
            with(aimed("valve", Z), [couple]),
            both(),
            mirror(X),
        ),
        (
            "a force in local axes",
            with(open(bare("valve")), [push("element", "part", "local")]),
            vec!["first"],
            rotate([2., 0.6, 0.], Z, 90.),
        ),
        (
            "a weight in local axes",
            with(open(bare("valve")), [weight("local", [0.; 3])]),
            vec!["first"],
            rotate([2., 0.6, 0.], Z, 90.),
        ),
        (
            "the arm of a weight",
            with(open(bare("valve")), [weight("model", [0.2, 0., 0.])]),
            vec!["first"],
            rotate([2., 0.6, 0.], Z, 90.),
        ),
        (
            "the branch of a tee alone",
            aimed("tee", Y),
            vec!["side"],
            through(mirror(Z), Z),
        ),
        (
            "the branch of an olet alone",
            aimed("olet", Z),
            vec!["side"],
            through(mirror(X), [3., 0., 0.]),
        ),
        (
            "a local y almost along the axis",
            aimed("bend", near_axis),
            both(),
            rotate([0.; 3], X, 0.1),
        ),
        (
            "rounding far from the origin",
            moved(aimed("bend", near_axis), &far),
            both(),
            rotate([2., 1e5, 1e5], [1., 5e-12, 0.], 90.),
        ),
    ]
}

fn what_belongs() -> Vec<Case> {
    let both = || vec!["first", "next"];
    let all = || vec!["first", "next", "span"];
    let plan = || rotate([0.; 3], Z, 90.);
    let at_h = || [guide("H"), push("node", "H", "model")];
    let hung = |end: Record| with(with(joint(&[]), [end]), at_h());
    let mut tee = bare("tee");
    tee.records.retain(|r| r.id != "side" && r.id != "E");
    let mut cap = bare("cap");
    let part = get(&mut cap, "part");
    part.fields.remove("to_node");
    text(part, "closed_end", "shut");
    let mut finding = row("intended_finding", "known");
    list(&mut finding, "concerning", &["outlet"]);
    let outlet = || end("outlet", None, None);
    let closed = with(
        bare("valve"),
        [region(&["first", "part", "next"]), outlet()],
    );
    let mut shared = joint(&[("joint_axes", "frame")]);
    let mut twin = row("expansion_joint", "twin");
    text(&mut twin, "replaces_span", "far");
    text(&mut twin, "joint_axes", "frame");
    shared.records.extend([
        node("K", [9., 0., 0.]),
        pipe("far", "B", "K"),
        twin,
        frame(),
    ]);
    let mut backwards = joint(&[("from_node", "G")]);
    vector(get(&mut backwards, "part"), "local_y", [1e6, 5e-9, 0.], "1");
    let mask = [node("M", [2.3, 0.4, 0.]), pipe("unrelated", "M", "H")];
    vec![
        (
            "a load at the open branch of a tee",
            with(tee, [push("node", "S", "model")]),
            vec!["next"],
            plan(),
        ),
        (
            "an end at the node of a closed end",
            with(
                cap,
                [
                    end("shut", None, Some("G")),
                    end("outlet", Some("part"), Some("G")),
                ],
            ),
            both(),
            plan(),
        ),
        (
            "an end that only the replaced pipe lists",
            listing(with(joint(&[]), [outlet()]), "span", "outlet"),
            both(),
            plan(),
        ),
        (
            "a terminal of a pressure region",
            closed.clone(),
            both(),
            plan(),
        ),
        (
            "a terminal with an intended finding",
            with(closed.clone(), [finding]),
            both(),
            plan(),
        ),
        (
            "a terminal at an unrelated node",
            with(closed, mask),
            both(),
            plan(),
        ),
        (
            "a frame shared with a joint that turns",
            shared,
            all(),
            rotate([0.; 3], X, 90.),
        ),
        (
            "a joint that names one end backwards",
            backwards.clone(),
            vec!["first"],
            rotate([0., 0.5, 0.], X, 90.),
        ),
        (
            "the same joint with both pipes",
            backwards,
            both(),
            rotate([0.; 3], X, 90.),
        ),
        (
            "a node that an end of the replaced pipe names",
            listing(hung(end("e", None, Some("H"))), "span", "e"),
            both(),
            plan(),
        ),
        (
            "a third node that an end of a turned joint names",
            listing(hung(end("e", None, Some("H"))), "part", "e"),
            all(),
            plan(),
        ),
        (
            "a third node through the turned pipe",
            listing(hung(end("e", None, Some("H"))), "span", "e"),
            all(),
            plan(),
        ),
        (
            "a third node through an end that names the joint",
            hung(end("e", Some("part"), Some("H"))),
            all(),
            plan(),
        ),
        (
            "a third node that a turned joint names itself",
            with(joint(&[("from_node", "H")]), at_h()),
            all(),
            rotate([0.; 3], X, 90.),
        ),
        (
            "a terminal beside a turned joint",
            with(joint(&[]), [region(&["first", "part", "next"]), outlet()]),
            all(),
            plan(),
        ),
        (
            "a terminal beside a turned pipe of a joint",
            with(joint(&[]), [region(&["first", "span", "next"]), outlet()]),
            all(),
            plan(),
        ),
        (
            "a closed end that the region of a distant pipe carries off",
            distant("cap", "closed_end"),
            vec!["line"],
            plan(),
        ),
        (
            "a listed end that such a region carries off",
            distant("valve", "ends"),
            vec!["line"],
            mirror(X),
        ),
        (
            "an end naming its component that such a region carries off",
            distant("valve", "element"),
            vec!["line"],
            plan(),
        ),
        (
            "an end at the node of a component that such a region carries off",
            distant("valve", "node"),
            vec!["line"],
            plan(),
        ),
        (
            "an end at the place of a component that such a region carries off",
            distant("valve", "place"),
            vec!["line"],
            plan(),
        ),
        (
            "a terminal that only its region links to an unfinished valve",
            unfinished(true),
            vec!["line"],
            mirror(X),
        ),
        (
            "a terminal that only its region links and that names only its node",
            {
                let mut d = unfinished(true);
                for key in ["x", "y", "z"] {
                    get(&mut d, "outlet").fields.remove(key);
                }
                d
            },
            vec!["line"],
            mirror(X),
        ),
        (
            "a terminal that two regions list, with no node on the valve",
            unfinished(false),
            vec!["line"],
            plan(),
        ),
    ]
}

fn unfinished(noded: bool) -> Draft {
    let mut d = loaded("B");
    let mut part = row("valve", "part");
    vector(&mut part, "local_y", Y, "1");
    let place = |id: &str, x: f64| {
        let mut end = row("end", id);
        vector(&mut end, "", [x, 0., 0.], "m");
        end
    };
    let (mut near, mut far) = (place("outlet", 2.), place("right", 3.));
    if noded {
        text(&mut near, "node", "B");
        text(&mut far, "node", "C");
        text(&mut far, "element", "part");
        text(&mut part, "to_node", "C");
    } else {
        let mut run = region(&["line"]);
        run.id = "run".into();
        d.records.push(run);
    }
    d.records.extend([
        node("A", [0.; 3]),
        node("B", [2., 0., 0.]),
        node("C", [3., 0., 0.]),
        pipe("line", "A", "B"),
        region(&["part"]),
        part,
        near,
        far,
    ]);
    d
}

fn distant(kind: &str, link: &str) -> Draft {
    let mut d = bare(kind);
    let mut shut = end("outlet", None, None);
    // Why: No pipe of the region comes near this component.
    d.records.extend([
        node("P", [0., 9., 0.]),
        node("Q", [3., 9., 0.]),
        pipe("line", "P", "Q"),
        region(&["line"]),
    ]);
    vector(&mut shut, "", [2., 0., 0.], "m");
    match link {
        "closed_end" => text(get(&mut d, "part"), link, "outlet"),
        "ends" => list(get(&mut d, "part"), link, &["outlet"]),
        "element" => text(&mut shut, link, "part"),
        "node" => text(&mut shut, link, "F"),
        _ => {}
    }
    d.records.push(shut);
    d
}

#[test]
fn every_turn_that_once_left_something_behind_is_refused_and_a_shift_goes_through() {
    let cases = directions_and_loads().into_iter().chain(what_belongs());
    let mut wrong = Vec::new();
    for (name, d, pipes, motion) in cases {
        let before = Model::from_records(d).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        let reason = refused(&before, &turn(&pipes, motion));
        let says =
            |reason: &String| reason.contains("these pipes in place") && !reason.contains("First ");
        if !reason.as_ref().is_some_and(says) {
            wrong.push(format!("{name}: {reason:?}"));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_component_meets_a_pipe_through_every_field_that_can_name_a_node() {
    let mut fields = 0;
    let kinds = MODEL.types["element_ref"].of.iter();
    for kind in kinds.filter(|kind| *kind != "pipe") {
        for (field, domain) in &MODEL.records[kind].fields {
            let domain = &MODEL.types[domain];
            let reaches = |of: &str| domain.of.iter().any(|kind| kind == of);
            if ![Form::Reference, Form::References].contains(&domain.form) {
                continue;
            }
            let mut d = loaded("B");
            let ends = [("A", 0.), ("B", 5.), ("C", 6.), ("K", 9.)];
            d.records.extend(ends.map(|(id, x)| node(id, [x, 0., 0.])));
            d.records.push(pipe("line", "A", "B"));
            let mut part = row(kind, "part");
            if reaches("node") {
                text(&mut part, field, "B");
            } else if reaches("end") {
                let named = end("e", None, Some("B"));
                d.records.push(named);
                match domain.form {
                    Form::References => list(&mut part, field, &["e"]),
                    _ => text(&mut part, field, "e"),
                }
            } else if reaches("pipe") {
                text(&mut part, field, "beyond");
                d.records.push(pipe("beyond", "B", "C"));
            } else {
                continue;
            }
            fields += 1;
            d.records.push(part);
            let mut apart = d.clone();
            apart.records.push(pipe("elsewhere", "C", "K"));
            let before = Model::from_records(d).unwrap();
            let name = format!("{} part", kind.replace('_', " "));
            for (motion, act) in [
                (rotate([0.; 3], X, 90.), "Rotating"),
                (rotate([0.; 3], X, 360.), "Rotating"),
                (rotate([1., 2., 3.], [1., 1., 0.], 1e-9), "Rotating"),
                (mirror(Z), "Mirroring"),
            ] {
                let reason = refused(&before, &turn(&["line"], motion));
                let whole = format!("{act} these pipes in place would leave {name} as it was");
                let reason = reason.unwrap_or_else(|| panic!("{kind}.{field} went through"));
                assert!(reason.starts_with(&whole), "{kind}.{field}: {reason}");
                assert!(
                    reason.ends_with("A shift or a copy is not refused for this reason"),
                    "{reason}"
                );
            }
            assert_eq!(
                refused(&before, &turn(&["line"], shift([1., 2., 3.]))),
                None,
                "{kind}.{field}"
            );
            let mut copy = turn(&["line"], rotate([0.; 3], X, 90.));
            copy["arguments"]["run"]["mode"] = json!("copy");
            copy["arguments"]["run"]["identities"] = json!({"line":"line2","A":"A2","B":"B2"});
            assert_eq!(refused(&before, &copy), None, "{kind}.{field}");
        }
    }
    assert!(fields > 40, "{fields}");
}

#[test]
fn an_end_or_a_replaced_pipe_that_names_the_component_joins_it_too() {
    let base = |rows: Vec<Record>| {
        let mut d = loaded("B");
        d.records.extend([
            node("A", [0.; 3]),
            node("B", [5., 0., 0.]),
            node("C", [6., 0., 0.]),
            pipe("line", "A", "B"),
        ]);
        with(d, rows)
    };
    let mut spanning = row("expansion_joint", "part");
    text(&mut spanning, "replaces_span", "span");
    let mut port = end("e", Some("part"), None);
    vector(&mut port, "", [5000., 0., 0.], "mm");
    let mut imported = row("cap", "part");
    list(&mut imported, "ends", &["port"]);
    let mut shared = row("cap", "part");
    text(&mut shared, "closed_end", "both");
    let mut listed = port.clone();
    listed.id = "port".into();
    listed.fields.remove("element");
    for (name, rows) in [
        (
            "an end that the pipe names too",
            vec![shared, end("both", Some("line"), None)],
        ),
        ("a position at the node", vec![row("cap", "part"), port]),
        ("a listed position at the node", vec![imported, listed]),
        (
            "an end of a cap",
            vec![row("cap", "part"), end("e", Some("part"), Some("B"))],
        ),
        (
            "an end of the replaced pipe",
            vec![
                spanning,
                pipe("span", "C", "D"),
                node("D", [7., 0., 0.]),
                end("e", Some("span"), Some("B")),
            ],
        ),
    ] {
        let before = Model::from_records(base(rows)).unwrap();
        for motion in [rotate([0.; 3], Z, 90.), mirror(X)] {
            assert!(
                refused(&before, &turn(&["line"], motion)).is_some(),
                "{name}"
            );
        }
    }
}

fn tip(model: &Model) -> Point {
    let solved = solve_straight_model(model, PreviewSolverMode::SparseInteractive).unwrap();
    let solved = serde_json::to_value(solved).unwrap();
    let results = solved["results"].as_array().unwrap();
    ["x", "y", "z"].map(|axis| {
        let id = format!("result:disp:B:u{axis}");
        let found = results.iter().find(|r| r["id"] == id.as_str());
        found.unwrap()["value"].as_f64().unwrap()
    })
}

#[test]
fn straight_pipes_away_from_components_still_turn_and_solve_to_the_turned_answer() {
    let mut d = loaded("B");
    d.records.extend([
        node("A", [0.; 3]),
        node("C", [3., 0., 0.]),
        node("B", [3., 2., 0.]),
        pipe("first", "A", "C"),
        pipe("next", "C", "B"),
    ]);
    for id in ["first", "next"] {
        vector(get(&mut d, id), "local_y", Z, "1");
    }
    let before = Model::from_records(d).unwrap();
    let old = tip(&before);
    let after = turned(&before, &turn(&["first", "next"], rotate([0.; 3], X, 90.)));
    let new = tip(&after);
    for (new, hand) in new.into_iter().zip([old[0], -old[2], old[1]]) {
        assert!((new - hand).abs() < 1e-9, "{old:?} {new}");
    }
    // Why: The valve stands between two pipes that stay, so the turned one does not meet it.
    let mut d = bare("valve");
    d.records
        .extend([node("K", [9., 0., 0.]), pipe("last", "B", "K")]);
    let before = Model::from_records(d).unwrap();
    assert_eq!(
        refused(&before, &turn(&["last"], rotate([5., 0., 0.], Z, 90.))),
        None
    );
}

#[test]
fn a_joint_turns_with_its_pipe_only_when_nothing_else_is_named() {
    let all = ["first", "span", "next"];
    let plan = rotate([0.; 3], Z, 90.);
    let at = |model: &Model| {
        let part = model.get("part").unwrap();
        ["x", "y", "z"].map(|axis| part.quantity(&format!("local_y_{axis}")).unwrap().value)
    };
    for ends in [
        vec![],
        vec![("from_node", "F")],
        vec![("from_node", "F"), ("to_node", "G")],
    ] {
        // Why: A joint that names both ends is checked whole, and this one has no frames or stiffness.
        let whole = ends.len() == 2;
        let mut d = joint(&ends);
        vector(get(&mut d, "part"), "local_y", Y, "1");
        let before = Model::from_records(d).unwrap();
        let step = turn(&all, plan.clone());
        if whole {
            assert!(!refused(&before, &step).unwrap().contains("in place"));
            continue;
        }
        let after = turned(&before, &step);
        for (new, hand) in at(&after).into_iter().zip([-1., 0., 0.]) {
            assert!((new - hand).abs() < 1e-12);
        }
        let reason = refused(&before, &turn(&["first", "next"], plan.clone())).unwrap();
        assert!(
            reason.contains("only with the pipe that it replaces"),
            "{reason}"
        );
    }
    let tied = with(joint(&[("from_node", "H")]), []);
    let ended = with(joint(&[]), [end("e", Some("part"), None)]);
    let ended = refused(
        &Model::from_records(ended).unwrap(),
        &turn(&all, plan.clone()),
    );
    let reason = refused(
        &Model::from_records(tied).unwrap(),
        &turn(&all, plan.clone()),
    )
    .unwrap();
    assert_eq!(ended.as_ref(), Some(&reason));
    let whole = "Rotating these pipes in place could leave something of expansion joint part behind. \
        An expansion joint can turn with its pipe only if they name two nodes and no end, and neither is in a pressure region. \
        A shift or a copy is not refused for this reason";
    assert_eq!(reason, whole);
    // Why: The ends of this region lie at the pipes beside the joint, so only its members tie the joint.
    for member in ["part", "span"] {
        let mut region = row("pressure_region", "r");
        list(&mut region, "members", &["first", member, "next"]);
        list(&mut region, "terminals", &["a", "b"]);
        let ends = [
            end("a", Some("first"), Some("A")),
            end("b", Some("next"), Some("B")),
        ];
        let mut d = with(joint(&[]), ends);
        d.records.push(region);
        let before = Model::from_records(d).unwrap();
        assert_eq!(refused(&before, &turn(&all, plan.clone())).unwrap(), whole);
        assert_eq!(refused(&before, &turn(&all, shift([1., 0., 0.]))), None);
    }
    let before = Model::from_records(row_of(["flange", "valve", "tee"])).unwrap();
    let reason = refused(&before, &turn(&["first", "next"], plan)).unwrap();
    // Why: The valve in the middle meets no pipe, but the two beside it do.
    assert!(
        reason.contains("leave flange part0, tee part2 as they were"),
        "{reason}"
    );
}

struct Hand {
    axis: Point,
    at: Point,
    angle: Option<f64>,
}

impl Hand {
    fn new(motion: &Value) -> Self {
        let read = |v: &Value| ["x", "y", "z"].map(|key| v[key].as_f64().unwrap());
        let angle = motion["angle"]["value"].as_f64().map(f64::to_radians);
        let axis = read(&motion[if angle.is_some() { "axis" } else { "normal" }]);
        let size = axis.iter().map(|v| v * v).sum::<f64>().sqrt();
        Self {
            axis: axis.map(|v| v / size),
            at: read(&motion["origin"]),
            angle,
        }
    }

    fn polar(&self, v: Point) -> Point {
        let k = self.axis;
        let along: f64 = (0..3).map(|i| k[i] * v[i]).sum();
        let Some(angle) = self.angle else {
            return [0, 1, 2].map(|i| v[i] - 2. * along * k[i]);
        };
        let (s, c) = angle.sin_cos();
        [0, 1, 2].map(|i| {
            let (j, l) = ((i + 1) % 3, (i + 2) % 3);
            v[i] * c + (k[j] * v[l] - k[l] * v[j]) * s + k[i] * along * (1. - c)
        })
    }

    fn axial(&self, v: Point) -> Point {
        self.polar(v)
            .map(|v| if self.angle.is_none() { -v } else { v })
    }

    fn point(&self, p: Point) -> Point {
        let moved = self.polar([0, 1, 2].map(|i| p[i] - self.at[i]));
        [0, 1, 2].map(|i| moved[i] + self.at[i])
    }
}

fn read(row: &Record, group: &str) -> Option<Point> {
    let keys = ["x", "y", "z"].map(|axis| format!("{group}_{axis}"));
    let found = keys.map(|key| row.quantity(key.trim_start_matches('_')).map(|q| q.value));
    found
        .iter()
        .any(Option::is_some)
        .then(|| found.map(|v| v.unwrap_or(0.)))
}

fn by_hand(name: &str, before: &Model, after: &Model, chosen: &[&str], hand: &Hand) {
    let on = |id: Option<&str>| id.is_some_and(|id| chosen.contains(&id));
    let mut nodes = Vec::new();
    for id in chosen {
        for key in ["from_node", "to_node", "centre", "tangent"] {
            nodes.extend(before.get(id).unwrap().text(key));
        }
    }
    let any = |ids: Option<&[String]>| ids.unwrap_or_default().iter().any(|id| on(Some(id)));
    for row in &before.records().records {
        let new = after.get(&row.id).unwrap();
        let carried = |id: &str| nodes.contains(&id);
        let node = row.text("node").is_some_and(carried);
        let zones = row.list("spans").unwrap_or_default().iter();
        let mut zones = zones.map(|id| before.get(id).unwrap().text("element"));
        let owner = |r: &Record| {
            let whole = r
                .list("members")
                .is_some_and(|ids| ids.iter().all(|id| on(Some(id))));
            let key = if whole { "terminals" } else { "ends" };
            (whole || on(Some(&r.id))) && r.list(key).is_some_and(|ends| ends.contains(&row.id))
        };
        let moves = match row.kind.as_str() {
            "node" => carried(&row.id),
            "end" => on(row.text("element")) || before.records().records.iter().any(owner),
            "pipe" | "bend" => on(Some(&row.id)),
            _ => on(row.text("element")) || node || any(row.list("elements")) || zones.any(on),
        };
        let weight = row.entered("is_weight") == Some(&Datum::Flag(true));
        for (group, axial) in [
            ("", false),
            ("local_y", false),
            ("offset", false),
            ("centre_of_gravity", false),
            ("force", false),
            ("moment", true),
            ("eccentricity", false),
            ("direction", false),
            ("acceleration", false),
        ] {
            let Some(old) = read(row, group) else {
                continue;
            };
            let local = row.text("axes") == Some("local");
            let right = match (moves, group) {
                (false, _) => old,
                (_, "") => hand.point(old),
                (_, "force" | "moment") if weight && !local => old,
                (..) if local && hand.angle.is_some() && !weight => old,
                (..) if local => panic!("{name}: work out {} by hand", row.id),
                _ if axial => hand.axial(old),
                _ => hand.polar(old),
            };
            let found = read(new, group).unwrap();
            let size = old.iter().map(|v| v.abs()).fold(1., f64::max);
            for (a, b) in found.into_iter().zip(right) {
                assert!(
                    (a - b).abs() < 1e-9 * size,
                    "{name}: {} {group} is {found:?}, by hand {right:?}",
                    row.id
                );
            }
        }
    }
}

#[test]
fn each_collected_case_turns_rightly_with_its_bend_selected_or_has_a_named_reason() {
    let mut refusals = Vec::new();
    let mut right = 0;
    for (name, mut d, pipes, motion) in directions_and_loads().into_iter().chain(what_belongs()) {
        let mut chosen = pipes;
        // Why: The same loads, ends and regions matter on a bend, which can be selected.
        for row in &mut d.records {
            let keys = ["from_node", "to_node"];
            let whole =
                keys.iter().all(|key| row.text(key).is_some()) && row.text("closed_end").is_none();
            if ["valve", "flange", "cap", "unclassified"].contains(&row.kind.as_str()) && whole {
                row.kind = "bend".into();
            }
        }
        let bends: Vec<_> = d
            .records
            .iter()
            .filter(|r| r.kind == "bend")
            .map(|r| r.id.clone())
            .collect();
        chosen.extend(bends.iter().map(String::as_str));
        let before = Model::from_records(d).unwrap();
        let step = turn(&chosen, motion.clone());
        if let Some(reason) = refused(&before, &step) {
            refusals.push((name, reason));
            continue;
        }
        by_hand(
            name,
            &before,
            &turned(&before, &step),
            &chosen,
            &Hand::new(&motion),
        );
        right += 1;
    }
    let left = "in place would leave";
    let tied = "An expansion joint can turn with its pipe only if";
    let kink = "This move would put a kink at";
    let named = [
        ("the rods of a joint", left),
        ("a joint without its own ends", left),
        ("a centre node that another pipe carries off", kink),
        ("one side of a valve", kink),
        ("a plane stated near by", kink),
        ("a plane stated far away", kink),
        (
            "a weight in local axes",
            "needs a valid local y reference on part",
        ),
        ("the branch of a tee alone", left),
        ("the branch of an olet alone", left),
        ("a load at the open branch of a tee", left),
        ("an end at the node of a closed end", left),
        ("an end that only the replaced pipe lists", left),
        ("a frame shared with a joint that turns", left),
        ("a joint that names one end backwards", left),
        ("the same joint with both pipes", left),
        ("a node that an end of the replaced pipe names", left),
        ("a third node that an end of a turned joint names", tied),
        ("a third node through the turned pipe", tied),
        ("a third node through an end that names the joint", tied),
        ("a third node that a turned joint names itself", tied),
        ("a terminal beside a turned joint", tied),
        ("a terminal beside a turned pipe of a joint", tied),
        (
            "a closed end that the region of a distant pipe carries off",
            left,
        ),
        ("a listed end that such a region carries off", kink),
        (
            "an end naming its component that such a region carries off",
            kink,
        ),
        (
            "an end at the node of a component that such a region carries off",
            kink,
        ),
        (
            "an end at the place of a component that such a region carries off",
            kink,
        ),
        (
            "a terminal that only its region links to an unfinished valve",
            left,
        ),
        (
            "a terminal that only its region links and that names only its node",
            left,
        ),
        (
            "a terminal that two regions list, with no node on the valve",
            left,
        ),
    ];
    let names: Vec<_> = refusals.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, named.map(|(name, _)| name));
    for ((name, reason), (_, why)) in refusals.iter().zip(named) {
        assert!(reason.contains(why), "{name}: {reason}");
    }
    assert_eq!(right, 18);
}

#[test]
fn a_valve_and_a_joint_that_both_stop_a_turn_are_both_named() {
    let mut d = inline("valve");
    let mut collar = row("expansion_joint", "collar");
    text(&mut collar, "replaces_span", "first");
    d.records
        .extend([collar, end("port", Some("collar"), Some("A"))]);
    let before = Model::from_records(d).unwrap();
    let whole = "Mirroring these pipes in place would leave valve part as it was. Select the components too. \
        An unselected expansion joint can turn only with the pipe that it replaces. Mirroring these pipes \
        in place could leave something of expansion joint collar behind. An expansion joint can turn \
        with its pipe only if they name two nodes and no end, and neither is in a pressure region. \
        A shift or a copy is not refused for this reason";
    assert_eq!(
        refused(&before, &turn(&["first"], mirror(X))).unwrap(),
        whole
    );
}

#[test]
fn a_region_shared_with_a_component_elsewhere_does_not_stop_a_turn() {
    // Why: Both terminals of the region stand at the open ends of pipes, so neither belongs to the valve.
    let mut d = bare("valve");
    let mut start = end("start", None, None);
    vector(&mut start, "", [0.; 3], "m");
    let mut outlet = end("outlet", None, None);
    vector(&mut outlet, "", [9., 0., 0.], "m");
    let mut whole = region(&["first", "part", "next", "last"]);
    // Why: Another member claims each of these by its place, by its node or by its element.
    let named = end("named", None, Some("K"));
    let mut owned = end("owned", Some("last"), None);
    vector(&mut owned, "", [7., 0., 0.], "m");
    list(
        &mut whole,
        "terminals",
        &["start", "outlet", "named", "owned"],
    );
    d.records.extend([
        node("K", [9., 0., 0.]),
        pipe("last", "B", "K"),
        start,
        outlet,
        named,
        owned,
        whole,
    ]);
    let before = Model::from_records(d).unwrap();
    let step = turn(&["last"], rotate([5., 0., 0.], Z, 90.));
    assert_eq!(refused(&before, &step), None);
    let after = turned(&before, &step);
    for (axis, hand) in ["x", "y", "z"].into_iter().zip([5., 4., 0.]) {
        let at = after.get("outlet").unwrap().quantity(axis).unwrap().value;
        assert!((at - hand).abs() < 1e-12);
    }
}

#[test]
fn an_unfinished_part_far_from_the_pipes_does_not_stop_a_turn() {
    let mut d = bare("valve");
    let mut apart = row("valve", "apart");
    text(&mut apart, "to_node", "H");
    let mut left = end("left", None, Some("H"));
    vector(&mut left, "", [2.6, 1., 0.], "m");
    // Why: The smallest number that can be stored is zero once it is read in metres.
    q(&mut left, "z", f64::from_bits(1), "mm");
    let mut own = region(&["apart"]);
    list(&mut own, "terminals", &["left"]);
    d.records.extend([
        node("P", [0., 9., 0.]),
        node("Q", [3., 9., 0.]),
        pipe("line", "P", "Q"),
        apart,
        left,
        own,
    ]);
    let before = Model::from_records(d).unwrap();
    assert_eq!(refused(&before, &turn(&["line"], mirror(X))), None);
}

#[test]
fn an_empty_load_interval_on_a_joint_does_not_stop_a_shift() {
    // Why: The editor makes no such load, but an imported model can hold one.
    let mut d = moved(joint(&[]), &[("G", [3., 0., 0.])]);
    let mut load = row("distributed_load", "empty");
    text(&mut load, "element", "part");
    text(&mut load, "axes", "model");
    q(&mut load, "start", 1., "m");
    q(&mut load, "end", 1., "m");
    q(&mut load, "y", 100., "N/m");
    d.records.push(load);
    let before = Model::from_records(d).unwrap();
    let step = turn(&["first", "span", "next"], shift(Y));
    assert_eq!(refused(&before, &step), None);
    assert_eq!(turned(&before, &step).get("empty"), before.get("empty"));
}

#[test]
fn selecting_the_actual_parts_clears_each_stop_except_an_invalid_weight_or_a_kink() {
    let mut stopped = Vec::new();
    for (name, d, mut chosen, motion) in directions_and_loads().into_iter().chain(what_belongs()) {
        let before = Model::from_records(d).unwrap();
        let parts: Vec<_> = before
            .records()
            .records
            .iter()
            .filter(|row| {
                row.kind != "pipe"
                    && row.id != "twin"
                    && MODEL.types["element_ref"].of.contains(&row.kind)
            })
            .collect();
        chosen.extend(parts.iter().map(|row| row.id.as_str()));
        if before.get("twin").is_some() {
            // Why: The second joint shares both a frame and the endpoint B of the selected pipe.
            let reason = refused(&before, &turn(&chosen, motion.clone())).unwrap();
            assert!(reason.contains("expansion joint twin"), "{reason}");
            chosen.push("twin");
        }
        let step = turn(&chosen, motion.clone());
        if let Some(reason) = refused(&before, &step) {
            stopped.push((name, reason));
            continue;
        }
        let after = turned(&before, &step);
        let hand = Hand::new(&motion);
        let check = |found: Point, expected: Point, old: Point| {
            let norm = |v: Point| v[0].hypot(v[1]).hypot(v[2]);
            let scale = norm(expected).max(norm(old)).max(norm(hand.at));
            for (a, b) in found.into_iter().zip(expected) {
                assert!(
                    (a - b).abs() <= 64. * f64::EPSILON * scale,
                    "{name}: {found:?} versus {expected:?}"
                );
            }
        };
        for row in parts {
            let new = after.get(&row.id).unwrap();
            for group in ["local_y", "centre_of_gravity", "offset"] {
                if let Some(old) = read(row, group) {
                    check(read(new, group).unwrap(), hand.polar(old), old);
                }
            }
            for key in [
                "from_node",
                "to_node",
                "run_node",
                "branch_node",
                "centre",
                "tangent",
            ] {
                if let Some(id) = row.text(key) {
                    assert_eq!(new.text(key), Some(id));
                    let old = read(before.get(id).unwrap(), "").unwrap();
                    check(
                        read(after.get(id).unwrap(), "").unwrap(),
                        hand.point(old),
                        old,
                    );
                }
            }
        }
        assert_eq!(after.get("twin"), before.get("twin"));
        if let Some(frame) = before.get("frame") {
            let moved = after.get("frame").unwrap();
            for column in ["x", "y", "z"] {
                let vector = |r: &Record| {
                    ["x", "y", "z"]
                        .map(|axis| r.quantity(&format!("{axis}{column}")).unwrap().value)
                };
                check(vector(moved), hand.polar(vector(frame)), vector(frame));
            }
        }
    }
    let reasons: Vec<_> = stopped.iter().map(|(name, _)| *name).collect();
    assert_eq!(
        reasons,
        [
            "a centre node that another pipe carries off",
            "a weight in local axes"
        ],
        "{stopped:?}"
    );
    assert!(stopped[0].1.contains("This move would put a kink at"));
    assert!(stopped[1]
        .1
        .contains("needs a valid local y reference on part"));
}

//! A bend selected with its pipes turns whole. Every expected vector is worked out here by hand.
#[path = "support/beside.rs"]
mod beside;
use beside::*;
use open_pipe_stress_canonical_json::model::{Author, Datum, Draft, Model, Record};
use open_pipe_stress_operation_applier::editor::{Editor, History, Travel};
use open_pipe_stress_product_physics::{solve_straight_model, PreviewSolverMode};
use serde_json::{json, Value};

const LINE: [&str; 3] = ["first", "elbow", "next"];

struct Turn {
    name: &'static str,
    motion: Value,
    map: fn(Point) -> Point,
    reflects: bool,
}

fn turns() -> [Turn; 6] {
    fn plan(v: Point) -> Point {
        [-v[1], v[0], v[2]]
    }
    fn skew(v: Point) -> Point {
        [v[2], v[0], v[1]]
    }
    [
        Turn {
            name: "a quarter turn in plan",
            motion: rotate([0.; 3], Z, 90.),
            map: plan,
            reflects: false,
        },
        Turn {
            name: "a turn in plan by 36.87 degrees",
            motion: rotate([0.; 3], Z, 0.6_f64.asin().to_degrees()),
            map: |v| [0.8 * v[0] - 0.6 * v[1], 0.6 * v[0] + 0.8 * v[1], v[2]],
            reflects: false,
        },
        Turn {
            name: "a third of a turn about the diagonal",
            motion: rotate([0.; 3], [1.; 3], 120.),
            map: skew,
            reflects: false,
        },
        Turn {
            name: "a quarter turn about X",
            motion: rotate([0.; 3], X, 90.),
            map: |v| [v[0], -v[2], v[1]],
            reflects: false,
        },
        Turn {
            name: "a quarter turn about Y",
            motion: rotate([0.; 3], Y, 90.),
            map: |v| [v[2], v[1], -v[0]],
            reflects: false,
        },
        Turn {
            name: "a mirror",
            motion: mirror(X),
            map: |v| [-v[0], v[1], v[2]],
            reflects: true,
        },
    ]
}

fn action(id: &str, axes: &str) -> Record {
    let mut load = row("point_load", id);
    text(&mut load, "element", "elbow");
    text(&mut load, "axes", axes);
    // Why: This point lies on the arc of 0.785 m, beyond the length of its chord.
    q(&mut load, "distance", 0.75, "m");
    vector(&mut load, "force", [30., 200., -70.], "N");
    vector(&mut load, "moment", [5., -6., 7.], "N*m");
    vector(&mut load, "eccentricity", [0.01, 0.05, 0.1], "m");
    load
}

fn furnished() -> Draft {
    let mut d = elbow().records().clone();
    let part = get(&mut d, "elbow");
    text(part, "centre", "O");
    text(part, "tangent", "C2");
    list(part, "ends", &["listed"]);
    vector(part, "offset", [0.01, 0.02, 0.03], "m");
    vector(part, "centre_of_gravity", [0.1, 0.2, 0.3], "m");
    let mut listed = row("end", "listed");
    vector(&mut listed, "", [4.5, 0.1, 0.2], "m");
    let mut owned = row("end", "owned");
    text(&mut owned, "element", "elbow");
    vector(&mut owned, "", [4.9, 0.3, 0.], "m");
    d.records.extend([
        node("O", [4.5, 0.5, 0.]),
        node("C2", [5., 0., 0.]),
        listed,
        owned,
        action("local", "local"),
        action("model", "model"),
    ]);
    d
}

fn stored(model: &Model, id: &str, group: &str) -> Point {
    ["x", "y", "z"].map(|axis| {
        let key = format!("{group}_{axis}");
        let row = model.get(id).unwrap();
        row.quantity(key.trim_start_matches('_')).unwrap().value
    })
}

fn near(name: &str, found: Point, hand: Point) {
    for (a, b) in found.into_iter().zip(hand) {
        assert!((a - b).abs() < 1e-9, "{name}: {found:?} is not {hand:?}");
    }
}

#[test]
fn everything_on_a_selected_bend_turns_and_one_undo_puts_it_back() {
    let before = Model::from_records(furnished()).unwrap();
    for Turn {
        name,
        motion,
        map,
        reflects,
    } in turns()
    {
        let step = turn(&LINE, motion);
        assert_eq!(refused(&before, &step), None, "{name}");
        let after = turned(&before, &step);
        let polar = [
            ("A", ""),
            ("T1", ""),
            ("T2", ""),
            ("B", ""),
            ("O", ""),
            ("C2", ""),
            ("listed", ""),
            ("owned", ""),
            ("elbow", "local_y"),
            ("elbow", "offset"),
            ("elbow", "centre_of_gravity"),
            ("model", "force"),
            ("model", "eccentricity"),
        ];
        for (id, group) in polar {
            let hand = map(stored(&before, id, group));
            near(
                &format!("{name}, {id} {group}"),
                stored(&after, id, group),
                hand,
            );
        }
        let sign = if reflects { -1. } else { 1. };
        let couple = map(stored(&before, "model", "moment")).map(|v| sign * v);
        near(name, stored(&after, "model", "moment"), couple);
        // Why: A reflected bend keeps its local x and y, so its own z axis points the other way.
        let [fx, fy, fz] = stored(&before, "local", "force");
        near(name, stored(&after, "local", "force"), [fx, fy, sign * fz]);
        let [mx, my, mz] = stored(&before, "local", "moment");
        near(
            name,
            stored(&after, "local", "moment"),
            [sign * mx, sign * my, mz],
        );
        let [ex, ey, ez] = stored(&before, "local", "eccentricity");
        near(
            name,
            stored(&after, "local", "eccentricity"),
            [ex, ey, sign * ez],
        );
        for key in ["radius", "angle"] {
            let of = |model: &Model| model.get("elbow").unwrap().quantity(key).cloned();
            assert_eq!(of(&before), of(&after), "{name}");
        }
        for id in ["local", "model"] {
            let at = |model: &Model| model.get(id).unwrap().quantity("distance").cloned();
            assert_eq!(at(&before), at(&after), "{name}");
        }
        for actor in AUTHORS {
            let mut editor = Editor::new(&OPERATIONS, before.clone(), ()).unwrap();
            apply(&mut editor, actor, &step);
            let after = editor.model().clone();
            let editor = Editor::new(&OPERATIONS, before.clone(), ()).unwrap();
            let mut history = History::new(editor);
            history.apply(actor, "one", &step.to_string()).unwrap();
            assert_eq!(history.model().stored(), after.stored(), "{name}");
            history.travel(actor, "back", Travel::Undo).unwrap();
            assert_eq!(history.model().stored(), before.stored(), "{name}");
            history.travel(actor, "again", Travel::Redo).unwrap();
            assert_eq!(history.model().stored(), after.stored(), "{name}");
        }
    }
}

fn moves(model: &Model) -> Vec<Point> {
    let solved = solve_straight_model(model, PreviewSolverMode::SparseInteractive).unwrap();
    let solved = serde_json::to_value(solved).unwrap();
    let results = solved["results"].as_array().unwrap();
    let of = |node: &str| {
        ["x", "y", "z"].map(|axis| {
            let id = format!("result:disp:{node}:u{axis}");
            let found = results.iter().find(|r| r["id"] == id.as_str());
            found.unwrap()["value"].as_f64().unwrap()
        })
    };
    ["T1", "T2", "B"].map(of).to_vec()
}

#[test]
fn a_line_turned_with_its_bend_solves_to_the_turned_answer() {
    let before = elbow();
    let old = moves(&before);
    for Turn {
        name, motion, map, ..
    } in turns()
    {
        let new = moves(&turned(&before, &turn(&LINE, motion)));
        for (old, new) in old.iter().zip(new) {
            near(name, new, map(*old));
        }
    }
}

#[test]
fn a_bend_left_out_stops_a_turn_but_a_selected_bend_or_valve_goes_with_its_run() {
    let before = elbow();
    let plan = || rotate([0.; 3], Z, 90.);
    let reason = refused(&before, &turn(&["first", "next"], plan())).unwrap();
    assert!(reason.contains("bend elbow"), "{reason}");
    let mut copy = turn(&LINE, plan());
    copy["arguments"]["run"]["mode"] = json!("copy");
    let names = ["first", "elbow", "next", "A", "T1", "T2", "B"];
    let map = names.map(|id| (id.to_string(), json!(format!("{id}2"))));
    copy["arguments"]["run"]["identities"] = Value::Object(map.into_iter().collect());
    for actor in AUTHORS {
        let mut editor = Editor::new(&OPERATIONS, before.clone(), ()).unwrap();
        apply(&mut editor, actor, &copy);
        let after = editor.model();
        let bend = after.get("elbow2").unwrap();
        assert_eq!(
            bend.text("from_node"),
            after.get("first2").unwrap().text("to_node")
        );
        assert_eq!(
            bend.text("to_node"),
            after.get("next2").unwrap().text("from_node")
        );
        assert_eq!(bend.text("from_node"), Some("T12"));
        assert_eq!(bend.text("to_node"), Some("T22"));
        near("copied arc", stored(after, "elbow2", "local_y"), Y);
        assert_eq!(after.get("elbow"), before.get("elbow"));
    }
    let valve = Model::from_records(inline("valve")).unwrap();
    let step = turn(&["first", "part", "next"], plan());
    assert_eq!(refused(&valve, &step), None);
    near(
        "valve outlet",
        stored(&turned(&valve, &step), "G", ""),
        [0., 2.6, 0.],
    );
    let mut wind = row("wind_load", "wind");
    text(&mut wind, "axes", "model");
    vector(&mut wind, "direction", Y, "1");
    set(
        &mut wind,
        "elements",
        Datum::List(LINE.map(String::from).to_vec()),
    );
    let mut d = elbow().records().clone();
    d.records.push(wind);
    let before = Model::from_records(d).unwrap();
    let mut editor = Editor::new(&OPERATIONS, before.clone(), ()).unwrap();
    apply(&mut editor, Author::Person, &turn(&LINE, plan()));
    near(
        "a shared wind",
        stored(editor.model(), "wind", "direction"),
        [-1., 0., 0.],
    );
    let whole = editor.model().get("wind").unwrap().list("elements");
    assert_eq!(whole.map(<[String]>::len), Some(3));
}

#[test]
fn a_kink_beside_the_bend_is_refused_and_a_roll_about_the_pipe_is_not() {
    let before = elbow();
    let some = ["elbow", "next"];
    for (name, motion) in [
        ("a turn in plan", rotate([4.5, 0., 0.], Z, 20.)),
        ("a mirror", through(mirror([1., 1., 0.]), [4.5, 0., 0.])),
        ("a shift across the pipe", shift([0., 0.5, 0.])),
        (
            "a turn a little over the limit",
            rotate([4.5, 0., 0.], Z, 0.06),
        ),
    ] {
        let reason = refused(&before, &turn(&some, motion)).expect(name);
        let whole =
            "This move would put a kink at T1 between bend elbow and pipe first, which are \
            in line now. Select first too";
        assert_eq!(reason, whole, "{name}");
    }
    let last = refused(&before, &turn(&["first", "elbow"], rotate([0.; 3], X, 20.))).unwrap();
    assert!(
        last.contains("kink at T2 between bend elbow and pipe next"),
        "{last}"
    );
    for (name, motion, map) in [
        (
            "a roll",
            rotate([0.; 3], X, 90.),
            (|v| [v[0], -v[2], v[1]]) as fn(Point) -> Point,
        ),
        ("a shift along the pipe", shift([1., 0., 0.]), |v| v),
        (
            "a turn a little under the limit",
            rotate([4.5, 0., 0.], Z, 0.05),
            |v| {
                let (s, c) = 0.05_f64.to_radians().sin_cos();
                [c * v[0] - s * v[1], s * v[0] + c * v[1], v[2]]
            },
        ),
    ] {
        let step = turn(&some, motion);
        assert_eq!(refused(&before, &step), None, "{name}");
        let after = turned(&before, &step);
        near(
            name,
            stored(&after, "elbow", "local_y"),
            map(stored(&before, "elbow", "local_y")),
        );
        assert_eq!(after.get("A"), before.get("A"));
    }
    // Why: A stub that never was in line with the bend may meet it at any angle.
    let mut d = before.records().clone();
    d.records
        .extend([node("K", [4.5, 0., 1.]), pipe("stub", "T1", "K")]);
    let stubbed = Model::from_records(d).unwrap();
    let step = turn(&["first", "elbow", "next"], rotate([0.; 3], Z, 5.));
    assert_eq!(refused(&stubbed, &step), None);
    // Why: An imported bend can lack the radius or local y that its arc needs.
    for field in ["radius", "local_y_x"] {
        let mut d = before.records().clone();
        for key in [field, "local_y_y", "local_y_z"] {
            if field == key || field == "local_y_x" {
                get(&mut d, "elbow").fields.remove(key);
            }
        }
        let bare = Model::from_records(d).unwrap();
        assert!(
            refused(&bare, &turn(&some, rotate([4.5, 0., 0.], Z, 20.))).is_some(),
            "{field}"
        );
        assert_eq!(
            refused(&bare, &turn(&some, rotate([0.; 3], X, 90.))),
            None,
            "{field}"
        );
    }
}

#[test]
fn a_part_of_the_bend_that_would_stay_is_refused_by_name() {
    let plan = || rotate([0.; 3], Z, 90.);
    let end = |id: &str, node: Option<&str>| {
        let mut end = row("end", id);
        match node {
            Some(node) => text(&mut end, "node", node),
            None => vector(&mut end, "", [4.6, 0.7, 0.], "m"),
        }
        end
    };
    let region = |members: &[&str]| {
        let mut region = row("pressure_region", "region");
        list(&mut region, "members", members);
        list(&mut region, "terminals", &["e"]);
        region
    };
    let line = |rows: Vec<Record>| {
        let mut d = elbow().records().clone();
        d.records.push(node("H", [4., 2., 0.]));
        d.records.extend(rows);
        d
    };
    let mut owned = end("e", Some("H"));
    text(&mut owned, "element", "elbow");
    let mut listed = line(vec![end("e", Some("H"))]);
    list(get(&mut listed, "elbow"), "ends", &["e"]);
    for (name, d) in [
        ("an owned end", line(vec![owned])),
        ("a listed end", listed),
    ] {
        let before = Model::from_records(d).unwrap();
        for motion in [plan(), shift(X)] {
            let reason = refused(&before, &turn(&LINE, motion)).expect(name);
            assert!(reason.contains("end e of bend elbow"), "{name}: {reason}");
        }
    }
    // Why: Only the region links this terminal to the bend.
    let linked = line(vec![end("e", Some("H")), region(&LINE)]);
    let reason = refused(&Model::from_records(linked).unwrap(), &turn(&LINE, plan())).unwrap();
    assert!(
        reason.contains("end e of bend elbow behind, because it names a node that stays"),
        "{reason}"
    );
    let d = line(vec![end("e", None), region(&LINE)]);
    let before = Model::from_records(d).unwrap();
    let after = turned(&before, &turn(&LINE, plan()));
    near("a terminal", stored(&after, "e", ""), [-0.7, 4.6, 0.]);
    let roll = turn(&["elbow", "next"], rotate([0.; 3], X, 90.));
    let reason = refused(&before, &roll).unwrap();
    assert!(
        reason.contains("only part of pressure region region"),
        "{reason}"
    );
    // Why: The first stands at the far end of the pipe that stays, and the second moves with its node.
    for place in [[0.; 3], [5., 6., 0.]] {
        let mut at = end("e", None);
        vector(&mut at, "", place, "m");
        let before = Model::from_records(line(vec![at, region(&LINE)])).unwrap();
        assert_eq!(refused(&before, &roll), None);
        let map = |v: Point| [v[0], -v[2], v[1]];
        near(
            "a kept terminal",
            stored(&turned(&before, &roll), "e", ""),
            map(place),
        );
    }
    // Why: A terminal on the axis of a whole region stays in place and is still right.
    let mut at = end("e", None);
    vector(&mut at, "", [0., 0., 1.], "m");
    let before = Model::from_records(line(vec![at, region(&LINE)])).unwrap();
    assert_eq!(refused(&before, &turn(&LINE, plan())), None);
}

#[test]
fn a_weight_on_a_turned_bend_keeps_pointing_down() {
    for axes in ["model", "local"] {
        let mut d = elbow().records().clone();
        let mut weight = action("weight", axes);
        for key in ["moment_x", "moment_y", "moment_z"] {
            weight.fields.remove(key);
        }
        set(&mut weight, "is_weight", Datum::Flag(true));
        // Why: The bend turns from +X to +Y and its local y starts along +X, so its local z points down.
        let force = if axes == "model" {
            [0., 0., -70.]
        } else {
            [0., 0., 70.]
        };
        vector(&mut weight, "force", force, "N");
        d.records.push(weight);
        let before = Model::from_records(d).unwrap();
        for degrees in [90., 37.] {
            let after = turned(&before, &turn(&LINE, rotate([0.; 3], Z, degrees)));
            near(axes, stored(&after, "weight", "force"), force);
            let (s, c) = degrees.to_radians().sin_cos();
            let arm = if axes == "model" {
                [c * 0.01 - s * 0.05, s * 0.01 + c * 0.05, 0.1]
            } else {
                [0.01, 0.05, 0.1]
            };
            near(axes, stored(&after, "weight", "eccentricity"), arm);
        }
    }
}

#[test]
fn a_load_at_the_very_end_of_a_bend_stays_there_when_the_turned_chord_rounds() {
    let mut d = elbow().records().clone();
    get(&mut d, "elbow").fields.remove("angle");
    let arc = std::f64::consts::FRAC_PI_4;
    let mut shifted = 0;
    for end in [
        arc.next_down().next_down(),
        arc.next_down(),
        arc,
        arc.next_up(),
    ] {
        let mut load = action("tip", "model");
        q(&mut load, "distance", end, "m");
        let mut d = d.clone();
        d.records.push(load);
        let before = Model::from_records(d).unwrap();
        let probe = Editor::new(&OPERATIONS, before.clone(), ()).unwrap();
        // Why: A shift by zero applies the ordinary check to the entry itself.
        let still = turn(&LINE, rotate([0.; 3], Z, 0.));
        if probe
            .check(Author::Person, "try", &still.to_string())
            .is_err()
        {
            continue;
        }
        for step in 1..60 {
            let motion = rotate([0.3, 0.7, 0.], [0., 0.2, 1.], f64::from(step) * 6.);
            let step = turn(&LINE, motion);
            let after = turned(&before, &step);
            let at = after
                .get("tip")
                .unwrap()
                .quantity("distance")
                .unwrap()
                .value;
            assert!((at - end).abs() < 1e-12, "{at} {end}");
            shifted += usize::from(at != end);
        }
    }
    assert!(shifted > 0);
}

fn wide(degrees: f64, from: Point, to: Point, y: Point, legs: [Point; 2]) -> Draft {
    let mut d = elbow().records().clone();
    for (id, place) in [("T1", from), ("T2", to), ("A", legs[0]), ("B", legs[1])] {
        vector(get(&mut d, id), "", place, "m");
    }
    let part = get(&mut d, "elbow");
    q(part, "angle", degrees, "deg");
    vector(part, "local_y", y, "1");
    d
}

#[test]
fn a_bend_of_a_half_circle_or_more_meets_its_pipes_along_its_own_arc() {
    // Why: This arc leaves along -X, runs three quarters round and arrives along -Y.
    let major = wide(
        270.,
        [4.5, 0., 0.],
        [5., 0.5, 0.],
        [-1., 1., 0.],
        [[8., 0., 0.], [5., -4., 0.]],
    );
    let kinked = turn(&["elbow", "next"], rotate([4.5, 0., 0.], Z, 20.));
    let before = Model::from_records(major.clone()).unwrap();
    let reason = refused(&before, &kinked).unwrap();
    assert!(
        reason.contains("kink at T1 between bend elbow and pipe first"),
        "{reason}"
    );
    let roll = turn(&["elbow", "next"], rotate([0.; 3], X, 90.));
    assert_eq!(refused(&before, &roll), None);
    let half = wide(180., [5., 0., 0.], [5., 1., 0.], X, [[0.; 3], [0., 1., 0.]]);
    for (mut d, at, stub) in [
        (major, [4.5, -3., 0.], "stub"),
        (half, [5., 0., 2.], "stub"),
    ] {
        d.records.extend([node("K", at), pipe(stub, "K", "T1")]);
        let before = Model::from_records(d).unwrap();
        let whole = turn(&LINE, rotate([0.; 3], Z, 5.));
        // Why: The stub never was in line with the bend.
        assert_eq!(refused(&before, &whole), None);
    }
}

#[test]
fn a_kink_that_only_the_stored_nodes_have_is_refused() {
    // Why: So far away the rounded chord turns the ends of this bend, which is almost a half circle.
    let base = 3e11;
    let top = base + (89.5_f64).to_radians().sin();
    let mut d = wide(
        179.,
        [base, base, 0.],
        [base, top, 0.],
        X,
        [[base - 5., base, 0.], [base - 5., top, 0.]],
    );
    get(&mut d, "elbow").fields.remove("angle");
    // Why: The bend takes its angle from the chord as stored, and the pipe has to meet that arc.
    let half = (top - base).asin();
    let leg = [half.cos(), half.sin()];
    vector(
        get(&mut d, "A"),
        "",
        [base - 1e4 * leg[1], base - 1e4 * leg[0], 0.],
        "m",
    );
    let before = Model::from_records(d).unwrap();
    let mut stopped = 0;
    for degrees in 1..90 {
        let axis = [leg[1], leg[0], 0.];
        let motion = rotate([base, base, 0.], axis, f64::from(degrees));
        if let Some(reason) = refused(&before, &turn(&["elbow", "next"], motion)) {
            stopped += usize::from(reason.contains("kink at T1"));
        }
    }
    assert!(stopped > 0);
}

#[test]
fn a_part_of_a_region_beside_a_bend_may_move_when_its_terminal_is_right() {
    let mut e = row("end", "e");
    vector(&mut e, "", [5., 6., 0.], "m");
    let mut region = row("pressure_region", "region");
    list(&mut region, "members", &LINE);
    list(&mut region, "terminals", &["e"]);
    for place in [[5., 6., 0.], [5., 0.5, 0.]] {
        let mut e = e.clone();
        vector(&mut e, "", place, "m");
        let mut d = elbow().records().clone();
        d.records.extend([e, region.clone()]);
        let before = Model::from_records(d).unwrap();
        // Why: The whole line lies in the plane of the mirror, so nothing has to move.
        assert_eq!(refused(&before, &turn(&["elbow", "next"], mirror(Z))), None);
    }
    let mut d = elbow().records().clone();
    let mut joint = row("expansion_joint", "ej");
    text(&mut joint, "replaces_span", "first");
    vector(&mut e, "", [0.; 3], "m");
    list(&mut region, "members", &["ej", "elbow", "next"]);
    d.records.extend([joint, e, region]);
    let before = Model::from_records(d).unwrap();
    let along = turn(&["elbow", "next"], shift([1., 0., 0.]));
    assert_eq!(refused(&before, &along), None);
}

#[test]
fn an_end_of_a_pipe_moved_with_a_bend_does_not_stay_behind() {
    for placed in [false, true] {
        let mut d = elbow().records().clone();
        let mut e = row("end", "e");
        text(&mut e, "element", "first");
        text(&mut e, "node", "H");
        if placed {
            vector(&mut e, "", [4., 2., 0.], "m");
        }
        d.records.extend([node("H", [4., 2., 0.]), e]);
        let before = Model::from_records(d).unwrap();
        let reason = refused(&before, &turn(&LINE, rotate([0.; 3], Z, 90.))).unwrap();
        assert!(reason.contains("end e of pipe first behind"), "{reason}");
    }
}

#[test]
fn a_transform_does_not_report_a_weight_that_turned_with_its_bend() {
    let mut d = elbow().records().clone();
    let mut weight = action("weight", "model");
    for key in ["moment_x", "moment_y", "moment_z"] {
        weight.fields.remove(key);
    }
    vector(&mut weight, "force", [0., 0., -70.], "N");
    set(&mut weight, "is_weight", Datum::Flag(true));
    d.records.push(weight);
    let before = Model::from_records(d).unwrap();
    for motion in [rotate([0.; 3], Z, 180.), rotate([0.; 3], X, 90.), mirror(X)] {
        let mut editor = Editor::new(&OPERATIONS, before.clone(), ()).unwrap();
        let receipt = apply(&mut editor, Author::Person, &turn(&LINE, motion.clone()));
        assert!(receipt[0].affected_loads.is_empty());
        near(
            "a weight in model axes",
            stored(editor.model(), "weight", "force"),
            [0., 0., -70.],
        );
        let mut local = before.records().clone();
        let load = get(&mut local, "weight");
        text(load, "axes", "local");
        vector(load, "force", [0., 0., 70.], "N");
        let after = turned(&Model::from_records(local).unwrap(), &turn(&LINE, motion));
        let ends = ["T1", "T2"].map(|id| stored(&after, id, ""));
        let chord = [0, 1, 2].map(|i| ends[1][i] - ends[0][i]);
        let global = in_model_axes(
            chord,
            stored(&after, "elbow", "local_y"),
            stored(&after, "weight", "force"),
        );
        near("a weight in local axes", global, [0., 0., -70.]);
    }
}

// Why: The axes are worked out here from their definition, apart from the code under test.
fn in_model_axes(chord: Point, y: Point, v: Point) -> Point {
    let dot = |a: Point, b: Point| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let unit = |a: Point| a.map(|v| v / dot(a, a).sqrt());
    let x = unit(chord);
    let along = dot(y, x);
    let y = unit([0, 1, 2].map(|i| y[i] - along * x[i]));
    let z = [0, 1, 2].map(|i| {
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        x[j] * y[k] - x[k] * y[j]
    });
    [0, 1, 2].map(|i| v[0] * x[i] + v[1] * y[i] + v[2] * z[i])
}

#[test]
fn a_line_entered_in_mixed_units_turns_to_the_same_place() {
    let mut d = elbow().records().clone();
    q(get(&mut d, "B"), "y", 6000., "mm");
    q(get(&mut d, "T1"), "x", 4.5 / 0.3048, "ft");
    q(get(&mut d, "T2"), "y", 0.5 / 0.0254, "in");
    let before = Model::from_records(d).unwrap();
    let after = turned(&before, &turn(&LINE, rotate([0.; 3], Z, 90.)));
    let metres = |id: &str| {
        ["x", "y", "z"].map(|key| {
            let found = after.get(id).unwrap().quantity(key).unwrap();
            let factor = match found.unit.as_str() {
                "mm" => 1e-3,
                "ft" => 0.3048,
                "in" => 0.0254,
                _ => 1.,
            };
            found.value * factor
        })
    };
    near("B", metres("B"), [-6., 5., 0.]);
    near("T1", metres("T1"), [0., 4.5, 0.]);
    near("T2", metres("T2"), [-0.5, 5., 0.]);
    let old = moves(&before);
    for (old, new) in old.iter().zip(moves(&after)) {
        near("the solved line", new, [-old[1], old[0], old[2]]);
    }
}

#[test]
fn a_kink_is_measured_on_the_arc_that_the_solver_uses() {
    // Why: The stated angle may differ a little from the arc of the chord and radius. That decides here.
    let slope = 0.004503;
    let mut d = elbow().records().clone();
    for id in ["T2", "B"] {
        q(get(&mut d, id), "x", 5.000_000_5, "m");
    }
    let mut inclined = d.clone();
    q(get(&mut inclined, "A"), "y", slope, "m");
    let inclined = Model::from_records(inclined).unwrap();
    let step = turn(&["elbow", "next"], rotate([4.5, 0., 0.], Z, 20.));
    let reason = refused(&inclined, &step).unwrap();
    assert!(reason.contains("kink at T1"), "{reason}");
    let level = Model::from_records(d).unwrap();
    let down = turn(&["elbow", "next"], shift([0., -slope, 0.]));
    assert_eq!(refused(&level, &down), None);
}

#[test]
fn a_terminal_moves_with_its_owner_and_is_not_left_at_a_centre_or_tangent_node() {
    let place = |id: &str, at: Point| {
        let mut end = row("end", id);
        vector(&mut end, "", at, "m");
        end
    };
    let zone = |members: &[&str], terminals: &[&str]| {
        let mut region = row("pressure_region", "region");
        list(&mut region, "members", members);
        list(&mut region, "terminals", terminals);
        region
    };
    let along = |pipes: &[&str]| turn(pipes, shift([1., 0., 0.]));
    for (key, at) in [("centre", [4.5, 0.5, 0.]), ("tangent", [5., 0., 0.])] {
        let mut d = elbow().records().clone();
        text(get(&mut d, "elbow"), key, "O");
        d.records
            .extend([node("O", at), place("e", at), zone(&LINE, &["e"])]);
        let before = Model::from_records(d).unwrap();
        let reason = refused(&before, &along(&["elbow", "next"])).unwrap();
        assert!(
            reason.contains("only part of pressure region region"),
            "{key}: {reason}"
        );
    }
    for owner in ["first", "elbow", "listed"] {
        let mut d = elbow().records().clone();
        let mut own = place("own", [-0.1, 0., 0.]);
        if owner == "listed" {
            list(get(&mut d, "elbow"), "ends", &["own"]);
        } else {
            text(&mut own, "element", owner);
        }
        let mut far = row("end", "far");
        text(&mut far, "element", "last");
        text(&mut far, "node", "K");
        let mut last = pipe("last", "B", "K");
        vector(&mut last, "local_y", Z, "1");
        d.records.extend([
            node("K", [5., 9., 0.]),
            last,
            own,
            far,
            zone(&["first", "elbow", "next", "last"], &["own", "far"]),
        ]);
        let before = Model::from_records(d).unwrap();
        let step = along(&LINE);
        assert_eq!(refused(&before, &step), None, "{owner}");
        near(
            owner,
            stored(&turned(&before, &step), "own", ""),
            [0.9, 0., 0.],
        );
    }
}

#[test]
fn a_terminal_that_moves_is_accepted_and_one_that_stays_is_refused_however_it_is_linked() {
    let some = ["elbow", "next"];
    let floating = [4.6, 0.7, 0.];
    let zone = |id: &str, members: &[&str]| {
        let mut region = row("pressure_region", id);
        list(&mut region, "members", members);
        list(&mut region, "terminals", &["e"]);
        region
    };
    let mut e = row("end", "e");
    vector(&mut e, "", floating, "m");
    let roll = |pipes: &[&str]| turn(pipes, rotate([0.; 3], X, 90.));
    let line = |rows: Vec<Record>| {
        let mut d = elbow().records().clone();
        d.records.extend(rows);
        d
    };
    let mut joint = row("expansion_joint", "ej");
    text(&mut joint, "replaces_span", "first");
    let whole = line(vec![
        e.clone(),
        joint,
        zone("region", &["ej", "elbow", "next"]),
    ]);
    let mut cases = vec![(
        "a whole region with a joint",
        whole,
        turn(&LINE, shift([1., 0., 0.])),
        Some([5.6, 0.7, 0.]),
    )];
    for owner in ["elbow", "next"] {
        let mut owned = e.clone();
        text(&mut owned, "element", owner);
        let d = line(vec![owned, zone("region", &LINE)]);
        cases.push((owner, d, roll(&some), Some([4.6, 0., 0.7])));
    }
    let mut listed = line(vec![e.clone(), zone("region", &LINE)]);
    list(get(&mut listed, "elbow"), "ends", &["e"]);
    cases.push(("a listed end", listed, roll(&some), Some([4.6, 0., 0.7])));
    let both = vec![e.clone(), zone("full", &some), zone("region", &LINE)];
    cases.push(("two regions", line(both), roll(&some), Some([4.6, 0., 0.7])));
    // Why: The terminal is where an unrelated pipe starts, but nothing links the two.
    let mut other = pipe("other", "P", "Q");
    vector(&mut other, "local_y", X, "1");
    let beside = line(vec![
        node("P", floating),
        node("Q", [4.6, 0.7, 3.]),
        other,
        e.clone(),
        zone("region", &LINE),
    ]);
    cases.push((
        "another pipe",
        beside,
        roll(&["elbow", "next", "other"]),
        None,
    ));
    let mut last = e.clone();
    vector(&mut last, "", [5., 6., 0.], "m");
    let outside = line(vec![last, zone("region", &["first", "elbow"])]);
    cases.push(("a pipe outside the region", outside, roll(&some), None));
    for (name, d, step, hand) in cases {
        let before = Model::from_records(d).unwrap();
        let reason = refused(&before, &step);
        if let Some(hand) = hand {
            assert_eq!(reason, None, "{name}");
            near(name, stored(&turned(&before, &step), "e", ""), hand);
        } else {
            assert!(
                reason.is_some_and(|why| why.contains("end e of bend elbow")),
                "{name}"
            );
        }
    }
}

fn return_line() -> Draft {
    let mut d = elbow().records().clone();
    let mut second = get(&mut d, "elbow").clone();
    second.id = "second".into();
    text(&mut second, "from_node", "T2");
    text(&mut second, "to_node", "T3");
    vector(&mut second, "local_y", Y, "1");
    text(&mut second, "centre", "O");
    text(get(&mut d, "elbow"), "centre", "O");
    vector(get(&mut d, "B"), "", [0., 1., 0.], "m");
    text(get(&mut d, "next"), "from_node", "T3");
    d.records.extend([
        second,
        node("O", [4.5, 0.5, 0.]),
        node("T3", [4.5, 1., 0.]),
        node("K", [5., 0.5, 0.]),
    ]);
    d
}

#[test]
fn two_selected_bends_do_not_leave_a_terminal_to_each_other() {
    let line = ["first", "elbow", "second", "next"];
    let bent = |node: Option<&str>, at: Point| {
        let mut d = return_line();
        let mut e = row("end", "e");
        vector(&mut e, "", at, "m");
        if let Some(node) = node {
            text(&mut e, "node", node);
        }
        let mut region = row("pressure_region", "region");
        list(&mut region, "members", &line);
        list(&mut region, "terminals", &["e"]);
        d.records.extend([e, region]);
        Model::from_records(d).unwrap()
    };
    let along = |pipes: &[&str]| turn(pipes, shift([1., 0., 0.]));
    // Why: K has the place of T2, but no part of the line names it.
    let named = refused(&bent(Some("K"), [5., 0.5, 0.]), &along(&line)).unwrap();
    assert!(named.contains("it names a node that stays"), "{named}");
    let shared = refused(&bent(None, [4.5, 0.5, 0.]), &along(&["elbow", "second"])).unwrap();
    assert!(shared.contains("end e of bend elbow behind"), "{shared}");
    let before = bent(None, [5., 0.5, 0.]);
    for pipes in [&line[..], &line[1..3]] {
        let step = along(pipes);
        assert_eq!(refused(&before, &step), None);
        near(
            "a terminal at T2",
            stored(&turned(&before, &step), "e", ""),
            [6., 0.5, 0.],
        );
    }
}

fn has(part: &str) -> &'static [&'static str] {
    match part {
        "first" => &["A", "T1"],
        "elbow" => &["T1", "T2", "O"],
        "second" => &["T2", "T3", "O"],
        "next" => &["T3", "B"],
        _ => &["V", "W"],
    }
}

struct Terminal {
    node: Option<&'static str>,
    place: Option<&'static str>,
    owner: Option<&'static str>,
    region: Vec<&'static str>,
}

impl Terminal {
    fn owners(&self) -> Vec<&'static str> {
        self.owner
            .map_or_else(|| self.region.clone(), |owner| vec![owner])
    }

    // Why: This says where a terminal belongs from the line alone. It is none where nobody can tell.
    fn moves(&self, selected: &[&str]) -> Option<bool> {
        let owners = self.owners();
        let spot = self.node.or(self.place).unwrap();
        if owners.iter().any(|part| has(part).contains(&spot)) {
            return Some(selected.iter().any(|part| has(part).contains(&spot)));
        }
        let along = owners.iter().filter(|part| selected.contains(part)).count();
        match along {
            0 => Some(false),
            n if n == owners.len() => Some(true),
            _ => None,
        }
    }

    fn linked(&self) -> bool {
        let spot = self.node.or(self.place).unwrap();
        self.owners().iter().any(|part| has(part).contains(&spot))
    }

    // Why: A terminal of one part at the end of another contradicts itself, and nobody can say what is right.
    fn contradictory(&self) -> bool {
        let spot = self.node.or(self.place).unwrap();
        !["K", "H"].contains(&spot) && !self.linked()
    }

    fn ordinary(&self) -> bool {
        self.linked() && self.node.or(self.place) != Some("O")
    }
}

#[test]
fn every_terminal_of_a_small_set_ends_where_it_belongs_or_stops_the_move() {
    let mut line = return_line();
    let mut valve = pipe("valve", "V", "W");
    valve.kind = "valve".into();
    vector(&mut valve, "local_y", Z, "1");
    line.records.extend([
        node("H", [4.6, 0.7, 0.]),
        node("V", [0., 20., 0.]),
        node("W", [1., 20., 0.]),
        valve,
    ]);
    let at = |d: &Draft, id: &str| stored(&Model::from_records(d.clone()).unwrap(), id, "");
    type Move = (Value, fn(Point) -> Point, Vec<&'static str>);
    let right: fn(Point) -> Point = |p| [p[0] + 1., p[1], p[2]];
    let moves: [Move; 5] = [
        (shift(X), right, vec!["first", "elbow", "second", "next"]),
        (shift(X), right, vec!["elbow", "second"]),
        (shift(X), right, vec!["first", "elbow", "second"]),
        (
            rotate([0.; 3], X, 90.),
            |p| [p[0], -p[2], p[1]],
            vec!["elbow", "second", "next"],
        ),
        (
            mirror(Z),
            |p| [p[0], p[1], -p[2]],
            vec!["elbow", "second", "next"],
        ),
    ];
    let spots = [
        (None, Some("T1")),
        (None, Some("T2")),
        (None, Some("O")),
        (None, Some("H")),
        (Some("K"), Some("K")),
        (Some("H"), None),
        (Some("B"), Some("B")),
    ];
    let regions = [
        vec!["first", "elbow", "second", "next"],
        vec!["elbow", "second"],
        vec!["first", "elbow"],
        vec!["elbow", "next", "valve"],
    ];
    let mut outcomes = [0, 0];
    for (motion, map, selected) in &moves {
        for (node, place) in spots {
            for region in &regions {
                for owner in [None, Some("elbow"), Some("listed"), Some("next")] {
                    let part = if owner == Some("listed") {
                        Some("elbow")
                    } else {
                        owner
                    };
                    if part.is_some_and(|part| !region.contains(&part)) {
                        continue;
                    }
                    let (region, owner_part) = (region.clone(), part);
                    let case = Terminal {
                        node,
                        place,
                        owner: owner_part,
                        region,
                    };
                    if case.contradictory() {
                        continue;
                    }
                    let mut d = line.clone();
                    let mut e = row("end", "e");
                    if let Some(node) = node {
                        text(&mut e, "node", node);
                    }
                    if let Some(place) = place {
                        vector(&mut e, "", at(&line, place), "m");
                    }
                    match owner {
                        Some("listed") => list(get(&mut d, "elbow"), "ends", &["e"]),
                        Some(owner) => text(&mut e, "element", owner),
                        None => {}
                    }
                    let mut zone = row("pressure_region", "region");
                    list(&mut zone, "members", &case.region);
                    list(&mut zone, "terminals", &["e"]);
                    d.records.extend([e, zone]);
                    let name = format!(
                        "{motion} of {selected:?}: node {node:?}, place {place:?}, owner {owner:?}, region {:?}",
                        case.region
                    );
                    let before = Model::from_records(d).unwrap();
                    let mut editor = Editor::new(&OPERATIONS, before, ()).unwrap();
                    let step = turn(selected, motion.clone()).to_string();
                    let done = editor.apply(Author::Person, "one", &step);
                    outcomes[usize::from(done.is_ok())] += 1;
                    let start = at(&line, node.or(place).unwrap());
                    if let Err(reason) = done {
                        assert!(!case.ordinary() && map(start) != start, "{name}: {reason}");
                        continue;
                    }
                    let hand = match case.moves(selected) {
                        Some(true) => map(start),
                        Some(false) => start,
                        None if map(start) == start => start,
                        None => panic!("{name}: nobody can tell where it belongs"),
                    };
                    for id in node.into_iter().chain(place.map(|_| "e")) {
                        near(&name, stored(editor.model(), id, ""), hand);
                    }
                }
            }
        }
    }
    assert!(outcomes.iter().all(|count| *count > 50), "{outcomes:?}");
}

#[test]
fn a_mirrored_copy_moves_the_bend_markers_both_ends_and_the_station_on_the_arc() {
    let before = Model::from_records(furnished()).unwrap();
    let mut step = turn(&LINE, mirror(X));
    let run = &mut step["arguments"]["run"];
    run["mode"] = json!("copy");
    for id in ["first", "elbow", "next", "A", "T1", "T2", "B", "O", "C2"] {
        run["identities"][id] = json!(format!("{id}-copy"));
    }
    for actor in AUTHORS {
        let mut history = History::new(Editor::new(&OPERATIONS, before.clone(), ()).unwrap());
        history.apply(actor, "copy", &step.to_string()).unwrap();
        let after = history.model().clone();
        for (id, place) in [
            ("T1-copy", [-4.5, 0., 0.]),
            ("T2-copy", [-5., 0.5, 0.]),
            ("O-copy", [-4.5, 0.5, 0.]),
            ("C2-copy", [-5., 0., 0.]),
            ("first-copy:listed", [-4.5, 0.1, 0.2]),
            ("first-copy:owned", [-4.9, 0.3, 0.]),
        ] {
            assert_eq!(stored(&after, id, ""), place);
        }
        let bend = after.get("elbow-copy").unwrap();
        assert_eq!(bend.text("centre"), Some("O-copy"));
        assert_eq!(bend.text("tangent"), Some("C2-copy"));
        assert_eq!(bend.list("ends").unwrap(), ["first-copy:listed"]);
        assert_eq!(
            after.get("first-copy:owned").unwrap().text("element"),
            Some("elbow-copy")
        );
        for id in ["first-copy:local", "first-copy:model"] {
            let load = after.get(id).unwrap();
            assert_eq!(load.text("element"), Some("elbow-copy"));
            assert_eq!(load.quantity("distance").unwrap().value, 0.75);
        }
        assert_eq!(stored(&after, "first-copy:local", "moment"), [-5., 6., 7.]);
        assert_eq!(stored(&after, "first-copy:model", "moment"), [5., 6., -7.]);
        history.travel(actor, "undo", Travel::Undo).unwrap();
        assert_eq!(history.model().stored(), before.stored());
        history.travel(actor, "redo", Travel::Redo).unwrap();
        assert_eq!(history.model().stored(), after.stored());
    }
}

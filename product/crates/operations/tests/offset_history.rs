//! Undo turns and offsets of a valve out of order. An accepted act must leave every offset where it was entered.
#[path = "support/advice.rs"]
mod advice;
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
#[path = "support/weights.rs"]
mod weights;

use beam::{q, row, text};
use open_pipe_stress_canonical_json::model::{Author, Model};
use open_pipe_stress_operation_applier::editor::{Document, Editor, History, Movement, Travel};
use requests::*;
use serde_json::{json, Value};
use weights::*;

const HISTORIES: u64 = 240;
const CENTRE: &str = "centre_of_gravity_";

fn opening(arm: Point) -> Model {
    let mut data = pair([[0.; 3], [2., 0., 0.], [3., 0., 0.]], [None, None], vec![]);
    data.records.retain(|r| r.id != "BC");
    let mut valve = row("valve", "V");
    text(&mut valve, "from_node", "B");
    text(&mut valve, "to_node", "C");
    for key in [
        "geometry_source",
        "modifier_source",
        "stiffness_behaviour_reference",
    ] {
        text(&mut valve, key, "Invented");
    }
    for (key, value, unit) in [
        ("rigid_body_length", 1., "m"),
        ("end_a_size", 0.2, "m"),
        ("end_b_size", 0.2, "m"),
        ("component_weight", 1000., "N"),
    ] {
        q(&mut valve, key, value, unit);
    }
    for (key, value) in KEYS.into_iter().zip([0.2, -0.3, 1.]) {
        q(&mut valve, &format!("local_y_{key}"), value, "1");
    }
    for (key, value) in KEYS.into_iter().zip(arm) {
        q(&mut valve, &format!("{CENTRE}{key}"), value, "m");
    }
    data.records.push(valve);
    Model::from_records(data).unwrap()
}

fn metres(model: &Model, id: &str, group: &str) -> Point {
    KEYS.map(|key| {
        let value = model
            .get(id)
            .unwrap()
            .quantity(&format!("{group}{key}"))
            .unwrap();
        value.value * if value.unit == "mm" { 1e-3 } else { 1. }
    })
}

fn cross(a: Point, b: Point) -> Point {
    std::array::from_fn(|i| a[(i + 1) % 3] * b[(i + 2) % 3] - a[(i + 2) % 3] * b[(i + 1) % 3])
}

fn dot(a: Point, b: Point) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}

fn unit(v: Point) -> Point {
    v.map(|x| x / dot(v, v).sqrt())
}

// Why: The components on the valve's own axes say where the offset lies, whichever way the valve points.
fn seated(model: &Model) -> Point {
    let [b, c] = ["B", "C"].map(|id| metres(model, id, ""));
    let x = unit(std::array::from_fn(|i| c[i] - b[i]));
    let z = unit(cross(x, metres(model, "V", "local_y_")));
    [x, cross(z, x), z].map(|axis| dot(axis, metres(model, "V", CENTRE)))
}

fn far(a: Point, b: Point) -> bool {
    (0..3).any(|i| (a[i] - b[i]).abs() > 1e-12)
}

struct Draw(u64);
impl Draw {
    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as usize % limit
    }
}

fn vector(group: &str, at: Point, unit: &str) -> Value {
    let size = if unit == "mm" { 1e3 } else { 1. };
    let values = KEYS.into_iter().zip(at);
    json!(values
        .map(|(key, v)| (
            format!("{group}{key}"),
            json!({"value":v * size,"unit":unit})
        ))
        .collect::<std::collections::BTreeMap<_, _>>())
}

fn set(id: &str, kind: &str, values: Value) -> Value {
    json!({"id":id,"operation":"set_field","arguments":{"target":id,"record":kind,"values":values}})
}

fn state(h: &History<()>) -> Value {
    json!([h.model().stored(), h.steps().collect::<Vec<_>>()])
}

// Why: Doing exactly what a refusal says must make the refused act possible.
fn follow(h: &mut History<()>, reason: &str, act: Travel) -> Result<Movement, String> {
    let sure = advice::sure(reason, h);
    let mut go = |act| h.travel(Author::Person, "follow", act);
    if let Some((_, way)) = reason.split_once("First ") {
        for part in way.split(", then ") {
            let (act, step) = part.split_once(" step ").unwrap();
            let step = step.parse().unwrap();
            go(match act {
                "undo" => Travel::UndoStep(step),
                "redo" => Travel::RedoStep(step),
                _ => panic!("{part}"),
            })?;
        }
        return go(act);
    }
    if let Some(mut acts) = sure {
        // Why: The last one named is the refused act itself.
        acts.pop();
        for act in acts {
            go(act)?;
        }
        return go(act);
    }
    assert!(
        reason.ends_with("Undo from the newest step back instead"),
        "{reason}"
    );
    loop {
        if let Ok(done) = go(act) {
            return Ok(done);
        }
        go(Travel::Undo)?;
    }
}

#[test]
fn random_acts_never_move_an_entered_offset_on_its_valve_and_every_named_order_works() {
    let list = catalogue();
    let places = [
        [3., 0., 0.],
        [4., 0., 0.],
        [2., 1., 0.],
        [2., 2., 0.],
        [1., 0., 0.],
        [2.5, 0.75, 0.5],
    ];
    let arms = [
        [0.; 3],
        [-0.5, 0., 0.],
        [0., -0.5, 0.],
        [0., 0., 0.25],
        [0.1, -0.2, 0.3],
    ];
    let [mut kept, mut followed] = [0; 2];
    for seed in 1..=HISTORIES {
        let draw = &mut Draw(seed * 0x9E37_79B9);
        let who = |draw: &mut Draw| AUTHORS[draw.below(2)];
        let start = opening([[0.; 3], arms[4]][usize::from(seed % 4 == 0)]);
        let mut h = History::new(Editor::new(&list, start.clone(), ()).unwrap());
        // Why: Each offset gives all three components, so the latest one applied alone decides.
        let mut given: Vec<Option<Point>> = Vec::new();
        for n in 0..14 {
            if n < 3 || draw.below(5) < 2 {
                let measure = ["m", "mm"][draw.below(2)];
                let arm = draw.below(2) == 1;
                let edit = match draw.below(6) {
                    0 => json!({"id":"name","operation":"rename_node","arguments":{"target":"C",
                        "values":{"name":format!("Outlet {n}")}}}),
                    _ if arm => set("V", "valve", vector(CENTRE, arms[draw.below(5)], measure)),
                    _ => set("C", "node", vector("", places[draw.below(6)], measure)),
                };
                let before = metres(h.model(), "V", CENTRE);
                h.apply(who(draw), "own", &edit.to_string()).unwrap();
                // Why: Entering the offset the valve already has edits nothing, so it ties nothing.
                let changed = far(metres(h.model(), "V", CENTRE), before);
                let entered = edit["arguments"]["target"] == "V" && changed;
                given.push(entered.then(|| seated(h.model())));
                continue;
            }
            let step = 1 + draw.below(given.len()) as u64;
            let applied = h.steps().nth(step as usize - 1).unwrap().applied;
            let act = if applied {
                Travel::UndoStep(step)
            } else {
                Travel::RedoStep(step)
            };
            let held = state(&h);
            match h.travel(who(draw), "go", act) {
                Ok(_) => kept += usize::from(applied && (step as usize) < given.len()),
                Err(reason) => {
                    assert_eq!(state(&h), held, "{reason}");
                    if reason.contains("centre of gravity") {
                        follow(&mut h, &reason, act)
                            .unwrap_or_else(|e| panic!("{seed}: {reason} but {e}"));
                        followed += 1;
                    }
                }
            }
            let live = h.steps().zip(&given).filter(|(step, _)| step.applied);
            let expected = live.filter_map(|(_, arm)| *arm).last();
            let expected = expected.unwrap_or_else(|| seated(&start));
            let actual = seated(h.model());
            assert!(
                !far(actual, expected),
                "{seed}: {actual:?} {expected:?} {}",
                state(&h)
            );
        }
        while h.steps().any(|step| step.applied) {
            h.travel(Author::Person, "back", Travel::Undo).unwrap();
        }
        assert_eq!(h.model().stored(), start.stored());
    }
    assert!(kept > 100 && followed > 100, "{kept} {followed}");
}

#[test]
fn a_turn_before_more_offsets_than_the_search_allows_points_back_from_the_newest() {
    let list = catalogue();
    let start = opening([0.; 3]);
    let mut h = History::new(Editor::new(&list, start, ()).unwrap());
    let mut apply = |edit: Value| h.apply(Author::Person, "own", &edit.to_string()).unwrap();
    apply(set("C", "node", vector("", [2., 1., 0.], "m")));
    for n in 1..=40 {
        apply(set(
            "V",
            "valve",
            vector(CENTRE, [0., -0.01 * f64::from(n), 0.], "m"),
        ));
    }
    let held = state(&h);
    let reason = h
        .travel(Author::Assistant, "skip", Travel::UndoStep(1))
        .unwrap_err();
    assert_eq!(state(&h), held);
    assert!(reason.contains("step 1 by the person"), "{reason}");
    assert!(
        reason.ends_with("Undo from the newest step back instead"),
        "{reason}"
    );
}

#[test]
fn a_redo_beyond_the_search_limit_names_only_the_steps_applied_at_entry() {
    let list = catalogue();
    for actor in AUTHORS {
        let mut h = History::new(Editor::new(&list, opening([0.; 3]), ()).unwrap());
        let rename = |id: &str, name: String| json!({"id":"name","operation":"rename_node","arguments":{"target":id,"values":{"name":name}}});
        let mut go = |edit: Value| h.apply(actor, "own", &edit.to_string()).unwrap();
        go(json!([
            rename("B", "N0".into()),
            set("B", "node", vector("", [2., 1., 0.], "m"))
        ]));
        h.travel(actor, "back", Travel::Undo).unwrap();
        let mut go = |edit: Value| h.apply(actor, "own", &edit.to_string()).unwrap();
        go(set("C", "node", vector("", [3., 2., 0.], "m")));
        go(set("V", "valve", vector(CENTRE, [-0.5, 0., 0.], "m")));
        let entered = h.model().stored().to_owned();
        h.travel(actor, "back", Travel::Undo).unwrap();
        h.travel(actor, "again", Travel::RedoStep(1)).unwrap();
        for n in 1..=13 {
            let id = ["B", "A"][usize::from(n > 3)];
            let edit = rename(id, format!("N{n}"));
            h.apply(actor, "own", &edit.to_string()).unwrap();
        }
        let act = Travel::RedoStep(3);
        let reason = h.travel(actor, "skip", act).unwrap_err();
        let way =
            "To be sure, undo each step from the newest back to step 1, then redo steps 2 and 3 in order";
        assert!(reason.ends_with(way), "{reason}");
        follow(&mut h, &reason, act).unwrap();
        assert_eq!(h.model().stored(), entered);
    }
}

//! Undo one step or one request out of order, and compare with a model built without it.
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
#[path = "support/weights.rs"]
mod weights;

use open_pipe_stress_canonical_json::model::{Author, Model};
use open_pipe_stress_operation_applier::editor::{
    Catalogue, Editor, History, RequestScope, Travel,
};
use requests::*;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use weights::*;

const HISTORIES: usize = 160;
const WALKS: usize = 24;
const PIPES: [(&str, &str, &str); 2] = [("AB", "A", "B"), ("BC", "B", "C")];

fn cross(a: Point, b: Point) -> Point {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(v: Point) -> Point {
    let size = v.iter().map(|x| x * x).sum::<f64>().sqrt();
    v.map(|x| x / size)
}

// Why: The direction of a weight in space, from its stored components and its pipe alone.
fn direction(model: &Model, id: &str) -> Option<Point> {
    let axes = axes(model, id)?;
    let v = read(model.get(id)?, "");
    Some(unit(std::array::from_fn(|i| {
        (0..3).map(|j| axes[j][i] * v[j]).sum()
    })))
}

fn axes(model: &Model, id: &str) -> Option<[Point; 3]> {
    Some(frame(model, model.get(id)?.text("element")?))
}

fn frame(model: &Model, pipe: &str) -> [Point; 3] {
    let row = model.get(pipe).unwrap();
    let [a, b] =
        ["from_node", "to_node"].map(|key| read(model.get(row.text(key).unwrap()).unwrap(), ""));
    let x = unit(std::array::from_fn(|i| b[i] - a[i]));
    let z = unit(cross(x, read(row, "local_y_")));
    [x, cross(z, x), z]
}

// Why: One step sets where pipes point and the other edits a weight on one. Nothing else ties them.
#[derive(Default)]
struct Step {
    turned: Vec<&'static str>,
    weighed: Option<String>,
    target: String,
}

fn observe(before: &Model, after: &Model, target: &str) -> Step {
    let turned = PIPES.iter().map(|(pipe, ..)| *pipe).filter(|pipe| {
        let [a, b] = [before, after].map(|m| {
            let row = m.get(pipe).unwrap();
            let end = |key| read(m.get(row.text(key).unwrap()).unwrap(), "");
            [end("from_node"), end("to_node"), read(row, "local_y_")]
        });
        a != b
    });
    let load = after.get(target).or(before.get(target));
    Step {
        turned: turned.collect(),
        weighed: load.and_then(|r| r.text("element")).map(str::to_owned),
        target: target.into(),
    }
}

impl Step {
    fn tied(&self, other: &Self) -> bool {
        let on = |a: &Self, b: &Self| {
            a.weighed
                .as_deref()
                .is_some_and(|pipe| b.turned.contains(&pipe))
        };
        on(self, other) || on(other, self)
    }
}

fn far(a: Point, b: Point) -> bool {
    (0..3).any(|i| (a[i] - b[i]).abs() > 1e-9)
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

fn quantities(prefix: &str, v: Point, unit: &str) -> Value {
    KEYS.into_iter()
        .zip(v)
        .map(|(key, value)| (format!("{prefix}{key}"), json!({"value":value,"unit":unit})))
        .collect()
}

fn edit(draw: &mut Draw, number: usize) -> (Value, String) {
    let field = |target: &str, record: &str, values: Value| {
        json!({"id":format!("edit{number}"),"operation":"set_field",
            "arguments":{"target":target,"record":record,"values":values}})
    };
    let (pipe, ..) = PIPES[draw.below(2)];
    let force = [[0., 0., -5.], [3., 0., 0.], [0., -7., 0.], [0., 2., -4.]][draw.below(4)];
    let load = |mut step: Value| {
        step["id"] = json!(format!("edit{number}"));
        step["arguments"]["record"] = json!("distributed_load");
        step
    };
    match draw.below(8) {
        0 | 1 => {
            let node = ["A", "B", "C"][draw.below(3)];
            let base = match node {
                "A" => 0.,
                "B" => 3.,
                _ => 7.,
            };
            let at = [
                [base, 0., 0.],
                [base, 0., 4.],
                [base, 3., 0.],
                [base, -1., 2.],
            ][draw.below(4)];
            (field(node, "node", quantities("", at, "m")), node.into())
        }
        2 | 3 => {
            let y = [[0., 1., 0.1], [0., 0., 1.], [0., -1., 1.], [0.2, 1., 0.]][draw.below(4)];
            (
                field(pipe, "pipe", quantities("local_y_", y, "1")),
                pipe.into(),
            )
        }
        4 => {
            let id = format!("W{pipe}");
            let mut step = call("update_load", &id);
            step["arguments"]["values"] = quantities("", force, "N/m");
            (load(step), id)
        }
        5 => {
            let id = format!("new{number}");
            let mut values = quantities("", force, "N/m");
            values["element"] = json!(pipe);
            values["axes"] = json!("local");
            values["is_weight"] = json!(true);
            let mut step = create("create_primitive_load", &id, 0, values);
            step["arguments"]["case"] = json!("case");
            (load(step), id)
        }
        6 if number > 0 => {
            let id = format!("new{}", draw.below(number));
            let mut step = call("delete_primitive_load", &id);
            step["arguments"]["case"] = json!("case");
            (load(step), id)
        }
        _ => (
            field(
                "C",
                "node",
                json!({"name":format!("caption {}", draw.below(9))}),
            ),
            "caption".into(),
        ),
    }
}

fn opening() -> Model {
    let up = Some([0., 1., 0.]);
    Model::from_records(pair(
        [[0., 0., 0.], [3., 0., 0.], [7., 0., 0.]],
        [up, up],
        vec![
            line("WAB", "AB", [0., 0., -23.]),
            line("WBC", "BC", [0., 0., -9.]),
        ],
    ))
    .unwrap()
}

type Steps = Vec<(Value, String)>;

fn history<'a>(list: &'a Catalogue, draw: &mut Draw) -> (History<'a, ()>, Steps) {
    let mut history = History::new(Editor::new(list, opening(), ()).unwrap());
    let mut steps = Vec::new();
    while steps.len() < 6 {
        let (step, target) = edit(draw, steps.len());
        // Why: The two requests alternate at random, so each has steps of the other in between.
        let applied = if draw.below(3) == 0 {
            history.apply(Author::Person, "own", &step.to_string())
        } else {
            let sequence = 1 + draw.below(2) as u64;
            let session = "trial".to_owned();
            let scope = RequestScope { session, sequence };
            history.apply_assistant(scope, "ask", &step.to_string())
        };
        if applied.is_ok() {
            steps.push((step, target));
        }
    }
    (history, steps)
}

// Why: A person has nothing but the message to go by, so follow exactly what it names.
fn named(reason: &str, history: &History<()>) -> Vec<Travel> {
    let Some(ways) = reason.split("First ").nth(1) else {
        assert!(
            reason.ends_with(". Undo from the newest step back instead"),
            "{reason}"
        );
        let applied = history.steps().filter(|s| s.applied).count();
        return vec![Travel::Undo; applied];
    };
    let ways = ways.split(", then ").map(|way| {
        let (way, step) = way.split_once(" step ").unwrap();
        let step = step.parse().unwrap();
        if way == "redo" {
            Travel::RedoStep(step)
        } else {
            Travel::UndoStep(step)
        }
    });
    ways.collect()
}

fn tie(reason: &str) -> bool {
    reason.contains("depend on each other through weight")
}

#[test]
fn an_undo_out_of_order_is_refused_for_a_later_turn_or_weight_on_the_same_pipe() {
    let list = catalogue();
    let mut draw = Draw(0x0503_0004);
    let mut tally = BTreeMap::new();
    let actor = Author::Person;
    for _ in 0..HISTORIES {
        let (mut history, steps) = history(&list, &mut draw);
        let anchor = 1 + draw.below(steps.len()) as u64;
        let info: Vec<_> = history.steps().collect();
        let first = &info[anchor as usize - 1];
        let whole = first.author == Author::Assistant && draw.below(2) == 0;
        let gone: Vec<bool> = info
            .iter()
            .map(|s| s.step == anchor || (whole && s.scope == first.scope))
            .collect();
        drop(info);

        let mut full = Editor::new(&list, opening(), ()).unwrap();
        let mut without = Editor::new(&list, opening(), ()).unwrap();
        let mut seen: Vec<Step> = Vec::new();
        let mut possible = true;
        for ((step, target), gone) in steps.iter().zip(&gone) {
            let before = full.model().clone();
            full.apply(actor, "one", &step.to_string()).unwrap();
            seen.push(observe(&before, full.model(), target));
            if !gone {
                possible &= without.apply(actor, "one", &step.to_string()).is_ok();
            }
        }
        let pairs = |test: &dyn Fn(&Step, &Step) -> bool| {
            (0..seen.len()).any(|i| {
                gone[i] && (i + 1..seen.len()).any(|j| !gone[j] && test(&seen[i], &seen[j]))
            })
        };
        let tied = pairs(&|a, b| a.tied(b));
        let shared = pairs(&|a, b| a.target == b.target);

        let applied = history.model().stored().to_owned();
        let action = if whole {
            Travel::UndoRequest(anchor)
        } else {
            Travel::UndoStep(anchor)
        };
        let kind = match history.travel(actor, "back", action) {
            Ok(_) => {
                assert!(possible && !tied, "{steps:?} {gone:?}");
                let kept = |m: &Model| {
                    let rows = m.records().records.iter();
                    let rows = rows.map(|r| (r.id.clone(), (read(r, ""), read(r, "local_y_"))));
                    rows.collect::<BTreeMap<_, _>>()
                };
                assert_eq!(kept(history.model()), kept(without.model()));
                history.travel(actor, "again", Travel::Redo).unwrap();
                "undone out of order"
            }
            Err(reason) => {
                assert!(tied || shared || !possible, "{reason} {steps:?} {gone:?}");
                assert_eq!(tie(&reason), tied, "{reason} {steps:?} {gone:?}");
                assert!(history.steps().all(|s| s.applied));
                if tied {
                    let mut later = history.clone();
                    for step in named(&reason, &history) {
                        later
                            .travel(actor, "way", step)
                            .unwrap_or_else(|why| panic!("{reason} then {why} {steps:?}"));
                    }
                    if !shared && possible && reason.contains("First") {
                        let done = later.travel(actor, "back", action);
                        done.unwrap_or_else(|why| panic!("{reason} still {why} {steps:?}"));
                    }
                    "refused for a tied step"
                } else {
                    "refused as before"
                }
            }
        };
        *tally.entry((whole, kind)).or_insert(0) += 1;
        assert_eq!(history.model().stored(), applied);
    }
    println!("{tally:?}");
    for whole in [false, true] {
        assert!(tally[&(whole, "undone out of order")] > 15);
        assert!(tally[&(whole, "refused for a tied step")] > 15);
    }
}

fn lift(height: usize) -> Value {
    json!({"id":"lift","operation":"set_field","arguments":{"target":"A","record":"node",
        "values":{"z":{"value":height,"unit":"m"}}}})
}

fn removal(id: &str) -> Value {
    let mut step = call("delete_primitive_load", id);
    step["arguments"]["record"] = json!("distributed_load");
    step["arguments"]["case"] = json!("case");
    step
}

fn entry(id: &str) -> Value {
    let values = json!({"element":"AB","axes":"local","is_weight":true,
        "z":{"value":-5,"unit":"N/m"}});
    let mut step = create("create_primitive_load", id, 0, values);
    step["arguments"]["record"] = json!("distributed_load");
    step["arguments"]["case"] = json!("case");
    step
}

fn ask(sequence: u64) -> RequestScope {
    RequestScope {
        session: "trial".into(),
        sequence,
    }
}

#[test]
fn undo_in_order_always_reaches_the_opening_and_every_weight_keeps_its_direction() {
    let list = catalogue();
    let actor = Author::Person;
    let mut draw = Draw(0x57ac_4001);
    let (mut later, mut earlier, mut plain) = (0, 0, 0);
    for walk in 0..WALKS {
        let mut history = History::new(Editor::new(&list, opening(), ()).unwrap());
        let mut entered: Vec<(String, Option<Point>)> = Vec::new();
        let mut note = vec![format!("walk {walk}")];
        if walk % 2 == 0 {
            // Why: With both undone, the weight alone must not come back before its turn.
            for (step, target) in [(lift(4), "A"), (entry("early"), "early")] {
                history.apply(actor, "own", &step.to_string()).unwrap();
                let at = direction(history.model(), target);
                entered.push((target.into(), at));
            }
            for _ in 0..2 {
                history.travel(actor, "back", Travel::Undo).unwrap();
            }
        }
        for number in 0..14 {
            let steps = history.steps().count() as u64;
            let any = 1 + draw.below(steps.max(1) as usize) as u64;
            let action = match draw.below(10) {
                0 | 1 => Some(Travel::Undo),
                2 => Some(Travel::Redo),
                3 => Some(Travel::UndoStep(any)),
                4 | 5 => Some(Travel::RedoStep(any)),
                6 => Some(Travel::UndoRequest(any)),
                _ => None,
            };
            let held = history.model().stored().to_owned();
            let flags: Vec<_> = history.steps().map(|s| s.applied).collect();
            let done = if let Some(action) = action {
                note.push(format!("{action:?}"));
                history.travel(actor, "go", action).map(drop)
            } else {
                let present = (0..number).map(|n| format!("new{n}"));
                let present = present
                    .filter(|id| history.model().get(id).is_some())
                    .last();
                let (step, target) = match (draw.below(4), present) {
                    (0, Some(id)) => (removal(&id), id),
                    (1, _) => (entry(&format!("new{number}")), format!("new{number}")),
                    (2, _) => (lift(draw.below(5)), "A".into()),
                    _ => edit(&mut draw, number),
                };
                note.push(step["arguments"].to_string());
                let scope = ask(1 + draw.below(2) as u64);
                let done = history.apply_assistant(scope, "ask", &step.to_string());
                if done.is_ok() {
                    let at = direction(history.model(), &target);
                    entered.push((target, at));
                }
                done.map(drop)
            };
            let note = note.join("; ");
            if let Err(reason) = done {
                assert_eq!(history.model().stored(), held);
                assert!(history.steps().map(|s| s.applied).eq(flags.clone()));
                if tie(&reason) {
                    let [a, b] =
                        [1, 4].map(|i| reason.split(' ').nth(i).unwrap().parse::<u64>().unwrap());
                    if b > a {
                        later += 1;
                    } else {
                        earlier += 1;
                    }
                    let mut other = history.clone();
                    for step in named(&reason, &history) {
                        let done = other.travel(actor, "way", step);
                        done.unwrap_or_else(|why| panic!("{reason} then {why} {note}"));
                    }
                } else {
                    plain += 1;
                }
            }
            for id in ["WAB", "WBC"]
                .map(String::from)
                .into_iter()
                .chain(entered.iter().map(|e| e.0.clone()))
            {
                let live = entered.iter().zip(history.steps());
                let last = live.filter(|(e, s)| s.applied && e.0 == id).last();
                let expected = match last {
                    Some((entry, _)) => entry.1,
                    None => direction(&opening(), &id),
                };
                let found = direction(history.model(), &id);
                assert_eq!(found.is_some(), expected.is_some(), "{id} {note}");
                if let (Some(a), Some(b)) = (found, expected) {
                    assert!(!far(a, b), "{id} {a:?} {b:?} {note}");
                }
            }
            let mut back = history.clone();
            while back.steps().any(|s| s.applied) {
                let done = back.travel(actor, "back", Travel::Undo);
                done.unwrap_or_else(|why| panic!("{why} {note}"));
            }
            assert_eq!(back.model().stored(), opening().stored());
        }
    }
    println!("refused for a later step {later}, for an earlier one {earlier}, as before {plain}");
    assert!(later > 3 && earlier > 3);
}

#[test]
fn a_weight_and_the_turn_before_it_only_go_back_and_forward_in_order() {
    let list = catalogue();
    let actor = Author::Person;
    // Why: A weight can be entered with the turn in place, or while the turn is undone.
    for turned in [true, false] {
        let mut history = History::new(Editor::new(&list, opening(), ()).unwrap());
        history.apply(actor, "own", &lift(4).to_string()).unwrap();
        if !turned {
            history.travel(actor, "back", Travel::Undo).unwrap();
        }
        history
            .apply(actor, "own", &entry("added").to_string())
            .unwrap();
        let entered = history.model().stored().to_owned();
        let change = if turned {
            Travel::UndoStep(1)
        } else {
            Travel::RedoStep(1)
        };
        assert_eq!(
            history.travel(actor, "alone", change).unwrap_err(),
            "Step 1 and step 2 depend on each other through weight added on AB. First undo step 2"
        );
        history.travel(actor, "back", Travel::Undo).unwrap();
        history.travel(actor, "alone", change).unwrap();
        let held = history.model().stored().to_owned();
        let way = if turned { "redo" } else { "undo" };
        assert_eq!(
            history
                .travel(actor, "alone", Travel::RedoStep(2))
                .unwrap_err(),
            format!(
                "Step 2 and step 1 depend on each other through weight added on AB. First {way} \
                 step 1"
            )
        );
        assert_eq!(history.model().stored(), held);
        let restore = if turned {
            Travel::RedoStep(1)
        } else {
            Travel::UndoStep(1)
        };
        history.travel(actor, "way", restore).unwrap();
        history.travel(actor, "alone", Travel::RedoStep(2)).unwrap();
        assert_eq!(history.model().stored(), entered);
    }
}

#[test]
fn a_move_that_turns_nothing_at_the_time_still_holds_a_later_weight() {
    let list = catalogue();
    let actor = Author::Person;
    let place = |node: &str, at: Point| {
        json!({"id":node,"operation":"set_field","arguments":{"target":node,"record":"node",
            "values":quantities("", at, "m")}})
    };
    let aim = json!({"id":"aim","operation":"set_field","arguments":{"target":"AB","record":"pipe",
        "values":quantities("local_y_", [0.5, 1., 0.], "1")}});
    // Why: Neither first step turns AB. The second does, by an amount that depends on the first.
    for first in [place("A", [-2., 0., 0.]), aim] {
        let mut history = History::new(Editor::new(&list, opening(), ()).unwrap());
        for step in [first, place("B", [3., 0., 4.]), entry("added")] {
            history.apply(actor, "own", &step.to_string()).unwrap();
        }
        let held = history.model().stored().to_owned();
        assert_eq!(
            history
                .travel(actor, "alone", Travel::UndoStep(1))
                .unwrap_err(),
            "Step 1 and step 3 depend on each other through weight added on AB. First undo step 3"
        );
        assert_eq!(history.model().stored(), held);
    }
}

#[test]
fn a_whole_request_waits_for_the_later_weight_and_then_goes_back_at_once() {
    let list = catalogue();
    let caption = json!({"id":"caption","operation":"rename_node",
        "arguments":{"target":"C","values":{"name":"Outlet"}}});
    let mut history = History::new(Editor::new(&list, opening(), ()).unwrap());
    let actor = Author::Person;
    history
        .apply_assistant(ask(1), "ask", &lift(4).to_string())
        .unwrap();
    history
        .apply(actor, "own", &entry("added").to_string())
        .unwrap();
    history
        .apply_assistant(ask(1), "ask", &caption.to_string())
        .unwrap();
    history
        .apply(actor, "own", &removal("added").to_string())
        .unwrap();
    let held = history.model().stored().to_owned();
    let reason = history
        .travel(actor, "back", Travel::UndoRequest(1))
        .unwrap_err();
    assert_eq!(
        reason,
        "Step 1 and step 2 depend on each other through weight added on AB. First undo step 4, \
         then undo step 2"
    );
    assert_eq!(history.model().stored(), held);
    assert!(history.steps().all(|s| s.applied));
    for step in [4, 2] {
        history
            .travel(actor, "own", Travel::UndoStep(step))
            .unwrap();
    }
    let movement = history
        .travel(actor, "back", Travel::UndoRequest(1))
        .unwrap();
    assert_eq!(movement.steps, [1, 3]);
    assert_eq!(history.model().stored(), opening().stored());
}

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
    let load = model.get(id)?;
    let pipe = model.get(load.text("element")?)?;
    let [a, b] =
        ["from_node", "to_node"].map(|key| read(model.get(pipe.text(key).unwrap()).unwrap(), ""));
    let x = unit(std::array::from_fn(|i| b[i] - a[i]));
    let z = unit(cross(x, read(pipe, "local_y_")));
    Some([x, cross(z, x), z])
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

#[test]
fn an_undo_out_of_order_is_refused_only_when_it_would_turn_a_later_weight() {
    let list = catalogue();
    let mut draw = Draw(0x0503_0004);
    let mut tally = BTreeMap::new();
    for _ in 0..HISTORIES {
        let (mut history, steps) = history(&list, &mut draw);
        let anchor = 1 + draw.below(steps.len()) as u64;
        let info: Vec<_> = history.steps().collect();
        let first = &info[anchor as usize - 1];
        let whole = first.author == Author::Assistant && draw.below(2) == 0;
        let undone: Vec<bool> = info
            .iter()
            .map(|s| s.step == anchor || (whole && s.scope == first.scope))
            .collect();
        drop(info);

        let mut full = Editor::new(&list, opening(), ()).unwrap();
        let mut without = Editor::new(&list, opening(), ()).unwrap();
        let mut entered = BTreeMap::new();
        let mut possible = true;
        let mut changed = false;
        for ((step, target), undone) in steps.iter().zip(&undone) {
            let wire = step.to_string();
            full.apply(Author::Person, "one", &wire).unwrap();
            if !undone {
                possible &= without.apply(Author::Person, "one", &wire).is_ok();
                // Why: This is where the weight pointed when a step that stays entered it.
                if let Some(d) = direction(full.model(), target) {
                    entered.insert(target.clone(), d);
                    let [then, now] = [&full, &without].map(|e| axes(e.model(), target));
                    changed |= now.is_some_and(|b| (0..3).any(|i| far(then.unwrap()[i], b[i])));
                }
            }
        }
        let turned = entered
            .iter()
            .any(|(id, d)| direction(without.model(), id).is_some_and(|now| far(now, *d)));
        let shared = steps.iter().zip(&undone).enumerate().any(|(i, (a, gone))| {
            let later = steps.iter().zip(&undone).skip(i + 1);
            *gone && later.into_iter().any(|(b, gone)| !gone && a.1 == b.1)
        });

        let applied = history.model().stored().to_owned();
        let count = history.steps().filter(|s| s.applied).count();
        let action = if whole {
            Travel::UndoRequest(anchor)
        } else {
            Travel::UndoStep(anchor)
        };
        let kind = match history.travel(Author::Person, "back", action) {
            Ok(_) => {
                assert!(possible && !turned, "{steps:?} {undone:?}");
                let kept = |m: &Model| {
                    let mut rows = m.records().records.clone();
                    rows.sort_by(|a, b| a.id.cmp(&b.id));
                    rows.into_iter()
                        .map(|r| (r.id.clone(), read(&r, ""), read(&r, "local_y_")))
                        .collect::<Vec<_>>()
                };
                assert_eq!(kept(history.model()), kept(without.model()));
                history
                    .travel(Author::Person, "again", Travel::Redo)
                    .unwrap();
                "undone out of order"
            }
            Err(reason) => {
                assert!(
                    changed || shared || !possible,
                    "{reason} {steps:?} {undone:?}"
                );
                assert_eq!(history.steps().filter(|s| s.applied).count(), count);
                assert!(changed || !turned);
                if changed && !shared && possible {
                    assert!(reason.contains("Weight") && reason.contains("Undo step"));
                    let number = reason.split("Undo step ").nth(1).unwrap();
                    let number: u64 = number.split(' ').next().unwrap().parse().unwrap();
                    assert!(!undone[number as usize - 1] && number > anchor.min(number - 1));
                    if turned {
                        "refused, would turn a later weight"
                    } else {
                        "refused, changes a value the turn had corrected"
                    }
                } else {
                    "refused, one value entered twice or a missing record"
                }
            }
        };
        *tally.entry((whole, kind)).or_insert(0) += 1;
        assert_eq!(history.model().stored(), applied);
        for _ in 0..steps.len() {
            history
                .travel(Author::Person, "back", Travel::Undo)
                .unwrap();
        }
        assert_eq!(history.model().stored(), opening().stored());
        for _ in 0..steps.len() {
            history
                .travel(Author::Person, "again", Travel::Redo)
                .unwrap();
        }
        assert_eq!(history.model().stored(), applied);
    }
    println!("{tally:?}");
    for whole in [false, true] {
        assert!(tally[&(whole, "undone out of order")] > 15);
        assert!(tally[&(whole, "refused, would turn a later weight")] > 1);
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

// Why: Follow only what the refusals say. A person has nothing else to go by.
fn unwind(mut history: History<()>, note: &str) -> usize {
    let actor = Author::Person;
    let mut redone = 0;
    while history.steps().any(|s| s.applied) {
        let held = history.model().stored().to_owned();
        let Err(reason) = history.travel(actor, "back", Travel::Undo) else {
            continue;
        };
        assert_eq!(history.model().stored(), held);
        let ways = reason.split("First ").nth(1);
        let ways = ways.unwrap_or_else(|| panic!("{reason} {note}"));
        for way in ways.split(", then ") {
            let (way, step) = way.split_once(" step ").unwrap();
            let step = step.parse().unwrap();
            let action = match way {
                "redo" => Travel::RedoStep(step),
                _ => Travel::UndoStep(step),
            };
            history
                .travel(actor, "way", action)
                .unwrap_or_else(|why| panic!("{reason} then {why} {note}"));
            redone += 1;
        }
        history
            .travel(actor, "back", Travel::Undo)
            .unwrap_or_else(|why| panic!("{reason} still {why} {note}"));
        assert!(redone < 60, "{note}");
    }
    assert_eq!(history.model().stored(), opening().stored());
    redone
}

#[test]
fn no_sequence_of_edits_undos_and_redos_ever_gets_stuck() {
    let list = catalogue();
    let mut draw = Draw(0x57ac_4001);
    let (mut refused, mut released) = (0, 0);
    for walk in 0..WALKS {
        let mut history = History::new(Editor::new(&list, opening(), ()).unwrap());
        let mut note = vec![format!("walk {walk}")];
        // Why: Turn a pipe by itself on either side of a weight that came and went.
        let actor = Author::Person;
        let own = |history: &mut History<()>, step: Value| {
            history.apply(actor, "own", &step.to_string()).unwrap();
        };
        own(&mut history, lift(4));
        if walk % 2 == 0 {
            history.travel(actor, "back", Travel::Undo).unwrap();
        }
        own(&mut history, entry("early"));
        own(&mut history, removal("early"));
        let turn = if walk % 2 == 0 {
            Travel::RedoStep(1)
        } else {
            Travel::UndoStep(1)
        };
        history.travel(actor, "alone", turn).unwrap();
        for number in 0..8 {
            let steps = history.steps().count() as u64;
            let any = 1 + draw.below(steps.max(1) as usize) as u64;
            let action = match draw.below(9) {
                0 => Some(Travel::Undo),
                1 => Some(Travel::Redo),
                2 | 3 => Some(Travel::UndoStep(any)),
                4 => Some(Travel::RedoStep(any)),
                5 => Some(Travel::UndoRequest(any)),
                _ => None,
            };
            let held = history.model().stored().to_owned();
            let flags: Vec<_> = history.steps().map(|s| s.applied).collect();
            let done = if let Some(action) = action {
                note.push(format!("{action:?}"));
                let done = history.travel(Author::Person, "go", action);
                done.map(drop)
            } else {
                // Why: Only a weight that has gone again can block an undo in order.
                let entered = (0..number).map(|n| format!("new{n}"));
                let mut entered = entered.filter(|id| history.model().get(id).is_some());
                let step = match (draw.below(4), entered.next()) {
                    (0, Some(id)) => removal(&id),
                    (1, _) => entry(&format!("new{number}")),
                    (2, _) => lift(draw.below(5)),
                    _ => edit(&mut draw, number).0,
                };
                note.push(step["arguments"].to_string());
                let scope = RequestScope {
                    session: "trial".into(),
                    sequence: 1 + draw.below(2) as u64,
                };
                let done = history.apply_assistant(scope, "ask", &step.to_string());
                done.map(drop)
            };
            if done.is_err() {
                assert_eq!(history.model().stored(), held);
                assert!(history.steps().map(|s| s.applied).eq(flags));
                refused += 1;
            }
            released += unwind(history.clone(), &note.join("; "));
        }
    }
    println!("refused {refused}, released by a named redo {released}");
    assert!(refused > 50 && released >= WALKS);
}

#[test]
fn an_undo_that_would_restore_a_turned_weight_names_the_step_to_redo() {
    let list = catalogue();
    let mut history = History::new(Editor::new(&list, opening(), ()).unwrap());
    let actor = Author::Person;
    for step in [lift(4), entry("added"), removal("added")] {
        history.apply(actor, "own", &step.to_string()).unwrap();
    }
    history.travel(actor, "back", Travel::UndoStep(1)).unwrap();
    let held = history.model().stored().to_owned();
    assert_eq!(
        history.travel(actor, "back", Travel::Undo).unwrap_err(),
        "Weight added on AB would go back to its entry in step 2, when AB had other axes. First \
         redo step 1"
    );
    assert_eq!(history.model().stored(), held);
    history.travel(actor, "again", Travel::RedoStep(1)).unwrap();
    for _ in 0..3 {
        history.travel(actor, "back", Travel::Undo).unwrap();
    }
    assert_eq!(history.model().stored(), opening().stored());
}

#[test]
fn undoing_or_removing_the_later_weight_lets_the_whole_request_go_back() {
    let list = catalogue();
    let scope = || RequestScope {
        session: "trial".into(),
        sequence: 1,
    };
    let caption = json!({"id":"caption","operation":"rename_node",
        "arguments":{"target":"C","values":{"name":"Outlet"}}});
    let ordinary = json!({"id":"plain","operation":"update_load","arguments":{"target":"added",
        "record":"distributed_load","values":{"is_weight":false}}});
    for remedy in [None, Some(removal("added")), Some(ordinary)] {
        let mut history = History::new(Editor::new(&list, opening(), ()).unwrap());
        history
            .apply_assistant(scope(), "ask", &lift(4).to_string())
            .unwrap();
        history
            .apply(Author::Person, "own", &entry("added").to_string())
            .unwrap();
        history
            .apply_assistant(scope(), "ask", &caption.to_string())
            .unwrap();
        let held = history.model().stored().to_owned();
        for action in [Travel::UndoRequest(1), Travel::UndoStep(1)] {
            let reason = history.travel(Author::Person, "back", action).unwrap_err();
            assert_eq!(
                reason,
                "Weight added on AB was entered in step 2, when AB had other axes. Undo step 2 or \
                 delete the weight first"
            );
            assert_eq!(history.model().stored(), held);
            assert!(history.steps().all(|s| s.applied));
        }
        match remedy {
            None => drop(
                history
                    .travel(Author::Person, "own", Travel::UndoStep(2))
                    .unwrap(),
            ),
            Some(step) => drop(
                history
                    .apply(Author::Person, "own", &step.to_string())
                    .unwrap(),
            ),
        }
        let movement = history
            .travel(Author::Person, "back", Travel::UndoRequest(1))
            .unwrap();
        assert_eq!(movement.steps, [1, 3]);
        for id in ["A", "C", "WAB"] {
            assert_eq!(history.model().get(id), opening().get(id));
        }
    }
}

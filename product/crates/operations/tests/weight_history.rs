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
                    let number: u64 = number.split(',').next().unwrap().parse().unwrap();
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

#[test]
fn undoing_or_removing_the_later_weight_lets_the_whole_request_go_back() {
    let list = catalogue();
    let scope = || RequestScope {
        session: "trial".into(),
        sequence: 1,
    };
    let lift = json!({"id":"lift","operation":"set_field","arguments":{"target":"A","record":"node",
        "values":{"z":{"value":4,"unit":"m"}}}});
    let caption = json!({"id":"caption","operation":"rename_node",
        "arguments":{"target":"C","values":{"name":"Outlet"}}});
    let mut entry = create(
        "create_primitive_load",
        "added",
        0,
        json!({"element":"AB","axes":"local","is_weight":true,"z":{"value":-5,"unit":"N/m"}}),
    );
    entry["arguments"]["record"] = json!("distributed_load");
    entry["arguments"]["case"] = json!("case");
    let mut removal = call("delete_primitive_load", "added");
    removal["arguments"]["record"] = json!("distributed_load");
    removal["arguments"]["case"] = json!("case");
    let ordinary = json!({"id":"plain","operation":"update_load","arguments":{"target":"added",
        "record":"distributed_load","values":{"is_weight":false}}});
    for remedy in [None, Some(removal), Some(ordinary)] {
        let mut history = History::new(Editor::new(&list, opening(), ()).unwrap());
        history
            .apply_assistant(scope(), "ask", &lift.to_string())
            .unwrap();
        history
            .apply(Author::Person, "own", &entry.to_string())
            .unwrap();
        history
            .apply_assistant(scope(), "ask", &caption.to_string())
            .unwrap();
        let held = history.model().stored().to_owned();
        for action in [Travel::UndoRequest(1), Travel::UndoStep(1)] {
            let reason = history.travel(Author::Person, "back", action).unwrap_err();
            assert_eq!(
                reason,
                "Weight added on AB was entered in step 2, when AB had other axes. Undo step 2, \
                 delete the weight or put the pipe back first"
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

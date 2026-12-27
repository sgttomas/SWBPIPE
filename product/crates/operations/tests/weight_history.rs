//! Undo one step or one request out of order, and compare with a model built without it.
#[path = "support/advice.rs"]
mod advice;
#[path = "../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "support/requests.rs"]
mod requests;
#[path = "support/weights.rs"]
mod weights;

use open_pipe_stress_canonical_json::model::{Author, Datum, Entry, Model, Record};
use open_pipe_stress_operation_applier::editor::{
    Catalogue, Document, Editor, History, RequestScope, Travel,
};
use requests::*;
use serde_json::{json, Value};
use std::{collections::BTreeMap, fs};
use weights::*;

const HISTORIES: usize = 240;
const WALKS: usize = 64;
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
    turned: Vec<String>,
    weighed: Vec<String>,
    target: String,
    run: bool,
}

fn observe(before: &Model, after: &Model, target: &str) -> Step {
    let ends = |m: &Model, pipe: &str| {
        let row = m.get(pipe).unwrap();
        ["from_node", "to_node"].map(|key| row.text(key).unwrap().to_owned())
    };
    let aim = |m: &Model, id: &str| {
        let row = m.get(id).unwrap();
        if row.kind == "node" {
            return (vec![read(row, "")], vec![]);
        }
        let nodes = ends(m, id);
        let mut places: Vec<_> = nodes.iter().map(|n| read(m.get(n).unwrap(), "")).collect();
        places.push(read(row, "local_y_"));
        (places, nodes.to_vec())
    };
    let turned = ["AB", "BC", "A", "B", "C", "D"].map(String::from);
    let turned = turned.into_iter();
    let turned = turned.filter(|id| aim(before, id) != aim(after, id));
    // Why: Entering the value a weight already has edits nothing, so it ties nothing.
    let rows = [before.get(target), after.get(target)];
    let values = |row: Option<&Record>| {
        row.map(|r| {
            let entered = r.fields.iter();
            let entered = entered.map(|(k, f)| (k.clone(), f.entered.clone().map(|e| e.value)));
            entered.collect::<Vec<_>>()
        })
    };
    let load = rows[1].or(rows[0]);
    let load = load.filter(|_| values(rows[0]) != values(rows[1]));
    let mut weighed = Vec::new();
    if let Some(pipe) = load.and_then(|r| r.text("element")) {
        weighed.push(pipe.to_owned());
        weighed.extend(ends(before, pipe));
    }
    Step {
        turned: turned.collect(),
        weighed,
        target: target.into(),
        run: false,
    }
}

impl Step {
    fn tied(&self, other: &Self) -> bool {
        let on = |a: &Self, b: &Self| a.weighed.iter().any(|id| b.turned.contains(id));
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
    match draw.below(12) {
        0 | 1 => {
            let node = ["A", "B", "C", "D"][draw.below(4)];
            let base = match node {
                "A" => 0.,
                "B" | "D" => 3.,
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
            let mut step = call("update_load", id.as_str());
            step["arguments"]["values"] = quantities("", force, "N/m");
            (load(step), id)
        }
        5 => {
            let id = format!("new{number}");
            let mut values = quantities("", force, "N/m");
            values["element"] = json!(pipe);
            values["axes"] = json!("local");
            values["is_weight"] = json!(true);
            let mut step = create("create_primitive_load", id.as_str(), 0, values);
            step["arguments"]["case"] = json!("case");
            (load(step), id)
        }
        6 => {
            let (axis, angle) = [([0., 1., 0.], 30.), ([0., 0., 1.], 90.)][draw.below(2)];
            let mut turn = step(rotate([0.; 3], axis, angle), false);
            turn["id"] = json!(format!("edit{number}"));
            (turn, "AB".into())
        }
        7 | 8 => {
            // Why: The end can join a node that moved while no pipe was on it.
            let ends = [["B", "D"], ["D", "B"]][draw.below(2)];
            let join = json!({"id":format!("edit{number}"),"operation":"reconnect_pipe_run",
                "arguments":{"target":"AB","connection":{"end":"to","previous":ends[0],
                    "node":ends[1]}}});
            (join, "AB".into())
        }
        9 => {
            let id = format!("W{pipe}");
            let note = json!({"id":format!("edit{number}"),"operation":"set_source_note",
                "arguments":{"target":id,"field":"z","note":format!("Drawing {number}")}});
            (note, id)
        }
        10 if number > 0 => {
            let id = format!("new{}", draw.below(number));
            let mut step = call("delete_primitive_load", id.as_str());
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
    let mut data = pair(
        [[0., 0., 0.], [3., 0., 0.], [7., 0., 0.]],
        [up, up],
        vec![
            line("WAB", "AB", [0., 0., -23.]),
            line("WBC", "BC", [0., 0., -9.]),
        ],
    );
    let mut spare = beam::get(&mut data, "B").clone();
    spare.id = "D".into();
    data.records.push(spare);
    Model::from_records(data).unwrap()
}

type Steps = Vec<(Value, String)>;

// Why: It stands in for the pack, so that one request can change both documents.
#[derive(Clone, Debug, PartialEq)]
struct Limit(f64);

impl Document for Limit {
    fn write(&mut self, _: &str, _: &str, entries: &BTreeMap<String, Entry>) -> Result<(), String> {
        let Datum::Quantity(limit) = &entries["limit"].value else {
            return Err("Expected a stress".into());
        };
        self.0 = limit.value;
        Ok(())
    }

    fn validate(&self) -> Result<(), String> {
        Ok(())
    }
}

fn both() -> Catalogue {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/declarations");
    let files = fs::read_dir(folder).unwrap().map(|f| f.unwrap().path());
    let mut files: Vec<_> = files
        .filter(|f| f.extension().is_some_and(|e| e == "json"))
        .map(|f| (f.clone(), fs::read_to_string(f).unwrap()))
        .collect();
    let limit = include_str!("fixtures/contributions/limit.json");
    files.push(("limit.json".into(), limit.into()));
    Catalogue::from_resources(files).unwrap()
}

fn limit(value: usize) -> Value {
    json!({"id":"limit","operation":"set_limit","arguments":{"target":"item",
        "values":{"limit":{"value":value,"unit":"MPa"}}}})
}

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
fn named<D: Document>(reason: &str, history: &History<D>) -> Vec<Travel> {
    if let Some(mut acts) = advice::sure(reason, history) {
        // Why: The last one named is the refused act, which each caller takes itself.
        acts.pop();
        return acts;
    }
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
        let authors: Vec<_> = info.iter().map(|s| s.author).collect();
        drop(info);

        let mut full = Editor::new(&list, opening(), ()).unwrap();
        let mut without = Editor::new(&list, opening(), ()).unwrap();
        let mut seen: Vec<Step> = Vec::new();
        let mut possible = true;
        for (((step, target), gone), author) in steps.iter().zip(&gone).zip(authors) {
            let before = full.model().clone();
            full.apply(author, "one", &step.to_string()).unwrap();
            seen.push(observe(&before, full.model(), target));
            seen.last_mut().unwrap().run = step["arguments"]["run"].is_object();
            if !gone {
                possible &= without.apply(author, "one", &step.to_string()).is_ok();
            }
        }
        let pairs = |test: &dyn Fn(&Step, &Step) -> bool| {
            (0..seen.len()).any(|i| {
                gone[i] && (i + 1..seen.len()).any(|j| !gone[j] && test(&seen[i], &seen[j]))
            })
        };
        let tied = pairs(&|a, b| a.tied(b));
        // Why: A transform also states where its own run went, so it relies on where that was.
        let run = |a: &Step, b: &Step| a.run && !b.turned.is_empty();
        let shared = pairs(&|a, b| a.target == b.target || run(a, b) || run(b, a));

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
                    if reason.contains("First") {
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
    json!({"id":id,"operation":"delete_primitive_load",
        "arguments":{"target":id,"record":"distributed_load","case":"case"}})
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
    let list = both();
    let actor = Author::Person;
    let mut draw = Draw(0x57ac_4001);
    let (mut later, mut earlier, mut plain) = (0, 0, 0);
    let mut spanning = BTreeMap::new();
    for walk in 0..WALKS {
        let mut history = History::new(Editor::new(&list, opening(), Limit(100.)).unwrap());
        let mut entered: Vec<(String, Option<Point>)> = Vec::new();
        let mut limits = Vec::new();
        let mut note = vec![format!("walk {walk}")];
        if walk % 2 == 0 {
            // Why: With both undone, the weight alone must not come back before its turn.
            for (step, target) in [(lift(4), "A"), (entry("early"), "early")] {
                history.apply(actor, "own", &step.to_string()).unwrap();
                let at = direction(history.model(), target);
                entered.push((target.into(), at));
                limits.push(100.);
            }
            for _ in 0..2 {
                history.travel(actor, "back", Travel::Undo).unwrap();
            }
        } else {
            for (step, target) in [(lift(4), "A"), (limit(80), "item")] {
                let done = history.apply_assistant(ask(1), "ask", &step.to_string());
                done.unwrap();
                entered.push((target.into(), direction(history.model(), target)));
                limits.push(history.other().0);
            }
            if draw.below(2) == 0 {
                let whole = Travel::UndoRequest(1);
                history.travel(actor, "back", whole).unwrap();
            }
            if draw.below(2) == 0 {
                let late = entry("early").to_string();
                history.apply(actor, "own", &late).unwrap();
                entered.push(("early".into(), direction(history.model(), "early")));
                limits.push(history.other().0);
            }
        }
        for number in 0..14 {
            let steps = history.steps().count() as u64;
            let any = 1 + draw.below(steps.max(1) as usize) as u64;
            let action = match draw.below(12) {
                0 | 1 => Some(Travel::Undo),
                2 | 3 => Some(Travel::Redo),
                4 => Some(Travel::UndoStep(any)),
                5 | 6 => Some(Travel::RedoStep(any)),
                7 | 8 => Some(Travel::UndoRequest(any)),
                _ => None,
            };
            let held = history.model().stored().to_owned();
            let flags: Vec<_> = history.steps().map(|s| s.applied).collect();
            let limited = history.other().clone();
            let done = if let Some(action) = action {
                note.push(format!("{action:?}"));
                let affected = history.affected(action).unwrap_or_default();
                let done = history.travel(actor, "go", action).map(drop);
                // Why: One step changes one document, so this counts requests that move as a group.
                if affected.model && affected.pack {
                    let result = match &done {
                        Ok(()) => "moved",
                        Err(reason) if tie(reason) => "refused for a tied step",
                        Err(_) => "refused as before",
                    };
                    let redo = matches!(action, Travel::Redo);
                    *spanning.entry((redo, result)).or_insert(0) += 1;
                }
                done
            } else {
                let present = (0..number).map(|n| format!("new{n}"));
                let present = present
                    .filter(|id| history.model().get(id).is_some())
                    .last();
                let (step, target) = match (draw.below(5), present) {
                    (0, Some(id)) => (removal(&id), id),
                    (1, _) => (entry(&format!("new{number}")), format!("new{number}")),
                    (2, _) => (lift(draw.below(5)), "A".into()),
                    (3, _) => (limit(50 + draw.below(100)), "item".into()),
                    _ => edit(&mut draw, number),
                };
                note.push(step["arguments"].to_string());
                let scope = ask(1 + draw.below(2) as u64);
                let done = history.apply_assistant(scope, "ask", &step.to_string());
                if done.is_ok() {
                    let at = direction(history.model(), &target);
                    entered.push((target, at));
                    limits.push(history.other().0);
                }
                done.map(drop)
            };
            let note = note.join("; ");
            if let Err(reason) = done {
                assert_eq!(history.model().stored(), held);
                assert_eq!(history.other(), &limited);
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
            let set = limits.iter().zip(entered.iter().zip(history.steps()));
            let set = set.filter(|(_, (e, s))| s.applied && e.0 == "item").last();
            assert_eq!(history.other().0, set.map_or(100., |(value, _)| *value));
            let mut back = history.clone();
            while back.steps().any(|s| s.applied) {
                let done = back.travel(actor, "back", Travel::Undo);
                done.unwrap_or_else(|why| panic!("{why} {note}"));
            }
            assert_eq!(back.model().stored(), opening().stored());
            assert_eq!(back.other(), &Limit(100.));
        }
    }
    println!("refused for a later step {later}, for an earlier one {earlier}, as before {plain}");
    println!("requests across both documents {spanning:?}");
    assert!(later > 3 && earlier > 3);
    for redo in [false, true] {
        assert!(spanning[&(redo, "moved")] > 3);
        assert!(spanning[&(redo, "refused for a tied step")] > 1);
    }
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

#[test]
fn a_request_across_both_documents_never_turns_a_weight_entered_after_it() {
    let list = both();
    let actor = Author::Person;
    let start = Editor::new(&list, opening(), Limit(100.)).unwrap();
    let mut history = History::new(start);
    let state = |h: &History<Limit>| {
        let applied: Vec<_> = h.steps().map(|s| s.applied).collect();
        (h.model().stored().to_owned(), h.other().0, applied)
    };
    for step in [lift(4), limit(80)] {
        let done = history.apply_assistant(ask(1), "ask", &step.to_string());
        done.unwrap();
    }
    let own = |h: &mut History<Limit>, id: &str| {
        h.apply(actor, "own", &entry(id).to_string()).unwrap();
        let aim = direction(h.model(), id);
        (state(h), aim)
    };

    let (held, aim) = own(&mut history, "after");
    let whole = Travel::UndoRequest(1);
    assert_eq!(
        history.travel(actor, "back", whole).unwrap_err(),
        "Step 1 and step 3 depend on each other through weight after on AB. First undo step 3"
    );
    assert_eq!(state(&history), held);
    assert_eq!(direction(history.model(), "after"), aim);
    history.travel(actor, "own", Travel::UndoStep(3)).unwrap();
    let movement = history.travel(actor, "back", whole).unwrap();
    assert_eq!(movement.steps, [1, 2]);
    assert!(movement.documents.model && movement.documents.pack);
    assert_eq!(history.model().stored(), opening().stored());
    assert_eq!(history.other(), &Limit(100.));

    let (held, aim) = own(&mut history, "between");
    assert_eq!(
        history.travel(actor, "again", Travel::Redo).unwrap_err(),
        "Step 1 and step 4 depend on each other through weight between on AB. First undo step 4"
    );
    assert_eq!(state(&history), held);
    assert_eq!(direction(history.model(), "between"), aim);
    history.travel(actor, "own", Travel::UndoStep(4)).unwrap();
    // Why: The latest undo is now step 4, so the steps of the request return one at a time.
    for step in [1, 2] {
        history
            .travel(actor, "again", Travel::RedoStep(step))
            .unwrap();
    }
    assert_eq!(state(&history).2, [true, true, false, false]);
    assert_eq!(history.other(), &Limit(80.));
}

#[test]
fn a_transform_and_a_move_of_one_loaded_pipe_go_back_one_at_a_time() {
    let list = catalogue();
    let actor = Author::Person;
    let turn = step(rotate([0.; 3], [0., 1., 0.], 30.), false);
    let mut slide = lift(0);
    slide["arguments"]["values"] = quantities("", [0., 0.5, 0.], "m");
    // Why: Each rewrites the weight to keep it still. Nobody edited the weight itself.
    for steps in [[&turn, &slide], [&slide, &turn]] {
        let start = || History::new(Editor::new(&list, opening(), ()).unwrap());
        let mut history = start();
        for step in steps {
            history.apply(actor, "own", &step.to_string()).unwrap();
        }
        let both = history.model().stored().to_owned();
        assert_ne!(history.model().get("WAB"), opening().get("WAB"));
        history.travel(actor, "back", Travel::UndoStep(1)).unwrap();
        let mut alone = start();
        alone.apply(actor, "own", &steps[1].to_string()).unwrap();
        assert_eq!(history.model().stored(), alone.model().stored());
        let [a, b] = [history.model(), &opening()].map(|m| direction(m, "WAB").unwrap());
        assert!(!far(a, b), "{a:?} {b:?}");
        history.travel(actor, "again", Travel::Redo).unwrap();
        assert_eq!(history.model().stored(), both);
    }
}

#[test]
fn a_weight_deleted_and_entered_again_never_traps_the_history() {
    let list = catalogue();
    let actor = Author::Person;
    let mut history = History::new(Editor::new(&list, opening(), ()).unwrap());
    let apply = |h: &mut History<()>, step: Value| {
        h.apply(actor, "own", &step.to_string()).unwrap();
    };
    for step in [lift(4), entry("added"), removal("added")] {
        apply(&mut history, step);
    }
    // Why: Undoing the turn here once left later steps that could go neither back nor forward.
    let way =
        "Step 1 and step 2 depend on each other through weight added on AB. First undo step 3, \
               then undo step 2";
    let refused = history.travel(actor, "alone", Travel::UndoStep(1));
    assert_eq!(refused.unwrap_err(), way);
    for step in [3, 2, 1] {
        history
            .travel(actor, "way", Travel::UndoStep(step))
            .unwrap();
    }
    for step in [entry("added"), removal("added")] {
        apply(&mut history, step);
    }
    let refused = history.travel(actor, "alone", Travel::RedoStep(1));
    assert_eq!(
        refused.unwrap_err(),
        "Step 1 and step 4 depend on each other through weight added on AB. First undo step 5, \
         then undo step 4"
    );
    for _ in 0..2 {
        history.travel(actor, "back", Travel::Undo).unwrap();
    }
    assert_eq!(history.model().stored(), opening().stored());
    for step in [1, 2, 3] {
        history
            .travel(actor, "again", Travel::RedoStep(step))
            .unwrap();
    }
}

#[test]
fn a_weight_relies_on_a_node_that_moved_before_its_pipe_joined_it() {
    let list = both();
    let actor = Author::Person;
    let place = json!({"id":"far","operation":"set_field","arguments":{"target":"D","record":"node",
        "values":quantities("", [-3., 0., 0.], "m")}});
    let join = json!({"id":"join","operation":"reconnect_pipe_run","arguments":{"target":"AB",
        "connection":{"end":"to","previous":"B","node":"D"}}});
    for undone in [false, true] {
        for whole in [false, true] {
            let mut history = History::new(Editor::new(&list, opening(), Limit(100.)).unwrap());
            for step in [&place, &limit(80)] {
                let done = history.apply_assistant(ask(1), "ask", &step.to_string());
                done.unwrap();
            }
            let back = if whole {
                Travel::UndoRequest(1)
            } else {
                Travel::UndoStep(1)
            };
            let mut change = back;
            if undone {
                history.travel(actor, "back", back).unwrap();
                change = if whole {
                    Travel::Redo
                } else {
                    Travel::RedoStep(1)
                };
            }
            for step in [&join, &entry("added")] {
                history.apply(actor, "own", &step.to_string()).unwrap();
            }
            let held = (history.model().stored().to_owned(), history.other().clone());
            let reason = history.travel(actor, "alone", change).unwrap_err();
            assert_eq!(
                reason,
                "Step 1 and step 4 depend on each other through weight added on AB. First undo step 4"
            );
            assert_eq!(
                (history.model().stored().to_owned(), history.other().clone()),
                held
            );
        }
    }
}

#[test]
fn a_note_on_a_weight_stays_when_an_earlier_turn_goes_back() {
    let list = catalogue();
    let actor = Author::Person;
    let note = json!({"id":"note","operation":"set_source_note",
        "arguments":{"target":"WAB","field":"z","note":"Stated on the drawing"}});
    let mut force = call("update_load", "WAB");
    force["arguments"]["record"] = json!("distributed_load");
    force["arguments"]["values"] = json!({"z":{"value":-5,"unit":"N/m"}});
    let mut alone = Editor::new(&list, opening(), ()).unwrap();
    alone.apply(actor, "own", &note.to_string()).unwrap();
    // Why: The turn restates the noted value. Only a person's own edit gives the note another value.
    for (first, kept) in [(lift(4), true), (force, false)] {
        let mut history = History::new(Editor::new(&list, opening(), ()).unwrap());
        for step in [&first, &note] {
            history.apply(actor, "own", &step.to_string()).unwrap();
        }
        assert_ne!(history.model().get("WAB"), alone.model().get("WAB"));
        let done = history.travel(actor, "back", Travel::UndoStep(1));
        assert_eq!(done.is_ok(), kept);
        if kept {
            assert_eq!(history.model().stored(), alone.model().stored());
        }
    }
}

#[test]
fn the_named_steps_reach_across_both_documents_and_leave_the_rest() {
    let list = both();
    let actor = Author::Person;
    let caption = json!({"id":"caption","operation":"rename_node",
        "arguments":{"target":"C","values":{"name":"Outlet"}}});
    let mut history = History::new(Editor::new(&list, opening(), Limit(100.)).unwrap());
    for step in [
        lift(4),
        json!([entry("added"), limit(44)]),
        limit(50),
        caption,
    ] {
        history.apply(actor, "own", &step.to_string()).unwrap();
    }
    let reason = history
        .travel(actor, "alone", Travel::UndoStep(1))
        .unwrap_err();
    assert_eq!(
        reason,
        "Step 1 and step 2 depend on each other through weight added on AB. First undo step 3, \
         then undo step 2"
    );
    for step in [3, 2, 1] {
        history
            .travel(actor, "way", Travel::UndoStep(step))
            .unwrap();
    }
    assert_eq!(
        history.model().get("C").unwrap().text("name"),
        Some("Outlet")
    );
    assert_eq!(history.other(), &Limit(100.));
}

#[test]
fn a_zero_entered_over_the_other_zero_goes_back_and_forward_like_any_edit() {
    let list = catalogue();
    let place = |id: &str, y: f64| {
        json!({"id":id,"operation":"set_field","arguments":{"target":"C","record":"node",
            "values":{"y":{"value":y,"unit":"m"}}}})
        .to_string()
    };
    for actor in AUTHORS {
        for zeros in [[0., -0.], [-0., 0.]] {
            let editor = Editor::new(&list, opening(), ()).unwrap();
            let mut history = History::new(editor);
            let mut states = vec![history.model().stored().to_owned()];
            for (id, y) in ["first", "second", "third"]
                .into_iter()
                .zip([zeros[0], zeros[1], 4.])
            {
                history.apply(actor, id, &place(id, y)).unwrap();
                states.push(history.model().stored().to_owned());
            }
            assert_ne!(states[1], states[2]);
            for state in states[..3].iter().rev() {
                history.travel(actor, "back", Travel::Undo).unwrap();
                assert_eq!(history.model().stored(), state);
            }
            for state in &states[1..] {
                history.travel(actor, "again", Travel::Redo).unwrap();
                assert_eq!(history.model().stored(), state);
            }
        }
    }
}

#[test]
fn a_redo_blocked_by_a_batch_whose_own_predecessor_is_missing_points_forward() {
    let list = catalogue();
    let rename = |name| {
        json!({"id":"label","operation":"rename_node",
        "arguments":{"target":"C","values":{"name":name}}})
    };
    for actor in AUTHORS {
        let mut h = History::new(Editor::new(&list, opening(), ()).unwrap());
        for step in [
            rename("One"),
            json!([rename("Two"), lift(4)]),
            entry("added"),
        ] {
            h.apply(actor, "edit", &step.to_string()).unwrap();
        }
        let final_state = h.model().stored().to_owned();
        for _ in 0..3 {
            h.travel(Author::Person, "back", Travel::Undo).unwrap();
        }
        let reason = h.travel(actor, "skip", Travel::RedoStep(3)).unwrap_err();
        assert_eq!(h.model().stored(), opening().stored());
        assert!(h.steps().all(|s| !s.applied));
        assert_eq!(reason, "Step 3 and step 2 depend on each other through weight added on AB. To be sure, redo steps 1 to 3 in order");
        for n in 1..=3 {
            let movement = h.travel(Author::Person, "in order", Travel::Redo).unwrap();
            assert_eq!(movement.steps, [n]);
            assert!(movement
                .changes
                .iter()
                .all(|c| c.author == actor && c.request == "edit"));
        }
        assert_eq!(h.model().stored(), final_state);
    }
}

#[test]
fn a_redo_beyond_the_search_limit_distinguishes_missing_turns_from_later_turns() {
    let list = both();
    for later in [false, true] {
        let mut h = History::new(Editor::new(&list, opening(), Limit(100.)).unwrap());
        let person = Author::Person;
        // Why: Restoring eight turns alone replays 1 + ... + 8 steps, more than thirty.
        for height in 1..=8 {
            h.apply(person, "move", &lift(height).to_string()).unwrap();
        }
        h.apply_assistant(ask(1), "weight", &entry("added").to_string())
            .unwrap();
        let expected = h.model().stored().to_owned();
        for _ in 0..9 {
            h.travel(person, "back", Travel::Undo).unwrap();
        }
        if later {
            h.apply(person, "later", &lift(10).to_string()).unwrap();
        }
        h.apply(person, "independent", &limit(80).to_string())
            .unwrap();
        let held = h.model().stored().to_owned();
        let before = json!(h.steps().collect::<Vec<_>>());
        let reason = h.travel(person, "skip", Travel::RedoStep(9)).unwrap_err();
        assert_eq!(json!(h.steps().collect::<Vec<_>>()), before);
        assert_eq!(h.model().stored(), held);
        assert_eq!(h.other(), &Limit(80.));
        let tied = if later { 10 } else { 1 };
        assert_eq!(reason, format!("Step 9 and step {tied} depend on each other through weight added on AB. To be sure, undo each step from the newest back to step 10, then redo steps 1 to 9 in order"));
        for act in named(&reason, &h) {
            h.travel(person, "advice", act).unwrap();
        }
        h.travel(person, "order", Travel::RedoStep(9)).unwrap();
        assert_eq!(h.model().stored(), expected);
        assert_eq!(h.other(), &Limit(100.));
    }
}

#[test]
fn restating_a_coordinate_in_mm_does_not_tie_a_later_weight_to_its_units() {
    let list = catalogue();
    for actor in AUTHORS {
        for (node, mm) in [("A", 0.), ("B", 3000.)] {
            let mut h = History::new(Editor::new(&list, opening(), ()).unwrap());
            let restate = json!({"id":"units","operation":"set_field","arguments":{"target":node,
                "record":"node","values":{"x":{"value":mm,"unit":"mm"}}}});
            h.apply(actor, "units", &restate.to_string()).unwrap();
            h.apply_assistant(ask(1), "weight", &entry("added").to_string())
                .unwrap();
            let after = h.model().clone();
            let entered = after.get(node).unwrap().fields["x"]
                .entered
                .as_ref()
                .unwrap();
            assert_eq!(entered.source.author, actor);
            assert_eq!(entered.source.pending, actor == Author::Assistant);
            assert_eq!(after.get(node).unwrap().quantity("x").unwrap().unit, "mm");
            h.travel(Author::Person, "undo", Travel::UndoStep(1))
                .unwrap();
            assert_eq!(h.model().get(node), opening().get(node));
            assert_eq!(h.model().get("added"), after.get("added"));
            let restored = h
                .travel(Author::Assistant, "redo", Travel::RedoStep(1))
                .unwrap();
            assert_eq!(restored.changes[0].author, actor);
            assert_eq!(h.model().stored(), after.stored());
        }
    }
}

#[test]
fn even_the_next_millimetre_reading_keeps_the_weight_tied_to_the_move() {
    let list = catalogue();
    // Why: The next representable reading above 3000 mm converts to more than 3 m.
    let mm = 3000_f64.next_up();
    assert!(mm * 0.001 > 3.);
    let step = json!({"id":"change","operation":"set_field","arguments":{"target":"B",
        "record":"node","values":{"x":{"value":mm,"unit":"mm"}}}});
    for actor in AUTHORS {
        let mut h = History::new(Editor::new(&list, opening(), ()).unwrap());
        h.apply(actor, "move", &step.to_string()).unwrap();
        h.apply(Author::Person, "later", &entry("added").to_string())
            .unwrap();
        let held = h.model().stored().to_owned();
        let reason = h.travel(actor, "skip", Travel::UndoStep(1)).unwrap_err();
        assert_eq!(
            reason,
            "Step 1 and step 2 depend on each other through weight added on AB. First undo step 2"
        );
        assert_eq!(h.model().stored(), held);
        assert!(h.steps().all(|s| s.applied));
        h.travel(actor, "weight", Travel::Undo).unwrap();
        h.travel(actor, "move", Travel::Undo).unwrap();
        assert_eq!(h.model().stored(), opening().stored());
    }
}

#[test]
fn completing_an_unavailable_position_is_not_a_restatement_of_zero() {
    let list = catalogue();
    for incomplete in [true, false] {
        let up = Some([0., 1., 0.]);
        let mut data = pair([[0.; 3], [3., 0., 0.], [7., 0., 0.]], [up, up], vec![]);
        let node = beam::get(&mut data, "A");
        if incomplete {
            node.fields.remove("z");
        } else {
            // Why: This nonzero coordinate underflows on conversion to metres.
            beam::q(node, "z", f64::from_bits(1), "mm");
        }
        let initial = Model::from_records(data).unwrap();
        let mut h = History::new(Editor::new(&list, initial.clone(), ()).unwrap());
        let actor = Author::Person;
        if !incomplete {
            // Why: A direct move must resolve the old position before it can move attachments.
            let error = h.apply(actor, "move", &lift(0).to_string()).unwrap_err();
            assert_eq!(error, "A.z underflows in metres");
            assert_eq!(h.model().stored(), initial.stored());
            assert_eq!(h.steps().count(), 0);
            continue;
        }
        h.apply(actor, "complete", &lift(0).to_string()).unwrap();
        h.apply(actor, "weight", &entry("added").to_string())
            .unwrap();
        let held = h.model().stored().to_owned();
        let reason = h.travel(actor, "alone", Travel::UndoStep(1)).unwrap_err();
        assert_eq!(
            reason,
            "Step 1 and step 2 depend on each other through weight added on AB. First undo step 2"
        );
        assert_eq!(h.model().stored(), held);
        h.travel(actor, "back", Travel::Undo).unwrap();
        h.travel(actor, "back", Travel::Undo).unwrap();
        assert_eq!(h.model().stored(), initial.stored());
    }
}

#[test]
fn a_weight_blocked_by_many_later_turns_still_names_the_newest_one() {
    let list = catalogue();
    let person = Author::Person;
    let mut h = History::new(Editor::new(&list, opening(), ()).unwrap());
    h.apply(person, "weight", &entry("added").to_string())
        .unwrap();
    for height in 1..=9 {
        h.apply(person, "move", &lift(height).to_string()).unwrap();
    }
    let held = h.model().stored().to_owned();
    let reason = h.travel(person, "alone", Travel::UndoStep(1)).unwrap_err();
    assert_eq!(reason, "Step 1 and step 10 depend on each other through weight added on AB. Undo from the newest step back instead");
    assert_eq!(h.model().stored(), held);
    for step in (1..=10).rev() {
        assert_eq!(
            h.travel(person, "back", Travel::Undo).unwrap().steps,
            [step]
        );
    }
    assert_eq!(h.model().stored(), opening().stored());
}

#[test]
fn restoring_an_untied_predecessor_can_require_undoing_a_later_edit() {
    let list = both();
    let rename = |name| {
        json!({"id":"label","operation":"rename_node",
        "arguments":{"target":"C","values":{"name":name}}})
    };
    for actor in AUTHORS {
        for obstructed in [true, false] {
            let mut h = History::new(Editor::new(&list, opening(), Limit(100.)).unwrap());
            let mut turn = lift(4);
            turn["arguments"]["target"] = json!("B");
            for step in [rename("One"), json!([rename("Two"), turn]), entry("added")] {
                h.apply(actor, "edit", &step.to_string()).unwrap();
            }
            let expected = h.model().stored().to_owned();
            for _ in 0..3 {
                h.travel(actor, "back", Travel::Undo).unwrap();
            }
            let later = if obstructed {
                rename("Conflict")
            } else {
                limit(80)
            };
            h.apply(actor, "later", &later.to_string()).unwrap();
            let held = h.model().stored().to_owned();
            let steps = json!(h.steps().collect::<Vec<_>>());
            let reason = h.travel(actor, "skip", Travel::RedoStep(3)).unwrap_err();
            assert_eq!(h.model().stored(), held);
            assert_eq!(json!(h.steps().collect::<Vec<_>>()), steps);
            let pair = "Step 3 and step 2 depend on each other through weight added on AB.";
            if obstructed {
                let why = h.travel(actor, "first", Travel::RedoStep(1)).unwrap_err();
                assert!(why.contains("Step 4 cannot be preserved"), "{why}");
            }
            assert_eq!(reason, format!("{pair} To be sure, undo each step from the newest back to step 4, then redo steps 1 to 3 in order"));
            for act in named(&reason, &h) {
                h.travel(actor, "advice", act).unwrap();
            }
            h.travel(actor, "restore", Travel::RedoStep(3)).unwrap();
            assert_eq!(h.model().stored(), expected);
            assert_eq!(h.other(), &Limit(100.));
        }
    }
}

#[test]
fn a_redo_beyond_the_search_limit_clears_the_later_edit_in_the_way() {
    let list = catalogue();
    let rename = |id: &str, name: String| {
        json!({"id":format!("label-{id}"),"operation":"rename_node",
        "arguments":{"target":id,"values":{"name":name}}})
    };
    let mut turn = lift(4);
    turn["arguments"]["target"] = json!("B");
    for actor in AUTHORS {
        let mut h = History::new(Editor::new(&list, opening(), ()).unwrap());
        let both = json!([rename("A", "A2".into()), rename("C", "C2".into()), turn]);
        for step in [
            rename("A", "A1".into()),
            rename("C", "C1".into()),
            both,
            entry("added"),
        ] {
            h.apply(actor, "edit", &step.to_string()).unwrap();
        }
        let expected = h.model().stored().to_owned();
        for _ in 0..4 {
            h.travel(actor, "back", Travel::Undo).unwrap();
        }
        let conflict = rename("C", "Conflict".into());
        h.apply(actor, "later", &conflict.to_string()).unwrap();
        for n in 0..16 {
            let step = rename("B", format!("B{n}"));
            h.apply(actor, "later", &step.to_string()).unwrap();
        }
        let reason = h.travel(actor, "skip", Travel::RedoStep(4)).unwrap_err();
        assert_eq!(reason, "Step 4 and step 3 depend on each other through weight added on AB. To be sure, undo each step from the newest back to step 5, then redo steps 1 to 4 in order");
        for act in named(&reason, &h) {
            h.travel(actor, "advice", act).unwrap();
        }
        h.travel(actor, "restore", Travel::RedoStep(4)).unwrap();
        assert_eq!(h.model().stored(), expected);
    }
}

#[test]
fn a_whole_request_returns_beside_the_steps_it_was_undone_from() {
    let list = catalogue();
    let person = Author::Person;
    let rename = |id: &str, name: String| {
        json!({"id":format!("label-{id}"),"operation":"rename_node",
        "arguments":{"target":id,"values":{"name":name}}})
    };
    let mut h = History::new(Editor::new(&list, opening(), ()).unwrap());
    h.apply(person, "own", &rename("A", "One".into()).to_string())
        .unwrap();
    h.apply_assistant(ask(1), "ask", &rename("A", "Two".into()).to_string())
        .unwrap();
    for _ in 0..2 {
        h.travel(person, "back", Travel::Undo).unwrap();
    }
    h.apply_assistant(ask(1), "ask", &entry("added").to_string())
        .unwrap();
    for step in [1, 2] {
        h.travel(person, "again", Travel::RedoStep(step)).unwrap();
    }
    let whole = h.model().stored().to_owned();
    h.travel(person, "request", Travel::UndoRequest(3)).unwrap();
    for height in [1, 2] {
        h.apply(person, "own", &lift(height).to_string()).unwrap();
    }
    for n in 0..12 {
        h.apply(person, "own", &rename("C", format!("C{n}")).to_string())
            .unwrap();
    }
    let reason = h.travel(person, "request", Travel::Redo).unwrap_err();
    let way = "To be sure, undo each step from the newest back to step 4, then redo steps 2 and 3 in order";
    assert!(reason.ends_with(way), "{reason}");
    for act in advice::sure(&reason, &h).unwrap() {
        h.travel(person, "advice", act).unwrap();
    }
    assert_eq!(h.model().stored(), whole);
}

#[test]
fn a_whole_request_returns_though_its_steps_were_made_beside_different_turns() {
    let list = catalogue();
    let person = Author::Person;
    let rename = |id: &str, name: String| {
        json!({"id":format!("label-{id}"),"operation":"rename_node",
        "arguments":{"target":id,"values":{"name":name}}})
    };
    let mut turn = lift(1);
    turn["arguments"]["target"] = json!("B");
    use Travel::{RedoStep, UndoStep};
    // Why: The turn was there for the weight and gone for the name, or the other way round.
    let beside: [[&[Travel]; 3]; 2] = [
        [
            &[],
            &[UndoStep(2), UndoStep(1)],
            &[RedoStep(1), RedoStep(2)],
        ],
        [
            &[UndoStep(1)],
            &[UndoStep(2), RedoStep(1)],
            &[UndoStep(1), RedoStep(2)],
        ],
    ];
    for [first, second, third] in beside {
        let mut h = History::new(Editor::new(&list, opening(), ()).unwrap());
        h.apply(person, "own", &turn.to_string()).unwrap();
        let edits = [entry("added"), rename("C", "Mid".into())].map(Some);
        for (acts, edit) in [first, second, third]
            .into_iter()
            .zip(edits.into_iter().chain([None]))
        {
            for act in acts {
                h.travel(person, "between", *act).unwrap();
            }
            if let Some(edit) = edit {
                h.apply_assistant(ask(1), "ask", &edit.to_string()).unwrap();
            }
        }
        let whole = h.model().stored().to_owned();
        h.travel(person, "request", Travel::UndoRequest(2)).unwrap();
        h.apply(person, "own", &lift(1).to_string()).unwrap();
        for n in 0..18 {
            h.apply(person, "own", &rename("C", format!("C{n}")).to_string())
                .unwrap();
        }
        let reason = h.travel(person, "request", Travel::Redo).unwrap_err();
        let acts = advice::sure(&reason, &h).unwrap_or_else(|| panic!("{reason}"));
        for act in acts {
            h.travel(person, "advice", act)
                .unwrap_or_else(|e| panic!("{reason}: {e}"));
        }
        assert_eq!(h.model().stored(), whole, "{reason}");
    }
}

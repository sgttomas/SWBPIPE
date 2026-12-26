//! Count the steps that a refused undo replays before it names a way or stops.
use super::*;
use crate::editor::{Catalogue, Editor, Model, RequestScope, Travel};
use open_pipe_stress_canonical_json::model::Author;
use serde_json::json;
use std::path::Path;

#[path = "../../../../tests/support/advice.rs"]
mod advice;
#[path = "../../../../../model-records/tests/support/cantilever.rs"]
mod beam;
#[path = "../../../../tests/support/weights.rs"]
mod weights;

fn catalogue() -> Catalogue {
    Catalogue::discover(&Path::new(env!("CARGO_MANIFEST_DIR")).join("declarations")).unwrap()
}

fn history(list: &Catalogue, weights: usize, steps: usize) -> History<'_, ()> {
    let up = Some([0., 1., 0.]);
    let points = [[0., 0., 0.], [3., 0., 0.], [7., 0., 0.]];
    let model = Model::from_records(weights::pair(points, [up, up], vec![])).unwrap();
    let mut history = History::new(Editor::new(list, model, ()).unwrap());
    let mut apply = |step: serde_json::Value| {
        let done = history.apply(Author::Person, "own", &step.to_string());
        done.unwrap();
    };
    apply(
        json!({"id":"lift","operation":"set_field","arguments":{"target":"A","record":"node",
        "values":{"z":{"value":4,"unit":"m"}}}}),
    );
    for n in 0..weights {
        let id = format!("W{n}");
        apply(
            json!({"id":id,"operation":"create_primitive_load","arguments":{"target":id,
            "position":0,"record":"distributed_load","case":"case","values":{"element":"AB",
                "axes":"local","is_weight":true,"z":{"value":-5,"unit":"N/m"}}}}),
        );
    }
    for n in weights + 1..steps {
        apply(
            json!({"id":"name","operation":"rename_node","arguments":{"target":"C",
            "values":{"name":format!("Outlet {n}")}}}),
        );
    }
    history
}

#[test]
fn a_refusal_replays_at_most_thirty_steps_or_about_two_undos() {
    let list = catalogue();
    for (weights, steps, replayed, named) in [
        // Why: Naming two steps replays all but one, all but two and all but three.
        (2, 12, 11 + 10 + 9, true),
        (2, 13, 12 + 11, false),
        (50, 51, 50 + 49, false),
        (3, 201, 200 + 199, false),
        (1, 201, 200 + 199, true),
    ] {
        let mut history = history(&list, weights, steps);
        let moves = (1..=weights).rev().map(|step| (step, false)).collect();
        let mut count = 0;
        let way = history.way(moves, &[0], false, &mut count);
        assert_eq!(
            (count, way.is_some()),
            (replayed, named),
            "{weights} {steps}"
        );
        assert!(count <= (2 * (steps + 2)).max(30));

        let undo =
            |h: &mut History<()>, step| h.travel(Author::Person, "back", Travel::UndoStep(step));
        let reason = undo(&mut history, 1).unwrap_err();
        if named {
            assert!(reason.contains(". First undo step "), "{reason}");
            continue;
        }
        // Why: The latest dependent step can go back at once, whatever else came later.
        for latest in (2..=weights as u64 + 1).rev().take(2) {
            let reason = undo(&mut history, 1).unwrap_err();
            let pair = format!("Step 1 and step {latest} depend on each other through weight ");
            assert!(reason.starts_with(&pair), "{reason}");
            undo(&mut history, latest).unwrap();
        }
    }
}

struct Draw(u64);
impl Draw {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n
    }
}

// Why: One seed always gives the same history, so each piece of advice starts from an equal copy.
fn wandered(list: &Catalogue, seed: u64) -> History<'_, ()> {
    let draw = &mut Draw(seed);
    let mut history = history(list, 0, 0);
    for n in 0..14 {
        let steps = history.steps.len();
        if n > 5 && draw.below(2) == 0 {
            let step = 1 + draw.below(steps) as u64;
            let act = match draw.below(4) {
                0 => Travel::UndoRequest(step),
                1 => Travel::RedoStep(step),
                _ => Travel::UndoStep(step),
            };
            let _ = history.travel(Author::Person, "go", act);
            continue;
        }
        let set = |id: &str, z: usize| {
            json!({"id":id,"operation":"set_field","arguments":{"target":id,"record":"node",
            "values":{"z":{"value":z,"unit":"m"}}}})
        };
        let [pipe, node] = [["AB", "BC"], ["A", "C"]].map(|names| names[draw.below(2)]);
        let edit = match draw.below(4) {
            0 => set(["A", "B"][draw.below(2)], 1 + draw.below(6)),
            1 => json!({"id":"W","operation":"create_primitive_load","arguments":{
                "target":format!("W{n}"),"position":0,"record":"distributed_load","case":"case",
                "values":{"element":pipe,"axes":"local","is_weight":true,
                "z":{"value":-5,"unit":"N/m"}}}}),
            _ => json!({"id":"name","operation":"rename_node","arguments":{
                "target":node,"values":{"name":format!("N{n}")}}}),
        };
        let session = "trial".into();
        let sequence = 1 + draw.below(3) as u64;
        let scope = RequestScope { session, sequence };
        history
            .apply_assistant(scope, "ask", &edit.to_string())
            .unwrap();
    }
    history
}

#[test]
fn the_sure_way_back_to_an_entry_always_works() {
    let list = catalogue();
    let [mut single, mut whole, mut far] = [0; 3];
    for seed in 1..=60 {
        let first = wandered(&list, seed);
        let undone = (0..first.steps.len()).filter(|&i| !first.steps[i].applied);
        let groups = first.redo.iter().filter(|g| g.len() > 1).cloned();
        for selected in undone.map(|i| vec![i]).chain(groups) {
            let mut h = wandered(&list, seed);
            let reason = format!("Refused. {}", h.sure(&selected, true));
            // Why: With every earlier step as it was at entry there is nothing to name.
            let acts = advice::sure(&reason, &h).unwrap_or_default();
            far += usize::from(acts.len() > 4);
            for act in acts {
                h.travel(Author::Person, "advice", act)
                    .unwrap_or_else(|e| panic!("{seed} {selected:?} {reason}: {e}"));
            }
            for &i in &selected {
                if !h.steps[i].applied {
                    h.travel(Author::Person, "act", Travel::RedoStep(number(i)))
                        .unwrap_or_else(|e| panic!("{seed} {selected:?} {reason}: {e}"));
                }
            }
            *(if selected.len() > 1 {
                &mut whole
            } else {
                &mut single
            }) += 1;
        }
    }
    assert!(
        single > 60 && whole > 10 && far > 30,
        "{single} {whole} {far}"
    );
}

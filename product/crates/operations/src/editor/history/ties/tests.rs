//! Count the steps that a refused undo replays before it names a way or stops.
use super::*;
use crate::editor::{Catalogue, Editor, Model, Travel};
use open_pipe_stress_canonical_json::model::Author;
use serde_json::json;
use std::path::Path;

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
        let way = history.way(moves, &[0], false, &mut count, &mut Needs::default());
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

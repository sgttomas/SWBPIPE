//! Compare every kept state with a replay from the opening, and count how much runs again.
#![cfg(test)]
use super::super::{History, RequestScope, Travel};
use super::*;
use crate::editor::{Catalogue, Entry};
use open_pipe_stress_canonical_json::model::Author;
use serde_json::{json, Value};
use std::fs;

#[path = "../../../../../model-records/tests/support/cantilever.rs"]
mod beam;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

// Why: It stands in for the pack, whose edits depend on one another by name.
#[derive(Clone, Debug, PartialEq)]
struct Limits(BTreeMap<String, Entry>);

impl Document for Limits {
    fn write(
        &mut self,
        _: &str,
        target: &str,
        entries: &BTreeMap<String, Entry>,
    ) -> Result<(), String> {
        self.0.insert(target.into(), entries["limit"].clone());
        Ok(())
    }

    fn validate(&self) -> Result<(), String> {
        Ok(())
    }
}

fn catalogue() -> Catalogue {
    let files = fs::read_dir(format!("{ROOT}/declarations")).unwrap();
    let mut paths: Vec<_> = files.map(|f| f.unwrap().path()).collect();
    paths.retain(|p| p.extension().is_some_and(|e| e == "json"));
    paths.push(format!("{ROOT}/tests/fixtures/contributions/limit.json").into());
    let read = |p: std::path::PathBuf| (p.clone(), fs::read_to_string(p).unwrap());
    Catalogue::from_resources(paths.into_iter().map(read).collect::<Vec<_>>()).unwrap()
}

fn begin(list: &Catalogue) -> History<'_, Limits> {
    let model = Model::from_records(beam::loaded(1000.)).unwrap();
    History::new(Editor::new(list, model, Limits(BTreeMap::new())).unwrap())
}

fn place(axis: &str, value: f64) -> Value {
    json!({"id":format!("place {axis}"),"operation":"set_field","arguments":{"target":"tip","record":"node",
        "values":{axis:{"value":value,"unit":"m"}}}})
}

fn node(id: &str) -> Value {
    let metre = |value| json!({"value":value,"unit":"m"});
    json!({"id":format!("add {id}"),"operation":"create_node","arguments":{"target":id,"position":0,
        "values":{"x":metre(9),"y":metre(0),"z":metre(0)}}})
}

fn limit(target: &str, value: usize) -> Value {
    json!({"id":format!("limit {target}"),"operation":"set_limit","arguments":{"target":target,
        "values":{"limit":{"value":value,"unit":"MPa"}}}})
}

fn act(history: &mut History<'_, Limits>, step: &Value) {
    history
        .apply(Author::Person, "own", &step.to_string())
        .unwrap();
}

fn rerun(history: &History<'_, Limits>, action: Travel) -> Result<usize, String> {
    let mut live = history.applied();
    for i in history.select(action)? {
        live[i] = action.redo();
    }
    let done = history.replay(&live, Some(&mut history.states.clone()));
    done.map(|(_, count)| count).map_err(|(_, reason)| reason)
}

fn go(history: &mut History<'_, Limits>, action: Travel) {
    history.travel(Author::Person, "go", action).unwrap();
}

// Why: Without a single applied step to rely on, the replay can only start at the opening.
fn stale(history: &History<'_, Limits>) -> Vec<usize> {
    let now = history.applied();
    let mut bare = history.clone();
    bare.current = (*history.opening).clone();
    bare.steps.iter_mut().for_each(|step| step.applied = false);
    let mut wrong = Vec::new();
    for (&step, state) in &history.states.after {
        let live: Vec<_> = (0..now.len()).map(|i| now[i] && i <= step).collect();
        let (fresh, count) = bare.replay(&live, None).map_err(|(_, why)| why).unwrap();
        assert_eq!(count, live.iter().filter(|applied| **applied).count());
        let held = state.restore(&history.opening).unwrap();
        let same = held.model.stored() == fresh.model.stored() && held.other == fresh.other;
        if !same || !now[step] {
            wrong.push(step);
        }
    }
    wrong
}

struct Draw(u64);

impl Draw {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn wander(history: &mut History<'_, Limits>, draw: &mut Draw, number: usize) -> String {
    let count = history.steps.len();
    let any = 1 + draw.below(count.max(1)) as u64;
    let action = match draw.below(12) {
        0 | 1 => Some(Travel::Undo),
        2 => Some(Travel::Redo),
        3 | 4 => Some(Travel::UndoStep(any)),
        5 => Some(Travel::RedoStep(any)),
        6 => Some(Travel::UndoRequest(any)),
        _ => None,
    };
    if let Some(action) = action {
        let done = history.travel(Author::Person, "go", action);
        return format!("{action:?} {done:?}");
    }
    let mut step = || match draw.below(4) {
        0 => limit(["a", "b"][draw.below(2)], 1 + draw.below(9)),
        1 => node(&format!("n{number}")),
        _ => {
            let value = [0., -0., 1., 2.][draw.below(4)];
            place(["x", "y", "z"][draw.below(3)], value + 3. * value)
        }
    };
    let steps = json!([step()]);
    let session = "trial".to_owned();
    let sequence = 1 + draw.below(3) as u64;
    let scope = RequestScope { session, sequence };
    let done = history.apply_assistant(scope, "ask", &steps.to_string());
    format!("{steps} {done:?}")
}

#[test]
fn undoing_the_newest_step_runs_nothing_again_and_redoing_it_runs_one() {
    let list = catalogue();
    let mut history = begin(&list);
    for i in 0..12 {
        act(&mut history, &node(&format!("n{i}")));
    }
    assert_eq!(rerun(&history, Travel::Undo), Ok(0));
    assert_eq!(rerun(&history, Travel::UndoStep(1)), Ok(11));
    go(&mut history, Travel::Undo);
    assert_eq!(rerun(&history, Travel::Redo), Ok(1));
    assert_eq!(rerun(&history, Travel::Undo), Ok(0));
    // Why: The undo of an early step replaces every later state, so the next undo must find the new ones.
    go(&mut history, Travel::UndoStep(2));
    assert!(stale(&history).is_empty());
    assert_eq!(rerun(&history, Travel::Undo), Ok(0));
    go(&mut history, Travel::Undo);
    assert!(history.model().get("n1").is_none());
    assert!(history.model().get("n10").is_none());
    assert!(history.model().get("n9").is_some());
    history.states.after.clear();
    assert_eq!(rerun(&history, Travel::Undo), Ok(8));
}

#[test]
fn every_kept_state_equals_a_replay_from_the_opening_and_a_stale_one_is_caught() {
    let list = catalogue();
    for seed in 1..=40_u64 {
        let mut draw = Draw(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut history = begin(&list);
        for number in 0..16 {
            let done = wander(&mut history, &mut draw, number);
            assert!(stale(&history).is_empty(), "{seed} {number} {done}");
            let applied = history.steps.iter().filter(|s| s.applied).count();
            assert_eq!(history.states.after.len(), applied);
        }
    }
    let mut history = begin(&list);
    for step in [place("x", 3.), place("y", 1.), limit("a", 5)] {
        act(&mut history, &step);
    }
    let before = history.states.clone();
    go(&mut history, Travel::UndoStep(1));
    assert!(stale(&history).is_empty());
    history.states = before;
    assert_eq!(stale(&history), [0, 1, 2]);
}

#[test]
fn a_low_ceiling_drops_the_oldest_states_and_changes_no_result() {
    let list = catalogue();
    let mut dropped = 0;
    for seed in 1..=40_u64 {
        let start = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let [mut free, mut tight] = [Draw(start), Draw(start)];
        let mut whole = begin(&list);
        let mut few = begin(&list);
        few.states.ceiling = 6_000;
        for number in 0..16 {
            let expected = wander(&mut whole, &mut free, number);
            assert_eq!(wander(&mut few, &mut tight, number), expected);
            assert_eq!(few.model().stored(), whole.model().stored());
            assert_eq!(few.other(), whole.other());
            assert!(few.states.charge() <= 6_000);
            let lost = whole.states.after.len() - few.states.after.len();
            let kept: Vec<_> = whole.states.after.keys().skip(lost).collect();
            assert!(few.states.after.keys().eq(kept));
            dropped += lost;
        }
    }
    assert!(dropped > 100, "{dropped}");
    let mut history = begin(&list);
    for i in 1..=COPIES + 3 {
        act(&mut history, &limit("a", i));
    }
    assert!(history.states.after.keys().copied().eq(3..COPIES + 3));
}

#[test]
fn both_documents_come_back_together_from_a_kept_state() {
    let list = catalogue();
    let mut history = begin(&list);
    act(&mut history, &json!([place("y", 1.), limit("a", 5)]));
    act(&mut history, &json!([place("y", 2.), limit("a", 6)]));
    let expected = (history.model().stored().to_owned(), history.other().clone());
    act(&mut history, &json!([place("y", 3.), limit("a", 7)]));
    assert_eq!(rerun(&history, Travel::Undo), Ok(0));
    go(&mut history, Travel::Undo);
    assert_eq!(history.model().stored(), expected.0);
    assert_eq!(*history.other(), expected.1);
}

#[test]
fn a_step_too_large_to_keep_does_not_lose_the_second_document() {
    let list = catalogue();
    let names: Vec<_> = (0..12).map(|i| format!("n{i}")).collect();
    let added = names.iter().map(|id| node(id));
    let many: Vec<_> = added.chain([limit("a", 5)]).collect();
    let gone = |id: &String| json!({"id":id,"operation":"delete_node","arguments":{"target":id}});
    let fewer: Vec<_> = names.iter().map(gone).collect();
    let mut history = begin(&list);
    history.states.ceiling = 6_000;
    act(&mut history, &json!(many));
    assert!(history.states.after.is_empty());
    act(&mut history, &json!(fewer));
    assert_eq!(history.states.after.len(), 1);
    assert!(stale(&history).is_empty());
    act(&mut history, &place("y", 3.));
    let expected = history.other().clone();
    go(&mut history, Travel::Undo);
    assert_eq!(*history.other(), expected);
    assert_eq!(history.other().0.len(), 1);
}

#[test]
fn a_replay_that_starts_late_still_knows_what_the_earlier_steps_wrote() {
    let list = catalogue();
    let mut history = begin(&list);
    for step in [limit("a", 5), node("spare"), limit("a", 6), limit("b", 7)] {
        act(&mut history, &step);
    }
    assert_eq!(rerun(&history, Travel::UndoStep(2)), Ok(2));
    let refused = rerun(&history, Travel::UndoStep(1)).unwrap_err();
    assert_eq!(refused, "Step 3 depends on a.limit");
    go(&mut history, Travel::UndoStep(2));
    assert!(stale(&history).is_empty());
    let refused = rerun(&history, Travel::UndoStep(1)).unwrap_err();
    assert_eq!(refused, "Step 3 depends on a.limit");
}

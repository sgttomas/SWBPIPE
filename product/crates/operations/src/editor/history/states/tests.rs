//! Compare every kept state with a replay from the opening, and count how much runs again.
#![cfg(test)]
use super::super::{History, RequestScope, Travel};
use super::*;
use crate::editor::{Catalogue, Entry};
use open_pipe_stress_canonical_json::model::{AttributeKind, Author, KeptAttribute, Origin};
use serde_json::{json, Value};
use std::fs;

#[path = "../../../../../model-records/tests/support/cantilever.rs"]
mod beam;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const LOW: usize = 15_000;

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

fn near(value: usize) -> Value {
    json!({"id":"near","operation":"set_model_setting","arguments":{"target":"cantilever",
        "values":{"near_node_distance":{"value":value,"unit":"mm"}}}})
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
    done.map(|(_, count)| count).map_err(|fault| fault.reason)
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
    for (&step, kept) in &history.states.after {
        let live: Vec<_> = (0..now.len()).map(|i| now[i] && i <= step).collect();
        let (fresh, count) = bare.replay(&live, None).map_err(|fault| fault.reason).unwrap();
        assert_eq!(count, live.iter().filter(|applied| **applied).count());
        let held = kept.state.restore(&history.opening);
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
        1 if draw.below(3) == 0 => near(4 + draw.below(3)),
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
fn kept_states_match_a_full_replay_when_deleted_loads_leave_the_snubber_lists() {
    let list = catalogue();
    let ids = ["P", "Q", "R"];
    let names = || Datum::List(ids.map(String::from).to_vec());
    for (entered, offered) in [(true, false), (false, true), (true, true)] {
        let mut data = beam::loaded(1000.);
        for id in ids {
            data.records.push(beam::row("occasional_load", id));
        }
        let case = beam::get(&mut data, "case");
        beam::list(case, "loads", &ids);
        beam::list(case, "resisted_loads", &ids);
        let field = case.fields.get_mut("resisted_loads").unwrap();
        field.entered = field.entered.take().filter(|_| entered);
        field.offered = offered.then(names);
        let model = Model::from_records(data).unwrap();
        for ceiling in [CEILING, LOW] {
            let editor = Editor::new(&list, model.clone(), Limits(BTreeMap::new())).unwrap();
            let mut history = History::new(editor);
            history.states.ceiling = ceiling;
            for id in ids {
                let gone = json!({"id":id,"operation":"delete_primitive_load",
                    "arguments":{"target":id,"record":"occasional_load","cases":["case"]}});
                act(&mut history, &gone);
            }
            for step in 1..=3 {
                for action in [Travel::UndoStep(step), Travel::RedoStep(step)] {
                    go(&mut history, action);
                    assert!(stale(&history).is_empty(), "{step} {action:?}");
                }
            }
            for step in [1, 3, 2] {
                go(&mut history, Travel::UndoStep(step));
                assert!(stale(&history).is_empty());
            }
            assert_eq!(history.model().stored(), model.stored());
        }
    }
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
        few.states.ceiling = LOW;
        for number in 0..16 {
            let expected = wander(&mut whole, &mut free, number);
            assert_eq!(wander(&mut few, &mut tight, number), expected);
            assert_eq!(few.model().stored(), whole.model().stored());
            assert_eq!(few.other(), whole.other());
            assert!(few.states.charge() <= LOW);
            assert_eq!(held(&few).0, few.states.charge());
            assert_eq!(held(&few).1, few.states.copies());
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

// Why: Work out the charge again from what is really in memory, each record and each copy once.
fn held(history: &History<'_, Limits>) -> (usize, usize) {
    let opening = &history.states.opening;
    let mut rows: HashMap<*const Row, usize> = HashMap::new();
    let mut copies = HashSet::new();
    let mut lists = 0;
    for kept in history.states.after.values() {
        lists += size_of::<State<Limits>>() + size_of_val(kept.state.records.as_slice());
        for row in kept.state.records.iter().chain([&kept.state.project]) {
            rows.insert(Arc::as_ptr(row), weight(&row.record));
        }
        copies.insert(Arc::as_ptr(&kept.state.other));
    }
    for row in opening.records.iter().chain([&opening.project]) {
        rows.remove(&Arc::as_ptr(row));
    }
    copies.remove(&Arc::as_ptr(&opening.other));
    (lists + rows.values().sum::<usize>(), copies.len())
}

#[test]
fn a_record_still_held_after_its_first_state_went_is_still_counted() {
    let list = catalogue();
    let name = |id: &str, length: usize| {
        let values = json!({"name":"n".repeat(length)});
        json!({"id":id,"operation":"rename_node","arguments":{"target":id,"values":values}})
    };
    let mut history = begin(&list);
    act(&mut history, &name("root", 16_000));
    act(&mut history, &name("tip", 12_000));
    let whole = history.states.charge();
    history.states.ceiling = whole - 1;
    act(&mut history, &place("z", 1.));
    let first = *history.states.after.keys().next().unwrap();
    assert!(first > 0);
    assert!(held(&history).0 > 28_000);
    assert_eq!(held(&history).0, history.states.charge());
    assert!(history.states.charge() < whole);
}

#[test]
fn a_record_that_only_moved_in_the_list_is_shared_and_not_counted_again() {
    let list = catalogue();
    let mut history = begin(&list);
    act(&mut history, &node("first"));
    let added = weight(history.model().get("first").unwrap());
    let lists = size_of::<State<Limits>>();
    let rows = history.model().records().records.len() * size_of::<Arc<Row>>();
    assert_eq!(history.states.charge(), lists + rows + added);
}

#[test]
fn every_act_makes_the_text_before_its_state_becomes_the_present_one() {
    let list = catalogue();
    let model = Model::from_records(beam::loaded(1000.)).unwrap();
    let changed = model.changed(beam::loaded(900.)).unwrap();
    assert!(!changed.is_written());
    let editor = Editor::new(&list, changed, Limits(BTreeMap::new())).unwrap();
    assert!(editor.model.is_written());
    let mut history = History::new(editor);
    let steps = json!([place("y", 1.), node("spare"), place("z", 2.)]);
    act(&mut history, &steps);
    assert!(history.current.model.is_written());
    history
        .import_record(
            Author::Person,
            "bring",
            "invented.pcf",
            "row 1",
            &node("brought").to_string(),
        )
        .unwrap();
    assert!(history.current.model.is_written());
    act(&mut history, &place("x", 3.));
    for action in [Travel::UndoStep(1), Travel::Undo, Travel::Redo] {
        go(&mut history, action);
        assert!(history.current.model.is_written());
    }
}

#[test]
fn every_text_on_a_record_counts_towards_the_ceiling() {
    let model = Model::from_records(beam::loaded(1000.)).unwrap();
    let mut row = model.get("tip").unwrap().clone();
    let entry = row.fields.get_mut("x").unwrap().entered.as_mut();
    entry.unwrap().source.note = None;
    let plain = weight(&row);
    let long = "n".repeat(5_000);
    let mut noted = row.clone();
    let entry = noted.fields.get_mut("x").unwrap().entered.as_mut();
    entry.unwrap().source.note = Some(long.clone());
    let mut brought = row.clone();
    brought.source.origin = Origin::Imported {
        file: long.clone(),
        record: long.clone(),
    };
    let mut attributed = row.clone();
    attributed.kept.push(KeptAttribute {
        id: long.clone(),
        kind: AttributeKind::FreeText,
        file: long.clone(),
        source_record: long.clone(),
        key: long.clone(),
        bytes: long.into_bytes(),
    });
    for (row, texts) in [(noted, 1), (brought, 2), (attributed, 5)] {
        assert!(weight(&row) >= plain + texts * 5_000);
    }
}

#[test]
fn no_more_than_the_stated_copies_of_the_second_document_are_held() {
    let list = catalogue();
    let mut history = begin(&list);
    act(&mut history, &limit("a", 1));
    act(&mut history, &place("y", 1.));
    for i in 0..COPIES {
        act(&mut history, &limit("a", i + 2));
        assert_eq!(held(&history).1, history.states.copies());
        assert!(held(&history).1 <= COPIES);
    }
    assert_eq!(held(&history).1, COPIES);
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
    history.states.ceiling = LOW;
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

impl crate::editor::OpenDocument for Limits {
    fn replacement_key() -> (String, String) {
        let mut key = String::with_capacity(262_145);
        key.push('k');
        (key, "v".into())
    }

    fn retained_bytes(&self) -> usize {
        assert!(self.0.is_empty());
        0
    }
}

#[test]
fn opening_prices_key_capacity_flags_and_both_step_buffers_without_a_second_model() {
    let list = catalogue();
    let mut h = begin(&list);
    let empty = Limits(BTreeMap::new());
    let first = h.open_cost("r", &empty).unwrap();
    assert!(first.retained_open_bytes >= 524_288);
    for i in 1..=32 {
        act(&mut h, &near(i));
    }
    let old = size_of_val(h.steps.as_slice());
    assert_eq!(h.steps.capacity(), h.steps.len());
    let before = h.states.charge();
    let cost = h.open_cost("r", &empty).unwrap();
    h.open_other("r", empty).unwrap();
    let next = h.steps.capacity() * size_of_val(&h.steps[0]);
    let initial = 4 * size_of_val(&h.steps[0]);
    let redo = |slots: usize| (slots * size_of::<super::super::Undone>()).next_power_of_two();
    let added = next - initial + 32 + redo(66_usize) - redo(4);
    assert_eq!(cost.retained_open_bytes - first.retained_open_bytes, added);
    assert!(cost.peak_open_bytes >= cost.retained_open_bytes + old);
    assert_eq!(h.states.charge(), before);
    assert_eq!(h.states.copies(), 0);
}

#[test]
fn borrowed_inputs_follow_the_actual_predecessor_and_live_transactions() {
    let list = catalogue();
    let mut history = begin(&list);
    act(&mut history, &limit("a", 1));
    let seed = history.other().clone();
    act(&mut history, &limit("b", 2));
    act(&mut history, &place("y", 2.));
    act(&mut history, &limit("c", 3));
    go(&mut history, Travel::UndoStep(3));
    let action = Travel::UndoStep(2);
    let inputs = history.travel_inputs(action).unwrap();
    assert_eq!(inputs.seed, &seed);
    assert_eq!(inputs.selected().next().unwrap()[0].target, "b");
    assert_eq!(inputs.replayed().next().unwrap().1.next().unwrap().target, "c");
    assert_eq!(inputs.replayed().count(), rerun(&history, action).unwrap());
    assert!(inputs.alternatives().is_none());
    history.states.after.clear();
    let inputs = history.travel_inputs(action).unwrap();
    assert!(inputs.seed.0.is_empty());
    assert_eq!(inputs.replayed().count(), 2);
    assert_eq!(inputs.replayed().count(), rerun(&history, action).unwrap());
    go(&mut history, Travel::Undo);
    let inputs = history.travel_inputs(Travel::Redo).unwrap();
    assert!(std::ptr::eq(inputs.seed, history.other()));
    assert_eq!(inputs.replayed().count(), 1);
    assert_eq!(inputs.replayed().count(), rerun(&history, Travel::Redo).unwrap());
}

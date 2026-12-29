//! A personal confirmation belongs to the particular entry the person saw.
#[path = "../../model-records/tests/support/cantilever.rs"]
pub mod beam;
#[path = "support/requests.rs"]
pub mod requests;

use open_pipe_stress_canonical_json::model::{Attribution, Author::*, Model};
use open_pipe_stress_operation_applier::editor::{
    Catalogue, Editor, History, RequestScope, Travel, Travel::*,
};
use serde_json::{json, Value};

fn history(list: &Catalogue) -> History<'_, ()> {
    let model = Model::from_records(beam::geometry(beam::properties())).unwrap();
    History::new(Editor::new(list, model, ()).unwrap())
}

fn cut(target: &str, name: &str, fraction: f64) -> String {
    json!({"id":"split","operation":"split_pipe_run","arguments":{"target":target,
        "split":{"fraction":fraction,"new_node":format!("{name}-mid"),"new_pipe":format!("{name}-tail")}}}).to_string()
}

fn confirm(target: &str, field: &str) -> String {
    json!({"id":"checked","operation":"confirm_value","arguments":{"target":target,"field":field}})
        .to_string()
}

fn name(target: &str, label: &str) -> String {
    json!({"id":"label","operation":"rename_node","arguments":{"target":target,"values":{"name":label}}}).to_string()
}

fn source<'a>(h: &'a History<()>, id: &str, field: &str) -> &'a Attribution {
    &h.model().get(id).unwrap().fields[field]
        .entered
        .as_ref()
        .unwrap()
        .source
}

fn state(h: &History<()>) -> (String, Value) {
    (
        h.model().stored().to_owned(),
        json!(h.steps().collect::<Vec<_>>()),
    )
}

fn undo(h: &mut History<()>, count: usize) {
    for _ in 0..count {
        h.travel(Person, "undo", Undo).unwrap();
    }
}

fn redo(h: &mut History<()>, steps: &[u64]) {
    for &step in steps {
        h.travel(Person, "redo", RedoStep(step)).unwrap();
    }
}

fn refused(h: &mut History<()>, action: Travel, step: u64, field: &str) {
    let before = state(h);
    let why = h.travel(Assistant, "retry", action).unwrap_err();
    assert!(
        why.contains(&format!("Step {step}")) && why.contains(field),
        "{why}"
    );
    assert_eq!(state(h), before);
}

#[test]
fn a_new_cut_with_the_same_names_does_not_share_a_confirmation() {
    let list = requests::catalogue();
    for fraction in [0.25, 0.5] {
        for (id, field) in [("x-tail", "from_node"), ("pipe", "to_node")] {
            let mut h = history(&list);
            h.apply(Assistant, "first", &cut("pipe", "x", 0.5)).unwrap();
            let first = h.model().stored().to_owned();
            h.travel(Person, "undo", Undo).unwrap();
            let split = h
                .apply(Assistant, "second", &cut("pipe", "x", fraction))
                .unwrap();
            let check = h.apply(Person, "inspect", &confirm(id, field)).unwrap();
            let confirmed = state(&h);
            let signed = source(&h, id, field);
            assert_eq!(signed.author, Assistant);
            assert!(!signed.pending);
            let by = signed.confirmation.as_ref().unwrap();
            assert_eq!((by.by, by.change.as_str()), (Person, "checked"));

            undo(&mut h, 2);
            h.travel(Person, "first", RedoStep(1)).unwrap();
            assert_eq!(h.model().stored(), first);
            refused(&mut h, RedoStep(3), 3, &format!("{id}.{field}"));
            assert!(source(&h, id, field).pending);
            h.travel(Person, "back", Undo).unwrap();
            assert_eq!(
                h.travel(Person, "second", RedoStep(2)).unwrap().changes,
                split
            );
            assert_eq!(
                h.travel(Assistant, "check", RedoStep(3)).unwrap().changes,
                check
            );
            assert_eq!(state(&h), confirmed);
        }
    }
}

#[test]
fn equal_direct_entries_stay_distinct_through_notes_and_ineffective_confirmations() {
    let list = requests::catalogue();
    let mut h = history(&list);
    let edit = name("tip", "Outlet");
    let sign = confirm("tip", "name");
    let note = json!({"id":"note","operation":"set_source_note","arguments":{
        "target":"tip","field":"name","note":"Survey"}})
    .to_string();
    h.apply(Assistant, "first", &edit).unwrap();
    h.travel(Person, "undo", Undo).unwrap();
    h.apply(Assistant, "second", &edit).unwrap();
    h.apply(Person, "note", &note).unwrap();
    h.apply(Assistant, "try", &sign).unwrap();
    assert!(source(&h, "tip", "name").pending);
    h.apply(Person, "accept", &sign).unwrap();
    let confirmed = state(&h);
    undo(&mut h, 4);
    redo(&mut h, &[1, 3, 4]);
    refused(&mut h, RedoStep(5), 5, "tip.name");
    undo(&mut h, 3);
    redo(&mut h, &[2, 3, 4, 5]);
    assert_eq!(state(&h), confirmed);
}

#[test]
fn the_same_entry_survives_a_node_move_an_unchanged_write_and_an_unrelated_edit() {
    let list = requests::catalogue();
    let mut h = history(&list);
    h.apply(Assistant, "cut", &cut("pipe", "x", 0.5)).unwrap();
    let move_node = json!({"id":"move","operation":"set_field","arguments":{"target":"x-mid",
        "record":"node","values":{"x":{"value":800,"unit":"mm"}}}});
    h.apply(Person, "move", &move_node.to_string()).unwrap();
    let sign = confirm("x-tail", "from_node");
    h.apply(Person, "inspect", &sign).unwrap();
    let checked = state(&h);
    undo(&mut h, 2);
    h.travel(Assistant, "check", RedoStep(3)).unwrap();
    assert!(!source(&h, "x-tail", "from_node").pending);
    h.travel(Person, "restore move", RedoStep(2)).unwrap();
    assert_eq!(state(&h), checked);

    let edit = name("tip", "Outlet");
    h.apply(Assistant, "label", &edit).unwrap();
    h.apply(Person, "same", &edit).unwrap();
    assert!(source(&h, "tip", "name").pending);
    h.apply(Person, "review", &confirm("tip", "name")).unwrap();
    h.apply(Person, "unrelated", &name("root", "Start"))
        .unwrap();
    let all = h.model().stored().to_owned();
    let repeat = json!({"id":"again","operation":"confirm_value","arguments":{"target":"tip","field":"name"}});
    h.apply(Person, "repeat", &repeat.to_string()).unwrap();
    assert_eq!(h.model().stored(), all);
    undo(&mut h, 1);
    h.travel(Person, "back", UndoStep(5)).unwrap();
    assert_eq!(h.model().stored(), all);
    h.travel(Assistant, "remove check", UndoStep(6)).unwrap();
    h.travel(Assistant, "restore check", RedoStep(6)).unwrap();
    assert_eq!(h.model().stored(), all);
}

#[test]
fn replacing_a_record_in_one_request_cannot_inherit_a_confirmation_after_restoration() {
    let list = requests::catalogue();
    let mut h = history(&list);
    let scope = |sequence| RequestScope {
        session: "room".into(),
        sequence,
    };
    let add = requests::create(
        "create_node",
        "extra",
        0,
        json!({"x":{"value":3,"unit":"m"},"y":{"value":0,"unit":"m"},"z":{"value":0,"unit":"m"}}),
    )
    .to_string();
    let delete = requests::call("delete_node", "extra").to_string();
    h.apply_assistant(scope(1), "same request", &add).unwrap();
    h.apply_assistant(scope(2), "same request", &delete)
        .unwrap();
    h.apply(Person, "keep", &name("root", "Start")).unwrap();
    h.apply_assistant(scope(2), "same request", &add).unwrap();
    h.apply(Person, "inspect", &confirm("extra", "x")).unwrap();
    let all = state(&h);
    refused(&mut h, UndoRequest(2), 5, "extra.x");
    h.travel(Person, "release", Undo).unwrap();
    let replacement = h.travel(Person, "withdraw", UndoRequest(4)).unwrap();
    assert_eq!(replacement.steps, [2, 4]);
    let mut checkpoint = h.clone();
    refused(&mut checkpoint, RedoStep(5), 5, "extra.x");
    let restored = checkpoint.travel(Person, "restore", Redo).unwrap();
    assert_eq!(restored.changes, replacement.changes);
    checkpoint.travel(Assistant, "confirm", Redo).unwrap();
    assert_eq!(state(&checkpoint), all);
    assert!(source(&h, "extra", "x").pending);
}

#[test]
fn a_later_cut_does_not_replace_its_parents_start() {
    let list = requests::catalogue();
    let mut data = beam::geometry(beam::properties());
    let mut outlet = beam::get(&mut data, "tip").clone();
    outlet.id = "outlet".into();
    beam::q(&mut outlet, "x", 4000., "mm");
    let mut next = beam::get(&mut data, "pipe").clone();
    next.id = "next".into();
    beam::text(&mut next, "from_node", "tip");
    beam::text(&mut next, "to_node", "outlet");
    data.records.extend([outlet, next]);
    let model = Model::from_records(data).unwrap();
    let mut h = History::new(Editor::new(&list, model, ()).unwrap());
    let parent = cut("pipe", "x", 0.5);
    h.apply(Assistant, "first", &parent).unwrap();
    undo(&mut h, 1);
    h.apply(Assistant, "second", &parent).unwrap();
    h.apply(Person, "keep", &cut("next", "z", 0.5)).unwrap();
    h.apply(Assistant, "child", &cut("x-tail", "y", 0.5))
        .unwrap();
    h.apply(Person, "parent start", &confirm("x-tail", "from_node"))
        .unwrap();
    h.apply(Person, "child start", &confirm("y-tail", "from_node"))
        .unwrap();
    let all = state(&h);
    undo(&mut h, 3);
    h.travel(Person, "release", UndoStep(2)).unwrap();
    redo(&mut h, &[1, 4]);
    refused(&mut h, RedoStep(5), 5, "x-tail.from_node");
    redo(&mut h, &[6]);
    assert!(source(&h, "x-tail", "from_node").pending);
    assert!(!source(&h, "y-tail", "from_node").pending);
    assert_eq!(
        h.model().get("next").unwrap().text("to_node"),
        Some("z-mid")
    );
    undo(&mut h, 2);
    h.travel(Person, "release", UndoStep(1)).unwrap();
    redo(&mut h, &[2, 4, 5, 6]);
    assert_eq!(state(&h), all);
}

#[test]
fn an_opening_entry_is_distinct_from_an_equal_value_reentered_in_a_batch() {
    let list = requests::catalogue();
    let mut start = history(&list);
    start
        .apply(Assistant, "opening", &name("tip", "Outlet"))
        .unwrap();
    let model = Model::open(start.model().stored()).unwrap();
    let mut h = History::new(Editor::new(&list, model, ()).unwrap());
    let batch = json!([
        {"id":"change","operation":"rename_node","arguments":{"target":"tip","values":{"name":"End"}}},
        {"id":"restore","operation":"rename_node","arguments":{"target":"tip","values":{"name":"Outlet"}}}
    ]);
    h.apply(Assistant, "rewrite", &batch.to_string()).unwrap();
    assert_eq!(h.model().stored(), start.model().stored());
    h.travel(Person, "undo", Undo).unwrap();
    h.apply(Person, "check", &confirm("tip", "name")).unwrap();
    refused(&mut h, RedoStep(1), 2, "tip.name");
    let all = state(&h);
    h.travel(Person, "back", Undo).unwrap();
    h.travel(Person, "restore", Redo).unwrap();
    assert_eq!(state(&h), all);
}

fn with_wind(pending: bool) -> Model {
    let mut data = beam::geometry(beam::properties());
    let mut span = beam::row("wind_span", "west");
    beam::text(&mut span, "element", "pipe");
    beam::q(&mut span, "start_fraction", 0., "1");
    beam::q(&mut span, "end_fraction", 1., "1");
    if pending {
        let end = span
            .fields
            .get_mut("end_fraction")
            .unwrap()
            .entered
            .as_mut()
            .unwrap();
        end.source = Attribution {
            author: Assistant,
            pending: true,
            note: None,
            confirmation: None,
            origin: open_pipe_stress_canonical_json::model::Origin::EnteredByAssistant {},
        };
    }
    data.records.push(span);
    Model::from_records(data).unwrap()
}

fn with_weight() -> Model {
    let mut data = beam::geometry(beam::properties());
    let pipe = beam::get(&mut data, "pipe");
    beam::q(pipe, "entered_weight", 20., "kg/m");
    beam::q(pipe, "imported_weight", 25., "kg/m");
    beam::text(pipe, "bare_basis", "entered");
    beam::text(pipe, "conversion_basis", "mass_per_length");
    beam::q(pipe, "conversion_gravity", 9.81, "m/s^2");
    Model::from_records(data).unwrap()
}

fn switch() -> String {
    json!({"id":"choose","operation":"choose_bare_weight","arguments":{
        "target":"pipe","basis":"imported","gravity":{"value":9.81,"unit":"m/s^2"}}})
    .to_string()
}

fn replacement(model: Model, first: &str, second: &str, id: &str, field: &str) {
    let list = requests::catalogue();
    let mut h = History::new(Editor::new(&list, model, ()).unwrap());
    h.apply(Assistant, "first", first).unwrap();
    undo(&mut h, 1);
    h.apply(Assistant, "second", second).unwrap();
    assert!(source(&h, id, field).pending);
    h.apply(Person, "check", &confirm(id, field)).unwrap();
    let all = state(&h);
    undo(&mut h, 2);
    redo(&mut h, &[1]);
    refused(&mut h, RedoStep(3), 3, &format!("{id}.{field}"));
    assert!(source(&h, id, field).pending);
    undo(&mut h, 1);
    redo(&mut h, &[2, 3]);
    assert_eq!(state(&h), all);
}

#[test]
fn a_new_boundary_replaces_an_equal_personal_fraction() {
    replacement(
        with_wind(false),
        &cut("pipe", "x", 0.5),
        &cut("pipe", "x", 0.25),
        "west",
        "end_fraction",
    );
}

#[test]
fn a_new_boundary_replaces_an_identical_pending_fraction() {
    replacement(
        with_wind(true),
        &cut("pipe", "x", 0.5),
        &cut("pipe", "x", 0.25),
        "west",
        "end_fraction",
    );
}

#[test]
fn a_cut_cannot_inherit_the_opening_confirmation_or_leave_its_own_behind() {
    let list = requests::catalogue();
    let mut h = History::new(Editor::new(&list, with_wind(true), ()).unwrap());
    let sign = confirm("west", "end_fraction");
    h.apply(Assistant, "cut", &cut("pipe", "x", 0.5)).unwrap();
    let mut cut_first = h.clone();
    undo(&mut h, 1);
    h.apply(Person, "opening", &sign).unwrap();
    refused(&mut h, RedoStep(1), 2, "west.end_fraction");
    cut_first.apply(Person, "boundary", &sign).unwrap();
    refused(&mut cut_first, UndoRequest(1), 2, "west.end_fraction");
}

#[test]
fn a_source_switch_replaces_the_same_weight_dimension() {
    replacement(
        with_weight(),
        &switch(),
        &switch(),
        "pipe",
        "conversion_basis",
    );
}

fn insulate() -> String {
    json!({"id":"wrap","operation":"set_field","arguments":{"record":"pipe","target":"pipe",
        "values":{"insulation_thickness":{"value":50,"unit":"mm"}}}})
    .to_string()
}

fn copy_pipe() -> String {
    json!({"id":"copy","operation":"transform_pipe_run","arguments":{"target":"pipe","run":{
        "mode":"copy","pipes":["pipe"],"identities":{"pipe":"pipe-copy","root":"start","tip":"finish"},
        "transform":{"kind":"translate","translation":{"x":0,"y":3,"z":0,"unit":"m"}}}}}).to_string()
}

fn inherited(opening: Model, edit: &str, make: &[String], id: &str, field: &str, batch: bool) {
    let list = requests::catalogue();
    let mut h = History::new(Editor::new(&list, opening, ()).unwrap());
    h.apply(Assistant, "first", edit).unwrap();
    undo(&mut h, 1);
    h.apply(Assistant, "second", edit).unwrap();
    let sign = confirm(id, field);
    let check = if batch {
        let batch = make.join(",");
        h.apply(Person, "both", &format!("[{batch},{sign}]"))
            .unwrap();
        3
    } else {
        for op in make {
            h.apply(Person, "make", op).unwrap();
        }
        assert!(source(&h, id, field).pending);
        h.apply(Person, "inspect", &sign).unwrap();
        3 + make.len() as u64
    };
    assert!(!source(&h, id, field).pending);
    let all = state(&h);
    undo(&mut h, check as usize - 1);
    redo(&mut h, &[1]);
    redo(&mut h, &(3..check).collect::<Vec<_>>());
    refused(&mut h, RedoStep(check), check, &format!("{id}.{field}"));
    undo(&mut h, check as usize - 2);
    redo(&mut h, &(2..=check).collect::<Vec<_>>());
    assert_eq!(state(&h), all);
}

fn lined_pipe() -> Model {
    Model::from_records(beam::geometry(beam::properties())).unwrap()
}

#[test]
fn successive_cuts_follow_the_entry_on_the_original_pipe() {
    let first = cut("pipe", "x", 0.5);
    let mut next: Value = serde_json::from_str(&cut("x-tail", "y", 0.5)).unwrap();
    next["id"] = json!("second");
    for batch in [true, false] {
        inherited(
            lined_pipe(),
            &insulate(),
            std::slice::from_ref(&first),
            "x-tail",
            "insulation_thickness",
            batch,
        );
        inherited(
            lined_pipe(),
            &insulate(),
            &[first.clone(), next.to_string()],
            "y-tail",
            "insulation_thickness",
            batch,
        );
    }
}

#[test]
fn a_detached_section_follows_the_original_wall_entry() {
    let mut data = beam::geometry(beam::properties());
    beam::text(beam::get(&mut data, "pipe"), "section", "section");
    let edit = json!({"id":"wall","operation":"set_field","arguments":{"record":"section","target":"section",
        "values":{"wall_thickness":{"value":12,"unit":"mm"}}}});
    let make = json!({"id":"local","operation":"detach_section","arguments":{
        "target":"pipe","section":"section","copy":"sec-local","position":0}});
    for batch in [true, false] {
        inherited(
            Model::from_records(data.clone()).unwrap(),
            &edit.to_string(),
            &[make.to_string()],
            "sec-local",
            "wall_thickness",
            batch,
        );
    }
}

#[test]
fn a_run_copy_follows_the_original_insulation_entry() {
    for batch in [true, false] {
        inherited(
            lined_pipe(),
            &insulate(),
            &[copy_pipe()],
            "pipe-copy",
            "insulation_thickness",
            batch,
        );
    }
}

#[test]
fn split_and_transform_follow_the_allocated_companion_after_a_collision() {
    let edit = json!({"id":"span","operation":"set_field","arguments":{
        "target":"west","record":"wind_span","values":{"name":"West span"}}});
    for (make, occupied) in [
        (cut("pipe", "x", 0.5), "x-tail:west"),
        (copy_pipe(), "pipe-copy:west"),
    ] {
        let mut data = with_wind(false).records().clone();
        let mut node = beam::get(&mut data, "tip").clone();
        node.id = occupied.into();
        beam::q(&mut node, "x", 6., "m");
        data.records.push(node);
        inherited(
            Model::from_records(data).unwrap(),
            &edit.to_string(),
            &[make],
            &format!("{occupied}:"),
            "name",
            false,
        );
    }
}

#[test]
fn two_copies_remember_the_source_present_when_each_was_confirmed() {
    let list = requests::catalogue();
    let mut h = history(&list);
    h.apply(Assistant, "opening", &insulate()).unwrap();
    let other = json!({"id":"more","operation":"set_field","arguments":{
        "record":"pipe","target":"pipe","values":{"insulation_thickness":{"value":60,"unit":"mm"}}}});
    h.apply(
        Assistant,
        "replacement",
        &format!("[{other},{}]", insulate()),
    )
    .unwrap();
    h.apply(Person, "copy", &copy_pipe()).unwrap();
    h.apply(Person, "split", &cut("pipe", "x", 0.5)).unwrap();
    let one = confirm("pipe-copy", "insulation_thickness");
    let two = confirm("x-tail", "insulation_thickness");
    h.apply(Person, "copy check", &one).unwrap();
    h.apply(Person, "tail check", &two).unwrap();
    let held = state(&h);
    refused(&mut h, UndoStep(2), 6, "x-tail.insulation_thickness");
    undo(&mut h, 1);
    refused(&mut h, UndoStep(2), 5, "pipe-copy.insulation_thickness");
    undo(&mut h, 1);
    h.travel(Person, "earlier source", UndoStep(2)).unwrap();
    h.apply(Person, "earlier copy check", &one).unwrap();
    refused(&mut h, RedoStep(2), 7, "pipe-copy.insulation_thickness");
    undo(&mut h, 1);
    redo(&mut h, &[2, 5, 6]);
    assert_eq!(h.model().stored(), held.0);
}

#[test]
fn an_explicit_carry_enters_a_new_value_on_the_new_row() {
    let list = requests::catalogue();
    let mut data = beam::geometry(beam::properties());
    let mut end = beam::get(&mut data, "tip").clone();
    end.id = "out".into();
    beam::q(&mut end, "x", 4000., "mm");
    data.records.push(end);
    let mut h = History::new(Editor::new(&list, Model::from_records(data).unwrap(), ()).unwrap());
    let extend = json!({"id":"extend","operation":"connect_pipe_run","arguments":{
        "target":"next","position":0,"carried":["insulation_thickness"],
        "values":{"from_node":"tip","to_node":"out","material":"material","section":"section",
        "local_y_x":{"value":0,"unit":"1"},"local_y_y":{"value":1,"unit":"1"},"local_y_z":{"value":0,"unit":"1"}}}});
    h.apply(Assistant, "first", &insulate()).unwrap();
    undo(&mut h, 1);
    h.apply(Assistant, "second", &insulate()).unwrap();
    h.apply(Assistant, "carry", &extend.to_string()).unwrap();
    h.apply(Person, "accept", &confirm("next", "insulation_thickness"))
        .unwrap();
    let all = h.model().stored().to_owned();
    undo(&mut h, 3);
    redo(&mut h, &[1, 3, 4]);
    assert_eq!(h.model().stored(), all);
    assert!(source(&h, "pipe", "insulation_thickness").pending);
}

#[test]
fn a_cut_reads_the_outer_end_before_replacing_it_on_the_first_piece() {
    let list = requests::catalogue();
    let mut data = with_wind(false).records().clone();
    beam::q(beam::get(&mut data, "west"), "end_fraction", 0.75, "1");
    let mut h = History::new(Editor::new(&list, Model::from_records(data).unwrap(), ()).unwrap());
    let edit = json!({"id":"length","operation":"set_field","arguments":{
        "record":"wind_span","target":"west","values":{"end_fraction":{"value":1.0,"unit":"1"}}}})
    .to_string();
    h.apply(Assistant, "first", &edit).unwrap();
    undo(&mut h, 1);
    h.apply(Assistant, "second", &edit).unwrap();
    h.apply(Assistant, "cut", &cut("pipe", "x", 0.5)).unwrap();
    h.apply(Person, "inside", &confirm("west", "end_fraction"))
        .unwrap();
    h.apply(Person, "outside", &confirm("x-tail:west", "end_fraction"))
        .unwrap();
    let all = state(&h);
    undo(&mut h, 4);
    redo(&mut h, &[1, 3, 4]);
    refused(&mut h, RedoStep(5), 5, "x-tail:west.end_fraction");
    undo(&mut h, 3);
    redo(&mut h, &[2, 3, 4, 5]);
    assert_eq!(state(&h), all);
}

#[test]
fn a_copy_cannot_switch_from_authoring_an_entry_to_inheriting_one() {
    let list = requests::catalogue();
    let mut h = history(&list);
    h.apply(Assistant, "source", &insulate()).unwrap();
    h.apply(Person, "review", &confirm("pipe", "insulation_thickness"))
        .unwrap();
    h.apply(Assistant, "copy", &copy_pipe()).unwrap();
    assert!(source(&h, "pipe-copy", "insulation_thickness").pending);
    h.apply(
        Person,
        "review copy",
        &confirm("pipe-copy", "insulation_thickness"),
    )
    .unwrap();
    refused(&mut h, UndoStep(2), 3, "pipe");
}

#[test]
fn undoing_a_turn_requires_releasing_the_confirmation_before_the_weight() {
    let list = requests::catalogue();
    let mut data = beam::geometry(beam::properties());
    let mut case = beam::row("case", "case");
    beam::list(&mut case, "loads", &[]);
    data.records.push(case);
    let mut h = History::new(Editor::new(&list, Model::from_records(data).unwrap(), ()).unwrap());
    let lift = json!({"id":"lift","operation":"set_field","arguments":{"record":"node","target":"tip","values":{"z":{"value":1,"unit":"m"}}}});
    let weight = json!({"id":"line","operation":"create_primitive_load","arguments":{
        "record":"distributed_load","target":"line","position":0,"case":"case","values":{
            "element":"pipe","is_weight":true,"axes":"local","z":{"value":-5,"unit":"N/m"}}}});
    h.apply(Person, "turn", &lift.to_string()).unwrap();
    h.apply(Assistant, "weight", &weight.to_string()).unwrap();
    h.apply(Person, "check", &confirm("line", "z")).unwrap();
    let held = state(&h);
    let reason = h.travel(Person, "withdraw", UndoStep(1)).unwrap_err();
    assert!(
        reason.contains("First undo step 3, then undo step 2"),
        "{reason}"
    );
    assert_eq!(state(&h), held);
    undo(&mut h, 3);
    redo(&mut h, &[1, 2, 3]);
    assert_eq!(state(&h), held);
}

fn rounded_split_weight(station: Option<f64>, companion: bool, replace: bool) {
    let list = requests::catalogue();
    let mut data = beam::geometry(beam::properties());
    for (id, coordinates) in [
        ("root", [1e6, 1e6, 0.]),
        ("tip", [1e6 + 0.03, 1e6 + 0.01, 0.01]),
    ] {
        for (key, value) in ["x", "y", "z"].into_iter().zip(coordinates) {
            beam::q(beam::get(&mut data, id), key, value, "m");
        }
    }
    let mut case = beam::row("case", "case");
    beam::list(&mut case, "loads", &[]);
    data.records.push(case);
    let mut h = History::new(Editor::new(&list, Model::from_records(data).unwrap(), ()).unwrap());
    let (kind, field, unit, prefix) = if station.is_some() {
        ("point_load", "force_z", "N", "force_")
    } else {
        ("distributed_load", "z", "N/m", "")
    };
    let mut values = json!({"element":"pipe","is_weight":true,"axes":"local"});
    for (key, value) in [("x", 1.), ("y", 2.), ("z", -5.)] {
        values[format!("{prefix}{key}")] = json!({"value":value,"unit":unit});
    }
    if let Some(distance) = station {
        values["distance"] = json!({"value":distance,"unit":"m"});
    }
    let create = json!({"id":"create","operation":"create_primitive_load","arguments":{
        "record":kind,"target":"W","position":0,"case":"case","values":values}})
    .to_string();
    h.apply(Assistant, "first", &create).unwrap();
    if replace {
        let set = |id, value| {
            json!({"id":id,"operation":"update_load","arguments":{
            "record":kind,"target":"W","values":{(field):{"value":value,"unit":unit}}}})
        };
        h.apply(
            Assistant,
            "second",
            &json!([set("change", -6.), set("restore", -5.)]).to_string(),
        )
        .unwrap();
    } else {
        undo(&mut h, 1);
        h.apply(Assistant, "second", &create).unwrap();
    }
    let mut copy: Value = serde_json::from_str(&copy_pipe()).unwrap();
    copy["arguments"]["run"]["transform"]["translation"] = json!({"x":0,"y":0,"z":16,"unit":"m"});
    h.apply(Person, "copy", &copy.to_string()).unwrap();
    let original = "pipe-copy:W";
    assert_eq!(
        h.model()
            .get(original)
            .unwrap()
            .quantity(field)
            .unwrap()
            .value,
        -5.
    );
    h.apply(Person, "cut", &cut("pipe-copy", "x", 0.3)).unwrap();
    let id = if companion {
        "x-tail:pipe-copy:W"
    } else {
        original
    };
    let weight = h.model().get(id).unwrap();
    let on_tail = companion || station.is_some_and(|d| d > 0.01);
    assert_eq!(
        weight.text("element"),
        Some(if on_tail { "x-tail" } else { "pipe-copy" })
    );
    assert_ne!(weight.quantity(field).unwrap().value, -5.);
    assert_eq!(source(&h, id, field), source(&h, "W", field));
    assert!(source(&h, id, field).pending);
    h.apply(Person, "inspect", &confirm(id, field)).unwrap();
    assert!(source(&h, id, field).confirmation.is_some());
    let confirmed = state(&h);
    let path = format!("{id}.{field}");
    if replace {
        refused(&mut h, UndoRequest(2), 5, &path);
        undo(&mut h, 1);
        h.travel(Person, "withdraw", UndoRequest(2)).unwrap();
        assert!(source(&h, id, field).pending);
        redo(&mut h, &[2, 5]);
    } else {
        undo(&mut h, 4);
        redo(&mut h, &[1, 3, 4]);
        refused(&mut h, RedoStep(5), 5, &path);
        undo(&mut h, 3);
        redo(&mut h, &[2, 3, 4, 5]);
    }
    assert_eq!(state(&h), confirmed);
}

#[test]
fn rounded_split_original_rejects_an_alternate_entry() {
    rounded_split_weight(None, false, false);
}

#[test]
fn rounded_split_companion_rejects_an_alternate_entry() {
    rounded_split_weight(None, true, false);
}

#[test]
fn rounded_split_original_requires_the_confirmed_request() {
    rounded_split_weight(None, false, true);
}

#[test]
fn rounded_split_companion_requires_the_confirmed_request() {
    rounded_split_weight(None, true, true);
}

#[test]
fn rounded_split_point_on_the_first_piece_requires_the_confirmed_request() {
    rounded_split_weight(Some(0.005), false, true);
}

#[test]
fn rounded_split_point_on_the_second_piece_requires_the_confirmed_request() {
    rounded_split_weight(Some(0.02), false, true);
}

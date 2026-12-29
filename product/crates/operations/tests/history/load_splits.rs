//! A split inserts the continuation beside its source in each affected load list.
use super::{
    beam, catalogue, json, state, Catalogue, Datum, Editor, History, Model, Pack, Travel, Value,
    PERSON, TOOL,
};

fn opening<'a>(list: &'a Catalogue, kind: &str) -> Editor<'a, Pack> {
    use beam::{get, list as members, q, row, text};
    let mut data = beam::geometry(beam::properties());
    let mut case = row("case", "case");
    members(&mut case, "pressure_regions", &[]);
    for (id, from, to, x) in [("next", "tip", "out", 4.), ("last", "out", "end", 6.)] {
        let mut node = row("node", to);
        for (field, value) in [("x", x), ("y", 0.), ("z", 0.)] {
            q(&mut node, field, value, "m");
        }
        let mut pipe = get(&mut data, "pipe").clone();
        pipe.id = id.into();
        text(&mut pipe, "from_node", from);
        text(&mut pipe, "to_node", to);
        data.records.extend([node, pipe]);
    }
    let mut load = row(kind, "shared");
    match kind {
        "temperature_load" => q(&mut load, "temperature", 100., "degC"),
        "weight_load" => {
            members(&mut load, "parts", &["pipe"]);
            q(&mut load, "gravity", 9.81, "m/s^2");
        }
        "pressure_load" => q(&mut load, "pressure", 2., "bar"),
        "seismic_load" => {
            text(&mut load, "axes", "model");
            q(&mut load, "acceleration_x", 2., "m/s^2");
        }
        "wind_load" | "spans" => {
            load.kind = "wind_load".into();
            text(&mut load, "axes", "model");
            q(&mut load, "uniform_pressure", 250., "Pa");
            q(&mut load, "shape_factor", 1.2, "1");
            for (axis, value) in [("x", 0.), ("y", 1.), ("z", 0.)] {
                q(&mut load, &format!("direction_{axis}"), value, "1");
            }
        }
        "distributed_load" => (),
        _ => unreachable!(),
    }
    if matches!(kind, "spans" | "distributed_load") {
        for (id, pipe) in [("west", "pipe"), ("east", "next")] {
            let mut part = if kind == "spans" {
                let mut span = row("wind_span", id);
                q(&mut span, "start_fraction", 0.25, "1");
                q(&mut span, "end_fraction", 0.75, "1");
                span
            } else {
                let mut band = row(kind, id);
                text(&mut band, "axes", "model");
                beam::set(&mut band, "occasional", Datum::Flag(true));
                q(&mut band, "start", 0.5, "m");
                q(&mut band, "end", 1.5, "m");
                q(&mut band, "y", 100., "N/m");
                band
            };
            text(&mut part, "element", pipe);
            data.records.push(part);
        }
        if kind == "spans" {
            members(&mut load, "spans", &["west", "east"]);
        }
    } else {
        members(&mut load, "elements", &["pipe", "next", "last"]);
    }
    if kind == "distributed_load" {
        members(&mut case, "loads", &["west", "east"]);
        members(&mut case, "resisted_loads", &["east", "west"]);
        case.fields.get_mut("resisted_loads").unwrap().offered =
            Some(Datum::List(vec!["west".into(), "east".into()]));
    } else {
        members(&mut case, "loads", &["shared"]);
        data.records.push(load);
    }
    data.records.push(case);
    Editor::new(list, Model::from_records(data).unwrap(), Pack::default()).unwrap()
}

fn cut(pipe: &str, name: &str) -> Value {
    json!({"id":name,"operation":"split_pipe_run","arguments":{"target":pipe,
        "split":{"fraction":0.5,"new_node":format!("{name}-mid"),"new_pipe":format!("{name}-tail")}}})
}

fn independent(kind: &str) {
    let list = catalogue();
    let base = opening(&list, kind);
    for (first, second) in [(TOOL, PERSON), (PERSON, TOOL)] {
        for (a, b) in [("pipe", "next"), ("next", "pipe")] {
            let mut h = History::new(base.clone());
            let mut only_a = base.clone();
            let mut only_b = base.clone();
            let left = cut(a, a).to_string();
            let right = cut(b, b).to_string();
            only_a.apply(first, "one", &left).unwrap();
            only_b.apply(second, "two", &right).unwrap();
            h.apply(first, "one", &left).unwrap();
            h.apply(second, "two", &right).unwrap();
            let both = state(&h);
            for (step, expected) in [(2, &only_a), (1, &only_b)] {
                h.travel(second, "undo", Travel::UndoStep(step)).unwrap();
                assert_eq!(h.model().stored(), expected.model().stored());
                h.travel(first, "redo", Travel::RedoStep(step)).unwrap();
                assert_eq!(state(&h), both);
            }
        }
    }
}

#[test]
fn temperature() {
    independent("temperature_load");
}
#[test]
fn weight() {
    independent("weight_load");
}
#[test]
fn seismic() {
    independent("seismic_load");
}
#[test]
fn stored_pressure_load() {
    independent("pressure_load");
}
#[test]
fn whole_wind_exposure() {
    independent("wind_load");
}
#[test]
fn partial_wind_exposure() {
    independent("spans");
}
#[test]
fn distributed_case_and_snubber_lists() {
    independent("distributed_load");
}

#[test]
fn undo_request_keeps_the_other_cut_and_redo_keeps_a_third_cut_made_while_undone() {
    let list = catalogue();
    let base = opening(&list, "temperature_load");
    let mut h = History::new(base.clone());
    // Why: The same step also writes a different field on this load.
    let temperature = json!({"id":"heat","operation":"update_load","arguments":{
        "target":"shared","record":"temperature_load","values":{"temperature":{"value":120.,"unit":"degC"}}}});
    let cut_one = json!([cut("pipe", "a"), temperature]).to_string();
    let cut_two = cut("next", "b").to_string();
    let cut_three = cut("last", "c").to_string();
    let limit = super::limit("rule", 80.).to_string();
    let other = super::limit("other", 90.).to_string();
    let mut expected = base.clone();
    let mut restored = base.clone();
    h.apply(TOOL, "group", &cut_one).unwrap();
    restored.apply(TOOL, "group", &cut_one).unwrap();
    for (who, request, text) in [
        (PERSON, "keep", &cut_two),
        (TOOL, "group", &limit),
        (TOOL, "later", &other),
    ] {
        h.apply(who, request, text).unwrap();
        restored.apply(who, request, text).unwrap();
        if request != "group" {
            expected.apply(who, request, text).unwrap();
        }
    }
    let group = h
        .travel(PERSON, "withdraw", Travel::UndoRequest(3))
        .unwrap();
    assert_eq!(group.steps, [1, 3]);
    assert!(group.documents.model && group.documents.pack);
    assert_eq!(h.model().stored(), expected.model().stored());
    assert_eq!(h.other(), expected.other());
    h.apply(TOOL, "new", &cut_three).unwrap();
    expected.apply(TOOL, "new", &cut_three).unwrap();
    restored.apply(TOOL, "new", &cut_three).unwrap();
    assert_eq!(h.model().stored(), expected.model().stored());
    let redo = h.travel(TOOL, "restore", Travel::Redo).unwrap();
    assert_eq!(redo.changes, group.changes);
    assert_eq!(h.model().stored(), restored.model().stored());
    assert_eq!(h.other(), restored.other());
    assert_eq!(
        h.model().get("shared").unwrap().list("elements").unwrap(),
        ["pipe", "a-tail", "next", "b-tail", "last", "c-tail"]
    );
}

#[test]
fn the_retained_span_keeps_its_station_and_attribution() {
    let list = catalogue();
    let base = opening(&list, "spans");
    let mut expected = base.clone();
    let mut h = History::new(base);
    h.apply(PERSON, "one", &cut("pipe", "a").to_string())
        .unwrap();
    let two = cut("next", "b").to_string();
    h.apply(TOOL, "two", &two).unwrap();
    expected.apply(TOOL, "two", &two).unwrap();
    h.travel(PERSON, "undo", Travel::UndoStep(1)).unwrap();
    let model = h.model();
    assert_eq!(model.stored(), expected.model().stored());
    assert_eq!(
        model.get("shared").unwrap().list("spans").unwrap(),
        ["west", "east", "b-tail:east"]
    );
    for (id, pipe, start, end) in [
        ("west", "pipe", 0.25, 0.75),
        ("east", "next", 0.5, 1.),
        ("b-tail:east", "b-tail", 0., 0.5),
    ] {
        let span = model.get(id).unwrap();
        assert_eq!(span.text("element"), Some(pipe));
        for (key, value) in [("start_fraction", start), ("end_fraction", end)] {
            let q = span.quantity(key).unwrap();
            assert_eq!((q.value, q.unit.as_str()), (value, "1"));
            let source = &span.fields[key].entered.as_ref().unwrap().source;
            if id == "west" {
                assert_eq!(source, &beam::source());
            } else {
                assert_eq!(source.author, TOOL);
                assert_eq!(source.origin, super::Origin::EnteredByAssistant {});
                assert!(source.pending && source.confirmation.is_none() && source.note.is_none());
            }
        }
    }
}

fn reorder(ids: &[&str]) -> Value {
    json!({"id":"reorder","operation":"update_load","arguments":{
        "target":"shared","record":"weight_load","values":{"elements":ids}}})
}

#[test]
fn dependent_edits_refuse_atomically_until_released() {
    let list = catalogue();
    let base = opening(&list, "weight_load");
    let mut expected = base.clone();
    let keep = cut("next", "b").to_string();
    expected.apply(TOOL, "keep", &keep).unwrap();
    let confirm = json!({"id":"checked","operation":"confirm_value","arguments":{"target":"shared","field":"elements"}});
    let note = json!({"id":"note","operation":"set_source_note","arguments":{"target":"shared","field":"elements","note":"Selected run"}});
    for dependent in [
        cut("a-tail", "descendant"),
        cut("pipe", "overlap"),
        reorder(&["next", "b-tail", "pipe", "last"]),
        confirm,
        note,
    ] {
        let mut h = History::new(base.clone());
        h.apply(TOOL, "group", &cut("pipe", "a").to_string())
            .unwrap();
        h.apply(TOOL, "keep", &keep).unwrap();
        h.apply(PERSON, "dependent", &dependent.to_string())
            .unwrap();
        h.apply(TOOL, "group", &super::limit("rule", 80.).to_string())
            .unwrap();
        let both = state(&h);
        for act in [Travel::UndoStep(1), Travel::UndoRequest(4)] {
            let reason = h.travel(PERSON, "withdraw", act).unwrap_err();
            assert!(reason.contains("Step 3"), "{reason}");
            assert_eq!(state(&h), both);
        }
        h.travel(PERSON, "release", Travel::UndoStep(3)).unwrap();
        h.travel(PERSON, "retry", Travel::UndoRequest(4)).unwrap();
        assert_eq!(h.model().stored(), expected.model().stored());
        assert_eq!(h.other(), expected.other());
        let only_b = state(&h);
        assert!(h.travel(TOOL, "too soon", Travel::RedoStep(3)).is_err());
        assert_eq!(state(&h), only_b);
        assert_eq!(
            h.travel(PERSON, "restore", Travel::Redo).unwrap().steps,
            [1, 4]
        );
        h.travel(TOOL, "restore", Travel::Redo).unwrap();
        assert_eq!(state(&h), both);
    }
}

#[test]
fn a_cut_cannot_mask_a_direct_change_to_the_list_it_expands() {
    let list = catalogue();
    for edit in [
        reorder(&["next", "pipe", "last"]),
        reorder(&["pipe", "next"]),
        json!([
            cut("pipe", "a"),
            reorder(&["next", "pipe", "a-tail", "last"])
        ]),
    ] {
        let mut h = History::new(opening(&list, "weight_load"));
        h.apply(TOOL, "choose", &edit.to_string()).unwrap();
        h.apply(PERSON, "cut", &cut("next", "b").to_string())
            .unwrap();
        let both = state(&h);
        assert!(h
            .travel(PERSON, "withdraw", Travel::UndoRequest(1))
            .is_err());
        assert_eq!(state(&h), both);
    }
}

#[test]
fn redo_cannot_steal_a_companion_identity_or_move_a_cut_on_the_same_pipe() {
    let list = catalogue();
    let base = opening(&list, "spans");
    let mut reuse = cut("next", "b");
    reuse["arguments"]["split"]["new_node"] = json!("a-tail:west");
    for conflict in [reuse, cut("pipe", "b")] {
        let mut h = History::new(base.clone());
        h.apply(TOOL, "one", &cut("pipe", "a").to_string()).unwrap();
        let original = state(&h);
        h.travel(PERSON, "undo", Travel::UndoRequest(1)).unwrap();
        h.apply(PERSON, "two", &conflict.to_string()).unwrap();
        let held = state(&h);
        assert!(h.travel(TOOL, "restore", Travel::Redo).is_err());
        assert_eq!(state(&h), held);
        h.travel(PERSON, "release", Travel::UndoStep(2)).unwrap();
        h.travel(TOOL, "retry", Travel::RedoStep(1)).unwrap();
        assert_eq!(h.model().stored(), original.0);
        assert_eq!(h.other(), &original.1);
    }
}

//! Replay copies of disjoint pipes with separate pressure regions on the same case.
use super::{
    beam, catalogue, json, label, limit, state, Editor, History, Model, Pack, Travel, Value,
    PERSON, TOOL,
};

fn pipes() -> Model {
    use beam::{list, q, row, text};
    let mut data = beam::properties();
    for (id, a, b, y, region) in [("AB", "A", "B", 0., "r1"), ("CD", "C", "D", 4., "r2")] {
        let ends = [format!("{a}-end"), format!("{b}-end")];
        for ((node, x), end) in [(a, 0.), (b, 2.)].into_iter().zip(&ends) {
            let mut point = row("node", node);
            q(&mut point, "x", x, "m");
            q(&mut point, "y", y, "m");
            q(&mut point, "z", 0., "m");
            let mut port = row("end", end);
            text(&mut port, "node", node);
            text(&mut port, "element", id);
            text(&mut port, "kind", "closed");
            data.records.extend([point, port]);
        }
        let mut pipe = row("pipe", id);
        text(&mut pipe, "from_node", a);
        text(&mut pipe, "to_node", b);
        text(&mut pipe, "section", "section");
        text(&mut pipe, "material", "material");
        let mut r = row("pressure_region", region);
        list(&mut r, "members", &[id]);
        list(&mut r, "terminals", &[&ends[0], &ends[1]]);
        q(&mut r, "pressure", 2., "bar");
        text(&mut r, "pressure_basis", "gauge");
        data.records.extend([pipe, r]);
    }
    let mut case = row("case", "case");
    list(&mut case, "pressure_regions", &["r1", "r2"]);
    data.records.push(case);
    Model::from_records(data).unwrap()
}

fn copy(pipe: &str, a: &str, b: &str) -> Value {
    json!({"id":pipe, "operation":"transform_pipe_run", "arguments":{"target":pipe, "run":{
        "mode":"copy","pipes":[pipe],
        "identities":{(pipe):format!("{pipe}2"),(a):format!("{a}2"),(b):format!("{b}2")},
        "transform":{"kind":"translate","translation":{"x":0,"y":2,"z":0,"unit":"m"}}
    }}})
}

fn regions(model: &Model) -> &[String] {
    model.get("case").unwrap().list("pressure_regions").unwrap()
}

#[test]
fn selective_undo_keeps_the_other_copy_and_its_pressure_region() {
    let list = catalogue();
    let first = copy("AB", "A", "B").to_string();
    let second = copy("CD", "C", "D").to_string();
    for (writer, later) in [(TOOL, PERSON), (PERSON, TOOL)] {
        let mut expected = Editor::new(&list, pipes(), Pack::default()).unwrap();
        let mut h = History::new(expected.clone());
        expected.apply(later, "second", &second).unwrap();
        assert_eq!(regions(expected.model()), ["r1", "r2", "CD2:r2"]);
        h.apply(writer, "first", &first).unwrap();
        h.apply(later, "second", &second).unwrap();
        assert_eq!(regions(h.model()), ["r1", "r2", "AB2:r1", "CD2:r2"]);
        let both = state(&h);
        let undone = h
            .travel(later, "remove first", Travel::UndoStep(1))
            .unwrap();
        assert_eq!(undone.steps, [1]);
        assert_eq!(h.model().stored(), expected.model().stored());
        h.travel(writer, "restore first", Travel::RedoStep(1))
            .unwrap();
        assert_eq!(state(&h), both);
    }
}

#[test]
fn request_undo_preserves_a_batch_with_a_copy_and_an_edit_of_the_new_node() {
    let list = catalogue();
    let mut expected = Editor::new(&list, pipes(), Pack::default()).unwrap();
    let mut h = History::new(expected.clone());
    let first = copy("AB", "A", "B");
    let second = json!([copy("CD", "C", "D"), label("C2", "Outlet")]);
    let opening = state(&h);
    assert!(h
        .apply(TOOL, "nested", &json!([first, second]).to_string())
        .is_err());
    assert_eq!(state(&h), opening);
    h.apply(TOOL, "group", &first.to_string()).unwrap();
    h.apply(PERSON, "keep", &second.to_string()).unwrap();
    h.apply(TOOL, "group", &limit("rule", 80.).to_string())
        .unwrap();
    let both = state(&h);
    expected.apply(PERSON, "keep", &second.to_string()).unwrap();
    assert_eq!(
        h.travel(PERSON, "undo", Travel::UndoRequest(3))
            .unwrap()
            .steps,
        [1, 3]
    );
    assert_eq!(h.model().stored(), expected.model().stored());
    assert_eq!(h.other(), expected.other());
    assert_eq!(
        h.travel(TOOL, "restore", Travel::Redo).unwrap().steps,
        [1, 3]
    );
    assert_eq!(state(&h), both);
}

#[test]
fn a_copy_needing_a_different_region_identity_or_an_earlier_node_blocks_replay() {
    let list = catalogue();
    for collision in [true, false] {
        let mut h = History::new(Editor::new(&list, pipes(), Pack::default()).unwrap());
        let mut first = copy("AB", "A", "B");
        let mut later = copy("CD", "C", "D");
        if collision {
            // Why: Reserving this name forces the copied region to take a different identity.
            first["arguments"]["run"]["identities"]["A"] = json!("CD2:r2");
        } else {
            later = json!([later, label("A2", "Inlet")]);
        }
        h.apply(
            TOOL,
            "first",
            &json!([first, limit("rule", 80.)]).to_string(),
        )
        .unwrap();
        h.apply(PERSON, "second", &later.to_string()).unwrap();
        if collision {
            assert_eq!(regions(h.model()).last().unwrap(), "CD2:r2:");
        }
        let both = state(&h);
        for action in [Travel::UndoStep(1), Travel::UndoRequest(1)] {
            let reason = h.travel(PERSON, "refuse", action).unwrap_err();
            assert!(reason.contains("Step 2"), "{reason}");
            assert_eq!(state(&h), both);
        }
        h.travel(PERSON, "second", Travel::Undo).unwrap();
        h.travel(PERSON, "first", Travel::Undo).unwrap();
        let neither = state(&h);
        let reason = h.travel(TOOL, "too soon", Travel::RedoStep(2)).unwrap_err();
        assert!(reason.contains("Step 2"), "{reason}");
        assert_eq!(state(&h), neither);
        h.travel(TOOL, "first", Travel::Redo).unwrap();
        h.travel(TOOL, "second", Travel::Redo).unwrap();
        assert_eq!(state(&h), both);
    }
}

#[test]
fn a_copy_must_add_the_same_regions_in_the_same_order() {
    let list = catalogue();
    let mut both = copy("AB", "A", "B");
    let run = &mut both["arguments"]["run"];
    run["pipes"] = json!(["AB", "CD"]);
    run["identities"] = json!({"AB":"AB2","A":"A2","B":"B2","CD":"CD2","C":"C2","D":"D2"});
    for members in [json!(["r1"]), json!(["r2", "r1"])] {
        let mut h = History::new(Editor::new(&list, pipes(), Pack::default()).unwrap());
        let set = json!({"id":"select","operation":"set_field","arguments":{
            "target":"case","record":"case","values":{"pressure_regions":members}}});
        h.apply(PERSON, "select", &set.to_string()).unwrap();
        for action in [Travel::UndoStep(1), Travel::RedoStep(1)] {
            let mut trial = h.clone();
            if action == Travel::RedoStep(1) {
                trial
                    .travel(PERSON, "undo selection", Travel::Undo)
                    .unwrap();
            }
            trial.apply(TOOL, "copy both", &both.to_string()).unwrap();
            let before = state(&trial);
            let reason = trial.travel(TOOL, "keep copies", action).unwrap_err();
            assert!(
                reason.contains("Step 2") && reason.contains("depends"),
                "{reason}"
            );
            assert_eq!(state(&trial), before);
        }
    }
}

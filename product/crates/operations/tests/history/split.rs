//! Independent cuts in a connected, pressurized run.
use super::{
    beam, catalogue, json, limit, state, Editor, History, Model, Pack, Travel, PERSON, TOOL,
};

fn run() -> Model {
    use beam::{get, list, q, row, text};
    let mut data = beam::geometry(beam::properties());
    let mut outlet = row("node", "outlet");
    q(&mut outlet, "x", 4000., "mm");
    q(&mut outlet, "y", 0., "in");
    q(&mut outlet, "z", 0., "m");
    let mut second = get(&mut data, "pipe").clone();
    second.id = "next".into();
    text(&mut second, "from_node", "tip");
    text(&mut second, "to_node", "outlet");
    data.records.extend([outlet, second]);
    for (pipe, node, end, load) in [
        ("pipe", "root", "in", "left"),
        ("next", "outlet", "out", "right"),
    ] {
        let mut port = row("end", end);
        text(&mut port, "element", pipe);
        text(&mut port, "node", node);
        text(&mut port, "kind", "closed");
        let mut action = row("point_load", load);
        text(&mut action, "element", pipe);
        text(&mut action, "axes", "model");
        q(&mut action, "distance", 1.5, "m");
        q(&mut action, "force_y", 1., "kN");
        data.records.extend([port, action]);
    }
    let mut region = row("pressure_region", "region");
    list(&mut region, "members", &["pipe", "next"]);
    list(&mut region, "terminals", &["in", "out"]);
    q(&mut region, "pressure", 2., "bar");
    text(&mut region, "pressure_basis", "gauge");
    let mut case = row("case", "case");
    list(&mut case, "pressure_regions", &["region"]);
    list(&mut case, "loads", &["left", "right"]);
    data.records.extend([region, case]);
    Model::from_records(data).unwrap()
}

fn split(id: &str) -> String {
    cut(id, id)
}

fn cut(id: &str, name: &str) -> String {
    json!({"id":name, "operation":"split_pipe_run","arguments":{"target":id,
        "split":{"fraction":0.5,"new_node":format!("{name}-mid"),"new_pipe":format!("{name}-tail")}}}).to_string()
}

fn members(model: &Model) -> &[String] {
    model.get("region").unwrap().list("members").unwrap()
}

#[test]
fn removing_one_cut_preserves_the_other_station_and_its_sources() {
    let list = catalogue();
    for (first, second) in [(TOOL, PERSON), (PERSON, TOOL)] {
        let mut expected = Editor::new(&list, run(), Pack::default()).unwrap();
        let mut h = History::new(expected.clone());
        expected.apply(second, "keep", &split("next")).unwrap();
        let change = h.apply(first, "remove", &split("pipe")).unwrap();
        let mut deferred = h.clone();
        deferred.travel(second, "undo", Travel::Undo).unwrap();
        h.apply(second, "keep", &split("next")).unwrap();
        assert_eq!(
            members(h.model()),
            ["pipe", "pipe-tail", "next", "next-tail"]
        );
        let both = state(&h);
        let undo = h.travel(second, "undo", Travel::UndoStep(1)).unwrap();
        assert_eq!(undo.steps, [1]);
        assert!(undo.documents.model && !undo.documents.pack);
        let model = h.model();
        assert_eq!(model.stored(), expected.model().stored());
        assert_eq!(members(model), ["pipe", "next", "next-tail"]);
        let row = |id: &str| model.get(id).unwrap();
        assert_eq!(row("left").text("element"), Some("pipe"));
        assert_eq!(row("left").quantity("distance").unwrap().value, 1.5);
        assert_eq!(row("right").text("element"), Some("next-tail"));
        assert_eq!(row("next-mid").quantity("x").unwrap().value, 3000.);
        assert_eq!(row("right").quantity("distance").unwrap().value, 0.5);
        assert_eq!(row("out").text("node"), Some("outlet"));
        assert_eq!(row("out").text("element"), Some("next-tail"));
        let source = &row("region").fields["members"]
            .entered
            .as_ref()
            .unwrap()
            .source;
        assert_eq!(source.author, second);
        assert_eq!(source.pending, second == TOOL);
        assert_eq!(
            row("right").fields["force_y"]
                .entered
                .as_ref()
                .unwrap()
                .source,
            beam::source()
        );
        let redo = h.travel(first, "redo", Travel::RedoStep(1)).unwrap();
        assert_eq!(redo.changes, change);
        assert_eq!(state(&h), both);

        // Why: Redo can also meet a cut made while the first was absent.
        deferred.apply(second, "keep", &split("next")).unwrap();
        assert_eq!(deferred.model().stored(), expected.model().stored());
        deferred.travel(first, "redo", Travel::RedoStep(1)).unwrap();
        assert_eq!(state(&deferred), both);
    }
}

fn confirm(target: &str, field: &str) -> String {
    json!({"id":"checked", "operation":"confirm_value","arguments":{"target":target,"field":field}})
        .to_string()
}

#[test]
fn undoing_a_request_keeps_the_other_cut_and_its_confirmed_station() {
    let list = catalogue();
    let mut expected = Editor::new(&list, run(), Pack::default()).unwrap();
    let mut h = History::new(expected.clone());
    h.apply(TOOL, "group", &split("next")).unwrap();
    for (actor, request, text) in [
        (TOOL, "keep", split("pipe")),
        (PERSON, "check", confirm("left", "distance")),
        (TOOL, "keep", limit("other", 90.).to_string()),
    ] {
        expected.apply(actor, request, &text).unwrap();
        h.apply(actor, request, &text).unwrap();
    }
    h.apply(TOOL, "group", &limit("rule", 80.).to_string())
        .unwrap();
    let both = state(&h);
    let group = h
        .travel(TOOL, "undo group", Travel::UndoRequest(5))
        .unwrap();
    assert_eq!(group.steps, [1, 5]);
    assert!(group.documents.model && group.documents.pack);
    assert_eq!(h.other(), expected.other());
    assert_eq!(h.model().stored(), expected.model().stored());
    assert_eq!(members(h.model()), ["pipe", "pipe-tail", "next"]);
    let station = h.model().get("left").unwrap().fields["distance"]
        .entered
        .as_ref()
        .unwrap();
    assert_eq!(station.source.author, TOOL);
    assert!(!station.source.pending);
    assert_eq!(
        station.source.confirmation.as_ref().unwrap().change,
        "checked"
    );
    let redo = h.travel(PERSON, "redo group", Travel::Redo).unwrap();
    assert_eq!(redo.changes, group.changes);
    assert_eq!(state(&h), both);
}

#[test]
fn dependent_cuts_and_explicit_choices_block_the_whole_request() {
    let list = catalogue();
    let reorder = json!({"id":"order","operation":"set_field","arguments":{
        "target":"region","record":"pressure_region",
        "values":{"members":["next","next-tail","pipe"]}}});
    for dependent in [
        split("pipe-tail"),
        cut("pipe", "early"),
        confirm("region", "members"),
        reorder.to_string(),
    ] {
        let mut h = History::new(Editor::new(&list, run(), Pack::default()).unwrap());
        h.apply(TOOL, "group", &split("pipe")).unwrap();
        h.apply(TOOL, "keep", &split("next")).unwrap();
        h.apply(PERSON, "dependent", &dependent).unwrap();
        h.apply(TOOL, "group", &limit("rule", 80.).to_string())
            .unwrap();
        let all = state(&h);
        for action in [Travel::UndoStep(1), Travel::UndoRequest(4)] {
            let reason = h.travel(PERSON, "blocked", action).unwrap_err();
            assert!(reason.contains("Step 3"), "{reason}");
            assert_eq!(state(&h), all);
        }
        h.travel(PERSON, "release", Travel::UndoStep(3)).unwrap();
        h.travel(TOOL, "undo group", Travel::UndoRequest(4))
            .unwrap();
        let only_second = state(&h);
        let reason = h
            .travel(TOOL, "too early", Travel::RedoStep(3))
            .unwrap_err();
        assert!(reason.contains("Step 3"), "{reason}");
        assert_eq!(state(&h), only_second);
        assert_eq!(
            h.travel(PERSON, "group", Travel::Redo).unwrap().steps,
            [1, 4]
        );
        h.travel(TOOL, "dependent", Travel::Redo).unwrap();
        assert_eq!(state(&h), all);
    }
}

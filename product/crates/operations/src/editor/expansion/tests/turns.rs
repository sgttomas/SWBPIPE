//! Selective undo must see the turns and weights inside a named step.
use super::{installed_with, weights, AUTHORS};
use crate::editor::{Catalogue, Editor, Expansion, ExpansionInput, History, Travel};
use open_pipe_stress_canonical_json::model::Model;
use serde_json::json;

fn opening() -> Model {
    let points = [[0., 0., 0.], [3., 0., 0.], [7., 0., 0.]];
    let load = weights::line("WAB", "AB", [0., 0., -23.]);
    Model::from_records(weights::pair(points, [Some([0., 1., 0.]); 2], vec![load])).unwrap()
}

fn lift(_: &Catalogue, _: &Model, input: ExpansionInput<'_>) -> Result<Expansion, String> {
    let calls = json!([{"id":"raise","operation":"set_field","arguments":{
        "target":input.target,"record":"node","values":{"z":input.run["z"]}}}]);
    Ok(Expansion {
        retain: &["z"],
        calls: serde_json::from_value(calls).unwrap(),
        selection: vec![],
    })
}

fn weigh(_: &Catalogue, model: &Model, input: ExpansionInput<'_>) -> Result<Expansion, String> {
    let project = &model.records().project.id;
    let calls = json!([
        {"id":"first","operation":"set_model_setting","arguments":{
            "target":project,"values":{"up":input.run["first"]}}},
        {"id":"add","operation":"create_primitive_load","arguments":{
            "target":input.target,"position":0,"record":"distributed_load","case":"case",
            "values":{"element":"AB","axes":"local","is_weight":true,"z":input.run["z"]}}},
        {"id":"last","operation":"set_model_setting","arguments":{
            "target":project,"values":{"up":input.run["last"]}}}
    ]);
    Ok(Expansion {
        retain: &["first", "z", "last"],
        calls: serde_json::from_value(calls).unwrap(),
        selection: vec![],
    })
}

fn catalogue() -> Catalogue {
    let turn = json!({"name":"trial_lift","description":"Raise one end of the pipe",
        "effect":{"action":"expand","fields":["z"]},
        "example":{"target":"A","run":{"z":{"value":4,"unit":"m"}}}});
    let load = json!({"name":"trial_weigh","description":"Insert a weight between changes of up",
        "effect":{"action":"expand","fields":["first","z","last"]},
        "example":{"target":"added","run":{"first":"+Y","z":{"value":-5,"unit":"N/m"},"last":"-Z"}}});
    installed_with(&[
        ("trial_lift", turn.to_string(), lift),
        ("trial_weigh", load.to_string(), weigh),
    ])
    .unwrap()
}

fn intent(list: &Catalogue, name: &str) -> String {
    let op = list.operation(name).unwrap();
    json!({"id":name,"operation":op.name,"arguments":op.example}).to_string()
}

#[test]
fn the_later_named_weight_depends_on_the_earlier_named_turn() {
    let list = catalogue();
    for [first, second] in [AUTHORS, [AUTHORS[1], AUTHORS[0]]] {
        let mut h = History::new(Editor::new(&list, opening(), ()).unwrap());
        h.apply(first, "turn", &intent(&list, "trial_lift"))
            .unwrap();
        h.apply(second, "weight", &intent(&list, "trial_weigh"))
            .unwrap();
        let entered = h.model().stored().to_owned();
        assert_eq!(
            h.travel(first, "alone", Travel::UndoStep(1)).unwrap_err(),
            "Step 1 and step 2 depend on each other through weight added on AB. First undo step 2"
        );
        assert_eq!(h.model().stored(), entered);
        h.travel(first, "weight", Travel::UndoStep(2)).unwrap();
        h.travel(first, "turn", Travel::UndoStep(1)).unwrap();
        assert_eq!(h.model().stored(), opening().stored());
        h.travel(first, "turn", Travel::RedoStep(1)).unwrap();
        h.travel(first, "weight", Travel::RedoStep(2)).unwrap();
        assert_eq!(h.model().stored(), entered);
    }
}

#[test]
fn a_note_survives_undo_of_the_named_turn_that_restated_its_weight() {
    let list = catalogue();
    let note = json!({"id":"source","operation":"set_source_note","arguments":{
        "target":"WAB","field":"z","note":"Stated on the drawing"}})
    .to_string();
    for [first, second] in [AUTHORS, [AUTHORS[1], AUTHORS[0]]] {
        let mut alone = Editor::new(&list, opening(), ()).unwrap();
        alone.apply(second, "note", &note).unwrap();
        let mut h = History::new(Editor::new(&list, opening(), ()).unwrap());
        h.apply(first, "turn", &intent(&list, "trial_lift"))
            .unwrap();
        h.apply(second, "note", &note).unwrap();
        assert_ne!(h.model().get("WAB"), alone.model().get("WAB"));
        let noted = h.model().stored().to_owned();
        h.travel(second, "back", Travel::UndoStep(1)).unwrap();
        assert_eq!(h.model().stored(), alone.model().stored());
        h.travel(second, "again", Travel::RedoStep(1)).unwrap();
        assert_eq!(h.model().stored(), noted);
    }
}

#[test]
fn the_receipt_names_affected_loads_once_in_first_seen_order() {
    let list = catalogue();
    let wire = intent(&list, "trial_weigh");
    for actor in AUTHORS {
        let mut editor = Editor::new(&list, opening(), ()).unwrap();
        let preview = editor.check(actor, "weight", &wire).unwrap();
        let receipt = editor.apply(actor, "weight", &wire).unwrap();
        assert_eq!(receipt, preview);
        let [change] = receipt.as_slice() else {
            panic!("one named edit")
        };
        let parts = &change.expansion.as_ref().unwrap().operations;
        assert_eq!(parts[0].change.affected_loads, ["WAB"]);
        assert!(parts[1].change.affected_loads.is_empty());
        assert_eq!(parts[2].change.affected_loads, ["added", "WAB"]);
        assert_eq!(change.affected_loads, ["WAB", "added"]);
    }
}

#[test]
fn an_omitted_load_and_the_one_that_stays_can_differ_on_the_same_field() {
    use crate::editor::Selection;
    let omitted = json!({"z":{"value":-5,"unit":"N/m"}});
    let retained = json!({"z":{"value":-23,"unit":"N/m"}});
    let detail = Selection::Omitted {
        record: "added".into(),
        retained: "WAB".into(),
        omitted_values: serde_json::from_value(omitted).unwrap(),
        retained_values: serde_json::from_value(retained).unwrap(),
    };
    assert_eq!(
        json!(detail),
        json!({"kind":"omitted","record":"added","retained":"WAB",
        "omitted_values":{"z":{"value":-5.0,"unit":"N/m"}},
        "retained_values":{"z":{"value":-23.0,"unit":"N/m"}}})
    );
}

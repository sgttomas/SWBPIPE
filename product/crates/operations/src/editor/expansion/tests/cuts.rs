//! A cut can both transfer pending values and amend a load's membership.
use super::{beam, installed_with, weights, AUTHORS};
use crate::editor::{Catalogue, Editor, Expansion, History, Travel::*};
use open_pipe_stress_canonical_json::model::{Author::*, Model};
use serde_json::json;

fn opening() -> Model {
    let mut heat = beam::row("temperature_load", "heat");
    beam::q(&mut heat, "temperature", 100., "degC");
    beam::list(&mut heat, "elements", &["AB", "BC"]);
    Model::from_records(weights::pair(
        [[0.; 3], [2., 0., 0.], [4., 0., 0.]],
        [Some([0., 1., 0.]); 2],
        vec![heat],
    ))
    .unwrap()
}

fn catalogue() -> Catalogue {
    let cut = json!({"name":"trial_cut","description":"Label the inlet and cut the first pipe",
        "effect":{"action":"expand","fields":["label"]},
        "example":{"target":"AB","run":{"label":"West"}}});
    let confirm = json!({"name":"trial_confirm","description":"Confirm the new tail connection",
        "effect":{"action":"expand","fields":["field"]},
        "example":{"target":"tail","run":{"field":"from_node"}}});
    installed_with(&[
        ("trial_cut",cut.to_string(),|_,_,input|{
            let calls=json!([
                {"id":"label","operation":"rename_node","arguments":{"target":"A","values":{"name":input.run["label"]}}},
                {"id":"cut","operation":"split_pipe_run","arguments":{"target":input.target,
                    "split":{"fraction":0.5,"new_node":"mid","new_pipe":"tail"}}}
            ]);
            Ok(Expansion{retain:&["label"],calls:serde_json::from_value(calls).unwrap(),selection:vec![]})
        }),
        ("trial_confirm",confirm.to_string(),|_,_,input|{
            let calls=json!([{"id":"checked","operation":"confirm_value","arguments":{"target":input.target,"field":input.run["field"]}}]);
            Ok(Expansion{retain:&["field"],calls:serde_json::from_value(calls).unwrap(),selection:vec![]})
        }),
    ]).unwrap()
}

fn example(list: &Catalogue, name: &str) -> String {
    let op = list.operation(name).unwrap();
    json!({"id":name,"operation":op.name,"arguments":op.example}).to_string()
}

#[test]
fn a_confirmed_cut_cannot_be_replaced_by_an_identical_earlier_cut() {
    let list = catalogue();
    let cut = example(&list, "trial_cut");
    let confirm = example(&list, "trial_confirm");
    let mut h = History::new(Editor::new(&list, opening(), ()).unwrap());
    h.apply(Assistant, "first", &cut).unwrap();
    let first = h.model().stored().to_owned();
    h.travel(Person, "undo", Undo).unwrap();
    h.apply(Assistant, "second", &cut).unwrap();
    assert_eq!(first, h.model().stored());
    let signed = h.apply(Person, "inspect", &confirm).unwrap();
    let after = h.model().stored().to_owned();
    let entry = &signed[0].expansion.as_ref().unwrap().operations[0]
        .change
        .entries["from_node"];
    assert_eq!(
        entry.source.confirmation.as_ref().unwrap().change,
        "checked"
    );
    for action in [Undo, Undo, RedoStep(1)] {
        h.travel(Person, "back", action).unwrap();
    }
    let why = h.travel(Assistant, "again", RedoStep(3)).unwrap_err();
    assert!(
        why.contains("Step 3 cannot confirm tail.from_node"),
        "{why}"
    );
    assert_eq!(first, h.model().stored());
    h.travel(Person, "undo", Undo).unwrap();
    h.travel(Person, "second", RedoStep(2)).unwrap();
    assert_eq!(
        h.travel(Assistant, "again", RedoStep(3)).unwrap().changes,
        signed
    );
    assert_eq!(after, h.model().stored());
}

#[test]
fn the_list_edit_inside_the_named_step_is_only_a_split() {
    let list = catalogue();
    let cut = example(&list, "trial_cut");
    let other = json!({"id":"right","operation":"split_pipe_run","arguments":{"target":"BC",
        "split":{"fraction":0.5,"new_node":"other-mid","new_pipe":"other-tail"}}})
    .to_string();
    for [a, b] in [AUTHORS, [AUTHORS[1], AUTHORS[0]]] {
        let mut only = Editor::new(&list, opening(), ()).unwrap();
        let mut h = History::new(only.clone());
        only.apply(b, "right", &other).unwrap();
        h.apply(a, "left", &cut).unwrap();
        h.apply(b, "right", &other).unwrap();
        let both = h.model().stored().to_owned();
        assert_eq!(
            h.model().get("heat").unwrap().list("elements").unwrap(),
            ["AB", "tail", "BC", "other-tail"]
        );
        h.travel(b, "back", UndoStep(1)).unwrap();
        assert_eq!(only.model().stored(), h.model().stored());
        h.travel(a, "again", RedoStep(1)).unwrap();
        assert_eq!(both, h.model().stored());
    }
}

//! Native caller retains the exact file alongside each successful opening.
pub mod support;
use open_pipe_stress_operation_applier::editor::{Editor, History, Travel};
use support::{Author, json, operations};
use swbpipe_app::{OpenedPackFile, PackOpening, WorkingPack, blank};
use swbpipe_rules::pack_file::{Origin, Pack, decode, encode};

fn history() -> History<'static, WorkingPack> {
    History::new(Editor::new(operations(), blank(), WorkingPack::default()).unwrap())
}

fn install(h: &mut History<'_, WorkingPack>, p: Pack) -> OpenedPackFile {
    let prepared = PackOpening::prepare(p).unwrap();
    let quoted = prepared.cost(h, "open").unwrap();
    let file = prepared.install(h, "open").unwrap();
    assert_eq!(h.current_open_cost().unwrap(), quoted);
    assert_eq!(h.last_open_step(), Some(file.step()));
    file
}

#[test]
fn only_the_matching_open_identifies_the_original_bytes() {
    let doc = json!({"grammar_version":"1.1.0","metadata":{"name":"Example"},
        "check_definitions":[],"value_slots":[{"slot_id":"x",
        "quantity_intent":{"dimension":"stress","unit_ref":"MPa"},
        "supplied_value":{"value":100.0,"unit_ref":"MPa"}}]});
    let mut bytes = encode(&doc).unwrap();
    let a = decode("one.json", &bytes).unwrap();
    let Origin::Saved(first) = a.source().origin.clone() else {
        panic!()
    };
    assert!(PackOpening::prepare(Pack::draft(&doc).unwrap()).is_none());
    assert!(PackOpening::prepare(a.edited(&doc).unwrap()).is_none());
    let mut h = history();
    let one = install(&mut h, a);
    let mut other = history();
    let foreign = install(&mut other, decode("other.json", &bytes).unwrap());
    assert_eq!(one.step(), foreign.step());
    assert_eq!(json!(h.other()), json!(other.other()));
    assert_eq!(
        json!(h.other()),
        json!({"content":doc, "text":null, "limits":{}})
    );
    assert_eq!(one.opened_from(&other), None);
    assert_eq!(foreign.opened_from(&h), None);
    assert_eq!(one.opened_from(&h), Some(&first));

    let set = &operations().operation("set_rule_limit").unwrap().name;
    let edit = json!({"id":"tighten","operation":set,"arguments":{"target":"x",
        "values":{"limit":{"value":80.0,"unit":"MPa"}}}});
    h.apply(Author::Assistant, "edit", &edit.to_string())
        .unwrap();
    let draft = json!(h.other());
    assert_eq!(
        draft["content"]["value_slots"][0]["supplied_value"]["value"],
        80.0
    );
    assert_eq!(draft["limits"]["x"]["pending"], true);
    assert_eq!(one.opened_from(&h), Some(&first));

    let mut copied = history();
    let duplicate = copied.open_other("copy", h.other().clone()).unwrap();
    assert_eq!(duplicate, one.step());
    assert_eq!(one.opened_from(&copied), None);

    bytes.push(b'\n');
    let b = decode("one.json", &bytes).unwrap();
    let Origin::Saved(second) = b.source().origin.clone() else {
        panic!()
    };
    assert_ne!(first.sha256, second.sha256);
    let two = install(&mut h, b);
    assert_eq!(two.opened_from(&h), Some(&second));
    assert_eq!(one.opened_from(&h), None);
    assert_eq!(json!(h.other()), json!(other.other()));
    h.travel(Author::Person, "back", Travel::Undo).unwrap();
    assert_eq!(one.opened_from(&h), Some(&first));
    assert_eq!(two.opened_from(&h), None);
    let before = h.current_open_cost().unwrap();
    let refused = PackOpening::prepare(decode("three.json", &bytes).unwrap()).unwrap();
    assert!(refused.cost(&h, " ").is_err());
    assert!(refused.install(&mut h, " ").is_err());
    assert_eq!(h.current_open_cost().unwrap(), before);
    assert_eq!(json!(h.other()), draft);
    assert_eq!(one.opened_from(&h), Some(&first));
    h.travel(Author::Person, "again", Travel::Redo).unwrap();
    assert_eq!(two.opened_from(&h), Some(&second));
    assert_eq!(one.opened_from(&h), None);
    assert_eq!(json!(h.other()), json!(other.other()));
}

//! A file has already been checked by the native caller. Only typed data crosses into history.
use super::{
    catalogue, document, force, json, limit, BTreeMap, Catalogue, Document, Editor, Entry, History,
    RequestScope, Travel, Value, PERSON, TOOL,
};
use open_pipe_stress_canonical_json::model::Confirmation;
use open_pipe_stress_operation_applier::editor::{Documents, OpenDocument};

#[derive(Clone, Debug, PartialEq)]
struct Draft {
    bytes: Vec<u8>,
    value: Option<Entry>,
    charge: usize,
}

fn file(bytes: &[u8]) -> Draft {
    Draft {
        bytes: bytes.into(),
        value: None,
        charge: 4096,
    }
}

impl OpenDocument for Draft {
    fn replacement_key() -> (String, String) {
        ("rule_pack::text".into(), "rule_pack".into())
    }

    fn retained_bytes(&self) -> usize {
        self.charge
    }
}

impl Document for Draft {
    fn history_key(operation: &str, target: &str, field: &str) -> (String, String) {
        if field == "text" {
            return Self::replacement_key();
        }
        (operation.into(), target.into())
    }

    fn history_parent(_: &str, _: &str, field: &str) -> Option<(String, String)> {
        (field != "text").then(Self::replacement_key)
    }

    fn validate(&self) -> Result<(), String> {
        if self.bytes.is_empty() {
            return Err("Missing document".into());
        }
        Ok(())
    }

    fn write(
        &mut self,
        operation: &str,
        _: &str,
        fields: &BTreeMap<String, Entry>,
    ) -> Result<(), String> {
        if let Some(text) = fields.get("text") {
            self.value = Some(text.clone());
        } else if let Some(confirm) = fields.get("confirm") {
            if confirm.source.author != PERSON {
                return Err("Only the person can confirm".into());
            }
            let source = &mut self.value.as_mut().ok_or("No value")?.source;
            source.pending = false;
            source.confirmation = Some(Confirmation {
                by: PERSON,
                change: operation.into(),
            });
        } else {
            self.value = Some(fields["limit"].clone());
        }
        Ok(())
    }
}

fn start(list: &Catalogue) -> History<'_, Draft> {
    History::new(Editor::new(list, document(), file(b"initial")).unwrap())
}

fn snapshot(h: &History<Draft>) -> (String, Draft, Value, usize) {
    (
        h.model().stored().into(),
        h.other().clone(),
        json!(h.steps().collect::<Vec<_>>()),
        h.retained_open_bytes(),
    )
}

#[test]
fn open_is_a_personal_step_even_for_identical_values_and_never_an_operation() {
    let list = catalogue();
    let mut h = start(&list);
    let before = snapshot(&h);
    let arguments = json!({"target":"rule_pack","values":{"text":"new"}});
    let spoof = json!({"id":"file","operation":"open_other","arguments":arguments}).to_string();
    for author in [PERSON, TOOL] {
        assert!(h.check(author, "open", &spoof).is_err());
        assert!(h.apply(author, "open", &spoof).is_err());
    }
    assert_eq!(snapshot(&h), before);
    let model = h.model().state_id();
    let pack = Documents {
        model: false,
        pack: true,
    };
    for (i, bytes) in [b"initial".as_slice(), b"initial", b"initial\n"]
        .into_iter()
        .enumerate()
    {
        let step = h.open_other("open", file(bytes)).unwrap();
        assert_eq!(step, i as u64 + 1);
        assert_eq!(h.last_open_step(), Some(step));
        assert_eq!(
            json!(h.steps().next_back().unwrap()),
            json!({
                "step":step,"opened":true,"applied":true,"author":"person","request":"open","scope":null,"documents":pack,"changes":[]
            })
        );
        assert_eq!(h.affected(Travel::Undo).unwrap(), pack);
        let after = snapshot(&h);
        assert!(h.travel(TOOL, "group", Travel::UndoRequest(step)).is_err());
        assert_eq!(snapshot(&h), after);
        let undo = h.travel(TOOL, "back", Travel::Undo).unwrap();
        assert!(undo.changes.is_empty());
        assert_eq!(undo.documents, pack);
        assert_eq!(h.last_open_step(), (i > 0).then_some(i as u64));
        assert_eq!(h.other(), &before.1);
        assert_eq!(h.model().stored(), before.0);
        assert_eq!(h.affected(Travel::Redo).unwrap(), pack);
        h.travel(PERSON, "again", Travel::Redo).unwrap();
        assert_eq!(snapshot(&h), after);
        assert_eq!(h.other(), &file(bytes));
        assert_eq!(h.model().state_id(), model);
    }
}

#[test]
fn a_checkpoint_replays_opens_without_losing_a_mixed_request_or_confirmation() {
    let list = catalogue();
    let mut h = start(&list);
    let scope = RequestScope {
        session: "session".into(),
        sequence: 7,
    };
    let model = h.model().stored().to_owned();
    h.apply_assistant(scope.clone(), "same", &force(300.).to_string())
        .unwrap();
    for i in 0..36 {
        let draft = file(&[i, 0, 255]);
        let cost = h.open_cost("same", &draft).unwrap();
        assert!(cost.retained_open_bytes >= h.retained_open_bytes() + draft.charge);
        assert!(cost.peak_open_bytes >= cost.retained_open_bytes + 64 * draft.charge);
        h.open_other("same", draft).unwrap();
        assert_eq!(h.retained_open_bytes(), cost.retained_open_bytes);
    }
    let installed = snapshot(&h);
    let slot = list.operation("set_rule_limit").unwrap();
    let edit = |values| {
        json!({"id":"slot","operation":slot.name,"arguments":{"target":"a","values":values}})
            .to_string()
    };
    let set = edit(json!({"limit":{"value":80,"unit":"MPa"}}));
    let confirm = edit(json!({"confirm":true}));
    h.apply_assistant(scope, "same", &set).unwrap();
    let pending = snapshot(&h);
    assert!(pending.1.value.as_ref().unwrap().source.pending);
    assert!(h.apply(TOOL, "same", &confirm).is_err());
    assert_eq!(snapshot(&h), pending);
    h.apply(PERSON, "confirm", &confirm).unwrap();
    let confirmed = snapshot(&h);
    assert!(confirmed
        .1
        .value
        .as_ref()
        .unwrap()
        .source
        .confirmation
        .is_some());
    for action in [
        Travel::UndoRequest(1),
        Travel::UndoStep(37),
        Travel::UndoStep(2),
    ] {
        assert!(h
            .travel(PERSON, "dependent", action)
            .unwrap_err()
            .contains("depends"));
        assert_eq!(snapshot(&h), confirmed);
    }
    h.travel(PERSON, "undo", Travel::Undo).unwrap();
    let unconfirmed = snapshot(&h);
    assert_eq!(unconfirmed.0, pending.0);
    assert_eq!(unconfirmed.1, pending.1);
    assert_eq!(unconfirmed.2[38]["applied"], false);
    let group = h.travel(PERSON, "undo", Travel::UndoRequest(1)).unwrap();
    assert_eq!(group.steps, [1, 38]);
    assert!(group.documents.model && group.documents.pack);
    assert_eq!(h.model().stored(), model);
    assert_eq!(h.other(), &installed.1);
    let mut resumed = h.clone();
    assert_eq!(resumed.peak_open_bytes(), h.peak_open_bytes());
    resumed.travel(PERSON, "again", Travel::Redo).unwrap();
    assert_eq!(snapshot(&resumed), unconfirmed);
    resumed.travel(PERSON, "again", Travel::Redo).unwrap();
    assert_eq!(snapshot(&resumed), confirmed);
    for i in (0..36).rev() {
        assert_eq!(h.other(), &file(&[i, 0, 255]));
        h.travel(PERSON, "undo", Travel::Undo).unwrap();
    }
    assert_eq!(h.other(), &file(b"initial"));
    assert_eq!(h.retained_open_bytes(), installed.3);
    assert_eq!(snapshot(&resumed), confirmed);
}

#[test]
fn refusal_preserves_redo_and_a_replacement_cannot_follow_a_different_writer() {
    let list = catalogue();
    let mut h = start(&list);
    let arguments = json!({"target":"rule_pack","values":{"text":"{}"}});
    let writer = list.operation("write_rule_pack").unwrap();
    let write = json!({"id":"write","operation":writer.name,"arguments":arguments}).to_string();
    h.apply(TOOL, "new", &write).unwrap();
    h.open_other("file", file(b"opened")).unwrap();
    let before = snapshot(&h);
    assert!(h.travel(PERSON, "back", Travel::UndoRequest(1)).is_err());
    assert_eq!(snapshot(&h), before);
    h.travel(PERSON, "back", Travel::Undo).unwrap();
    let pending = snapshot(&h);
    assert!(pending.1.value.as_ref().unwrap().source.pending);
    for charge in [usize::MAX, usize::MAX / 32] {
        let mut large = file(b"large");
        large.charge = charge;
        assert!(h.open_cost("file", &large).is_err());
        assert!(h.open_other("file", large).is_err());
    }
    assert!(h.open_other("file", file(b"")).is_err());
    assert!(h.open_other(" ", file(b"new")).is_err());
    assert_eq!(snapshot(&h), pending);
    h.travel(PERSON, "again", Travel::Redo).unwrap();
    assert_eq!(snapshot(&h), before);
    h.travel(PERSON, "back", Travel::Undo).unwrap();
    h.travel(PERSON, "back", Travel::Undo).unwrap();
    h.apply(PERSON, "unrelated", &limit("a", 9.).to_string())
        .unwrap();
    let now = snapshot(&h);
    assert!(h.travel(PERSON, "stale", Travel::RedoStep(2)).is_err());
    assert_eq!(snapshot(&h), now);
}

#[test]
fn opening_starts_a_new_chain_for_the_same_slot_and_keeps_undone_snapshots_priced() {
    let list = catalogue();
    let mut h = start(&list);
    let old = limit("a", 70.).to_string();
    h.apply(TOOL, "old", &old).unwrap();
    let mut opened = file(b"initial");
    opened.charge = 1 << 20;
    let cost = h.open_cost("file", &opened).unwrap();
    h.open_other("file", opened).unwrap();
    h.apply(PERSON, "new", &limit("a", 90.).to_string())
        .unwrap();
    let new = snapshot(&h);
    h.travel(PERSON, "old", Travel::UndoRequest(1)).unwrap();
    assert_eq!(h.other(), &new.1);
    h.travel(PERSON, "old", Travel::Redo).unwrap();
    assert_eq!(snapshot(&h), new);
    h.travel(PERSON, "new", Travel::Undo).unwrap();
    h.travel(PERSON, "file", Travel::Undo).unwrap();
    assert!(h.other().value.as_ref().unwrap().source.pending);
    assert_eq!(h.peak_open_bytes(), cost.peak_open_bytes);
    let small = file(b"another");
    let additional = h.open_cost("next", &small).unwrap();
    assert!(additional.peak_open_bytes >= cost.peak_open_bytes + small.charge);
    h.open_other("next", small).unwrap();
    let replaced = snapshot(&h);
    for step in [2, 3] {
        assert!(h.travel(PERSON, "stale", Travel::RedoStep(step)).is_err());
        assert_eq!(snapshot(&h), replaced);
    }
}

#[test]
fn opening_prices_each_request_allocation_even_when_the_pack_is_tiny() {
    let list = catalogue();
    let mut h = start(&list);
    let mut small = file(b"A");
    small.charge = 2480;
    let price = |n| h.open_cost(&"r".repeat(n), &small).unwrap();
    assert_eq!(price(1), price(16));
    for boundary in [16, 32, 256, 262_144] {
        let at = price(boundary);
        let over = price(boundary + 1);
        assert_eq!(over.retained_open_bytes - at.retained_open_bytes, boundary);
        assert_eq!(over.peak_open_bytes - at.peak_open_bytes, boundary);
    }
    let request = "r".repeat(262_145);
    h.open_other(&request, small).unwrap();
    assert!(h.retained_open_bytes() >= 524_288 + 2480);
    assert!(h.peak_open_bytes() >= 527_888);
}

#[test]
fn a_root_that_cannot_be_priced_never_reports_an_empty_reservation() {
    let list = catalogue();
    let mut root = file(b"carried");
    root.charge = usize::MAX;
    assert!(History::opening_cost(&root).is_err());
    let mut h = History::new(Editor::new(&list, document(), root).unwrap());
    assert!(h.current_open_cost().is_err());
    assert_eq!(h.retained_open_bytes(), usize::MAX);
    assert_eq!(h.peak_open_bytes(), usize::MAX);
    assert!(h.open_other("tiny", file(b"a")).is_err());
    assert_eq!(h.steps().count(), 0);
}

#[test]
fn an_open_only_branch_still_refuses_to_skip_the_replaced_document() {
    let list = catalogue();
    let mut h = start(&list);
    h.open_other("first", file(b"a")).unwrap();
    h.open_other("second", file(b"b")).unwrap();
    let before = snapshot(&h);
    assert!(h.travel(PERSON, "skip", Travel::UndoStep(1)).is_err());
    assert_eq!(snapshot(&h), before);
    h.travel(PERSON, "last", Travel::Undo).unwrap();
    h.open_other("third", file(b"c")).unwrap();
    let branch = snapshot(&h);
    assert!(h.travel(PERSON, "stale", Travel::Redo).is_err());
    assert_eq!(snapshot(&h), branch);
    h.travel(PERSON, "back", Travel::Undo).unwrap();
    h.travel(PERSON, "second", Travel::RedoStep(2)).unwrap();
    assert_eq!(h.other(), &before.1);
}

#[test]
fn a_catalogue_without_the_writer_still_binds_a_slot_to_the_open() {
    let list = Catalogue::from_resources([(
        "slot.json".into(),
        include_str!("../../declarations/set_rule_limit.json").into(),
    )])
    .unwrap();
    assert!(list.operation("write_rule_pack").is_err());
    let slot = list.operation("set_rule_limit").unwrap();
    let mut h = start(&list);
    let opened = h.open_other("open", file(b"first")).unwrap();
    let call = json!({"id":"slot","operation":slot.name,
        "arguments":{"target":"a","values":{"limit":{"value":80,"unit":"MPa"}}}});
    h.apply(TOOL, "edit", &call.to_string()).unwrap();
    let edited = snapshot(&h);
    assert!(h.travel(PERSON, "back", Travel::UndoStep(opened)).is_err());
    assert_eq!(snapshot(&h), edited);
    h.travel(PERSON, "remove edit", Travel::Undo).unwrap();
    h.travel(PERSON, "remove open", Travel::Undo).unwrap();
    assert_eq!(h.other(), &file(b"initial"));
    h.travel(TOOL, "restore open", Travel::Redo).unwrap();
    assert_eq!(h.other(), &file(b"first"));
    let replay = h.travel(PERSON, "restore edit", Travel::Redo).unwrap();
    assert_eq!(replay.changes[0].author, TOOL);
    assert_eq!(replay.changes[0].operation, slot.name);
    assert_eq!(snapshot(&h), edited);
}

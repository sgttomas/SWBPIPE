use super::*;
use crate::{Capabilities, blank};
use open_pipe_stress_operation_applier::editor::{
    Action, Arguments, Editor, History, RequestScope, Travel,
};
use swbpipe_model_records::model::{Field, Model, Origin, Quantity};
use swbpipe_rules::pack_file::{decode, encode};
use swbpipe_solve_process::counting::measure;

fn document() -> Value {
    json!({"grammar_version":"1.1.0","metadata":{"name":"A"},"check_definitions":[],
        "value_slots":[{"slot_id":"x","quantity_intent":{"dimension":"stress","unit_ref":"MPa"},
            "supplied_value":{"value":100.0,"unit_ref":"MPa"}}]})
}

fn opened() -> WorkingPack {
    let p = decode("one.json", &encode(&document()).unwrap()).unwrap();
    let prepared = PackOpening::prepare(p).unwrap();
    let list = Capabilities::installed().unwrap();
    let mut history =
        History::new(Editor::new(&list.operations, blank(), WorkingPack::default()).unwrap());
    prepared.install(&mut history, "open").unwrap();
    history.other().clone()
}

fn model() -> Model {
    let mut d = blank().records().clone();
    let mut node = d.project.clone();
    node.kind = "node".into();
    node.id = "node".into();
    node.fields = BTreeMap::from([(
        "number".into(),
        Field {
            entered: None,
            offered: Some(Datum::Text("23".into())),
        },
    )]);
    d.records.push(node);
    Model::from_records(d).unwrap()
}

#[test]
fn a_cold_replacement_key_allocates_only_its_two_strings() {
    crate::allocation_trial::run(
        "working_pack::tests::a_cold_replacement_key_allocates_only_its_two_strings",
        || {
            let (key, used) = measure(WorkingPack::replacement_key);
            assert_eq!((key.0.capacity(), key.1.capacity()), (15, 9));
            assert_eq!(used.allocations, 2);
            assert_eq!((used.peak_requested, used.live_requested), (24, 24));
            assert_eq!((used.peak_priced, used.live_priced), (32, 32));
        },
    );
}

#[test]
fn the_open_is_the_parent_of_limits_and_confirmation() {
    let list = Capabilities::installed().unwrap();
    let mut h =
        History::new(Editor::new(&list.operations, model(), WorkingPack::default()).unwrap());
    let write = json!({"id":"try","operation":"write_rule_pack",
        "arguments":{"target":"rule_pack","values":{"text":document().to_string()}}});
    let name = write["operation"].as_str().unwrap();
    let writer = list.operations.operation(name).ok();
    assert_eq!(EDITS.text.as_deref(), writer.map(|op| op.name.as_str()));
    for layer in [crate::Layer::Window, crate::Layer::Assistant] {
        assert_eq!(
            list.descriptions(layer).contains_key(name),
            writer.is_some()
        );
    }
    println!("whole-pack writer installed: {}", writer.is_some());
    if let Some(op) = writer {
        assert_eq!(op.name, name);
        let Action::Other { fields } = &op.effect else {
            panic!("Expected a document edit");
        };
        for field in ["text", "confirm"] {
            assert!(fields.iter().any(|key| key == field));
        }
        assert!(matches!(&op.example, Arguments::Enter { target, .. } if target == "rule_pack"));
    }
    for author in [Author::Person, Author::Assistant] {
        let mut trial = h.clone();
        let result = trial.apply(author, "try", &write.to_string());
        assert_eq!(result.is_ok(), writer.is_some());
        assert_eq!(trial.steps().count(), usize::from(writer.is_some()));
        if let Ok(changes) = result {
            assert_eq!(changes[0].operation, name);
            assert_eq!(trial.steps().next().unwrap().changes[0].operation, name);
        } else {
            assert_eq!(json!(trial.other()), json!(h.other()));
        }
    }
    let slot = &list.operations.operation("set_rule_limit").unwrap().name;
    assert_eq!(EDITS.limit.as_ref(), Some(slot));
    let key = WorkingPack::replacement_key();
    let again = WorkingPack::replacement_key();
    assert_ne!(key.0, name);
    assert!(list.operations.operation(&key.0).is_err());
    assert_eq!(key.1, "rule_pack");
    assert_eq!(
        (key.0.capacity(), key.1.capacity()),
        (again.0.capacity(), again.1.capacity())
    );
    assert_eq!(key, again);
    assert_eq!(key, WorkingPack::history_key(name, "rule_pack", "text"));
    assert_eq!(
        WorkingPack::history_parent(slot, "x", "limit"),
        Some(key.clone())
    );
    assert_eq!(
        WorkingPack::history_parent(slot, "x", "confirm"),
        Some(key.clone())
    );
    assert_eq!(
        WorkingPack::history_parent(name, "rule_pack", "confirm"),
        Some(key)
    );
    let s = RequestScope {
        session: "case".into(),
        sequence: 1,
    };
    let offer = list.operations.operation("use_offered_value").unwrap();
    let offered =
        json!({"id":"use","operation":offer.name,"arguments":{"target":"node","field":"number"}});
    let limit = |values: Value| {
        json!({"id":"edit","operation":slot,"arguments":{"target":"x","values":values}}).to_string()
    };
    let change = limit(json!({"limit":{"value":80.,"unit":"MPa"}}));
    let confirm = limit(json!({"confirm":true}));
    let before = h.model().state_id();
    h.apply_assistant(s.clone(), "mixed", &offered.to_string())
        .unwrap();
    let pack = decode("one.json", &encode(&document()).unwrap()).unwrap();
    let prepared = PackOpening::prepare(pack).unwrap();
    let quote = prepared.cost(&h, "open").unwrap();
    let binding = prepared.install(&mut h, "open").unwrap();
    let open = binding.step();
    let original = binding.opened_from(&h).unwrap();
    assert_eq!(h.current_open_cost().unwrap(), quote);
    let initial = json!(h.other());
    h.apply_assistant(s, "mixed", &change).unwrap();
    let edited = json!(h.other());
    assert_eq!(edited["limits"]["x"]["pending"], true);
    let origin = h.model().get("node").unwrap().fields["number"]
        .entered
        .as_ref()
        .unwrap()
        .source
        .origin
        .clone();
    assert_eq!(
        origin,
        Origin::Proposed {
            proposal: format!("{before}:node.number")
        }
    );
    assert!(
        h.travel(Author::Person, "old", Travel::UndoStep(open))
            .is_err()
    );
    h.apply(Author::Person, "check", &confirm).unwrap();
    let confirmed = json!(h.other());
    assert_eq!(confirmed["limits"]["x"]["confirmation"]["by"], "person");
    assert!(
        h.travel(Author::Person, "group", Travel::UndoRequest(1))
            .is_err()
    );
    assert_eq!(json!(h.other()), confirmed);
    h.travel(Author::Person, "confirm", Travel::Undo).unwrap();
    let group = h
        .travel(Author::Person, "group", Travel::UndoRequest(1))
        .unwrap();
    assert_eq!(group.steps, [1, 3]);
    assert_eq!(h.model().state_id(), before);
    assert_eq!(json!(h.other()), initial);
    let mut checkpoint = h.clone();
    checkpoint
        .travel(Author::Person, "restore", Travel::Redo)
        .unwrap();
    assert_eq!(json!(checkpoint.other()), edited);
    assert_eq!(
        checkpoint.model().get("node").unwrap().fields["number"]
            .entered
            .as_ref()
            .unwrap()
            .source
            .origin,
        origin
    );
    checkpoint
        .travel(Author::Person, "restore", Travel::Redo)
        .unwrap();
    assert_eq!(json!(checkpoint.other()), confirmed);
    assert_eq!(binding.opened_from(&checkpoint), Some(original));
    let carried = checkpoint.other();
    let expected = History::opening_cost(carried).unwrap();
    let rebound = History::new(Editor::new(&list.operations, blank(), carried.clone()).unwrap());
    assert_eq!(rebound.current_open_cost().unwrap(), expected);
    assert_eq!(rebound.last_open_step(), None);
    assert_eq!(binding.opened_from(&rebound), None);
    assert_eq!(json!(rebound.other()), confirmed);
    assert_eq!(json!(h.other()), initial);
}

#[test]
fn confirming_the_pack_and_confirming_a_slot_have_independent_histories() {
    let list = Capabilities::installed().unwrap();
    let (Some(writer), Some(limit)) = (&EDITS.text, &EDITS.limit) else {
        return;
    };
    let text = WorkingPack::replacement_key();
    let confirmation = WorkingPack::history_key(writer, TARGET, "confirm");
    assert_ne!(text, confirmation);
    let slots = ["rule_pack", "confirm"].map(|id| {
        let key = WorkingPack::history_key(limit, id, "limit");
        assert_eq!(WorkingPack::history_key(limit, id, "confirm"), key);
        assert_ne!(key, text);
        assert_ne!(key, confirmation);
        key
    });
    assert_ne!(slots[0], slots[1]);

    let mut h =
        History::new(Editor::new(&list.operations, model(), WorkingPack::default()).unwrap());
    let open = h.open_other("open", opened()).unwrap();
    let pack = json!({"value_slots":[{"slot_id":"rule_pack"},{"slot_id":"confirm"}]});
    let write = json!({"id":"write","operation":writer,
        "arguments":{"target":TARGET,"values":{"text":pack.to_string()}}});
    h.apply(Author::Assistant, "replace", &write.to_string())
        .unwrap();
    assert!(
        h.travel(Author::Person, "skip", Travel::UndoStep(open))
            .is_err()
    );
    let confirm = |op: &str, target: &str| {
        json!({"id":"check","operation":op,"arguments":{"target":target,"values":{"confirm":true}}})
            .to_string()
    };
    h.apply(Author::Person, "pack", &confirm(writer, TARGET))
        .unwrap();
    let batch = ["rule_pack", "confirm"].map(|id| {
        json!({"id":id,"operation":limit,
            "arguments":{"target":id,"values":{"limit":{"value":80.,"unit":"MPa"}}}})
    });
    h.apply(Author::Assistant, "limits", &json!(batch).to_string())
        .unwrap();
    h.apply(Author::Person, "slot", &confirm(limit, "confirm"))
        .unwrap();
    let both = json!(h.other());
    assert_eq!(both["text"]["confirmation"]["change"], writer.as_str());
    assert_eq!(
        both["limits"]["confirm"]["confirmation"]["change"],
        limit.as_str()
    );
    assert!(
        h.travel(Author::Person, "skip", Travel::UndoStep(4))
            .is_err()
    );
    assert_eq!(json!(h.other()), both);
    h.travel(Author::Person, "unconfirm pack", Travel::UndoStep(3))
        .unwrap();
    let after = json!(h.other());
    assert_eq!(after["text"]["pending"], true);
    assert_eq!(after["limits"], both["limits"]);
    assert_eq!(after["content"], both["content"]);
    h.travel(Author::Assistant, "restore", Travel::Redo)
        .unwrap();
    assert_eq!(json!(h.other()), both);
}

#[test]
fn detached_root_includes_all_marks_and_spare_capacity() {
    crate::allocation_trial::run(
        "working_pack::tests::detached_root_includes_all_marks_and_spare_capacity",
        || {
            #[track_caller]
            fn check(p: &WorkingPack, exact: bool) {
                let (cost, pricing) = measure(|| History::opening_cost(p).unwrap());
                assert_eq!(pricing.allocations, 0);
                let (detached, used) = measure(|| {
                    let mut copy = p.clone();
                    if let Some(marks) = copy.limits.as_mut() {
                        Arc::make_mut(marks);
                    }
                    if let Some(tree) = copy.content.as_mut() {
                        Arc::make_mut(tree);
                    }
                    Arc::new(copy)
                });
                assert_eq!(json!(*detached), json!(p));
                assert!(
                    used.live_priced > 0 && used.live_priced as usize <= cost.retained_open_bytes,
                    "{cost:?} {used:?}"
                );
                if exact {
                    assert_eq!(cost.retained_open_bytes, used.live_priced as usize);
                }
                assert_eq!(cost, History::opening_cost(p).unwrap());
                println!(
                    "slots={} heap={} detached={} actual={} peak={}",
                    p.limits.as_deref().map_or(0, BTreeMap::len),
                    p.retained_bytes(),
                    cost.retained_open_bytes,
                    used.live_priced,
                    used.peak_priced
                );
            }
            let mut p = WorkingPack::default();
            assert_eq!(p.retained_bytes(), 0);
            check(&p, true);
            // Why: Moving the file frees source metadata before allocating the shared value.
            let bytes = encode(&document()).unwrap();
            let control = decode("one.json", &bytes).unwrap();
            let (_, moved_only) = measure(|| control.into_saved().unwrap());
            assert_eq!(moved_only.allocations, 0);
            let file = decode("one.json", &bytes).unwrap();
            let (prepared, used) = measure(|| PackOpening::prepare(file).unwrap());
            assert_eq!(used.allocations, 1);
            let gross = used.live_priced - moved_only.live_priced;
            assert!(gross > 0);
            assert_eq!(gross as usize, PackOpening::preparation_bytes());
            drop(prepared);
            // Why: Cloning compacts the reader's spare array capacity, so measure both allocations.
            let original = Arc::new(opened());
            let moved = History::opening_cost(original.as_ref()).unwrap();
            check(&original, false);
            p = (*original).clone();
            Arc::make_mut(p.content.as_mut().unwrap());
            assert_eq!(json!(p), json!(*original));
            assert!(p.retained_bytes() < original.retained_bytes());
            let (_, freed) = measure(|| drop(original));
            assert_eq!(freed.allocations, 0);
            assert_eq!(moved.retained_open_bytes as i64, -freed.live_priced);
            check(&p, true);
            let mut a = Attribution {
                origin: Origin::Proposed {
                    proposal: "P".repeat(65537),
                },
                pending: true,
                author: Author::Assistant,
                confirmation: None,
                note: None,
            };
            let before = p.retained_bytes();
            let entry = Entry {
                value: Datum::Quantity(Quantity {
                    value: 80.,
                    unit: "MPa".into(),
                }),
                source: a.clone(),
            };
            let list = Capabilities::installed().unwrap();
            p.write(
                &list.operations.operation("set_rule_limit").unwrap().name,
                "x",
                &BTreeMap::from([("limit".into(), entry)]),
            )
            .unwrap();
            assert!(p.retained_bytes() >= before + 131072);
            check(&p, true);
            let (reserved, used) = measure(|| String::with_capacity(131073));
            assert_eq!(used.live_priced, 262144);
            let mut reserved = reserved;
            reserved.push('x');
            a.note = Some(reserved);
            a.confirmation = Some(Confirmation {
                by: Author::Person,
                change: "T".repeat(4097),
            });
            a.pending = false;
            let was = p.retained_bytes();
            p.text = Some(a);
            assert_eq!(p.retained_bytes() - was, 131072 + 262144 + 8192);
            let old = p.retained_bytes();
            let (items, used) = measure(|| Vec::<Value>::with_capacity(1025));
            assert_eq!(used.live_priced, 65536);
            Arc::make_mut(p.content.as_mut().unwrap())["extra"] = Value::Array(items);
            assert_eq!(p.retained_bytes() - old, 65536 + 16);
            check(&p, false);
            let mixed = [
                Origin::Carried {
                    record: "r".repeat(17),
                    field: "n".repeat(33),
                },
                Origin::Imported {
                    file: "f".repeat(513),
                    record: "a".repeat(257),
                },
                Origin::Library {
                    record: "m".repeat(65),
                    file: "f".repeat(513),
                    version: "v".repeat(2049),
                    content_sha256: "0".repeat(64),
                },
                Origin::EnteredByAssistant {},
            ];
            let bare = |origin| Attribution {
                origin,
                author: Author::Person,
                pending: false,
                note: None,
                confirmation: None,
            };
            // Why: An unrelated reservation must never cover an omitted origin or tree node.
            for origin in mixed.iter().cloned().chain([
                Origin::Entered {},
                Origin::Proposed {
                    proposal: "p".repeat(129),
                },
            ]) {
                let mark = bare(origin);
                let text = WorkingPack {
                    text: Some(mark.clone()),
                    ..Default::default()
                };
                check(&text, true);
                let slot = WorkingPack {
                    limits: Some(Arc::new(BTreeMap::from([("x".into(), mark)]))),
                    ..Default::default()
                };
                check(&slot, true);
            }
            for n in [11, 12, 128] {
                let keys = (0..n).map(|i| i.to_string());
                let object = keys.clone().map(|key| (key, Value::Null)).collect();
                let content = WorkingPack {
                    content: Some(Arc::new(Value::Object(object))),
                    ..Default::default()
                };
                check(&content, false);
                let marks = keys.map(|key| (key, bare(Origin::Entered {}))).collect();
                let limits = WorkingPack {
                    limits: Some(Arc::new(marks)),
                    ..Default::default()
                };
                check(&limits, false);
            }
            for i in 0..128 {
                let mut mark = p.text.clone().unwrap();
                mark.origin = mixed[i % mixed.len()].clone();
                Arc::make_mut(p.limits.as_mut().unwrap()).insert(format!("slot {i}"), mark);
                if [0, 4, 9, 10, 11, 31, 127].contains(&i) {
                    check(&p, false);
                }
            }
        },
    );
}

#[test]
fn typed_open_only_replays_the_named_document_in_both_directions() {
    let (empty, used) = measure(WorkingPack::default);
    assert_eq!(used.allocations, 0);
    assert_eq!(empty.retained_bytes(), 0);
    assert_eq!(json!(empty)["limits"], json!({}));
    let list = Capabilities::installed().unwrap();
    let mut h = History::new(Editor::new(&list.operations, model(), empty).unwrap());
    let model = h.model().state_id();
    let first = opened();
    let mut second = first.clone();
    Arc::make_mut(second.content.as_mut().unwrap())["metadata"]["name"] = json!("B");
    let documents = [json!(h.other()), json!(first), json!(second)];
    for (request, document) in [("open-A", first), ("open-B", second)] {
        let expected = h.open_cost(request, &document).unwrap();
        h.open_other(request, document).unwrap();
        assert_eq!(h.current_open_cost().unwrap(), expected);
    }
    let retained = h.current_open_cost().unwrap();
    for (action, target) in [
        (Travel::Undo, 1),
        (Travel::Undo, 0),
        (Travel::Redo, 1),
        (Travel::Redo, 2),
    ] {
        let plan = h.travel_inputs(action).unwrap();
        assert!(plan.selected().next().unwrap().is_empty());
        let mut result = plan.seed;
        for (document, mut edits) in plan.replayed() {
            assert!(edits.next().is_none());
            result = document.unwrap();
        }
        assert_eq!(json!(result), documents[target]);
        let movement = h.travel(Author::Assistant, "move", action).unwrap();
        assert_eq!(movement.author, Author::Assistant);
        assert_eq!(movement.request, "move");
        assert!(movement.changes.is_empty());
        assert!(movement.documents.pack && !movement.documents.model);
        assert_eq!(json!(h.other()), documents[target]);
        assert_eq!(h.model().state_id(), model);
        assert_eq!(h.current_open_cost().unwrap(), retained);
        for step in h.steps() {
            assert!(step.opened && step.scope.is_none());
            assert_eq!(step.author, Author::Person);
            assert_eq!(
                step.request,
                if step.step == 1 { "open-A" } else { "open-B" }
            );
            assert!(step.changes.is_empty());
        }
    }
}

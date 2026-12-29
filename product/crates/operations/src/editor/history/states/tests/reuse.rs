//! A move in the second document can use the model already held by the editor.
use super::*;

#[test]
fn pack_only_moves_keep_the_written_model_allocation() {
    let list = catalogue();
    for extra in [0, 128] {
        let mut data = beam::loaded(1000.);
        let tip = beam::get(&mut data, "tip").clone();
        for i in 0..extra {
            let mut row = tip.clone();
            row.id = format!("unused{i}");
            data.records.push(row);
        }
        let model = Model::from_records(data).unwrap();
        let editor = Editor::new(&list, model, Limits(BTreeMap::new())).unwrap();
        let mut history = History::new(editor);
        act(&mut history, &near(5));
        act(&mut history, &limit("a", 1));
        let text = history.model().stored().as_ptr();
        let rows = history.model().records().records.as_ptr();
        for action in [Travel::Undo, Travel::Redo] {
            go(&mut history, action);
            assert!(history.model().is_written());
            assert_eq!(history.model().stored().as_ptr(), text);
            assert_eq!(history.model().records().records.as_ptr(), rows);
            assert_eq!(history.other().0.contains_key("a"), action == Travel::Redo);
        }
    }
}

#[test]
fn reuse_requires_the_full_ordered_draft_and_both_zero_signs() {
    let list = catalogue();
    let mut history = begin(&list);
    act(&mut history, &near(5));
    let state = history.states.before(1).unwrap().1;
    let original = history.model().records();
    assert!(state.matches(original));
    let differs = |change: fn(&mut Draft)| {
        let mut data = original.clone();
        change(&mut data);
        assert!(!state.matches(&data));
    };
    differs(|data| data.schema_version.push('1'));
    differs(|data| data.project.source.note = None);
    differs(|data| data.records.swap(0, 1));
    differs(|data| {
        data.records.pop();
    });
    differs(|data| {
        let row = beam::get(data, "tip");
        let x = row.fields.get_mut("x").unwrap();
        x.entered.as_mut().unwrap().source.pending = true;
    });
    differs(|data| {
        beam::get(data, "tip").kept.push(KeptAttribute {
            id: "original".into(),
            kind: AttributeKind::FreeText,
            file: "input".into(),
            source_record: "1".into(),
            key: "unit".into(),
            bytes: vec![0, 255],
        });
    });
    let mut data = original.clone();
    beam::q(beam::get(&mut data, "tip"), "z", -0., "m");
    assert_eq!(&data, original);
    assert!(!state.matches(&data));

    let mut row = history.model().get("tip").unwrap().clone();
    let field = row.fields.get_mut("z").unwrap();
    field.offered = Some(field.entered.as_ref().unwrap().value.clone());
    let mut changed = row.clone();
    let field = changed.fields.get_mut("z").unwrap();
    let Some(Datum::Quantity(q)) = &mut field.offered else {
        panic!()
    };
    q.value = -0.;
    assert_eq!(row, changed);
    assert!(!same(&row, &changed));
}

#[test]
fn the_cache_releases_the_model_and_a_partial_request_replays_the_intervening_edit() {
    let list = catalogue();
    let mut h = begin(&list);
    act(&mut h, &near(5));
    let predecessor = Arc::downgrade(&h.current.model);
    let ask = |h: &mut History<'_, Limits>, step: Value| {
        let scope = RequestScope {
            session: "draft".into(),
            sequence: 1,
        };
        h.apply_assistant(scope, "R", &step.to_string()).unwrap();
    };
    ask(&mut h, limit("a", 1));
    act(&mut h, &place("y", 2.));
    assert!(predecessor.upgrade().is_none());
    ask(&mut h, limit("b", 2));
    ask(&mut h, near(8));
    let full = h.clone();
    go(&mut h, Travel::UndoStep(5));
    let model = h.model().stored().to_owned();
    let movement = h
        .travel(Author::Person, "back", Travel::UndoRequest(5))
        .unwrap();
    assert_eq!(movement.steps, [2, 4]);
    assert!(!movement.documents.model && movement.documents.pack);
    assert_eq!(h.model().stored(), model);
    assert!(h.other().0.is_empty());
    assert!(stale(&h).is_empty());
    go(&mut h, Travel::RedoStep(2));
    let rest = h.travel(Author::Person, "again", Travel::Redo).unwrap();
    assert_eq!(rest.steps, [4]);
    go(&mut h, Travel::Redo);
    assert_eq!(h.model().stored(), full.model().stored());
    assert_eq!(h.other(), full.other());
    assert!(stale(&h).is_empty());
}

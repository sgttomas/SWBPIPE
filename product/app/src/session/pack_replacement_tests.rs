//! A different model in the same session cannot take the surviving pack's history with it.
use super::*;

fn properties_file() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/cantilever-properties.json")
}

fn replace_model(s: &Desk<'_>) {
    s.window_with_dialog("open_model", &wire(s, &json!({})), &|_| {
        Ok(Some(properties_file()))
    })
    .unwrap();
}

fn travel(s: &Desk<'_>, action: &str, number: &Value) -> Value {
    s.window(action, &wire(s, &json!({"step":number}))).unwrap()
}

#[test]
fn an_edited_limit_is_still_undoable_after_replacing_the_model() {
    let list = Capabilities::installed().unwrap();
    let s = open(&list, WorkingPack::default());
    s.window(write_pack(&list), &wire(&s, &whole(2))).unwrap();
    let original = state(&s);
    let changed = s
        .window(set_limit(&list), &wire(&s, &limit("tight", 80.)))
        .unwrap();
    let before = state(&s);
    replace_model(&s);
    let after = state(&s);
    assert_eq!(before[3], after[3]);
    assert_eq!(before[1], after[1]);
    assert_eq!(after[4], json!([before[4][1], before[4][2]]));
    assert_ne!(before[2], after[2]);
    assert!(s.unsaved().contains_key(&Work::Pack));
    let movement = travel(&s, "undo_change", &changed["step"]);
    assert_eq!(
        movement["movement"]["documents"],
        json!({"model":false,"pack":true})
    );
    assert_eq!(state(&s)[3], original[3]);
    assert_eq!(state(&s)[2], after[2]);
    travel(&s, "redo_change", &changed["step"]);
    assert_eq!(state(&s)[3], before[3]);
}

#[test]
fn mixed_changes_stay_one_step_and_replacement_charges_before_committing() {
    let list = Capabilities::installed().unwrap();
    let s = open(&list, WorkingPack::default());
    let pool = s.0.jobs.pool();
    let actor = s.begin("draft", "R").unwrap();
    let mixed = json!({"changes":[step("pack",write_pack(&list),whole(128)),load(load_edit(&list)),step("slot",set_limit(&list),limit("tight",81.))]});
    let change = actor.call("apply_changes", &wire(&s, &mixed)).unwrap();
    let before = state(&s);
    let prior = s.checkpoint();
    let price = s.state().document.records().unwrap().replacement_bytes().unwrap();
    let raw = wire(&s, &json!({}));
    let outer = admit_raw(&s.0.jobs, raw.as_bytes()).unwrap().bytes();
    let full = outer + price;
    let events = s.subscribe();
    let invoke = || s.window_with_dialog("open_model", &raw, &|_| Ok(Some(properties_file())));
    pool.configure(POOL, full - 1, false).unwrap();
    let reason = invoke().unwrap_err();
    assert!(reason.contains("Memory unavailable"), "{reason}");
    assert_eq!(state(&s), before);
    assert!(actor.is_active());
    assert!(events.try_recv().is_err());
    assert_eq!(pool.reserved_total(), 0);
    pool.configure(POOL, full, false).unwrap();
    invoke().unwrap();
    assert!(!actor.is_active());
    assert!(actor.call("read_pack", &raw).is_err());
    assert_eq!(pool.reserved_total(), 0);
    pool.configure(POOL, POOL, false).unwrap();
    let after = state(&s);
    let mixed = &before[4][1];
    let mut kept = mixed.clone();
    kept["changes"].as_array_mut().unwrap().remove(1);
    kept["documents"]["model"] = json!(false);
    assert_eq!(after[4], json!([kept]));
    assert_eq!(after[3], before[3]);
    let add = s
        .window("apply_changes", &wire(&s, &examples::construction()["arguments"]))
        .unwrap();
    assert_eq!(add["step"], 3);
    let updated = state(&s);
    let stale = json!({"step":1});
    assert!(
        s.window("undo_change", &wire(&s, &stale))
            .unwrap_err()
            .contains("Unknown history step")
    );
    assert_eq!(state(&s), updated);
    let undone = travel(&s, "undo_request", &change["step"]);
    assert_eq!(undone["movement"]["steps"], json!([change["step"]]));
    assert_eq!(undone["movement"]["changes"].as_array().unwrap().len(), 2);
    assert!(state(&s)[3]["content"].is_null());
    assert_eq!(state(&s)[2], updated[2]);
    travel(&s, "redo_change", &change["step"]);
    assert_eq!(state(&s)[3], before[3]);
    assert_eq!(state(&s)[2], updated[2]);
    let previous = Session::resume(
        prior,
        SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).unwrap(),
        Bindings::new(),
    )
    .unwrap();
    assert_eq!(state(&previous), before);
}

#[test]
fn typed_open_and_group_redo_keep_their_scope_across_two_replacements() {
    let list = Capabilities::installed().unwrap();
    let s = open(&list, WorkingPack::default());
    let (_held, origin) = install_open(&s);
    let opening = state(&s);
    let file = origin
        .opened_from(s.state().document.records().unwrap())
        .unwrap()
        .clone();
    let set = set_limit(&list);
    let actor = s.begin("draft", "R").unwrap();
    let first = actor.call(set, &wire(&s, &limit("tight", 80.))).unwrap();
    let model = actor
        .call(load_edit(&list), &wire(&s, &load(load_edit(&list))["arguments"]))
        .unwrap();
    s.window(set, &wire(&s, &limit("generous", 125.))).unwrap();
    let next = actor.call(set, &wire(&s, &limit("tight", 72.))).unwrap();
    let edited = state(&s);
    travel(&s, "undo_request", &first["step"]);
    let undone = state(&s);
    assert_eq!(undone[3]["limits"]["generous"]["author"], "person");
    replace_model(&s);
    assert_eq!(state(&s)[3], undone[3]);
    assert_eq!(
        origin.opened_from(s.state().document.records().unwrap()),
        Some(&file)
    );
    let redo = s.window("redo", &wire(&s, &json!({}))).unwrap();
    assert_eq!(redo["movement"]["steps"], json!([first["step"], next["step"]]));
    assert_eq!(state(&s)[3], edited[3]);
    let before = state(&s);
    assert!(
        s.window("undo_change", &wire(&s, &json!({"step":first["step"]})))
            .is_err()
    );
    assert!(
        s.window("undo_request", &wire(&s, &json!({"step":model["step"]})))
            .is_err()
    );
    assert_eq!(state(&s), before);
    let second = s.begin("draft", "R").unwrap();
    let later = second.call(set, &wire(&s, &limit("spare-2", 67.))).unwrap();
    let moved = travel(&s, "undo_request", &first["step"]);
    assert_eq!(moved["movement"]["steps"], json!([first["step"], next["step"]]));
    assert_eq!(state(&s)[3]["limits"]["spare-2"]["pending"], true);
    travel(&s, "undo_change", &later["step"]);
    s.window("undo", &wire(&s, &json!({}))).unwrap();
    assert_eq!(state(&s)[3], opening[3]);
    travel(&s, "undo_change", &json!(origin.step()));
    assert!(
        origin
            .opened_from(s.state().document.records().unwrap())
            .is_none()
    );
    replace_model(&s);
    travel(&s, "redo_change", &json!(origin.step()));
    assert_eq!(
        origin.opened_from(s.state().document.records().unwrap()),
        Some(&file)
    );
    assert_eq!(state(&s)[3], opening[3]);
}

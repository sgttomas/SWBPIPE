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

#[test]
fn an_edit_during_the_picker_is_retained_and_must_be_confirmed_by_the_person() {
    let list = Capabilities::installed().unwrap();
    let s = open(&list, WorkingPack::default());
    assert_eq!(
        s.state().document.records().unwrap().replacement_bytes().unwrap(),
        0
    );
    s.window(write_pack(&list), &wire(&s, &whole(2))).unwrap();
    let actor = s.begin("draft", "R").unwrap();
    let set = set_limit(&list);
    let initial = state(&s);
    s.window_with_dialog("open_model", &wire(&s, &json!({})), &|_| {
        actor.call(set, &wire(&s, &limit("tight", 80.)))?;
        Ok(Some(properties_file()))
    })
    .unwrap();
    let after = state(&s);
    assert!(!actor.is_active());
    assert_eq!(after[1], 3);
    assert_eq!(after[3]["limits"]["tight"]["pending"], true);
    let confirm = json!({"target":"tight","values":{"confirm":true}});
    let mark = s.window(set, &wire(&s, &confirm)).unwrap();
    let confirmed = state(&s);
    assert_eq!(confirmed[3]["limits"]["tight"]["author"], "assistant");
    assert_eq!(confirmed[3]["limits"]["tight"]["pending"], false);
    assert!(s.window("undo_change", &wire(&s, &json!({"step":3}))).is_err());
    assert_eq!(state(&s), confirmed);
    travel(&s, "undo_change", &mark["step"]);
    assert_eq!(state(&s)[3], after[3]);
    travel(&s, "undo_change", &json!(3));
    assert_eq!(state(&s)[3], initial[3]);
    assert_eq!(state(&s)[2], after[2]);
}

#[test]
fn replacing_a_project_retains_only_the_pack_part_of_an_undone_request() {
    let list = Capabilities::installed().unwrap();
    let s = open(&list, WorkingPack::default());
    let (_grant, origin) = install_open(&s);
    let set = set_limit(&list);
    let update = load_edit(&list);
    let first = s.begin("draft", "R").unwrap();
    let mixed = json!({"changes":[load(update),step("rule",set,limit("tight",80.))]});
    first.call("apply_changes", &wire(&s, &mixed)).unwrap();
    s.window(set, &wire(&s, &limit("generous", 61.))).unwrap();
    first.call(set, &wire(&s, &limit("spare-2", 82.))).unwrap();
    first.end("done").unwrap();
    let second = s.begin("draft", "R").unwrap();
    second.call(set, &wire(&s, &limit("spare-3", 83.))).unwrap();
    second.end("done").unwrap();
    s.window(
        set,
        &wire(&s, &json!({"target":"spare-3","values":{"confirm":true}})),
    )
    .unwrap();
    s.window(set, &wire(&s, &limit("spare-4", 84.))).unwrap();
    let all = state(&s);
    s.window("undo", &wire(&s, &json!({}))).unwrap();
    let group = state(&s);
    travel(&s, "undo_request", &json!(5));
    let before = state(&s);
    let donor = open(&list, WorkingPack::default());
    let force = json!({"target":"pull","values":{"force_y":examples::q(321.,"N")}});
    donor.window(update, &wire(&donor, &force)).unwrap();
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).unwrap();
    let path = std::env::temp_dir().join(format!(
        "pack-project-{:032x}.swbpipe",
        u128::from_ne_bytes(nonce)
    ));
    donor
        .window_with_dialog("save_project", &wire(&donor, &json!({})), &|_| {
            Ok(Some(path.clone()))
        })
        .unwrap();
    let raw = wire(&s, &json!({}));
    assert!(
        s.window_with_dialog("open_project", &raw, &|_| Ok(None))
            .unwrap()
            .is_null()
    );
    assert_eq!(state(&s), before);
    let result = s.window_with_dialog("open_project", &raw, &|_| Ok(Some(path.clone())));
    std::fs::remove_file(path).unwrap();
    result.unwrap();
    let after = state(&s);
    assert_eq!(after[3], before[3]);
    assert_eq!(after[1], before[1]);
    assert_eq!(after[2], state(&donor)[2]);
    let mut stale: Value = serde_json::from_str(&raw).unwrap();
    stale["expected"]["pack"] = json!(9);
    assert!(s.window("redo", &stale.to_string()).is_err());
    assert_eq!(state(&s), after);
    // Why: The model revision in this request is stale. Only the pack is still affected.
    let redone = s.window("redo", &raw).unwrap();
    assert_eq!(redone["movement"]["steps"], json!([3, 5]));
    assert_eq!(redone["movement"]["changes"].as_array().unwrap().len(), 2);
    assert_eq!(state(&s)[3], group[3]);
    let personal = s.window("redo", &wire(&s, &json!({}))).unwrap();
    assert_eq!(personal["movement"]["steps"], json!([8]));
    assert_eq!(state(&s)[3], all[3]);
    assert_eq!(state(&s)[2], after[2]);
    assert_eq!(state(&s)[0], after[0]);
    assert!(
        origin
            .opened_from(s.state().document.records().unwrap())
            .is_some()
    );
}

#[test]
fn replacing_only_model_steps_restarts_numbering_through_undo_and_redo() {
    let list = Capabilities::installed().unwrap();
    let s = open(&list, WorkingPack::default());
    let edit = load(load_edit(&list));
    let second = s
        .window(load_edit(&list), &wire(&s, &edit["arguments"]))
        .unwrap();
    assert_eq!(second["step"], 2);
    travel(&s, "undo_change", &second["step"]);
    replace_model(&s);
    let history = || s.window("read_history", &wire(&s, &json!({}))).unwrap()["steps"].clone();
    assert_eq!(history(), json!([]));
    let first = s
        .window(
            "apply_changes",
            &wire(&s, &examples::construction()["arguments"]),
        )
        .unwrap();
    assert_eq!(first["step"], 1);
    let applied = history();
    assert_eq!(applied.as_array().unwrap().len(), 1);
    assert_eq!(applied[0]["step"], 1);
    assert_eq!(applied[0]["applied"], true);
    travel(&s, "undo_change", &json!(1));
    let mut undone = applied.clone();
    undone[0]["applied"] = json!(false);
    assert_eq!(history(), undone);
    travel(&s, "redo_change", &json!(1));
    assert_eq!(history(), applied);
}

#[test]
fn surviving_pack_steps_keep_the_counter_past_discarded_model_edits() {
    let list = Capabilities::installed().unwrap();
    for undone in [false, true] {
        let s = open(&list, WorkingPack::default());
        let pack = s.window(write_pack(&list), &wire(&s, &whole(2))).unwrap();
        assert_eq!(pack["step"], 2);
        let edit = load(load_edit(&list));
        let model = s
            .window(load_edit(&list), &wire(&s, &edit["arguments"]))
            .unwrap();
        assert_eq!(model["step"], 3);
        if undone {
            travel(&s, "undo_change", &pack["step"]);
        }
        let retained = state(&s)[4][1].clone();
        replace_model(&s);
        assert_eq!(state(&s)[4], json!([retained]));
        if undone {
            travel(&s, "redo_change", &pack["step"]);
        }
        let next = s
            .window(
                "apply_changes",
                &wire(&s, &examples::construction()["arguments"]),
            )
            .unwrap();
        assert_eq!(next["step"], 4);
        let steps = &state(&s)[4];
        assert_eq!(steps[0]["step"], 2);
        assert_eq!(steps[1]["step"], 4);
    }
}

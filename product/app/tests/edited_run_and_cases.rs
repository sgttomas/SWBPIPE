//! Exercise case entry and a joined run together through the two native session interfaces.
mod support;
use open_pipe_stress_operation_applier::editor::Editor;
use support::*;

fn draft(id: &str, case: &str) -> Value {
    json!({"id":id,"operation":"create_support_choice","arguments":{
        "target":id,"position":0,"values":{"case":case,"support":"hanger"},"unanswered":"behaviour"}})
}

fn opening(list: &Capabilities) -> Model {
    let session = start(list, properties());
    let mut build = construction();
    let changes = build["arguments"]["changes"].as_array_mut().unwrap();
    changes.extend([
        json!({"id":"other","operation":"create_load_case","arguments":{"position":0,"target":"other",
            "values":{"category":"Hydrostatic test","loads":[],"pressure_regions":[]}}}),
        json!({"id":"hanger","operation":"create_support","arguments":{"position":0,"target":"hanger",
            "values":{"node":"tip","family":"spring_hanger","restraints":["UZ"],"stiffness_axis":"UZ",
            "spring_stiffness":q(15.,"N/mm"),"hanger_type":"spring_hanger","travel":q(15.,"mm"),
            "source_reference":"Invented","installed_load":q(240.,"N"),"cold_load":q(220.,"N"),"hot_load":q(190.,"N")}}}),
    ]);
    command(&session, None, "apply_changes", &build).unwrap();
    session.current().1
}

fn copy() -> Value {
    json!({"id":"extend","operation":"transform_pipe_run","arguments":{"target":"pipe","run":{
        "mode":"copy","pipes":["pipe"],"identities":{"pipe":"out","root":"tip","tip":"next"},
        "join":{"source":"root","target":"tip"},
        "transform":{"kind":"translate","translation":{"x":2,"y":0,"z":0,"unit":"m"}}}}})
}

fn write(s: &Session<'_, ()>, actor: Author, change: Value) -> u64 {
    let revision = s.current().0;
    let client = (actor == Author::Assistant).then(|| s.begin("designer", "R").unwrap());
    let reply = apply(s, client.as_ref(), change, revision).unwrap();
    if let Some(client) = client {
        client.end("done").unwrap();
    }
    assert_eq!(reply["model"], revision + 1);
    reply["step"].as_u64().unwrap()
}

fn travel(s: &Session<'_, ()>, action: &str, step: u64) -> Result<Value, String> {
    let revision = s.current().0;
    let result = command(s, None, action, &request(json!({"step":step}), revision))?;
    assert_eq!(result["movement"]["steps"], json!([step]));
    assert_eq!(result["model"], revision + 1);
    Ok(result)
}

fn state(s: &Session<'_, ()>) -> [Value; 2] {
    ["read_model", "read_history"]
        .map(|name| command(s, None, name, &request(json!({}), s.current().0)).unwrap())
}

fn unanswered(model: &Model, id: &str) {
    let choice = model.get(id).unwrap();
    assert_eq!(
        json!(choice.fields["behaviour"]),
        json!({"offered":"as_designed"})
    );
}

fn answer(target: &str) -> Value {
    json!({"id":"choose","operation":"use_offered_value","arguments":{"target":target,"field":"behaviour"}})
}

fn confirm(target: &str, field: &str) -> Value {
    json!({"id":"confirm","operation":"confirm_value","arguments":{"target":target,"field":field}})
}

#[test]
fn answering_one_copied_pair_keeps_the_unanswered_source_and_independent_case() {
    let list = catalogue();
    for actor in [Author::Person, Author::Assistant] {
        let s = start(&list, opening(&list));
        write(&s, actor, draft("service", "case"));
        write(&s, actor, draft("test", "other"));
        let original = s.current().1;
        unanswered(&original, "service");
        unanswered(&original, "test");
        let joined = write(&s, actor, copy());
        let (rev, copy) = s.current();
        assert_eq!(copy.get("tip"), original.get("tip"));
        assert_eq!(copy.get("out").unwrap().text("from_node"), Some("tip"));
        assert_eq!(copy.get("out:hanger").unwrap().text("node"), Some("next"));
        for (id, case) in [("out:service", "case"), ("out:test", "other")] {
            unanswered(&copy, id);
            assert_eq!(copy.get(id).unwrap().text("support"), Some("out:hanger"));
            assert_eq!(copy.get(id).unwrap().text("case"), Some(case));
        }
        // Why: Only the copied pair is missing here. A stored offer must not satisfy solve input.
        let only = start(&list, Model::open(copy.stored()).unwrap());
        for id in ["service", "test", "out:test"] {
            write(&only, actor, answer(id));
        }
        let missing = only.current().1;
        assert_eq!(
            missing.straight_static_input().unwrap_err(),
            "case[case].support[out:hanger].behaviour is missing"
        );
        let repaired = write(&only, actor, answer("out:service"));
        only.current().1.straight_static_input().unwrap();
        travel(&only, "undo_change", repaired).unwrap();
        assert_eq!(only.current().1.stored(), missing.stored());

        let chosen = write(&s, actor, answer("out:service"));
        let accepted = s.current().1;
        let entry = accepted.get("out:service").unwrap().fields["behaviour"]
            .entered
            .as_ref()
            .unwrap();
        assert_eq!(json!(entry.value), "as_designed");
        assert_eq!(entry.source.author, actor);
        assert_eq!(entry.source.pending, actor == Author::Assistant);
        assert_eq!(
            entry.source.origin,
            Origin::Proposed {
                proposal: format!("{}:out:service.behaviour", copy.state_id())
            }
        );
        let locked = json!({"id":"lock","operation":"set_field","arguments":{"target":"test","record":"support_choice","values":{"behaviour":"locked"}}});
        write(&s, Author::Assistant, locked.clone());
        write(&s, Author::Person, confirm("test", "behaviour"));
        let both = s.current().1;
        let independent = both.get("test").unwrap();
        assert_eq!(independent.text("behaviour"), Some("locked"));
        assert!(
            independent.fields["behaviour"]
                .entered
                .as_ref()
                .unwrap()
                .source
                .confirmation
                .is_some()
        );
        let before = state(&s);
        assert!(
            apply(&s, None, answer("out:test"), rev)
                .unwrap_err()
                .contains("revision")
        );
        assert!(travel(&s, "undo_change", joined).is_err());
        assert_eq!(state(&s), before);
        let resumed = Session::resume(s.checkpoint(), jobs(), Bindings::new()).unwrap();
        travel(&resumed, "undo_change", chosen).unwrap();
        let undone = resumed.current().1;
        for id in ["service", "out:service", "out:test"] {
            unanswered(&undone, id);
        }
        assert_eq!(undone.get("test"), Some(independent));
        assert_eq!(undone.get("other"), original.get("other"));
        travel(&resumed, "undo_change", joined).unwrap();
        let separate = start(&list, original.clone());
        write(&separate, Author::Assistant, locked);
        write(&separate, Author::Person, confirm("test", "behaviour"));
        assert_eq!(resumed.current().1.stored(), separate.current().1.stored());
        travel(&resumed, "redo_change", joined).unwrap();
        assert_eq!(resumed.current().1.stored(), undone.stored());
        travel(&resumed, "redo_change", chosen).unwrap();
        assert_eq!(resumed.current().1.stored(), both.stored());
    }
}

#[test]
fn a_current_revision_cannot_move_a_confirmation_to_a_different_entry() {
    let list = catalogue();
    let setup = start(&list, opening(&list));
    write(&setup, Author::Person, draft("service", "case"));
    let ordinate = |id: &str| {
        json!({"id":"position","operation":"set_field","arguments":{
        "record":"node","target":id,"values":{"y":q(1.,"in")}}})
    };
    write(&setup, Author::Assistant, ordinate("root"));
    for (id, field) in [("tip", "y"), ("out:service", "behaviour")] {
        let s = start(&list, setup.current().1);
        let edit = json!({"changes":[ordinate("tip"),answer("service")]});
        for request_id in ["first", "second"] {
            let assistant = s.begin("designer", request_id).unwrap();
            let mut input = request(edit.clone(), s.current().0);
            input["request"] = json!(request_id);
            command(&s, Some(&assistant), "apply_changes", &input).unwrap();
            assistant.end("done").unwrap();
            if request_id == "first" {
                travel(&s, "undo_change", 1).unwrap();
            }
        }
        let held = s.current().1;
        assert_eq!(write(&s, Author::Person, copy()), 3);
        assert_eq!(s.current().1.get("tip"), held.get("tip"));
        let (revision, observed) = s.current();
        let source = &observed.get(id).unwrap().fields[field]
            .entered
            .as_ref()
            .unwrap()
            .source;
        assert!(source.pending && source.author == Author::Assistant);
        assert_eq!(write(&s, Author::Person, confirm(id, field)), 4);
        let confirmed = s.current().1;
        if id == "tip" {
            travel(&s, "undo_change", 3).unwrap();
            assert_eq!(s.current().1.get("tip"), confirmed.get("tip"));
            travel(&s, "redo_change", 3).unwrap();
            assert_eq!(s.current().1.stored(), confirmed.stored());
        }
        for step in [4, 3, 2] {
            travel(&s, "undo_change", step).unwrap();
        }
        for step in [1, 3] {
            travel(&s, "redo_change", step).unwrap();
        }
        let resumed = Session::resume(s.checkpoint(), jobs(), Bindings::new()).unwrap();
        assert!(resumed.current().0 > revision);
        assert_eq!(resumed.current().1.stored(), observed.stored());
        let before = state(&resumed);
        let events = resumed.subscribe();
        let error = travel(&resumed, "redo_change", 4).unwrap_err();
        assert!(
            error.contains("Step 4") && error.contains(&format!("{id}.{field}")),
            "{error}"
        );
        assert_eq!(state(&resumed), before);
        assert!(events.try_recv().is_err());
        for step in [3, 1] {
            travel(&resumed, "undo_change", step).unwrap();
        }
        for step in [2, 3, 4] {
            travel(&resumed, "redo_change", step).unwrap();
        }
        assert_eq!(resumed.current().1.stored(), confirmed.stored());
    }
}

#[test]
fn a_decoded_import_cannot_create_or_accept_a_spring_offer() {
    let list = catalogue();
    let before = opening(&list);
    let mut editor = Editor::new(operations(), before.clone(), ()).unwrap();
    let draft = draft("service", "case");
    let mut both = draft.clone();
    both["arguments"]["values"]["behaviour"] = json!("as_designed");
    let mut forged = both.clone();
    forged["arguments"]
        .as_object_mut()
        .unwrap()
        .remove("unanswered");
    forged["arguments"]["values"]["behaviour"] = json!({"offered":"as_designed"});
    for input in [&draft, &both, &forged] {
        let wire = input.to_string();
        let error = editor
            .check_import_record(Author::Person, "load", "example.json", "row", &wire)
            .unwrap_err();
        if input == &draft {
            assert!(
                error.contains("An import must supply a declared record creation"),
                "{error}"
            );
        }
        assert_eq!(
            editor
                .import_record(Author::Person, "load", "example.json", "row", &wire)
                .unwrap_err(),
            error
        );
        assert_eq!(editor.model().stored(), before.stored());
    }
    editor
        .apply(Author::Person, "keep", &draft.to_string())
        .unwrap();
    let held = editor.model().clone();
    unanswered(&held, "service");
    assert!(
        editor
            .import_record(
                Author::Person,
                "load",
                "example.json",
                "row",
                &answer("service").to_string()
            )
            .is_err()
    );
    assert_eq!(editor.model().stored(), held.stored());
    let mut explicit = draft;
    explicit["arguments"]
        .as_object_mut()
        .unwrap()
        .remove("unanswered");
    explicit["arguments"]["target"] = json!("explicit");
    explicit["arguments"]["values"] =
        json!({"case":"other","support":"hanger","behaviour":"locked"});
    let record = editor
        .import_record(
            Author::Person,
            "load",
            "example.json",
            "row",
            &explicit.to_string(),
        )
        .unwrap();
    assert_eq!(
        record.entries["behaviour"].source.origin,
        Origin::Imported {
            file: "example.json".into(),
            record: "row".into()
        }
    );
    unanswered(editor.model(), "service");
}

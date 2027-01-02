//! Saving and replacing a project must account for every unsaved record.
use super::*;
use crate::services::Prompt;

struct TrialFolder(std::path::PathBuf);

impl TrialFolder {
    fn new() -> Self {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).unwrap();
        let path = std::env::temp_dir().join(format!("records-{:x}", u128::from_ne_bytes(bytes)));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn blank_file(&self, command: &str) -> std::path::PathBuf {
        let path = self.0.join(command);
        if command == "open_model" {
            swbpipe_project_store::save(&path, &blank()).unwrap();
        } else {
            swbpipe_project_store::Project::new()
                .unwrap()
                .save(&path, &blank(), &SolveJobRegistry::native().unwrap())
                .unwrap();
        }
        path
    }
}

impl Drop for TrialFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn project_records() -> [(Work, &'static str); 3] {
    [
        (Work::History, "unsaved project history changes"),
        (Work::Import("in".into()), "an unsaved import"),
        (Work::Export("out".into()), "an unsaved export record"),
    ]
}

#[test]
fn each_project_record_requires_consent_and_only_pack_work_survives_replacement() {
    let list = Capabilities::installed().unwrap();
    let folder = TrialFolder::new();
    for (command, act) in
        [("open_model", "Opening another model"), ("open_project", "Opening another project")]
    {
        let path = folder.blank_file(command);
        for (work, named) in project_records() {
            let s = build(&list, SolveJobRegistry::native().unwrap());
            let before = s.current().1.state_id();
            assert!(s.saved(&Work::Model, s.unsaved()[&Work::Model]));
            s.acknowledged(work).unwrap();
            let ask = |answer: services::Choice| {
                s.window_with_dialog(command, &packet(json!({})), &|prompt| {
                    let Prompt::Open { dialog, loss } = prompt else { panic!() };
                    assert_eq!(dialog.act, act);
                    assert_eq!(loss.sentence(act), Some(format!("{act} will discard {named}.")));
                    answer.clone()
                })
            };
            assert_eq!(ask(Ok(None)).unwrap(), Value::Null);
            let pack = s.acknowledged(Work::Pack).unwrap();
            let pending = s.unsaved();
            assert!(
                ask(Ok(Some(folder.0.clone())))
                    .unwrap_err()
                    .ends_with("The open work is unchanged.")
            );
            assert_eq!(s.current().1.state_id(), before);
            assert_eq!(s.unsaved(), pending);
            ask(Ok(Some(path.clone()))).unwrap();
            assert_eq!(s.current().1.state_id(), blank().state_id());
            assert_eq!(s.unsaved(), BTreeMap::from([(Work::Pack, pack)]));
            assert!(s.saved(&Work::Pack, pack));
            assert_eq!(s.request_close(CloseKind::Quit), CloseDecision::Proceed);
        }
    }
}

#[test]
fn a_project_record_added_or_revised_in_the_picker_invalidates_the_choice() {
    let list = Capabilities::installed().unwrap();
    let folder = TrialFolder::new();
    for command in ["open_model", "open_project", "save_project"] {
        let path = folder.blank_file(command);
        let original = std::fs::read(&path).unwrap();
        for (work, _) in project_records() {
            let s = build(&list, SolveJobRegistry::native().unwrap());
            assert!(s.saved(&Work::Model, s.unsaved()[&Work::Model]));
            let pack = s.acknowledged(Work::Pack).unwrap();
            for already_present in [false, true] {
                let result = s.window_with_dialog(command, &packet(json!({})), &|prompt| {
                    if let Prompt::Open { loss, .. } = prompt {
                        assert_eq!(loss.any(), already_present);
                    }
                    s.acknowledged(work.clone()).unwrap();
                    Ok(Some(path.clone()))
                });
                assert!(
                    result
                        .unwrap_err()
                        .starts_with("The unsaved work changed while you were choosing a file.")
                );
                assert_eq!(s.current().0, 2);
                assert_eq!(std::fs::read(&path).unwrap(), original);
                assert_eq!(s.unsaved()[&Work::Pack], pack);
                assert!(s.unsaved().contains_key(&work));
            }
        }
    }
}

#[test]
fn only_project_save_acknowledges_the_records_it_actually_persists() {
    use swbpipe_project_store::{Annotation, Axes, Entry, Export, Import, Project};
    let list = Capabilities::installed().unwrap();
    let s = build(&list, SolveJobRegistry::native().unwrap());
    let jobs = &s.0.jobs;
    let folder = TrialFolder::new();
    let root = &folder.0;
    let choose = |command: &str, name: &str| {
        s.window_with_dialog(command, &packet(json!({})), &|_| Ok(Some(root.join(name))))
    };
    choose("save_project", "before").unwrap();
    let old = std::fs::read(root.join("before")).unwrap();
    let project = s.state().project().unwrap();
    let state = s.current().1.state_id();
    let label = Annotation { name: "Before the move".into(), ..Default::default() };
    let import = Entry::Import(Import {
        format: "trial".into(),
        file: "in.txt".into(),
        sha256: "a".repeat(64),
        unread: vec![],
    });
    let export = Entry::Export(Export {
        format: "trial".into(),
        file: "out.txt".into(),
        sha256: "b".repeat(64),
        options: BTreeMap::new(),
        units: BTreeMap::new(),
        items: vec![],
        losses: vec![],
        axes: Axes { up: "+Y".into(), rows: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]] },
    });
    project.label_state(&state, &label, jobs).unwrap();
    project.record_entry("in", &import, None, None, &[], jobs).unwrap();
    project.record_entry("out", &export, Some(&state), None, &[], jobs).unwrap();
    for (work, _) in project_records() {
        s.acknowledged(work).unwrap();
    }
    let pack = s.acknowledged(Work::Pack).unwrap();
    let dirty = s.unsaved();
    for (kind, act) in [(CloseKind::Window, "Closing the window"), (CloseKind::Quit, "Quitting")] {
        let question = s.close_question(kind).unwrap();
        assert_eq!(
            question.text,
            format!(
                "{act} will discard unsaved rule pack changes, unsaved project history changes, an unsaved import and an unsaved export record."
            )
        );
        assert_eq!(s.answer_close(question.attempt, false), CloseAnswer::Keep);
        assert_eq!(s.unsaved(), dirty);
    }
    for command in ["open_model", "open_project"] {
        let cancelled = s.window_with_dialog(command, &packet(json!({})), &|prompt| {
            let Prompt::Open { dialog, loss } = prompt else { panic!() };
            let records = "unsaved project history changes, an unsaved import and an unsaved export record";
            assert_eq!(loss.sentence(dialog.act).unwrap(), format!("{} will discard {records}.", dialog.act));
            Ok(None)
        });
        assert_eq!(cancelled.unwrap(), Value::Null);
        assert_eq!(s.unsaved(), dirty);
    }
    assert!(choose("save_project", "").is_err());
    assert_eq!(s.unsaved(), dirty);
    assert!(choose("open_project", "absent").is_err());
    assert_eq!(s.unsaved(), dirty);
    assert_eq!(s.state().project().unwrap().entry("in", jobs).unwrap().0, import);
    choose("save_model", "model").unwrap();
    assert_eq!(s.unsaved(), dirty);
    assert_eq!(std::fs::read(root.join("before")).unwrap(), old);
    choose("save_project", "after").unwrap();
    let opened = Project::open(&root.join("after"), jobs).unwrap().project;
    assert_eq!(opened.history(jobs).unwrap()[0].label, label);
    assert_eq!(opened.entry("in", jobs).unwrap().0, import);
    assert_eq!(opened.entry("out", jobs).unwrap().0, export);
    assert_eq!(s.unsaved(), BTreeMap::from([(Work::Pack, pack)]));
    project.label_state(&state, &Annotation::default(), jobs).unwrap();
    s.acknowledged(Work::History).unwrap();
    s.window_with_dialog("open_project", &packet(json!({})), &|prompt| {
        let Prompt::Open { dialog, loss } = prompt else { panic!() };
        assert_eq!(
            loss.sentence(dialog.act).unwrap(),
            "Opening another project will discard unsaved project history changes."
        );
        Ok(Some(root.join("after")))
    })
    .unwrap();
    let replacement = s.state().project().unwrap();
    assert_eq!(replacement.history(jobs).unwrap()[0].label, label);
    assert_eq!(s.unsaved(), BTreeMap::from([(Work::Pack, pack)]));
    assert!(s.saved(&Work::Pack, pack));
    assert_eq!(s.request_close(CloseKind::Quit), CloseDecision::Proceed);
}

#[test]
fn a_recorded_rule_outcome_on_a_saved_solve_is_project_history() {
    use swbpipe_project_store::{Evaluation, Outcome, Project, Run, RunRule, Source};
    let folder = TrialFolder::new();
    let list = Capabilities::installed().unwrap();
    let jobs = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal()))
        .unwrap()
        .process(Arc::new(Reply));
    let s = build(&list, jobs.clone());
    let events = s.subscribe();
    let id = solve(&s);
    assert_eq!(outcome(&s, &events, &id)["state"], "completed");
    let path = folder.0.join("study.swbpipe");
    let save = |destination: &std::path::Path| {
        s.window_with_dialog("save_project", &packet(json!({})), &|_| Ok(Some(destination.to_owned())))
    };
    save(&path).unwrap();
    let original = std::fs::read(&path).unwrap();
    assert!(s.unsaved().is_empty());
    let project = s.state().project().unwrap();
    let state = s.current().1.state_id();
    let run = Run {
        source: Source::Draft {
            name: "Trial".into(),
            version: "1".into(),
            content_sha256: "c".repeat(64),
            opened_from: None,
        },
        pack_id: "trial".into(),
        pack: "Trial".into(),
        language_version: "2".into(),
        swbpipe_version: "0.0.0".into(),
        rules: vec![RunRule { id: "one".into(), name: "One".into(), relation: None }],
        library: vec![],
        cases: vec![],
        warnings_of_no_case: vec![],
        rules_without_a_case: vec![],
    };
    let evaluation = Evaluation {
        rule: 0,
        case: None,
        places: vec![],
        readings: vec![],
        entered: vec![],
        inputs_converted: false,
        result: Ok(Outcome {
            exceeds: false,
            value: None,
            limit: None,
            value_in_limit_unit: None,
            ratio: Ok(0.5),
        }),
    };
    let kept = project
        .record_run(&run, || std::iter::once(evaluation.clone()), &state, &id, &jobs)
        .unwrap();
    assert!(kept.new);
    // Why: This direct record exercises the guard before a pack writer is connected to the session.
    s.acknowledged(Work::History).unwrap();
    let quit = s.close_question(CloseKind::Quit).unwrap();
    assert_eq!(quit.text, "Quitting will discard unsaved project history changes.");
    assert_eq!(s.answer_close(quit.attempt, false), CloseAnswer::Keep);
    assert!(s.unsaved().contains_key(&Work::History));
    let dirty = s.unsaved();
    let refusal = save(&path).unwrap_err();
    assert!(refusal.contains("Use Save As and choose a new name"), "{refusal}");
    assert_eq!(s.unsaved(), dirty);
    let next = folder.0.join("With rule.swbpipe");
    save(&next).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert!(s.unsaved().is_empty());
    let reopened = Project::open(&next, &jobs).unwrap().project;
    assert_eq!(reopened.run(&kept.name, &jobs).unwrap().run, run);
    assert_eq!(reopened.run_page(&kept.name, 0, 1, &jobs).unwrap().evaluations, [evaluation]);
}
#[test]
fn a_claim_during_the_picker_keeps_the_model_marks_and_pack_draft() {
    use std::io::Write;
    let list = Capabilities::installed().unwrap();
    for command in ["save_model", "save_project"] {
        let folder = TrialFolder::new();
        let s = build_with(
            &list,
            SolveJobRegistry::native().unwrap(),
            crate::WorkingPack::default(),
        );
        let actor = s.begin("trial", "R").unwrap();
        let text = json!({"metadata":{"name":"Draft retained across Save As"}}).to_string();
        let mut edit = request(json!({"target":"rule_pack","values":{"text":text}}), 2);
        edit["expected"] = json!({"pack":1});
        let op = &list.operations.operation("write_rule_pack").unwrap().name;
        actor.call(op, &edit.to_string()).unwrap();
        let load = &list.operations.operation("update_load").unwrap().name;
        actor
            .call(
                load,
                &packet(json!({"target":"pull","values":{"force_y":example::q(425., "N")}})),
            )
            .unwrap();
        actor.end("Finished").unwrap();
        let current = request(json!({}), 3).to_string();
        let read = |name| s.window(name, &current).unwrap();
        let draft = read("read_pack");
        assert_eq!(draft["document"]["text"]["pending"], true);
        assert_eq!(draft["document"]["text"]["author"], "assistant");
        let dirty = s.unsaved();
        let pack = dirty[&Work::Pack];
        assert!(dirty.contains_key(&Work::Model));
        let before = (read("read_model"), read("read_history"));
        let entry = before.0["document"]["records"]
            .as_array()
            .unwrap()
            .iter()
            .find(|record| record["id"] == "pull")
            .unwrap();
        let mark = &entry["fields"]["force_y"]["entered"]["source"];
        assert_eq!(mark["pending"], true);
        assert_eq!(mark["author"], "assistant");
        let name = folder.0.join("chosen");
        let refusal = s
            .window_with_dialog(command, &current, &|_| {
                std::fs::File::create_new(&name)
                    .unwrap()
                    .write_all(b"claimed")
                    .unwrap();
                Ok(Some(name.clone()))
            })
            .unwrap_err();
        assert!(
            refusal.contains("Use Save As and choose a new name"),
            "{refusal}"
        );
        assert_eq!(std::fs::read(&name).unwrap(), b"claimed");
        assert_eq!(s.unsaved(), dirty);
        assert_eq!((read("read_model"), read("read_history")), before);
        assert_eq!(read("read_pack"), draft);
        let quit = s.close_question(CloseKind::Quit).unwrap();
        assert_eq!(
            quit.text,
            "Quitting will discard unsaved model changes and unsaved rule pack changes."
        );
        assert_eq!(s.answer_close(quit.attempt, false), CloseAnswer::Keep);
        let next = folder.0.join("another");
        let retry = s
            .window_with_dialog(command, &current, &|_| Ok(Some(next.clone())))
            .unwrap();
        assert_eq!(retry["replaced"], false);
        assert_eq!(s.unsaved(), BTreeMap::from([(Work::Pack, pack)]));
        assert_eq!(read("read_pack"), draft);
        let quit = s.close_question(CloseKind::Quit).unwrap();
        assert_eq!(
            quit.text,
            "Quitting will discard unsaved rule pack changes."
        );
        assert_eq!(s.answer_close(quit.attempt, false), CloseAnswer::Keep);
        let open = if command == "save_model" {
            "open_model"
        } else {
            "open_project"
        };
        s.window_with_dialog(open, &current, &|_| Ok(Some(next.clone())))
            .unwrap();
        assert_eq!(retry["file"]["state"], s.current().1.state_id());
        let after = request(json!({}), 4).to_string();
        assert_eq!(
            s.window("read_model", &after).unwrap()["document"],
            before.0["document"]
        );
        assert_eq!(s.window("read_pack", &after).unwrap(), draft);
        assert_eq!(s.unsaved(), BTreeMap::from([(Work::Pack, pack)]));
        assert_eq!(std::fs::read(&name).unwrap(), b"claimed");
    }
}

#[test]
fn two_sessions_save_distinct_files_in_the_same_directory() {
    let list = Capabilities::installed().unwrap();
    let folder = TrialFolder::new();
    let model = build(&list, SolveJobRegistry::native().unwrap());
    let project = build(&list, SolveJobRegistry::native().unwrap());
    let op = &list.operations.operation("update_load").unwrap().name;
    project
        .window(
            op,
            &packet(json!({"target":"pull","values":{"force_y":example::q(730., "N")}})),
        )
        .unwrap();
    let model_path = folder.0.join("First.json");
    let project_path = folder.0.join("Second.swbpipe");
    let left = model.current().1;
    let right = project.current().1;
    assert_ne!(left.state_id(), right.state_id());
    std::thread::scope(|scope| {
        let (waiting, ready) = mpsc::channel();
        let (go, start) = mpsc::channel();
        let model = &model;
        let model_path = &model_path;
        let first = scope.spawn(move || {
            model.window_with_dialog("save_model", &packet(json!({})), &|_| {
                waiting.send(()).unwrap();
                start.recv_timeout(Duration::from_secs(10)).unwrap();
                Ok(Some(model_path.clone()))
            })
        });
        ready.recv_timeout(Duration::from_secs(10)).unwrap();
        let save = request(json!({}), 3).to_string();
        let second = project
            .window_with_dialog("save_project", &save, &|_| {
                go.send(()).unwrap();
                Ok(Some(project_path.clone()))
            })
            .unwrap();
        let first = first.join().unwrap().unwrap();
        assert_eq!(first["file"]["state"], left.state_id());
        assert_eq!(second["file"]["state"], right.state_id());
        assert_eq!(first["replaced"], false);
        assert_eq!(second["replaced"], false);
    });
    assert!(model.unsaved().is_empty() && project.unsaved().is_empty());
    assert_eq!(
        std::fs::read(&model_path).unwrap(),
        left.stored().as_bytes()
    );
    let opened = swbpipe_project_store::Project::open(&project_path, &project.0.jobs).unwrap();
    assert_eq!(opened.model.stored(), right.stored());
    assert_eq!(std::fs::read_dir(&folder.0).unwrap().count(), 2);
}

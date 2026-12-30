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
    let save =
        || s.window_with_dialog("save_project", &packet(json!({})), &|_| Ok(Some(path.clone())));
    save().unwrap();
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
    save().unwrap();
    assert!(s.unsaved().is_empty());
    let reopened = Project::open(&path, &jobs).unwrap().project;
    assert_eq!(reopened.run(&kept.name, &jobs).unwrap().run, run);
    assert_eq!(reopened.run_page(&kept.name, 0, 1, &jobs).unwrap().evaluations, [evaluation]);
}

//! Personal model files, revision changes and results held by real worker processes.
pub mod support;
use support::*;
#[cfg(feature = "native-smoke")]
use swbpipe_app::SolveBytes;

const OPEN: &str = "open_model";
const SAVE: &str = "save_model";

#[test]
fn neither_client_can_supply_a_model_path_or_skip_the_native_choice() {
    let list = catalogue();
    let s = start(&list, properties());
    let who = s.begin("test", "R").unwrap();
    for name in [OPEN, SAVE] {
        assert!(!who.tools().unwrap().contains_key(name));
        let args = request(json!({}), 1);
        assert_eq!(
            command(&s, None, name, &args).unwrap_err(),
            "Use the window to choose a model file"
        );
        assert!(
            command(&s, Some(&who), name, &args)
                .unwrap_err()
                .contains("Unknown or unavailable")
        );
        assert!(command(&s, None, name, &request(json!({"path":"a.json"}), 1)).is_err());
    }
    assert_eq!(s.current().0, 1);
    assert!(s.unsaved().is_empty());
}

#[cfg(feature = "native-smoke")]
#[path = "support/published.rs"]
mod published;

#[cfg(feature = "native-smoke")]
mod choices {
    use super::*;
    use std::{cell::Cell, fs, time::Duration};
    use swbpipe_app::DocumentChoice as ModelChoice;
    use swbpipe_case_solving::{PreviewSolverMode, solve_straight_model};

    static FILES: std::sync::Mutex<()> = std::sync::Mutex::new(());

    struct Folder(PathBuf);
    impl Folder {
        fn new() -> Self {
            let mut random = [0; 16];
            getrandom::fill(&mut random).unwrap();
            let path =
                std::env::temp_dir().join(format!("work-{:032x}", u128::from_ne_bytes(random)));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn file(&self) -> PathBuf {
            self.0.join("A Δ model.json")
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn packet(revision: u64) -> String {
        request(json!({}), revision).to_string()
    }

    fn solve(session: &Session<'_, ()>) -> (String, u64, String) {
        let (revision, model) = session.current();
        let updates = session.subscribe();
        let call = request(json!({"mode":"sparse_interactive"}), revision);
        let job = command(session, None, "solve", &call).unwrap();
        for event in ["progress", "outcome"] {
            let update = updates.recv_timeout(Duration::from_secs(20)).unwrap();
            assert_eq!(update["revision"], revision);
            assert_eq!(update["event"], event);
            if event == "outcome" {
                assert_eq!(update["report"]["job_id"], job["job_id"]);
                assert_eq!(update["report"]["state"], "completed");
                assert_eq!(update["current"], true);
                let id = job["job_id"].as_str().unwrap();
                let pid = update["report"]["resource"]["worker_pid"].as_u64().unwrap();
                assert_ne!(pid, std::process::id() as u64);
                let answer =
                    solve_straight_model(&model, PreviewSolverMode::SparseInteractive).unwrap();
                let publication = serde_json::to_string(&answer).unwrap();
                let bytes = session.solved(id, revision).unwrap();
                published::compare(&bytes, &publication, published::kinds());
                assert!(!answer.results.is_empty());
                return (id.to_owned(), pid, publication);
            }
        }
        unreachable!()
    }

    #[test]
    fn the_file_holds_the_input_and_a_fresh_session_must_solve_it_again() {
        let _guard = FILES.lock().unwrap_or_else(|failure| failure.into_inner());
        let list = catalogue();
        let folder = Folder::new();
        let path = folder.file();
        let first = start(&list, properties());
        let who = first.begin("test", "R").unwrap();
        command(&first, Some(&who), "apply_changes", &construction()).unwrap();
        let (revision, built) = first.current();
        let (id, pid, before) = solve(&first);
        let recorded = Work::Solve(id.clone());
        let solve_stamp = first.unsaved()[&recorded];
        let stamp = first.acknowledged(Work::Pack).unwrap();
        let saved = first
            .native_smoke_document(SAVE, &packet(revision), &|choice| {
                assert_eq!(choice, ModelChoice::Save);
                Ok(Some(path.clone()))
            })
            .unwrap();
        assert_eq!(saved["revision"], revision);
        assert_eq!(saved["file"]["state"], built.state_id());
        assert_eq!(saved["file"]["sha256"], built.state_id());
        assert_eq!(saved["file"]["name"], "A Δ model.json");
        assert_eq!(saved["file"]["bytes"], built.stored().len());
        assert_eq!(saved["durability"], "synced");
        assert_eq!(saved["replaced"], false);
        let pending = first.unsaved();
        let refusal = first
            .native_smoke_document(SAVE, &packet(revision), &|_| Ok(Some(path.clone())))
            .unwrap_err();
        assert!(
            refusal.contains("Use Save As and choose a new name"),
            "{refusal}"
        );
        assert_eq!(first.unsaved(), pending);
        assert_eq!(fs::read(&path).unwrap(), built.stored().as_bytes());
        let copy = folder.0.join("Another Δ model.json");
        let again = first
            .native_smoke_document(SAVE, &packet(revision), &|_| Ok(Some(copy.clone())))
            .unwrap();
        let mut expected = saved["file"].clone();
        expected["name"] = json!("Another Δ model.json");
        assert_eq!(again["file"], expected);
        assert_eq!(again["replaced"], false);
        assert_eq!(again["durability"], "synced");
        assert_eq!(fs::read(copy).unwrap(), built.stored().as_bytes());
        assert_eq!(
            first.unsaved().into_iter().collect::<Vec<_>>(),
            [(Work::Pack, stamp), (recorded, solve_stamp)]
        );
        assert_eq!(fs::read(&path).unwrap(), built.stored().as_bytes());
        published::compare(
            &first.solved(&id, revision).unwrap(),
            &before,
            published::kinds(),
        );
        drop(who);
        drop(first);
        let reopened = start(&list, swbpipe_app::blank());
        let messages = reopened.subscribe();
        let opening = reopened
            .native_smoke_document(OPEN, &packet(1), &|choice| {
                assert_eq!(choice, ModelChoice::Open { unsaved: false });
                Ok(Some(path.clone()))
            })
            .unwrap();
        assert_eq!(opening["file"], saved["file"]);
        assert_eq!(opening["revision"], 2);
        let view = messages.try_recv().unwrap();
        assert_eq!(view["event"], "view");
        assert_eq!(view["opened_at"], 2);
        assert_eq!(view["view"]["state"], built.state_id());
        assert_eq!(view["view"]["revision"], 2);
        assert!(messages.try_recv().is_err());
        assert!(reopened.solved(&id, revision).is_err());
        assert!(reopened.unsaved().is_empty());
        let (_, after) = reopened.current();
        assert_eq!(after.stored(), built.stored());
        assert_eq!(
            after.straight_static_input().unwrap(),
            built.straight_static_input().unwrap()
        );
        let (next, worker, output) = solve(&reopened);
        assert_ne!(next, id);
        assert_ne!(worker, pid);
        assert_eq!(output, before);
    }

    #[test]
    fn opening_retires_the_old_preview_and_the_old_assistant_request_without_clearing_pack_work() {
        let _guard = FILES.lock().unwrap_or_else(|failure| failure.into_inner());
        let list = catalogue();
        let dir = Folder::new();
        let s = start(&list, properties());
        swbpipe_project_store::save(&dir.file(), &properties()).unwrap();
        command(&s, None, "apply_changes", &construction()).unwrap();
        let (id, _, _) = solve(&s);
        let old = s.begin("test", "R").unwrap();
        let token = s.acknowledged(Work::Pack).unwrap();
        let messages = s.subscribe();
        let answer = s
            .native_smoke_document(OPEN, &packet(2), &|choice| {
                assert_eq!(choice, ModelChoice::Open { unsaved: true });
                Ok(Some(dir.file()))
            })
            .unwrap();
        assert_eq!(answer["revision"], 3);
        assert!(old.tools().is_err());
        let received: Vec<_> = messages.try_iter().collect();
        assert_eq!(received.len(), 3);
        assert_eq!(received[0]["event"], "ended");
        assert_eq!(received[0]["reason"], "Opened another model");
        assert_eq!(
            received[1],
            json!({"event":"preview_discarded","revision":2,"current":false,"solve":id})
        );
        assert_eq!(received[2]["event"], "view");
        assert_eq!(received[2]["opened_at"], 3);
        assert_eq!(received[2]["view"]["revision"], 3);
        assert_eq!(received[2]["view"]["state"], properties().state_id());
        assert_eq!(
            s.unsaved().into_iter().collect::<Vec<_>>(),
            [(Work::Pack, token)]
        );
        assert!(s.solved(&id, 2).is_err());
        assert!(command(&s, None, "solve_status", &request(json!({"solve":id}), 3)).is_err());
        assert_eq!(s.current().1.stored(), properties().stored());
        assert!(s.begin("next", "R").is_ok());
        let mut edit = construction();
        edit["expected"]["model"] = json!(3);
        command(&s, None, "apply_changes", &edit).unwrap();
        let edited = messages.try_iter().find(|m| m["event"] == "view").unwrap();
        assert_eq!(edited["view"]["revision"], 4);
        assert_eq!(edited["opened_at"], 3);
    }

    #[test]
    fn model_and_result_choices_cannot_overlap_or_outlive_the_open_model() {
        let _guard = FILES.lock().unwrap_or_else(|failure| failure.into_inner());
        let list = catalogue();
        let dir = Folder::new();
        swbpipe_project_store::save(&dir.file(), &properties()).unwrap();
        let s = start(&list, properties());
        command(&s, None, "apply_changes", &construction()).unwrap();
        let (job, _, _) = solve(&s);
        let table = request(
            json!({"solve":job,"revision":2,"units":"si",
        "query":{"offset":0,"limit":2}}),
            2,
        );
        let page = command(&s, None, "prepare_result_table", &table).unwrap();
        let csv = request(
            json!({"solve":job,"revision":2,"selection":page["selection"]}),
            2,
        )
        .to_string();
        let export = "save_result_table";
        let never_model =
            |_| -> Result<Option<PathBuf>, String> { panic!("unexpected model chooser") };
        let never_csv = || -> Result<Option<PathBuf>, String> { panic!("unexpected CSV chooser") };
        assert!(s.native_smoke_document(export, &csv, &never_model).is_err());
        for name in [OPEN, SAVE] {
            s.native_smoke_document(name, &packet(2), &|_| {
                let result = s.native_smoke_save_table(&csv, &never_csv);
                assert_eq!(result.unwrap_err(), "A file choice is already in progress");
                Ok(None)
            })
            .unwrap();
            s.native_smoke_save_table(&csv, &|| {
                let model = s.native_smoke_document(name, &packet(2), &never_model);
                assert!(model.unwrap_err().contains("already in progress"));
                Ok(None)
            })
            .unwrap();
        }
        s.native_smoke_document(OPEN, &packet(2), &|_| Ok(Some(dir.file())))
            .unwrap();
        assert_eq!(s.current().0, 3);
        assert_eq!(
            s.native_smoke_save_table(&csv, &never_csv).unwrap_err(),
            "Open a table before saving"
        );
        assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 1);
    }

    #[test]
    fn names_and_contents_cannot_be_supplied_by_the_page_or_the_assistant() {
        let list = catalogue();
        let s = start(&list, properties());
        let who = s.begin("test", "R").unwrap();
        let tools = who.tools().unwrap();
        let commands = s.window_commands();
        let never = |_| -> Result<Option<PathBuf>, String> { panic!("unexpected file choice") };
        for name in [OPEN, SAVE] {
            assert_eq!(commands[name]["layers"], json!(["window"]));
            assert_eq!(commands[name]["arguments"], json!({}));
            assert!(!tools.contains_key(name));
            assert!(
                who.call(name, &packet(1))
                    .unwrap_err()
                    .contains("Unknown or unavailable")
            );
            assert_eq!(
                s.window(name, &packet(1)).unwrap_err(),
                "Use the window to choose a model file"
            );
            for args in [
                json!({"path":"/tmp/untrusted"}),
                json!({"bytes":"arbitrary"}),
                json!({"model":{}}),
            ] {
                let input = request(args, 1).to_string();
                assert!(s.native_smoke_document(name, &input, &never).is_err());
                assert!(who.call(name, &input).is_err());
            }
            assert!(s.native_smoke_document(name, &packet(0), &never).is_err());
            let called = Cell::new(0);
            let cancelled = s
                .native_smoke_document(name, &packet(1), &|_| {
                    called.set(called.get() + 1);
                    assert_eq!(s.current().0, 1);
                    assert_eq!(
                        s.native_smoke_document(SAVE, &packet(1), &never)
                            .unwrap_err(),
                        "A file choice is already in progress"
                    );
                    Ok(None)
                })
                .unwrap();
            assert_eq!(cancelled, Value::Null);
            assert_eq!(called.get(), 1);
            assert_eq!(
                s.native_smoke_document(name, &packet(1), &|_| Err("choice failed".into()))
                    .unwrap_err(),
                "choice failed"
            );
        }
        assert!(who.tools().is_ok());
        assert!(s.unsaved().is_empty());
    }

    #[test]
    fn a_late_chooser_cannot_replace_or_mark_saved_a_newer_state() {
        let _guard = FILES.lock().unwrap_or_else(|failure| failure.into_inner());
        let list = catalogue();
        let dir = Folder::new();
        swbpipe_project_store::save(&dir.file(), &properties()).unwrap();
        for name in [OPEN, SAVE] {
            let s = start(&list, properties());
            let result = s.native_smoke_document(name, &packet(1), &|_| {
                command(&s, None, "apply_changes", &construction()).unwrap();
                Ok(Some(dir.file()))
            });
            assert!(
                result
                    .unwrap_err()
                    .contains("The model was edited while you were choosing a file.")
            );
            assert_eq!(s.current().0, 2);
            assert!(s.current().1.get("pull").is_some());
            let before = s.current().1.stored().to_owned();
            let result = s.native_smoke_document(name, &packet(2), &|_| {
                s.acknowledged(Work::Model).unwrap();
                Ok(Some(dir.file()))
            });
            let mut reason =
                "The model was edited while you were choosing a file. Choose it again.".to_owned();
            reason.push_str(if name == OPEN {
                "\nThe open work is unchanged."
            } else {
                "\nNothing was saved. Any earlier file is as it was."
            });
            assert_eq!(result.unwrap_err(), reason);
            assert!(s.unsaved().contains_key(&Work::Model));
            assert_eq!(s.current().1.stored(), before);
            assert_eq!(
                fs::read(dir.file()).unwrap(),
                properties().stored().as_bytes()
            );
            let broken = dir.0.join("malformed.json");
            fs::write(&broken, b"{}").unwrap();
            assert!(
                s.native_smoke_document(OPEN, &packet(2), &|_| Ok(Some(broken.clone())))
                    .is_err()
            );
            assert!(
                s.native_smoke_document(SAVE, &packet(2), &|_| Ok(Some(dir.0.clone())))
                    .is_err()
            );
            assert_eq!(s.current().1.stored(), before);
            assert!(s.unsaved().contains_key(&Work::Model));
        }
    }

    #[test]
    fn opening_during_a_solve_frees_the_old_result_without_announcing_it_as_the_new_model() {
        use std::sync::{Mutex, mpsc};
        let _guard = FILES.lock().unwrap_or_else(|failure| failure.into_inner());
        let dir = Folder::new();
        swbpipe_project_store::save(&dir.file(), &properties()).unwrap();
        let list = catalogue();
        let (started, wait) = mpsc::channel();
        let (resume, signal) = mpsc::channel();
        let signal = Mutex::new(signal);
        let launcher = jobs().receive(move |revision| {
            started.send(revision).unwrap();
            let _ = signal.lock().unwrap().recv_timeout(Duration::from_secs(20));
        });
        let s = Session::open(
            &list,
            properties(),
            (),
            Default::default(),
            launcher,
            Bindings::default(),
        )
        .unwrap();
        command(&s, None, "apply_changes", &construction()).unwrap();
        let events = s.subscribe();
        let request = request(json!({"mode":"sparse_interactive"}), 2);
        let started = command(&s, None, "solve", &request).unwrap();
        assert_eq!(wait.recv_timeout(Duration::from_secs(20)).unwrap(), 2);
        assert_eq!(
            events.recv_timeout(Duration::from_secs(20)).unwrap()["event"],
            "progress"
        );
        let opened = s
            .native_smoke_document(OPEN, &packet(2), &|_| Ok(Some(dir.file())))
            .unwrap();
        assert_eq!(opened["revision"], 3);
        let discarded = events.try_recv().unwrap();
        assert_eq!(discarded["event"], "preview_discarded");
        assert_eq!(discarded["solve"], started["job_id"]);
        assert_eq!(events.try_recv().unwrap()["event"], "view");
        resume.send(()).unwrap();
        assert!(s.solved(started["job_id"].as_str().unwrap(), 2).is_err());
        assert!(events.recv_timeout(Duration::from_millis(180)).is_err());
        assert_eq!(s.request_close(CloseKind::Window), CloseDecision::Proceed);
        assert_eq!(
            s.native_smoke_document(OPEN, &packet(3), &|_| panic!("closed"))
                .unwrap_err(),
            "The application is closing"
        );
    }

    #[test]
    fn the_study_opens_over_an_empty_session_and_supplies_only_the_explicit_properties() {
        let list = catalogue();
        let s = start(&list, swbpipe_app::blank());
        let (_, blank) = s.current();
        assert!(blank.records().records.is_empty());
        assert!(blank.records().project.fields.is_empty());
        let folder = Folder::new();
        let path = folder.file();
        let fixture = fs::read(root().join("tests/fixtures/cantilever-properties.json")).unwrap();
        fs::write(&path, &fixture).unwrap();
        let response = s
            .native_smoke_document(OPEN, &packet(1), &|choice| {
                assert_eq!(choice, ModelChoice::Open { unsaved: false });
                Ok(Some(path.clone()))
            })
            .unwrap();
        assert_eq!(fs::read(path).unwrap(), fixture);
        assert_eq!(response["revision"], 2);
        let (revision, opened) = s.current();
        let input = opened.records();
        assert_eq!(input.records.len(), 2);
        let fields = |item: &str| {
            opened
                .get(item)
                .unwrap()
                .fields
                .keys()
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(fields("study"), ["pressure_treatment", "shear_model", "up"]);
        assert_eq!(
            fields("material"),
            ["constitutive_basis", "elastic_modulus", "poisson_ratio"]
        );
        assert_eq!(
            fields("section"),
            ["corrosion_allowance", "outside_diameter", "wall_thickness"]
        );
        assert_eq!(
            input
                .records
                .iter()
                .map(|r| r.kind.as_str())
                .collect::<Vec<_>>(),
            ["material", "section"]
        );
        assert_eq!(input.project.text("up"), Some("+Z"));
        assert_eq!(
            input.project.text("pressure_treatment"),
            Some("exact_pressure_v3")
        );
        assert_eq!(input.project.text("shear_model"), Some("euler_bernoulli"));
        assert_eq!(
            opened.get("material").unwrap().text("constitutive_basis"),
            Some("homogeneous_isotropic_E_nu_v1")
        );
        for (item, field, number, unit) in [
            ("material", "elastic_modulus", 200.0, "GPa"),
            ("material", "poisson_ratio", 0.3, "1"),
            ("section", "outside_diameter", 200.0, "mm"),
            ("section", "wall_thickness", 10.0, "mm"),
            ("section", "corrosion_allowance", 0.0, "mm"),
        ] {
            let quantity = opened.get(item).unwrap().quantity(field).unwrap();
            assert_eq!((quantity.value, quantity.unit.as_str()), (number, unit));
        }
        assert!(opened.straight_static_input().is_err());
        let mut changes = construction();
        changes["expected"]["model"] = json!(revision);
        command(&s, None, "apply_changes", &changes).unwrap();
        // Why: The fixture states the beam theory used by the hand calculation. The solver cannot infer it.
        let mut unstated = s.current().1.records().clone();
        unstated.project.fields.remove("shear_model").unwrap();
        let missing = Model::from_records(unstated).unwrap();
        assert_eq!(
            missing.straight_static_input().unwrap_err(),
            "project[study].shear_model is missing"
        );
        let (_, _, actual) = solve(&s);
        assert!(actual.contains("result:disp:tip:uy"));
        let (_, new) = start(&list, swbpipe_app::blank()).current();
        assert_eq!(new.stored(), blank.stored());
    }
}

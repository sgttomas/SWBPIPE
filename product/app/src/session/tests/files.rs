//! Replacing the native document must be atomic even if a previous job finishes during cancellation.
use super::*;
use crate::services::{DocumentFile, Opened, Prompt, Snapshot, SourceDialog};

const REPLACE: DocumentFile = DocumentFile::Replace(
    SourceDialog {
        title: "Read local sample",
        filter: "Document",
        extension: "json",
        warning: "Replace sample?",
        act: "Reading a sample",
        unavailable: "Use the window",
    },
    |path, _| {
        assert_eq!(path, std::path::Path::new("chosen.json"));
        Ok(Opened {
            project: swbpipe_project_store::Project::new().unwrap(),
            snapshot: Snapshot { model: blank() },
            receipt: Default::default(),
        })
    },
);

fn replace<D: Document + Serialize>(
    session: &Session<'_, D>,
    revision: u64,
    dirty: bool,
) -> Result<Value, String> {
    session.document_file(
        session.state(),
        REPLACE,
        Some(revision),
        Some(&|prompt| {
            let Prompt::Open { loss, .. } = prompt else {
                panic!("Expected a source")
            };
            assert_eq!(loss.any(), dirty);
            Ok(Some("chosen.json".into()))
        }),
    )
}

#[test]
fn a_worker_finishing_during_model_replacement_cannot_announce_an_abandoned_solve() {
    let (submit, waiting) = mpsc::channel();
    let spawn: SpawnFn = Arc::new(move |job| {
        submit.send(job).unwrap();
        Ok(())
    });
    let mut jobs = SolveJobRegistry::with_hooks(
        MemoryPool::new(ScriptedHost::normal()),
        Arc::new(Reply),
        spawn,
    );
    // Why: Run the actual queued task as soon as the reset wakes it, before the picker returns.
    let waiting = Mutex::new(waiting);
    jobs.after_disposal = Some(Arc::new(move || {
        if let Ok(job) = waiting.lock().unwrap().try_recv() {
            let (finished, done) = mpsc::channel();
            std::thread::spawn(move || {
                job();
                finished.send(()).unwrap();
            });
            done.recv_timeout(Duration::from_secs(10)).unwrap();
        }
    }));
    let list = Capabilities::installed().unwrap();
    let session = build(&list, jobs);
    let events = session.subscribe();
    let id = solve(&session);
    assert_eq!(events.try_recv().unwrap()["event"], "progress");
    let opened = replace(&session, 2, true).unwrap();
    assert_eq!(opened["revision"], 3);
    let abandoned = session.0.jobs.status(&id).unwrap();
    assert!(abandoned.cancellation_requested);
    assert_eq!(abandoned.state, "cancelled");
    assert!(!abandoned.result_available);
    assert_eq!(abandoned.resource.worker_pid, None);
    let sent: Vec<_> = events.try_iter().collect();
    assert_eq!(
        sent.iter()
            .map(|event| event["event"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["preview_discarded", "view"]
    );
    assert_eq!(sent[0]["solve"], id);
    assert_eq!(sent[1]["view"]["revision"], 3);
}

#[test]
fn opening_cannot_partly_reset_the_session_on_revision_exhaustion_or_pack_refusal() {
    use swbpipe_model_records::model::Entry;
    #[derive(Serialize)]
    struct Pack(bool);
    impl Clone for Pack {
        fn clone(&self) -> Self {
            Self(false)
        }
    }
    impl Document for Pack {
        fn write(&mut self, _: &str, _: &str, _: &BTreeMap<String, Entry>) -> Result<(), String> {
            unreachable!()
        }
        fn validate(&self) -> Result<(), String> {
            self.0
                .then_some(())
                .ok_or_else(|| "Invalid second document".into())
        }
    }
    let list = Capabilities::installed().unwrap();
    let s = Session::open(
        &list,
        blank(),
        Pack(true),
        Sources::default(),
        SolveJobRegistry::native().unwrap(),
        Bindings::new(),
    )
    .unwrap();
    let prior = s.current().1.state_id();
    let receiver = s.subscribe();
    for (revision, reason) in [
        (1, "Invalid second document"),
        (u64::MAX, "No further revision number is available"),
    ] {
        s.state().revision = revision;
        assert_eq!(
            replace(&s, revision, false).unwrap_err(),
            format!("{reason}\nThe open work is unchanged.")
        );
        assert_eq!(s.current().0, revision);
        assert_eq!(s.current().1.state_id(), prior);
        assert!(receiver.try_recv().is_err());
    }
}

#[test]
fn project_work_uses_the_session_pool_even_without_a_live_worker() {
    let list = Capabilities::installed().unwrap();
    let host = ScriptedHost::normal();
    let pool = MemoryPool::new(host.clone());
    let session = build(&list, SolveJobRegistry::new(pool.clone()).unwrap());
    let path = std::env::temp_dir().join(format!("project-grant-{}.swbpipe", std::process::id()));
    let save = || {
        session.window_with_dialog("save_project", &packet(json!({})), &|_| {
            Ok(Some(path.clone()))
        })
    };
    let initial = session.unsaved();
    host.set(|sample| sample.headroom_bytes = Some(1 << 20));
    assert!(save().unwrap_err().contains("saving the project"));
    assert!(!path.exists());
    assert_eq!(session.unsaved(), initial);
    assert_eq!(pool.reserved_total(), 0);
    host.set(|sample| sample.headroom_bytes = Some(1 << 30));
    save().unwrap();
    let before = session
        .window("read_project_history", &packet(json!({})))
        .unwrap();
    assert_eq!(before["states"].as_array().unwrap().len(), 1);
    let at = pool.reserved_total();
    let snapshot = session.checkpoint();
    assert!(pool.reserved_total() > at);
    let other = MemoryPool::new(ScriptedHost::normal());
    let copy = Session::resume(
        snapshot,
        SolveJobRegistry::new(other.clone()).unwrap(),
        Bindings::new(),
    )
    .unwrap();
    assert_eq!(pool.reserved_total(), at);
    assert!(other.reserved_total() > 0);
    assert_eq!(
        copy.window("read_project_history", &packet(json!({})))
            .unwrap(),
        before
    );
    drop(copy);
    assert_eq!(other.reserved_total(), 0);
    host.set(|sample| sample.headroom_bytes = Some(1 << 20));
    let snapshot = session.checkpoint();
    assert!(
        Session::resume(
            snapshot,
            SolveJobRegistry::new(other).unwrap(),
            Bindings::new()
        )
        .is_err()
    );
    assert!(
        session
            .window("read_project_history", &packet(json!({})))
            .is_err()
    );
    assert!(
        session
            .window_with_dialog("open_project", &packet(json!({})), &|_| Ok(Some(
                path.clone()
            )))
            .is_err()
    );
    host.set(|sample| sample.headroom_bytes = Some(1 << 30));
    assert_eq!(
        session
            .window("read_project_history", &packet(json!({})))
            .unwrap(),
        before
    );
    assert_eq!(session.current().0, 2);
    drop(session);
    assert_eq!(pool.reserved_total(), 0);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn a_document_refusal_reserves_each_copy_and_keeps_case_diagnostics_separate() {
    use swbpipe_results::reader::Builder;
    struct Blocked(String);
    impl WorkerLauncher for Blocked {
        fn command(&self) -> std::io::Result<Command> {
            let bytes = Builder::with_context(0, usize::MAX, self.0.clone())
                .unwrap()
                .finish()
                .unwrap();
            let mut command = Reply.command()?;
            command.arg("valid").arg(json!(bytes).to_string());
            Ok(command)
        }
    }
    let list = Capabilities::installed().unwrap();
    let seed = build(&list, SolveJobRegistry::native().unwrap());
    let mut model = seed.current().1.records().clone();
    let original = model
        .records
        .iter()
        .find(|r| r.kind == "case")
        .unwrap()
        .clone();
    for n in 1..128 {
        let mut extra = original.clone();
        extra.id = format!("extra-{n}");
        model.records.push(extra);
    }
    let model = Model::from_records(model).unwrap();
    let text = "No restraint. ".repeat(2300);
    let run = |general: bool, withheld: bool, short: bool| {
        let mut diagnostics = vec![
            json!({"severity":"warning","code":"NOTE","message":"A warning","affected_refs":["case"]}),
            json!({"severity":"blocking","code":"STOP","message":"Specific refusal","affected_refs":["case","tip"]}),
        ];
        if general {
            diagnostics.push(json!({"severity":"blocking","code":"STOP_ALL","message":text,"affected_refs":["root"]}));
        }
        if withheld {
            // Why: The short grant must refuse the copies of this message, even though this model has no combination.
            diagnostics.push(json!({"id":"diagnostic:combination:3:sum:load_combination_declared_difference_withheld",
                "severity":"warning","code":"WITHHELD","message":text,"affected_refs":["sum"]}));
        }
        let message = json!({"diagnostics":diagnostics,"status":{"mechanics":"MODEL_INCOMPLETE",
            "rule_check":"RULE_INPUTS_INCOMPLETE","professional_acceptance":"NOT_PROVIDED"}});
        let pool = MemoryPool::new(ScriptedHost::normal());
        let budget = pool.clone();
        let jobs = SolveJobRegistry::new(pool.clone())
            .unwrap()
            .process(Arc::new(Blocked(message.to_string())))
            .receive(move |_| {
                // Why: The admitted worker retains its budget. The next interactive grant uses this one.
                if short {
                    budget
                        .configure(budget.settings().0, 3 << 20, false)
                        .unwrap();
                }
            });
        let s = Session::open(
            &list,
            model.clone(),
            (),
            Sources::default(),
            jobs,
            Bindings::new(),
        )
        .unwrap();
        let events = s.subscribe();
        let input = request(json!({"mode":MODE}), 1);
        let job = s.window("solve", &input.to_string()).unwrap();
        let id = job["job_id"].as_str().unwrap();
        let event = || wait_for_job(&s, id, &events, Duration::from_secs(20));
        assert_eq!(event()["event"], "progress");
        let report = &event()["report"];
        if short {
            assert_eq!(report["state"], "refused", "{report}");
            assert!(
                report["error_message"]
                    .as_str()
                    .is_some_and(|e| e.contains("recorded case messages")),
                "{report}"
            );
            assert!(s.unsaved().is_empty());
            assert!(s.solved(id, 1).is_err());
            assert_eq!(pool.reserved_total(), 0);
            return;
        }
        assert_eq!(report["state"], "completed", "{report}");
        let query = request(json!({}), 1);
        let history = s
            .window("read_project_history", &query.to_string())
            .unwrap();
        let cases = history["states"][0]["solves"][0]["cases"]
            .as_array()
            .unwrap();
        assert_eq!(cases.len(), 128);
        for case in cases {
            let end = &case["result"];
            assert_eq!(end["end"], "not_solved");
            if case["id"] == "case" {
                assert_eq!(end["reason"], "Specific refusal");
                assert_eq!(end["places"], json!(["case", "tip"]));
            } else if general {
                assert_eq!(end["reason"], text);
                assert_eq!(end["places"], json!(["root"]));
            } else {
                assert!(
                    end["reason"]
                        .as_str()
                        .unwrap()
                        .contains("Another case blocked")
                );
                assert_eq!(end["places"], json!([case["id"]]));
            }
        }
    };
    run(false, false, false);
    run(true, false, true);
    run(true, false, false);
    run(false, true, true);
}

fn record_original(list: &Capabilities, session: &Session<'_, ()>) {
    use swbpipe_case_solving::{PreviewSolverMode, solve_straight_model};
    use swbpipe_project_store::{NewSolve, Solver};
    use swbpipe_results::reader::{Frame, Held as Results, Identity};

    let (revision, model) = session.current();
    let state = model.state_id();
    let result = solve_straight_model(&model, PreviewSolverMode::SparseInteractive).unwrap();
    let frame = Frame::open(crate::publication::encode(result, usize::MAX).unwrap()).unwrap();
    let identity = Identity {
        solve: "original".into(),
        state: state.clone(),
        revision,
    };
    let table = Results::new(identity, frame, list.kinds.clone()).unwrap();
    let project = session.state().project().unwrap();
    project
        .record_solved_state(
            NewSolve {
                state: &state,
                model: &model,
                table: &table,
                mode: MODE,
                solver: Solver::Person,
                build: env!("CARGO_PKG_VERSION"),
                cases: vec![],
            },
            &session.0.jobs,
        )
        .unwrap();
}

#[test]
fn recorded_drawing_releases_the_model_group_and_reply_on_success_and_refusal() {
    let list = Capabilities::installed().unwrap();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let jobs = SolveJobRegistry::new(pool.clone()).unwrap();
    let session = build(&list, jobs.clone());
    record_original(&list, &session);
    let state = session.current().1.state_id();
    let source = json!({"solve":"original","state":state,"revision":2});
    let mut page = source.clone();
    page["query"] = json!({"offset":0,"limit":1,"filter":{"ids":["result:disp:tip:uy"]}});
    let page = session.window("read_project_page", &packet(page)).unwrap();
    let row = &page["rows"][0];
    assert_eq!(row["row"]["entity_ref"], "tip");
    let mut args = source;
    args["ordinal"] = row["ordinal"].clone();
    args["id"] = row["row"]["id"].clone();
    let before = pool.reserved_total();
    let settings = pool.settings();
    let actor = session.begin("drawing", "R").unwrap();
    let name = "read_project_drawing";
    assert!(actor.reads_project(name) && session.blocking_command(name));
    for query in [
        json!({"view":"geometry"}),
        json!({"view":"group","basis":row["row"]["basis_ref"],"kind":row["row"]["kind"]}),
    ] {
        args["query"] = query;
        let raw = packet(args.clone());
        let expected = session.window(name, &raw).unwrap();
        assert_eq!(pool.reserved_total(), before);
        // Why: The model now shares two 2 MiB caches with the reader. Give that room to another operation.
        pool.configure(15 << 20, 15 << 20, false).unwrap();
        let other = pool.acquire_interactive(4 << 20).unwrap();
        let reason = actor.call(name, &raw).unwrap_err();
        drop(other);
        assert!(reason.contains("drawing buffer") && reason.contains("PoolExhausted"), "{reason}");
        assert_eq!(pool.reserved_total(), before);
        pool.configure(settings.0, settings.1, false).unwrap();
        assert_eq!(actor.call(name, &raw).unwrap(), expected);
        assert_eq!(pool.reserved_total(), before);
    }
    actor.end("Stop inspecting").unwrap();
    assert!(actor.call(name, &packet(args)).is_err());
    assert_eq!(pool.reserved_total(), before);
}

#[test]
fn a_historical_page_needs_room_for_its_rows_and_the_model_lending_their_names() {
    use swbpipe_project_store::Need;
    let list = Capabilities::installed().unwrap();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let jobs = SolveJobRegistry::new(pool.clone()).unwrap();
    let session = build(&list, jobs.clone());
    let (revision, model) = session.current();
    let state = model.state_id();
    record_original(&list, &session);
    let project = session.state().project().unwrap();
    let args = packet(json!({"solve":"original","state":state,"revision":revision,
        "query":{"offset":0,"limit":64}}));
    let page = || session.window("read_project_page", &args);
    // Why: First reading verifies the solve separately, before the two overlapping grants.
    let expected = page().unwrap();
    assert_eq!(expected["names"]["tip"]["kind"], "node");
    let before = pool.reserved_total();
    let model_bytes = project
        .with_model(&state, &jobs, |source| {
            assert_eq!(source.stored(), model.stored());
            pool.reserved_total() - before
        })
        .unwrap();
    let page_bytes = project
        .table("original")
        .unwrap()
        .price(&Need::Rows(64))
        .unwrap();
    let input = admit_raw(&jobs, args.as_bytes()).unwrap().bytes();
    assert!(model_bytes > 0 && page_bytes > 0);
    let combined = before + input + page_bytes + model_bytes;
    pool.configure(combined - 1, combined - 1, false).unwrap();
    let refusal = page().unwrap_err();
    assert!(
        refusal.contains("a model") && refusal.contains("PoolExhausted"),
        "{refusal}"
    );
    assert_eq!(pool.reserved_total(), before);
    pool.configure(combined, combined, false).unwrap();
    assert_eq!(page().unwrap(), expected);
    assert_eq!(pool.reserved_total(), before);
}

#[test]
fn selection_and_stop_keep_working_during_recording_and_final_admission_is_atomic() {
    use std::time::Instant;
    let list = Capabilities::installed().unwrap();
    for act in ["cancel", "stop-window", "stop-quit", "close", "replace", "retention", "save"] {
        let (ready, staged) = mpsc::channel();
        let (resume, wait) = mpsc::channel();
        let wait = Mutex::new(wait);
        let mut jobs = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal()))
            .unwrap()
            .process(Arc::new(Reply));
        let limit = Duration::from_secs(10);
        jobs.before_record_commit = Some(Arc::new(move || {
            ready.send(()).unwrap();
            let _ = wait.lock().unwrap().recv_timeout(limit);
        }));
        let session = build(&list, jobs.clone());
        let actor = session.begin("record", "R").unwrap();
        let events = session.subscribe();
        let receipt = session
            .window("solve", &packet(json!({"mode":MODE})))
            .unwrap();
        let id = receipt["job_id"].as_str().unwrap();
        assert_eq!(events.recv_timeout(limit).unwrap()["event"], "progress");
        staged.recv_timeout(limit).unwrap();
        let start = Instant::now();
        let project = session.state().project().unwrap();
        let selected = packet(json!({"record":"tip","revision":2}));
        let mut selection = Vec::new();
        for _ in 0..100 {
            let click = Instant::now();
            let reply = session.window("read_record", &selected).unwrap();
            assert_eq!(reply["record"]["id"], "tip");
            selection.push(click.elapsed());
        }
        selection.sort_unstable();
        println!(
            "{act} selection p95 {:?}, max {:?}",
            selection[94], selection[99]
        );
        assert!(selection[94] < Duration::from_millis(100));
        session
            .window("stop_request", &packet(json!(actor.key())))
            .unwrap();
        assert_eq!(events.recv_timeout(limit).unwrap()["event"], "ended");
        assert!(actor.tools().is_err());
        assert_eq!(jobs.status(id).unwrap().state, "running");
        assert!(session.solved(id, 2).is_err());
        assert!(!session.unsaved().contains_key(&Work::Solve(id.into())));
        assert!(start.elapsed() < limit);
        assert!(session.blocking_command("read_project_page"));
        assert!(session.blocking_command("read_project_history"));
        assert!(!session.blocking_command("read_record"));
        match act {
            "cancel" | "stop-window" | "stop-quit" => {
                let close = match act {
                    "stop-window" => Some(CloseKind::Window),
                    "stop-quit" => Some(CloseKind::Quit),
                    _ => None,
                };
                if let Some(kind) = close {
                    assert!(session.saved(&Work::Model, session.unsaved()[&Work::Model]));
                    assert!(session.unsaved().is_empty());
                    let question = session.close_question(kind).unwrap();
                    assert_eq!(session.answer_close(question.attempt, false), CloseAnswer::Keep);
                }
                let token = receipt["backend_cancellation_token"].as_str().unwrap();
                assert!(jobs.cancel(id, token).unwrap().accepted);
                if let Some(kind) = close {
                    // Why: Stop has been accepted but the worker has not returned yet.
                    assert_eq!(jobs.status(id).unwrap().state, "running");
                    assert!(session.close_question(kind).is_none());
                    assert!(session.closed());
                }
            }
            "close" => {
                assert!(session.saved(&Work::Model, session.unsaved()[&Work::Model]));
                let CloseDecision::Ask {
                    request_id,
                    attempt,
                    ..
                } = session.request_close(CloseKind::Window)
                else {
                    panic!("the solve being recorded was not guarded")
                };
                assert_eq!(
                    session.resolve_close(request_id, attempt, true),
                    Some(CloseKind::Window)
                );
            }
            "replace" => {
                replace(&session, 2, true).unwrap();
                assert_eq!(session.current().0, 3);
            }
            "retention" => {
                let state = session.current().1.state_id();
                for _ in 0..crate::memory_pool::MAX_RETAINED_RESULTS {
                    let frame =
                        swbpipe_results::reader::Builder::with_context(0, 1024, "{}".into())
                            .unwrap()
                            .finish()
                            .unwrap();
                    jobs.supply_table(2, state.clone(), frame).unwrap();
                }
            }
            "save" => {
                let (chosen, choosing) = mpsc::channel();
                let path =
                    std::env::temp_dir().join(format!("competing-{}.swbpipe", std::process::id()));
                std::thread::scope(|scope| {
                    let saving = scope.spawn(|| {
                        session.window_with_dialog("save_project", &packet(json!({})), &|_| {
                            chosen.send(()).unwrap();
                            Ok(Some(path.clone()))
                        })
                    });
                    choosing.recv_timeout(limit).unwrap();
                    assert_eq!(
                        session.window("read_record", &selected).unwrap()["record"]["id"],
                        "tip"
                    );
                    resume.send(()).unwrap();
                    assert_eq!(
                        saving.join().unwrap().unwrap_err(),
                        "A solve finished while you were choosing a file. Choose it again.\n\
                         Nothing was saved. Any earlier file is as it was."
                    );
                });
                assert!(!path.exists());
                let event = events.recv_timeout(limit).unwrap();
                assert_eq!(event["report"]["state"], "completed");
                assert!(session.unsaved().contains_key(&Work::Solve(id.into())));
                assert_eq!(project.history(&jobs).unwrap()[0].solves[0].solve, id);
                session
                    .window_with_dialog("save_project", &packet(json!({})), &|_| {
                        Ok(Some(path.clone()))
                    })
                    .unwrap();
                assert!(session.unsaved().is_empty());
                std::fs::remove_file(path).unwrap();
                continue;
            }
            _ => unreachable!(),
        }
        resume.send(()).unwrap();
        if act != "replace" {
            let outcome = events.recv_timeout(limit).unwrap();
            let expected = if matches!(act, "cancel" | "stop-window" | "stop-quit") {
                "cancelled"
            } else {
                "refused"
            };
            assert_eq!(outcome["report"]["state"], expected);
            if act == "retention" {
                assert!(
                    outcome["report"]["resource_refusal"].is_object(),
                    "{outcome}"
                );
            }
        }
        assert!(project.history(&jobs).unwrap().is_empty());
        assert!(session.solved(id, 2).is_err());
        assert!(!session.unsaved().contains_key(&Work::Solve(id.into())));
    }
}

#[test]
fn a_running_solve_is_named_before_it_is_lost_and_keeping_the_work_lets_it_finish() {
    let list = Capabilities::installed().unwrap();
    for (name, act) in [
        ("open_project", "Opening another project"),
        ("open_model", "Opening another model"),
    ] {
        let (submit, waiting) = mpsc::channel();
        let spawn: SpawnFn = Arc::new(move |job| {
            submit.send(job).unwrap();
            Ok(())
        });
        let jobs = SolveJobRegistry::with_hooks(
            MemoryPool::new(ScriptedHost::normal()),
            Arc::new(Reply),
            spawn,
        );
        let session = build(&list, jobs);
        let events = session.subscribe();
        let ask = |revision: u64, answer: &dyn Fn(Option<String>) -> services::Choice| {
            let input = request(json!({}), revision).to_string();
            session.window_with_dialog(name, &input, &|prompt| {
                let Prompt::Open { dialog, loss } = prompt else {
                    panic!("Expected a source")
                };
                assert_eq!(dialog.act, act);
                answer(loss.sentence(dialog.act))
            })
        };
        let keep = |named: Option<&str>| {
            let answer = ask(2, &|question| {
                assert_eq!(question, named.map(|n| format!("{act} will discard {n}.")));
                // Why: A quit can arrive while this question is on the screen. It names the same loss.
                if let Some(named) = named {
                    let quit = session.close_question(CloseKind::Quit).unwrap();
                    assert_eq!(quit.text, format!("Quitting will discard {named}."));
                    assert_eq!(session.answer_close(quit.attempt, false), CloseAnswer::Keep);
                }
                Ok(None)
            });
            assert_eq!(answer.unwrap(), Value::Null);
        };
        keep(Some("unsaved model changes"));
        let id = solve(&session);
        keep(Some("unsaved model changes and a solve that is still running"));
        assert!(session.saved(&Work::Model, session.unsaved()[&Work::Model]));
        keep(Some("a solve that is still running"));
        assert!(!session.0.jobs.status(&id).unwrap().cancellation_requested);

        let unchanged = |reason: String, what: &str| {
            assert_eq!(
                reason,
                format!("{what} while you were choosing a file. Choose it again.\nThe open work is unchanged.")
            );
            assert_eq!(session.current().0, 2);
        };
        // Why: The person agreed to lose one solve and was never asked about the other.
        let second = std::cell::RefCell::new(String::new());
        let started = ask(2, &|_| {
            *second.borrow_mut() = solve(&session);
            Ok(Some("unread".into()))
        });
        unchanged(started.unwrap_err(), "A solve started");
        keep(Some("solves that are still running"));
        let finished = ask(2, &|_| {
            waiting.recv().unwrap()();
            Ok(Some("unread".into()))
        });
        unchanged(finished.unwrap_err(), "A solve finished");
        keep(Some("a recorded solve that is not saved and a solve that is still running"));
        waiting.recv().unwrap()();
        for job in [&id, &*second.borrow()] {
            assert_eq!(session.0.jobs.status(job).unwrap().state, "completed");
            assert!(session.solved(job, 2).is_ok());
        }
        keep(Some("recorded solves that are not saved"));

        let stopped = session.window("solve", &packet(json!({"mode":MODE}))).unwrap();
        let token = stopped["backend_cancellation_token"].as_str().unwrap();
        let stopped = stopped["job_id"].as_str().unwrap();
        assert!(session.0.jobs.cancel(stopped, token).unwrap().accepted);
        // Why: Stopping a solve already says that its result is not wanted.
        keep(Some("recorded solves that are not saved"));
        for (work, version) in session.unsaved() {
            session.saved(&work, version);
        }
        keep(None);
        assert!(events.try_iter().all(|event| event["event"] != "preview_discarded"));
    }
}

// Why: SQLite's memory high water belongs to the process. Run this only in an isolated allocator trial.
fn drawing_peak(session: &Session<'_, ()>, raw: &str, projection: &str) {
    use crate::memory_pool::ResourceRefusal;
    unsafe extern "C" {
        fn sqlite3_memory_used() -> i64;
        fn sqlite3_memory_highwater(reset: i32) -> i64;
    }

    let jobs = &session.0.jobs;
    let pool = jobs.pool();
    let before = pool.reserved_total();
    let settings = pool.settings();
    let read = |limit| {
        pool.configure(limit, limit, false).unwrap();
        let result = session.window("read_project_drawing", raw);
        assert_eq!(pool.reserved_total(), before);
        result
    };
    // Why: Successive refusals expose the actual overlapping leases without summing disjoint grants.
    let mut limit = before + 1;
    while let Err(reason) = read(limit) {
        let next = match jobs.pool_status().last_refusal {
            Some(ResourceRefusal::PoolExhausted {
                requested_bytes,
                reserved_bytes,
                ..
            }) => reserved_bytes + requested_bytes,
            Some(ResourceRefusal::IngressExceedsBudget { required_bytes, .. }) => required_bytes,
            _ => panic!("{reason}"),
        };
        assert!(next > limit && next <= settings.0, "{reason}");
        limit = next;
    }
    // Why: The model can release more cache space than the projection needs. Cut the pool at the actual request.
    struct Short<'a>(&'a SolveJobRegistry, &'a str);
    impl swbpipe_project_store::Memory for Short<'_> {
        fn reserve(&self, what: &str, bytes: u64) -> Result<Box<dyn swbpipe_project_store::Lease>, String> {
            if what == self.1 {
                let pool = self.0.pool();
                let limit = pool.reserved_total() + bytes - 1;
                pool.configure(limit, limit, false).unwrap();
            }
            self.0.reserve(what, bytes)
        }
    }
    {
        let catalogue = session.0.list;
        let name = "read_project_drawing";
        let binding = catalogue.implementations.get(name).unwrap();
        let services::Implementation::ReadProject(draw) = binding.implementation else { panic!() };
        let capability = catalogue.resolve(Layer::Window, name).unwrap();
        let request = Request::parse_with_integers(&capability, raw, binding.integers).unwrap();
        let mut reply = admit_raw(jobs, raw.as_bytes()).unwrap();
        let project = session.state().project().unwrap();
        let reason = draw(services::ProjectRead {
            reply: &mut reply,
            project: Some(&project),
            memory: &Short(jobs, projection),
            catalogue,
            revision: session.current().0,
        }, &request).unwrap_err();
        assert!(reason.contains(projection) && reason.contains("PoolExhausted"), "{reason}");
    }
    assert_eq!(pool.reserved_total(), before);
    let short = read(limit - 1).unwrap_err();
    assert!(
        short.contains("drawing reply") && short.contains("PoolExhausted"),
        "{short}"
    );

    assert!(matches!(
        jobs.pool_status().last_refusal,
        Some(ResourceRefusal::PoolExhausted { requested_bytes, reserved_bytes, .. })
            if requested_bytes + reserved_bytes == limit
    ));

    // SAFETY: These calls only sample and reset SQLite's own counters in this isolated process.
    let sqlite = unsafe {
        sqlite3_memory_highwater(1);
        sqlite3_memory_used()
    };
    pool.configure(limit, limit, false).unwrap();
    let (reply, heap) = crate::ingress::counting::measure(|| {
        session.window_with_reply("read_project_drawing", raw, &|_| unreachable!())
    });
    // SAFETY: This call only reads the high water of the same SQLite library.
    let high = unsafe { sqlite3_memory_highwater(0) };
    let sqlite = high.saturating_sub(sqlite).max(0) as u64;
    let grant = limit - before;
    println!(
        "{projection}: {grant} granted, {} Rust, {sqlite} SQLite, {} live at return",
        heap.peak_requested, heap.live_requested
    );
    assert!(heap.live_requested > 0 && heap.peak_requested + sqlite <= grant);
    let reply = reply.unwrap();
    assert_eq!(reply.value()["current"], false);
    assert!(heap.live_priced as u64 <= pool.reserved_total() - before);
    let (text, reservation) = reply.into_text(|_| 0).unwrap();
    assert_eq!(
        pool.reserved_total() - before,
        crate::ingress::allocation_envelope(text.len() as u64).unwrap()
    );
    drop((text, reservation));
    pool.configure(settings.0, settings.1, false).unwrap();
    assert_eq!(pool.reserved_total(), before);
}

#[test]
fn recorded_drawing_pages_cover_a_group_larger_than_one_reply_for_both_callers() {
    crate::allocation_trial::run(
        "session::tests::files::recorded_drawing_pages_cover_a_group_larger_than_one_reply_for_both_callers",
        trial_drawing_pages,
    );
}

fn trial_drawing_pages() {
    use swbpipe_project_store::{NewSolve, Solver};
    use swbpipe_results::reader::{Basis, Builder, Frame, Held as Results, Identity, Metadata};

    let list = Capabilities::installed().unwrap();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let jobs = SolveJobRegistry::new(pool.clone()).unwrap();
    let session = build(&list, jobs.clone());
    let (revision, model) = session.current();
    let state = model.state_id();
    let kind = "element_local_normal_stress_extreme";
    let basis = Basis::new("load_case", "case");
    let mut row = list.kinds.get(kind).unwrap().example.clone();
    row.entity_ref = "pipe".into();
    row.basis_ref = Some(basis.clone());
    // Why: The frame interns shared text, but each projected entry carries its own basis.
    row.metadata = Some(Metadata {
        component: "normal".into(),
        coordinate_system: "member".into(),
        location: "end_i".into(),
        basis: "section ".repeat(1024),
        sign_convention: "positive tension".into(),
    });
    let count = 1003;
    let mut frame = Builder::with_context(count + 1, usize::MAX, "{}".into()).unwrap();
    for i in 0..count {
        row.id = format!("stress:{i}");
        row.value = Some(i as f64 + 0.25);
        frame.push(row.clone()).unwrap();
    }
    row.id = "model-stress".into();
    row.basis_ref = None;
    row.component_body = Some(swbpipe_results::reader::ComponentBody {
        component_ref: "pipe".into(),
        stiffness_scale: 1.,
        section_role: "reference_pipe_section".into(),
    });
    frame.push(row).unwrap();
    let source = Identity {
        solve: "stress".into(),
        state: state.clone(),
        revision,
    };
    let table = Results::new(
        source.clone(),
        Frame::open(frame.finish().unwrap()).unwrap(),
        list.kinds.clone(),
    )
    .unwrap();
    session
        .state()
        .project()
        .unwrap()
        .record_solved_state(
            NewSolve {
                state: &state,
                model: &model,
                table: &table,
                mode: MODE,
                solver: Solver::Person,
                build: env!("CARGO_PKG_VERSION"),
                cases: vec![],
            },
            &jobs,
        )
        .unwrap();
    let actor = session.begin("drawing", "R").unwrap();
    let before = pool.reserved_total();
    let mut args = json!({"solve":"stress","revision":revision,"state":state,"ordinal":1002,"id":"stress:1002",
        "query":{"view":"group","kind":kind,"basis":basis}});
    let read = |args: &Value, automated: bool| {
        let raw = packet(args.clone());
        let command = "read_project_drawing";
        let result = if automated {
            actor.call_with_reply(command, &raw).map(|reply| {
                assert!(reply.reserved());
                reply.into_value()
            })
        } else {
            session.window(command, &raw)
        };
        assert_eq!(pool.reserved_total(), before);
        result
    };
    assert!(read(&args, false).unwrap_err().contains("size limit"));
    let mut selected = args.clone();
    selected["query"]["page"] = json!({"offset":500,"limit":500});
    drawing_peak(&session, &packet(selected.clone()), "drawing labels");
    selected["query"] = json!({"view":"geometry"});
    drawing_peak(&session, &packet(selected), "drawing geometry");
    for automated in [false, true] {
        let mut model = args.clone();
        model["query"] = json!({"view":"group","kind":kind,"basis":{"model":true}});
        let whole = read(&model, automated).unwrap();
        assert_eq!(whole["entries"][0]["row"]["id"], "model-stress");
        assert_eq!(
            whole["entries"][0]["row"]["component_body"]["component_ref"],
            "pipe"
        );
        model["query"]["page"] = json!({"offset":0,"limit":1});
        let part = read(&model, automated).unwrap();
        assert_eq!(part["page"]["basis"], json!({"model":true}));
        assert_eq!(part["page"]["array"]["entries"], whole["entries"]);
        let mut offset = 0;
        loop {
            args["query"]["page"] = json!({"offset":offset,"limit":500});
            let reply = read(&args, automated).unwrap();
            assert!(reply.get("entries").is_none());
            assert_eq!(reply["identity"], json!(source));
            assert_eq!(reply["current"], false);
            assert_eq!(reply["project_revision"], revision);
            assert_eq!(reply["ordinal"], 1002);
            assert_eq!(reply["id"], "stress:1002");
            let page = &reply["page"];
            assert_eq!(page["kind"], kind);
            assert_eq!(page["basis"], json!(basis));
            assert_eq!(page["total"], count);
            assert_eq!(page["offset"], offset);
            assert_eq!(page["limit"], 500);
            assert_eq!(page["names"]["pipe"]["kind"], "pipe");
            assert_eq!(page["array"]["identity"], json!(source));
            let entries = page["array"]["entries"].as_array().unwrap();
            assert_eq!(entries.len(), 500.min(count - offset));
            for entry in entries {
                assert_eq!(entry["ordinal"], offset);
                assert_eq!(entry["row"]["id"], format!("stress:{offset}"));
                assert_eq!(entry["si_value"], (offset as f64 + 0.25) * 1e6);
                offset += 1;
            }
            if offset == count {
                assert!(page["next"].is_null());
                break;
            }
            assert_eq!(page["next"], offset);
        }
        for invalid in [
            Value::Null,
            json!([]),
            json!({"offset":0,"limit":0}),
            json!({"offset":0,"limit":1001}),
            json!({"offset":1003,"limit":1}),
            json!({"offset":0,"limit":1,"path":"unopened"}),
        ] {
            args["query"]["page"] = invalid;
            assert!(read(&args, automated).is_err());
        }
    }
}

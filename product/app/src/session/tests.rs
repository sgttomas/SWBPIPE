//! Observe failures at the boundaries of a real session, with deterministic worker and scheduling controls.
#![cfg(test)]
use super::*;
use crate::blank;
use crate::memory_pool::{MAX_TERMINAL_RECORDS, MemoryPool, test_host::ScriptedHost};
use crate::solve_jobs::SpawnFn;
use serde_json::json;
use std::process::Command;
use std::time::Duration;
use swbpipe_solve_process::WorkerLauncher;

#[path = "../../tests/support/solve_wait.rs"]
mod solve_wait;
use solve_wait::wait_for_job;

#[path = "../../tests/support/example.rs"]
mod example;
mod combinations;
mod files;
mod project_guard;
mod recorded_warnings;
use example::{construction, properties, request};

const MODE: &str = "sparse_interactive";
struct Reply;
impl WorkerLauncher for Reply {
    fn command(&self) -> std::io::Result<Command> {
        let mut cmd = Command::new("/usr/bin/python3");
        cmd.env_clear().args([
            "-I",
            "-S",
            "-c",
            r#"
import struct,sys,os
source=sys.stdin.buffer
request=struct.unpack('<4s6Q',source.read(52))
revision=request[-1]
payload=source.read(request[-2])
if 'CHECK_INPUT' in os.environ:
    assert payload == os.environ['CHECK_INPUT'].encode()
    assert revision == 17
os.write(1,struct.pack('<4s3Q',b'RDY!',0,0,revision))
assert struct.unpack('<4s3Q',source.read(28))==(b'STRT',0,0,revision)
frame=struct.pack('<8sIIQI4s',b'SWBROW02',0,8,32,2,b'{}')
action=sys.argv[1] if len(sys.argv)>1 else 'empty'
if action!='empty':
    import json
    frame=bytes(json.loads(sys.argv[2]))
if action=='refuse':
    reason=b'publication refused'
    os.write(1,struct.pack('<4s3Q',b'FAIL',len(reason),0,0)+reason)
    sys.exit(0)
if action=='damaged': frame=frame[:-1]
if action=='corrupt':
    assert frame.count(b'{}')==1
    frame=frame.replace(b'{}',b'\xff}')
size=request[2]+1 if action=='oversize' else len(frame)
if action=='truncated': frame=frame[:-1]
if action=='revision': revision+=1
if action=='trailing': frame+=b'!'
os.write(1,struct.pack('<4s3Q',b'RSLT',size,0,revision)+frame)
"#,
        ]);
        Ok(cmd)
    }
}

fn build(list: &Capabilities, jobs: SolveJobRegistry) -> Session<'_, ()> {
    build_with(list, jobs, ())
}

fn build_with<D: Document + Serialize>(list: &Capabilities, jobs: SolveJobRegistry, pack: D) -> Session<'_, D> {
    let s = Session::open(
        list,
        properties(),
        pack,
        Sources::default(),
        jobs,
        Bindings::new(),
    )
    .unwrap();
    s.window("apply_changes", &construction().to_string())
        .unwrap();
    s
}

fn packet(args: Value) -> String {
    request(args, 2).to_string()
}

#[test]
fn the_end_signal_belongs_to_one_request_without_subscribing_to_model_events() {
    use std::pin::pin;
    use std::task::{Context, Waker};

    let list = Capabilities::installed().unwrap();
    let s = build(&list, SolveJobRegistry::native().unwrap());
    let mut cx = Context::from_waker(Waker::noop());
    let first = s.begin("model", "R").unwrap();
    let mut stopped = pin!(first.ended());
    assert!(stopped.as_mut().poll(&mut cx).is_pending());
    let rename = list.operations.operation("rename_node").unwrap();
    s.window(&rename.name, &packet(json!({"target":"tip","values":{"name":"Outlet"}}))).unwrap();
    assert_eq!(s.current().0, 3);
    assert!(s.0.events.lock().unwrap().readers.is_empty());
    assert!(stopped.as_mut().poll(&mut cx).is_pending());
    let stop = packet(json!(first.key()));
    s.window("stop_request", &stop).unwrap();

    let next = s.begin("model", "R").unwrap();
    let mut finished = pin!(next.ended());
    assert!(stopped.as_mut().poll(&mut cx).is_ready());
    assert!(pin!(first.ended()).as_mut().poll(&mut cx).is_ready());
    assert!(s.window("stop_request", &stop).is_err());
    assert!(next.end(" ").is_err());
    assert!(finished.as_mut().poll(&mut cx).is_pending());
    next.end("Completed").unwrap();
    assert!(finished.as_mut().poll(&mut cx).is_ready());

    let current = s.begin("model", "R").unwrap();
    let mut replaced = pin!(current.ended());
    let open = request(json!({}), 3).to_string();
    s.window_with_dialog("open_model", &open, &|_| Ok(None)).unwrap();
    assert!(replaced.as_mut().poll(&mut cx).is_pending());
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/cantilever-properties.json");
    s.window_with_dialog("open_model", &open, &|_| Ok(Some(file.clone()))).unwrap();
    assert!(replaced.as_mut().poll(&mut cx).is_ready());
    assert!(current.tools().is_err());
    let last = s.begin("model", "R").unwrap();
    let mut closed = pin!(last.ended());
    assert!(closed.as_mut().poll(&mut cx).is_pending());
    s.disconnect();
    assert!(closed.as_mut().poll(&mut cx).is_ready());
    assert!(last.tools().is_err());
}

#[test]
fn publication_keeps_component_provenance_and_refuses_a_short_grant_and_nonfinite_values() {
    use crate::publication;
    use swbpipe_case_solving::{ComponentBody, PreviewSolverMode, solve_straight_model};
    use swbpipe_results::reader::{Builder, Held, Identity, Query};
    let list = Capabilities::installed().unwrap();
    let session = build(&list, SolveJobRegistry::native().unwrap());
    let (revision, model) = session.current();
    let mut output = solve_straight_model(&model, PreviewSolverMode::SparseInteractive).unwrap();
    let index = output
        .results
        .iter()
        .position(|row| row.kind.contains("stress"))
        .unwrap();
    let original = output.results[index].clone();
    output.results[index].component_body = Some(ComponentBody {
        component_ref: "body-2".to_owned(),
        stiffness_scale: 4.25,
        section_role: "reference_pipe_section",
    });
    let full = publication::encode(output.clone(), usize::MAX).unwrap();
    assert!(publication::encode(output.clone(), 0).is_err());
    assert!(publication::encode(output.clone(), full.len() - 1).is_err());
    let exact = publication::encode(output.clone(), full.len()).unwrap();
    assert_eq!(exact, full);
    let address = exact.as_ptr();
    let frame = publication::receive(exact).unwrap();
    assert_eq!(frame.bytes().as_ptr(), address);
    let key = Identity {
        solve: "trial".into(),
        revision,
        state: model.state_id(),
    };
    let held = Held::new(key, frame, list.kinds.clone()).unwrap();
    let query: Query = serde_json::from_value(json!({"offset":index,"limit":1})).unwrap();
    let row = held.page(&query).unwrap().rows.pop().unwrap().row;
    assert_eq!(row.value.unwrap().to_bits(), original.value.to_bits());
    assert_eq!(json!(row), json!(output.results[index]));
    output.results[index].value = f64::NAN;
    assert!(publication::encode(output, usize::MAX).is_err());
    assert!(publication::receive(Builder::new(0).unwrap().finish().unwrap()).is_err());
    for name in ["read_model", "read_result_array"] {
        let malformed = packet(json!({"query":{"limit":1}}));
        assert!(session.window(name, &malformed).is_err());
    }
}

fn solve<D: Document + Serialize>(s: &Session<'_, D>) -> String {
    s.window("solve", &packet(json!({"mode":MODE}))).unwrap()["job_id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn outcome<D: Document + Serialize>(session: &Session<'_, D>, rx: &mpsc::Receiver<Value>, job: &str) -> Value {
    let progress = wait_for_job(session, job, rx, Duration::from_secs(10));
    assert_eq!(progress["event"], "progress");
    assert_eq!(progress["solve"], job);
    assert_eq!(progress["revision"], 2);
    let end = wait_for_job(session, job, rx, Duration::from_secs(10));
    assert_eq!(end["event"], "outcome");
    assert_ne!(end["report"]["state"], "refused", "{end}");
    assert_eq!(end["report"]["job_id"], job);
    assert_eq!(end["revision"], 2);
    assert_eq!(end["current"], true);
    assert!(rx.try_recv().is_err());
    end["report"].clone()
}

#[test]
fn only_the_checked_file_supplies_a_reopened_solver_request() {
    let list = Capabilities::installed().unwrap();
    let jobs = || SolveJobRegistry::native().unwrap();
    let mut input = build(&list, jobs())
        .current()
        .1
        .straight_static_input()
        .unwrap();
    input["model"]["nodes"][0]["position"]["x"] = json!(-0.0);
    // Why: The file spells this value as 2. Returning the original JSON would leave it as 2.0.
    input["model"]["nodes"][1]["position"]["x"] = json!(2.0);
    let (fresh, file) = Session::reopened_translation(&list, &input, 17, jobs()).unwrap();
    let state = fresh.state();
    let (request, identity) = state.document.projection().unwrap();
    assert_eq!(state.revision, 17);
    assert_eq!(file.state, identity);
    assert_eq!(file.name, "model.json");
    assert!(input["model"]["nodes"][1]["position"]["x"].is_f64());
    assert_eq!(
        request["model"]["nodes"][1]["position"]["x"].as_u64(),
        Some(2)
    );
    assert_eq!(
        request["model"]["nodes"][0]["position"]["x"]
            .as_f64()
            .unwrap()
            .to_bits(),
        (-0.0f64).to_bits()
    );
    assert_eq!(request["materials"], input["materials"]);
    assert!(Model::open(&request.to_string()).is_err());
    for changed in [
        json!(null),
        json!({"model":null}),
        json!({"model":input["model"],"materials":[{}]}),
        json!({"model":input["model"],"results":[]}),
    ] {
        assert!(Session::reopened_translation(&list, &changed, 17, jobs()).is_err());
    }
}

#[test]
fn a_translated_model_owns_the_input_and_revision_of_the_registered_solve() {
    use swbpipe_model_records::binary64::engineering::Canonical;
    struct CheckInput(String);
    impl WorkerLauncher for CheckInput {
        fn command(&self) -> std::io::Result<Command> {
            let mut command = Reply.command()?;
            command.env("CHECK_INPUT", &self.0);
            Ok(command)
        }
    }

    let list = Capabilities::installed().unwrap();
    let jobs = || SolveJobRegistry::native().unwrap();
    let original = build(&list, jobs())
        .current()
        .1
        .straight_static_input()
        .unwrap();
    let expected = Canonical::parse(&original.to_string()).unwrap().sha256();
    let mut invalid = original.clone();
    invalid["model"]["nodes"] = json!(false);
    assert!(Session::translated(&list, Arc::new(invalid), 17, jobs()).is_err());
    let mut positional = original.clone();
    let node = &mut positional["model"]["nodes"][0];
    *node = json!([node["id"], node["position"]]);
    let refusal = swbpipe_case_solving::LinearStaticPreviewRequest::solve_input_checks_value(
        positional.clone(),
    )
    .unwrap_err();
    assert_eq!(
        Session::translated(&list, Arc::new(positional), 17, jobs())
            .err()
            .unwrap(),
        refusal
    );
    assert_eq!(
        Session::translated(&list, Arc::new(original.clone()), 0, jobs())
            .err()
            .unwrap(),
        "A translated model requires a positive revision"
    );

    let registry = jobs().process(Arc::new(CheckInput(original.to_string())));
    let session = Session::translated(&list, Arc::new(original), 17, registry).unwrap();
    let events = session.subscribe();
    let raw = |args| request(args, 17).to_string();
    let missing = json!({"id":"solve","request":"R","arguments":{"mode":MODE}});
    assert_eq!(
        session.window("solve", &missing.to_string()).unwrap_err(),
        "Missing expected.model. The current model revision is 17. \
         For editable models, call read_model first. Retry with the intended revision in expected.model."
    );
    assert_eq!(
        session
            .window("solve", &packet(json!({"mode":MODE})))
            .unwrap_err(),
        "Expected the current model revision 17"
    );
    assert!(
        session
            .window("solve", &raw(json!({"mode":MODE,"model":{}})))
            .is_err()
    );
    let reason = "The translated model has no editable records";
    for (name, args) in [
        ("read_model", json!({})),
        ("read_pack", json!({})),
        ("read_history", json!({})),
        ("read_record", json!({"revision":17,"record":"root"})),
        ("preview_conditions", json!({})),
        (
            "generate_self_weight_operation_plan",
            json!({"case_id":"case","label":"weight","pipe_refs":["pipe"],"gravity":{},"provenance":"test"}),
        ),
        ("check_changes", construction()["arguments"].clone()),
        ("apply_changes", construction()["arguments"].clone()),
        ("undo", json!({})),
    ] {
        assert_eq!(
            session.window(name, &raw(args)).unwrap_err(),
            reason,
            "{name}"
        );
    }
    for name in ["open_model", "save_model"] {
        assert_eq!(
            session
                .window_with_dialog(name, &raw(json!({})), &|_| panic!("Unexpected file choice"))
                .unwrap_err(),
            reason
        );
    }
    assert!(events.try_recv().is_err());
    let result = crate::native_replay_tests::solve_open_model(&session, 17, MODE).unwrap();
    assert_eq!(result.state, expected);
    assert_eq!(result.revision, 17);
    for event in ["progress", "outcome", "preview_discarded"] {
        let message = events.try_recv().unwrap();
        assert_eq!(message["event"], event);
        assert_eq!(message["revision"], 17);
    }
    assert!(events.try_recv().is_err());
    assert!(session.0.events.lock().unwrap().sources.is_empty());
    assert!(session.unsaved().is_empty());
}

#[test]
fn a_solved_translation_cannot_supply_an_editable_record() {
    let list = Capabilities::installed().unwrap();
    let source = build(&list, SolveJobRegistry::native().unwrap());
    let input = source.current().1.straight_static_input().unwrap();
    let jobs = SolveJobRegistry::native().unwrap().process(Arc::new(Reply));
    let session = Session::translated(&list, Arc::new(input), 2, jobs).unwrap();
    let events = session.subscribe();
    let id = solve(&session);
    assert_eq!(outcome(&session, &events, &id)["result_available"], true);
    let args = packet(json!({"solve":id,"revision":2}));
    assert_eq!(
        session.window("read_results", &args).unwrap()["current"],
        true
    );
    assert_eq!(
        session.window("read_solved_view", &args).unwrap_err(),
        "The translated model has no editable records"
    );
    assert_eq!(
        session
            .window(
                "read_solved_record",
                &packet(json!({"solve":id,"revision":2,"record":"root"})),
            )
            .unwrap_err(),
        "The translated model has no editable records"
    );
    assert!(session.solved(&id, 2).is_ok());
    session.window("discard_solve_preview", &args).unwrap();
    assert!(session.solved(&id, 2).is_err());
}

#[test]
fn a_timed_out_wait_reports_pressure_while_the_worker_is_queued() {
    use crate::memory_pool::PressureLevel;
    use std::time::Instant;
    let list = Capabilities::installed().unwrap();
    let host = ScriptedHost::normal();
    let (send, pending) = mpsc::channel();
    let spawn: SpawnFn = Arc::new(move |job| {
        send.send(job).unwrap();
        Ok(())
    });
    let registry =
        SolveJobRegistry::with_hooks(MemoryPool::new(host.clone()), Arc::new(Reply), spawn);
    let session = build(&list, registry);
    let events = session.subscribe();
    let job = solve(&session);
    let bound = Duration::from_secs(10);
    assert_eq!(
        wait_for_job(&session, &job, &events, bound)["event"],
        "progress"
    );
    let work = pending.recv_timeout(bound).unwrap();
    host.set(|sample| sample.pressure = PressureLevel::Warning);
    let worker = std::thread::spawn(work);
    let deadline = Instant::now() + bound;
    while session.0.jobs.status(&job).unwrap().queue_reason.is_none() {
        assert!(Instant::now() < deadline, "Missing queue reason");
        std::thread::sleep(Duration::from_millis(5));
    }
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wait_for_job(&session, &job, &events, Duration::ZERO)
    }));
    host.set(|sample| sample.pressure = PressureLevel::Normal);
    let outcome = wait_for_job(&session, &job, &events, bound);
    worker.join().unwrap();
    assert_eq!(outcome["report"]["state"], "completed", "{outcome}");
    let failure = failure.unwrap_err();
    let message = failure.downcast_ref::<String>().unwrap();
    for key in [
        job.as_str(),
        "Timeout",
        "queue_reason",
        "pressure_elevated",
        "warning",
    ] {
        assert!(message.contains(key), "{message}");
    }
}

#[test]
fn rejected_worker_frames_leave_the_previous_signed_result_and_its_reservation_intact() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use swbpipe_results::reader::{Basis, Builder, Row};

    struct Sequence(AtomicUsize);
    impl WorkerLauncher for Sequence {
        fn command(&self) -> std::io::Result<Command> {
            let cases = [
                "valid",
                "truncated",
                "damaged",
                "revision",
                "oversize",
                "trailing",
                "corrupt",
                "refuse",
            ];
            let action = cases[self.0.fetch_add(1, Ordering::Relaxed)];
            let mut frame = Builder::with_context(1, 1024, "{}".into()).unwrap();
            frame
                .push(Row {
                    id: "signed".into(),
                    kind: "global_nodal_displacement_y".into(),
                    value: Some(-0.25),
                    unit: "mm".into(),
                    entity_ref: "tip".into(),
                    basis_ref: Some(Basis::new("load_case", "case")),
                    metadata: None,
                    component_body: None,
                    source_result_refs: vec![],
                })
                .unwrap();
            let mut command = Reply.command()?;
            command
                .arg(action)
                .arg(json!(frame.finish().unwrap()).to_string());
            Ok(command)
        }
    }

    let list = Capabilities::installed().unwrap();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let jobs = SolveJobRegistry::new(pool.clone())
        .unwrap()
        .process(Arc::new(Sequence(AtomicUsize::new(0))));
    let session = build(&list, jobs);
    let rx = session.subscribe();
    let first = solve(&session);
    let receipt = outcome(&session, &rx, &first);
    assert_eq!(receipt["state"], "completed", "{receipt}");
    let reserved = session.solved(&first, 2).unwrap().reserved();
    assert!(reserved > 0 && reserved >= receipt["result_bytes"].as_u64().unwrap());
    let expected = json!({"solve": first, "revision": 2, "state": session.current().1.state_id()});
    let check = || {
        let read = |name: &str, args| session.window(name, &packet(args)).unwrap();
        let page = read(
            "read_result_page",
            json!({"solve":first,"revision":2,"query":{"offset":0,"limit":1}}),
        );
        let array = read(
            "read_result_array",
            json!({"solve":first,"revision":2,"kind":"global_nodal_displacement_y",
            "basis":{"ref_type":"load_case","ref_id":"case"}}),
        );
        for (response, entries) in [(page, "rows"), (array, "entries")] {
            assert_eq!(response["identity"], expected);
            assert_eq!(response[entries][0]["row"]["value"], -0.25);
        }
        assert_eq!(pool.reserved_total(), reserved);
    };
    check();
    for reason in [
        "truncated",
        "Invalid solved table",
        "another revision",
        "exceeds the worker's grant",
        "output after the result",
        "Invalid solved table",
        "publication refused",
    ] {
        let id = solve(&session);
        let report = outcome(&session, &rx, &id);
        assert_eq!(report["state"], "failed", "{report}");
        assert_eq!(report["result_available"], false);
        assert!(
            report["error_message"].as_str().unwrap().contains(reason),
            "{report}"
        );
        assert!(session.solved(&id, 2).is_err());
        {
            let events = session.0.events.lock().unwrap();
            assert!(!events.sources.contains_key(&id));
            assert!(!events.announced.contains(&id));
        }
        check();
    }
    drop(session);
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn failed_starts_release_models_and_keep_only_a_bounded_terminal_history() {
    let list = Capabilities::installed().unwrap();
    let spawn: SpawnFn = Arc::new(|_| Err(std::io::Error::other("cannot start")));
    let pool = MemoryPool::new(ScriptedHost::normal());
    let jobs = SolveJobRegistry::with_hooks(pool.clone(), Arc::new(Reply), spawn);
    let s = build(&list, jobs);
    let rx = s.subscribe();
    let mut ids = Vec::new();
    for _ in 0..MAX_TERMINAL_RECORDS + 2 {
        let job = solve(&s);
        let report = outcome(&s, &rx, &job);
        assert_eq!(report["state"], "failed");
        assert!(
            report["error_message"]
                .as_str()
                .unwrap()
                .contains("cannot start")
        );
        assert!(s.solved(&job, 2).is_err());
        let args = packet(json!({"solve":job,"revision":2}));
        assert!(s.window("read_results", &args).is_err());
        assert!(s.0.events.lock().unwrap().sources.is_empty());
        assert_eq!(pool.reserved_total(), 0);
        ids.push(job);
    }
    assert_eq!(s.state().solved.len(), MAX_TERMINAL_RECORDS);
    assert!(!s.state().solved.contains_key(&ids[0]));
    let current = ids.last().unwrap();
    let status = s
        .window("solve_status", &packet(json!({"solve":current})))
        .unwrap();
    assert_eq!(status["revision"], 2);
    assert_eq!(status["current"], true);
    assert_eq!(status["report"]["state"], "failed");
    s.state().solved.insert(ids[0].clone(), 2);
    let expired = s
        .window("solve_status", &packet(json!({"solve":ids[0]})))
        .unwrap_err();
    assert!(expired.contains("unknown solve job"));
}

#[test]
fn a_save_request_reaches_the_native_picker_only_for_the_prepared_solve() {
    use crate::command_webview::{dispatch_with, main_webview_only};
    use crate::native_dispatch_tests::dispatch;
    use crate::command_webview::choose;
    use std::sync::OnceLock;
    use std::thread::{self, ThreadId};
    use tauri::ipc::InvokeBody;
    use tauri::test::{mock_builder, mock_context, noop_assets};
    use tauri_plugin_dialog::FilePath;

    let list = Box::leak(Box::new(Capabilities::installed().unwrap()));
    let jobs = SolveJobRegistry::native().unwrap().process(Arc::new(Reply));
    let session = build_with(list, jobs, crate::WorkingPack::default());
    let rx = session.subscribe();
    let id = solve(&session);
    assert_eq!(outcome(&session, &rx, &id)["state"], "completed");
    let other = solve(&session);
    assert_eq!(outcome(&session, &rx, &other)["state"], "completed");
    let args = json!({"solve":id, "revision":2, "query":{"offset":0,"limit":8},"units":"stored"});
    let page = session
        .window("prepare_result_table", &packet(args))
        .unwrap();
    let choice = json!({"solve":id, "revision":2, "selection":page["selection"]});
    let (plan, admission) = {
        let mut state = session.state();
        let tables = state.services.tables();
        (tables.preview.selected(&choice).unwrap(), tables.admission.clone())
    };
    let wrong = session.solved(&other, 2).unwrap();
    let refusal = plan.save(&wrong, list.kinds.clone(), &admission, || {
        panic!("wrong solve")
    });
    assert_eq!(
        refusal.unwrap_err(),
        "The solve no longer matches the table"
    );

    static DISPATCH: OnceLock<ThreadId> = OnceLock::new();
    static PICKER: OnceLock<ThreadId> = OnceLock::new();
    let app = mock_builder()
        .plugin(tauri_plugin_dialog::init())
        .manage(session)
        .invoke_handler(main_webview_only(|invoke| {
            DISPATCH.set(thread::current().id()).unwrap();
            dispatch_with(invoke, |_| {
                PICKER.set(thread::current().id()).unwrap();
                None
            })
        }))
        .build(mock_context(noop_assets()))
        .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let input = InvokeBody::Raw(packet(choice).into_bytes());
    assert_eq!(
        dispatch(&window, "save_result_table", input).unwrap(),
        Value::Null
    );

    // Why: Waiting for the chooser on the dispatch thread can freeze the window.
    assert_ne!(DISPATCH.get().unwrap(), PICKER.get().unwrap());

    let services::Implementation::ChooseSave(dialog, _) =
        list.implementations["save_result_table"].implementation else { panic!("missing save dialog") };
    let selected = choose(app.handle(), dialog, |builder| {
        // Why: The dialog plugin exposes the settings of the pending native chooser only through Debug.
        let dialog = format!("{builder:?}");
        assert!(dialog.contains(r#"title: Some("Save results as CSV")"#));
        assert!(dialog.contains(r#"file_name: Some("results.csv")"#));
        assert!(dialog.contains(r#"filters: [Filter { name: "CSV", extensions: ["csv"] }]"#));
        Some(FilePath::Path("/chosen.csv".into()))
    });
    assert_eq!(
        selected.unwrap().unwrap(),
        std::path::Path::new("/chosen.csv")
    );
    let remote = FilePath::Url("https://invalid.invalid/results.csv".parse().unwrap());
    let expected = remote.into_path().unwrap_err().to_string();
    let result = choose(app.handle(), dialog, |_| {
        Some(FilePath::Url(
            "https://invalid.invalid/results.csv".parse().unwrap(),
        ))
    });
    assert_eq!(result.unwrap_err(), expected);
}

#[test]
fn mismatched_holdings_do_not_reach_the_readers_or_personal_chooser() {
    let list = Capabilities::installed().unwrap();
    let jobs = SolveJobRegistry::native().unwrap().process(Arc::new(Reply));
    let s = build(&list, jobs);
    let rx = s.subscribe();
    let first = solve(&s);
    assert_eq!(outcome(&s, &rx, &first)["state"], "completed");
    let second = solve(&s);
    assert_eq!(outcome(&s, &rx, &second)["state"], "completed");
    let page = json!({"solve": second, "revision": 2, "query":{"offset":0,"limit":1}});
    let mut table = page.clone();
    table["units"] = json!("si");
    let selected = s.window("prepare_result_table", &packet(table.clone())).unwrap();
    let save = packet(json!({"solve": second, "revision": 2, "selection": selected["selection"]}));
    s.0.jobs.misplace_for_test(&first, &second);
    let wrong = "Result belongs to a different solve";
    let read = |id| s.with_solution(&s.state().solved, id, 2, |source, result| {
        Ok((source.records()?.state_id(), result.job.clone()))
    });
    assert_eq!(read(&first).unwrap(), (s.current().1.state_id(), first.clone()));
    assert_eq!(read(&second).unwrap_err(), wrong);
    for (name, args) in [
        ("read_result_page", page),
        ("prepare_result_table", table),
        ("read_solved_view", json!({"solve":second,"revision":2})),
        ("read_view_array", json!({"solve":second,"revision":2,"kind":"global_nodal_displacement_y",
            "basis":{"ref_type":"load_case","ref_id":"case"}})),
        ("read_result_array", json!({"solve":second,"revision":2,"kind":"global_nodal_displacement_y",
            "basis":{"ref_type":"load_case","ref_id":"case"}})),
    ] {
        assert_eq!(s.window(name, &packet(args)).unwrap_err(), wrong);
    }
    assert_eq!(
        s.window_with_chooser("save_result_table", &save, &|| panic!("invalid solve reached chooser"))
            .unwrap_err(),
        wrong
    );
    let status = s.window("solve_status", &packet(json!({"solve":second}))).unwrap();
    assert_eq!(status["report"]["result_available"], false);
    assert!(s.solved(&first, 2).is_ok());
}

#[test]
fn report_identity_and_result_custody_are_checked_before_reading_a_source_record() {
    let list = Capabilities::installed().unwrap();
    let jobs = SolveJobRegistry::native().unwrap().process(Arc::new(Reply));
    let s = build(&list, jobs);
    let rx = s.subscribe();
    let id = solve(&s);
    assert_eq!(outcome(&s, &rx, &id)["state"], "completed");
    assert_eq!(s.solved(&id, 2).unwrap().context(), "{}");
    let result = s.solved(&id, 2).unwrap();
    let basis = json!({"ref_type":"load_case","ref_id":"case"});
    assert_eq!(
        crate::publication::read(
            &result,
            Some(&s.current().1),
            true,
            &list.kinds,
            Handler::ResultArray,
            &json!({"basis":basis, "kind":3})
        )
        .unwrap_err(),
        "Name a result kind"
    );
    let bad = packet(json!({"solve":id,"revision":2,"query":{"offset":0,"limit":8,"locate":1}}))
        .replace("\"limit\":8", "\"limit\":8.0000000000000000000000000001");
    assert!(s.window("read_result_page", &bad).is_err());
    let read = packet(json!({"solve":id,"record":"missing","revision":2}));
    assert!(
        s.window("read_solved_record", &read)
            .unwrap_err()
            .contains("Unknown record")
    );
    assert_eq!(s.0.events.lock().unwrap().sources.len(), 1);
    s.state().solved.insert(id.clone(), 3);
    assert_eq!(
        s.solved(&id, 3).err().unwrap(),
        "Result belongs to a different revision"
    );
    assert_eq!(
        s.window("read_results", &packet(json!({"solve":id,"revision":3})))
            .unwrap_err(),
        "Result belongs to a different revision"
    );
    s.state().solved.insert(id.clone(), 2);
    s.0.events
        .lock()
        .unwrap()
        .sources
        .insert(id.clone(), Arc::new(Held::Records(blank())));
    let query = json!({"solve":id,"revision":2,"query":{"offset":0,"limit":1}});
    let mut table = query.clone();
    table["units"] = json!("si");
    assert_eq!(
        s.window("prepare_result_table", &packet(table))
            .unwrap_err(),
        "Result belongs to a different model state"
    );
    assert_eq!(
        s.window("read_result_page", &packet(query)).unwrap_err(),
        "Result belongs to a different model state"
    );
    for (name, args) in [
        ("read_result_array", json!({"solve": id, "revision": 2, "kind": "global_nodal_displacement_y", "basis": basis})),
        ("read_solved_view", json!({"solve":id,"revision":2})),
        ("read_view_array", json!({"solve":id,"revision":2,"kind":"global_nodal_displacement_y","basis":basis})),
        (
            "read_solved_record",
            json!({"solve":id,"revision":2,"record":"a"}),
        ),
        ("read_results", json!({"solve":id,"revision":2})),
    ] {
        assert_eq!(
            s.window(name, &packet(args)).unwrap_err(),
            "Result belongs to a different model state"
        );
    }
    s.0.events.lock().unwrap().sources.remove(&id);
    let err = s
        .window("read_results", &packet(json!({"solve":id,"revision":2})))
        .unwrap_err();
    assert_eq!(err, "Solved source is no longer held");
}

#[test]
fn discarding_only_removes_an_announced_preview_and_its_own_source() {
    let list = Capabilities::installed().unwrap();
    let jobs = SolveJobRegistry::native().unwrap().process(Arc::new(Reply));
    let s = build(&list, jobs);
    let rx = s.subscribe();
    let first = solve(&s);
    assert_eq!(outcome(&s, &rx, &first)["result_available"], true);
    let second = solve(&s);
    assert_eq!(outcome(&s, &rx, &second)["result_available"], true);
    let discard = |job: &str| {
        s.window(
            "discard_solve_preview",
            &packet(json!({"solve":job,"revision":2})),
        )
    };
    let stamp = s.unsaved();
    let reply = discard(&first).unwrap();
    assert_eq!(rx.try_recv().unwrap(), reply);
    {
        let held = s.0.events.lock().unwrap();
        assert_eq!(held.sources.keys().collect::<Vec<_>>(), [&second]);
        assert_eq!(held.announced.iter().collect::<Vec<_>>(), [&second]);
    }
    assert_eq!(
        discard(&first).unwrap_err(),
        "No completed preview is available for this solve"
    );
    assert!(s.0.jobs.dispose_result(&second).unwrap());
    assert_eq!(
        discard(&second).unwrap_err(),
        "The preview is no longer held"
    );
    assert_eq!(s.unsaved(), stamp);
    assert!(rx.try_recv().is_err());
}

#[test]
fn the_application_publishes_an_asynchronous_refusal_without_retaining_a_model() {
    struct Broken;
    impl WorkerLauncher for Broken {
        fn command(&self) -> std::io::Result<Command> {
            Err(std::io::Error::other("unavailable child"))
        }
    }
    let list = Capabilities::installed().unwrap();
    let s = build(
        &list,
        SolveJobRegistry::native()
            .unwrap()
            .process(Arc::new(Broken)),
    );
    let rx = s.subscribe();
    let id = solve(&s);
    let report = outcome(&s, &rx, &id);
    assert_eq!(report["state"], "failed");
    assert!(!report["result_available"].as_bool().unwrap());
    assert!(
        report["error_message"]
            .as_str()
            .unwrap()
            .contains("unavailable child")
    );
    assert!(s.0.events.lock().unwrap().sources.is_empty());
    let pool = s.0.jobs.pool();
    let (physical, _) = pool.settings();
    s.0.jobs
        .configure_pool(physical, 1024 * 1024, false)
        .unwrap();
    let failure = s
        .window("solve", &packet(json!({"mode":MODE})))
        .unwrap_err();
    assert!(failure.contains("Memory unavailable"), "{failure}");
    assert!(rx.try_recv().is_err());
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn an_archived_source_keeps_its_identity_without_becoming_a_model() {
    let list = Capabilities::installed().unwrap();
    let source = "recorded-cantilever";
    let state = Open::new(Held::Archived(source.into()), 1);
    let session: Session<'_, ()> = Session::resume(
        Checkpoint::initial(&list, state),
        SolveJobRegistry::native().unwrap(),
        Bindings::new(),
    )
    .unwrap();
    let events = session.subscribe();
    let reason = "An archived result has no editable records";
    for (command, arguments) in [
        ("read_model", json!({})),
        ("preview_conditions", json!({})),
        ("apply_changes", construction()["arguments"].clone()),
    ] {
        assert_eq!(
            session
                .window(command, &request(arguments, 1).to_string())
                .unwrap_err(),
            reason,
            "{command}"
        );
    }
    assert_eq!(
        session
            .window("solve", &request(json!({"mode": MODE}), 1).to_string())
            .unwrap_err(),
        "An archived result cannot start a solve"
    );
    #[cfg(feature = "native-smoke")]
    assert_eq!(session.supply_cantilever().unwrap_err(), reason);
    let open = session.state();
    assert_eq!(open.document.snapshot().state_id(), source);
    assert_eq!(open.revision, 1);
    assert!(open.solved.is_empty());
    assert!(events.try_recv().is_err());
}

#[test]
fn exhausted_counters_cannot_wrap_or_publish_partial_edits() {
    let list = Capabilities::installed().unwrap();
    let s = build(&list, SolveJobRegistry::native().unwrap());
    let before = s.current().1;
    let rx = s.subscribe();
    {
        let mut state = s.state();
        state.revision = u64::MAX;
        state.next_request = u64::MAX;
    }
    assert!(s.begin("session", "R").is_err());
    let mut edit = construction();
    edit["expected"]["model"] = json!(u64::MAX);
    let problem = s.window("apply_changes", &edit.to_string()).unwrap_err();
    assert!(problem.contains("No further revision"), "{problem}");
    let undo = request(json!({}), u64::MAX);
    let problem = s.window("undo", &undo.to_string()).unwrap_err();
    assert!(problem.contains("No further revision"), "{problem}");
    assert!(
        s.state()
            .document
            .records()
            .unwrap()
            .steps()
            .next()
            .unwrap()
            .applied
    );
    assert_eq!(s.current().0, u64::MAX);
    assert_eq!(s.current().1.stored(), before.stored());
    assert!(rx.try_recv().is_err());
}

#[test]
fn malformed_service_arguments_cannot_be_reinterpreted_by_a_handler() {
    let list = Capabilities::installed().unwrap();
    let s = build(&list, SolveJobRegistry::native().unwrap());
    let before = s.current().1;
    let rx = s.subscribe();
    for (handler, args, expected) in [
        (Handler::Weight, json!({}), "Name the pipes in the plan"),
        (Handler::Batch, json!({}), "Supply a batch of changes"),
        (Handler::CanonicalValue, json!({}), "Missing text"),
        (Handler::CheckDocument, json!({}), "Missing text"),
        (
            Handler::CheckDocument,
            json!({"text":"{}"}),
            "Missing scope",
        ),
        (Handler::PreviewConditionSource, json!({}), "Missing text"),
        (
            Handler::DisplayNumbers,
            json!({}),
            "Supply a list of numbers",
        ),
        (Handler::DeriveShearModulus, json!({}), "Missing unit"),
        (
            Handler::DeriveShearModulus,
            json!({"unit":"Pa"}),
            "Expected a number",
        ),
        (
            Handler::DeriveShearModulus,
            json!({"unit":"Pa","elastic_modulus":1.0}),
            "Expected a number",
        ),
        (
            Handler::UndoChange,
            json!({}),
            "Supply the history step number",
        ),
        (
            Handler::RedoChange,
            json!({}),
            "Supply the history step number",
        ),
        (
            Handler::UndoRequest,
            json!({}),
            "Supply the history step number",
        ),
        (Handler::Solve, json!({}), "Missing mode"),
        (Handler::Status, json!({}), "Missing solve"),
        (Handler::Stop, json!({}), "Missing session"),
        (Handler::Stop, json!({"session":"x"}), "Missing request"),
        (
            Handler::Stop,
            json!({"session":"x","request":"R"}),
            "A request sequence is required",
        ),
        (Handler::Read, json!({}), "Missing native binding"),
    ] {
        let service = Service {
            name: "test".into(),
            description: "trial".into(),
            layers: vec![Layer::Window],
            handler,
            arguments: BTreeMap::new(),
        };
        let cap = Capability::Service(&service);
        let mut call = Request::parse(&cap, &packet(json!({}))).unwrap();
        call.arguments = args;
        assert_eq!(
            s.service(&mut s.state(), Author::Person, &service, &call)
                .unwrap_err(),
            expected,
            "{handler:?}"
        );
    }
    assert_eq!(s.current().1.stored(), before.stored());
    assert!(rx.try_recv().is_err());
}

#[test]
fn a_bad_draft_or_an_exhausted_draft_revision_cannot_create_an_edit() {
    use crate::resources;
    use swbpipe_model_records::model::Entry;
    #[derive(Clone, Serialize)]
    struct Draft(bool);
    impl Document for Draft {
        fn write(&mut self, _: &str, _: &str, _: &BTreeMap<String, Entry>) -> Result<(), String> {
            self.0 = false;
            Ok(())
        }
        fn validate(&self) -> Result<(), String> {
            if self.0 {
                Ok(())
            } else {
                Err("invalid pack draft".into())
            }
        }
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut operations = resources::read(&root.join("../crates/operations/declarations")).unwrap();
    let limit = include_str!("../../../crates/operations/tests/fixtures/contributions/limit.json");
    let sample: Value = serde_json::from_str(limit).unwrap();
    operations.insert("test.json".into(), limit.to_string());
    let kinds = resources::read(&root.join("../crates/results/kinds")).unwrap();
    let list = Capabilities::from_bundle(
        [operations, resources::read(&root.join("services")).unwrap()],
        kinds.into_values().collect(),
    )
    .unwrap();
    let open = |valid| {
        Session::open(
            &list,
            blank(),
            Draft(valid),
            Sources::default(),
            SolveJobRegistry::native().unwrap(),
            Bindings::new(),
        )
    };
    assert_eq!(open(false).err().unwrap(), "invalid pack draft");
    let s = open(true).unwrap();
    s.state().pack_revision = u64::MAX;
    let mut edit = request(sample["example"].clone(), 1);
    edit["expected"] = json!({"pack":u64::MAX});
    let rx = s.subscribe();
    let error = s
        .window(sample["name"].as_str().unwrap(), &edit.to_string())
        .unwrap_err();
    assert!(error.contains("No further revision"));
    assert_eq!(s.state().pack_revision, u64::MAX);
    assert!(s.state().document.records().unwrap().other().0);
    assert!(s.unsaved().is_empty());
    assert!(rx.try_recv().is_err());
}

#[test]
fn pipe_identity_labels_are_inert_but_a_missing_material_is_not_a_mass_basis() {
    let list = Capabilities::installed().unwrap();
    let session = build(&list, SolveJobRegistry::native().unwrap());
    let model = session.current().1;
    let mut draft = json!(model.records());
    let pipe = draft["records"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["id"] == "pipe")
        .unwrap();
    pipe["fields"]["name"] = json!({"entered":{"source":pipe["source"],"value":"label"}});
    let labelled = Model::open(&draft.to_string()).unwrap();
    assert_eq!(
        labelled.straight_static_input().unwrap(),
        model.straight_static_input().unwrap()
    );
    let pipe = draft["records"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["id"] == "pipe")
        .unwrap();
    pipe["fields"].as_object_mut().unwrap().remove("material");
    let partial = Model::open(&draft.to_string()).unwrap();
    assert_eq!(
        partial.weight_plan_model().unwrap_err(),
        "pipe[pipe].material is missing"
    );
    assert_eq!(
        partial.straight_static_input().unwrap_err(),
        "pipe[pipe].material is missing"
    );
}

#[test]
fn the_very_first_request_and_solve_use_the_opening_revision() {
    let list = Capabilities::installed().unwrap();
    let model = build(&list, SolveJobRegistry::native().unwrap())
        .current()
        .1;
    let jobs = SolveJobRegistry::native().unwrap().process(Arc::new(Reply));
    let s = Session::open(&list, model, (), Sources::default(), jobs, Bindings::new()).unwrap();
    let actor = s.begin("test", "R").unwrap();
    assert_eq!(actor.key().sequence, 1);
    let updates = s.subscribe();
    let start = actor
        .call("solve", &request(json!({"mode":MODE}), 1).to_string())
        .unwrap();
    assert_eq!(start["revision"], 1);
    let id = start["job_id"].as_str().unwrap();
    let p = wait_for_job(&s, id, &updates, Duration::from_secs(10));
    assert_eq!(p["revision"], 1);
    assert_eq!(p["solve"], start["job_id"]);
    let done = wait_for_job(&s, id, &updates, Duration::from_secs(10));
    assert_eq!(done["event"], "outcome");
    assert_eq!(done["report"]["state"], "completed", "{done}");
    assert_eq!(done["revision"], 1);
    assert_eq!(done["current"], true);
    assert_eq!(done["report"]["revision"], 1);
    assert!(
        s.0.events
            .lock()
            .unwrap()
            .sources
            .contains_key(start["job_id"].as_str().unwrap())
    );
}

#[test]
fn a_window_can_read_while_publishing_and_a_second_writer_cannot_overtake_its_change() {
    let list = Box::leak(Box::new(Capabilities::installed().unwrap()));
    let s = Session::open(
        list,
        properties(),
        (),
        Sources::default(),
        SolveJobRegistry::native().unwrap(),
        Bindings::new(),
    )
    .unwrap();
    let assistant = s.begin("trial", "R").unwrap();
    let (opened, ready) = mpsc::channel();
    let (release, resume) = mpsc::channel();
    let wait = Mutex::new(resume);
    let (screen, messages) = mpsc::channel();
    let window = s.clone();
    let bound = Duration::from_secs(5);
    s.connect(move |message| {
        if message["event"] == "view" && message["view"]["revision"] == 2 {
            let copy = window.window("read_model", &packet(json!({}))).unwrap();
            opened.send(copy).unwrap();
            wait.lock().unwrap().recv_timeout(bound).unwrap();
        }
        screen.send(message).unwrap();
    });
    let first = s.clone();
    let writer =
        std::thread::spawn(move || first.window("apply_changes", &construction().to_string()));
    let copy = ready.recv_timeout(bound).unwrap();
    assert_eq!(copy["revision"], 2);
    assert_eq!(copy["document"], json!(s.current().1.records()));
    let applied = s.subscribe();
    let (done, answer) = mpsc::channel();
    let second = std::thread::spawn(move || {
        let mut create = construction()["arguments"]["changes"][0].clone();
        create["arguments"]["target"] = json!("extra");
        let receipt = assistant
            .call(
                create["operation"].as_str().unwrap(),
                &packet(create["arguments"].clone()),
            )
            .unwrap();
        let current = assistant.call("read_model", &packet(json!({}))).unwrap();
        done.send((receipt, current)).unwrap();
        assistant.end("complete").unwrap();
    });
    let change = applied.recv_timeout(bound).unwrap();
    assert_eq!(change["event"], "change");
    assert_eq!(change["model"], 3);
    assert_eq!(change["change"]["author"], "assistant");
    assert_eq!(s.current().0, 3);
    assert!(matches!(
        answer.recv_timeout(Duration::from_millis(100)),
        Err(mpsc::RecvTimeoutError::Timeout)
    ));
    release.send(()).unwrap();
    let (receipt, current) = answer.recv_timeout(bound).unwrap();
    assert_eq!(receipt["model"], 3);
    assert_eq!(current["document"], json!(s.current().1.records()));
    let received: Vec<_> = messages.try_iter().take(9).collect();
    assert_eq!(received[6], json!({"event":"view","view":copy}));
    assert_eq!(received[7], change);
    assert_eq!(received[8], json!({"event":"view","view":current}));
    assert_eq!(writer.join().unwrap().unwrap()["model"], 2);
    second.join().unwrap();
    assert_eq!(messages.try_recv().unwrap()["reason"], "complete");
    s.disconnect();
    assert!(matches!(
        messages.try_recv(),
        Err(mpsc::TryRecvError::Disconnected)
    ));
    assert!(matches!(
        applied.try_iter().last().unwrap()["event"].as_str(),
        Some("ended")
    ));
    assert!(matches!(
        applied.try_recv(),
        Err(mpsc::TryRecvError::Disconnected)
    ));
}

#[test]
fn only_model_project_library_and_pack_files_and_the_two_result_exports_use_native_dialogs() {
    let list = Capabilities::installed().unwrap();
    let session = build(&list, SolveJobRegistry::native().unwrap());
    for name in list.descriptions(Layer::Window).keys() {
        assert_eq!(
            session.opens_file_dialog(name),
            matches!(
                name.as_str(),
                "open_model" | "save_model" | "open_project" | "save_project"
                    | "open_library" | "inspect_rule_source" | "save_result_table" | "save_rule_outcomes"
            ),
            "{name}"
        );
    }
    assert!(!session.opens_file_dialog("unlisted"));
    for name in ["open_model", "save_model", "open_project", "save_project", "open_library", "inspect_rule_source"] {
        let refusal = session.window_with_chooser(name, &packet(json!({})), &|| panic!("export choice"));
        assert_eq!(refusal.unwrap_err(), "Expected an export choice");
    }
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
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/cantilever-properties.json");
    let opened = session
        .window_with_dialog("open_model", &packet(json!({})), &|_| {
            Ok(Some(file.clone()))
        })
        .unwrap();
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
    let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/cantilever-properties.json");
    let prior = s.current().1.state_id();
    let receiver = s.subscribe();
    for (revision, reason) in [
        (1, "Invalid second document"),
        (u64::MAX, "No further revision number is available"),
    ] {
        s.state().revision = revision;
        let args = request(json!({}), revision).to_string();
        assert_eq!(
            s.window_with_dialog("open_model", &args, &|choice| {
                assert!(matches!(choice, services::Prompt::Open { loss, .. } if !loss.any()));
                Ok(Some(file.clone()))
            })
            .unwrap_err(),
            format!("{reason}\nThe open work is unchanged.")
        );
        assert_eq!(s.current().0, revision);
        assert_eq!(s.current().1.state_id(), prior);
        assert!(receiver.try_recv().is_err());
    }
}

//! Compare both native callers to the held editor, using every supplied operation.
#![cfg(test)]
use crate::SolveBytes;
use crate::{Bindings, Capabilities, Session, SolveJobRegistry, blank};
use open_pipe_stress_operation_applier::editor::{Action, Catalogue, Editor, RecordKinds, Sources};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use swbpipe_model_records::model::{Author, Model, Record, definition::MODEL};

#[path = "../tests/support/published.rs"]
mod published;
mod project;

#[path = "../../crates/operations/tests/support/editor.rs"]
mod fixture;
use fixture::document;
#[path = "../../crates/operations/tests/support/example_model.rs"]
mod example_model;

fn inputs() -> Sources {
    let mut inputs = Sources::default();
    inputs.layout(&["bound-pipe", "next-row"]).unwrap();
    inputs
        .add_library(
            "sample",
            "opened-library.json",
            include_bytes!("../../crates/operations/tests/fixtures/opened-library.json"),
        )
        .unwrap();
    inputs
}

fn catalogue() -> (PathBuf, Capabilities) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let operations = root.join("../crates/operations/declarations");
    let list = Capabilities::discover(
        &operations,
        &root.join("services"),
        &root.join("../crates/results/kinds"),
    )
    .unwrap();
    (operations, list)
}

fn geometry_matches(model: &Model, geometry: &Value) {
    use swbpipe_model_records::model::definition::Form;
    use swbpipe_units::{Dimension, UnitId, convert, unit_by_symbol};
    let mut connections = Vec::new();
    let mut points = Vec::new();
    let mut ends = Vec::new();
    for row in &model.records().records {
        let mut links = json!({});
        for (field, domain) in &MODEL.records[&row.kind].fields {
            let types = &MODEL.types[domain];
            if types.form == Form::Reference && types.of == ["node"] {
                if let Some(id) = row.text(field) {
                    links[field] = json!(id);
                }
            }
        }
        if links != json!({}) {
            connections.push(json!({"id":row.id,"kind":row.kind,"nodes":links}));
        }
        if matches!(row.kind.as_str(), "node" | "end") {
            let coordinates = ["x", "y", "z"].map(|key| {
                row.quantity(key).and_then(|q| {
                    let unit = unit_by_symbol(&q.unit, Dimension::Length).unwrap();
                    convert(q.value, unit, UnitId::Meter)
                        .ok()
                        .filter(|n| n.is_finite())
                })
            });
            let destination = if row.kind == "node" {
                &mut points
            } else {
                &mut ends
            };
            destination.push(json!({"id":row.id,"metres":coordinates}));
        }
    }
    assert_eq!(geometry["connections"], json!(connections));
    assert_eq!(geometry["points"], json!(points));
    assert_eq!(geometry["ends"], json!(ends));
}

fn representative() -> Model {
    let mut draft = example_model::example_document().records().clone();
    let mut kinds = std::collections::BTreeSet::new();
    kinds.insert(draft.project.kind.clone());
    for row in &draft.records {
        kinds.insert(row.kind.clone());
    }
    for kind in MODEL.records.keys() {
        if !kinds.contains(kind) {
            draft.records.push(Record {
                kind: kind.clone(),
                id: format!("draft-{kind}"),
                fields: Default::default(),
                kept: vec![],
                source: draft.project.source.clone(),
            });
        }
    }
    Model::from_records(draft).unwrap()
}

// Why: A create names a new target. Its references still have to resolve in the open model.
fn record_arguments(action: &Action, args: &Value) -> Vec<String> {
    use swbpipe_model_records::model::definition::Form;
    let record = match action {
        Action::Create { record, .. } | Action::Assign { record } => record,
        Action::Corner {} => return vec!["/corner/incoming".into()],
        _ => return vec!["/target".into()],
    };
    let kind = match record {
        RecordKinds::Fixed(kind) => kind.as_str(),
        RecordKinds::Choice(_) => args["record"].as_str().unwrap(),
        RecordKinds::WithDefault { default, .. } => args["record"].as_str().unwrap_or(default),
    };
    let mut pointers = Vec::new();
    if args.get("case").is_some() {
        pointers.push("/case".into());
    }
    for (name, value) in args["values"].as_object().unwrap() {
        let domain = &MODEL.records[kind].fields[name];
        match MODEL.types[domain].form {
            Form::Reference => pointers.push(format!("/values/{name}")),
            Form::References if !value.as_array().unwrap().is_empty() => {
                pointers.push(format!("/values/{name}/0"));
            }
            _ => {}
        }
    }
    pointers
}

#[test]
fn both_clients_read_identical_records_and_the_catalogue_has_no_obsolete_commands() {
    let (path, list) = catalogue();
    let before = representative();
    let session = Session::open(
        &list,
        before.clone(),
        (),
        inputs(),
        SolveJobRegistry::native().unwrap(),
        Bindings::new(),
    )
    .unwrap();
    let host = session.begin("model-test", "R").unwrap();
    let commands = session.window_commands();
    let tools = host.tools().unwrap();
    let editor = Catalogue::discover(&path).unwrap();
    assert!(editor.operations().count() >= 62);
    for op in editor.operations() {
        assert_eq!(commands[&op.name], tools[&op.name]);
        assert_eq!(commands[&op.name]["example"], json!(op.example));
        assert_eq!(commands[&op.name]["operation"], json!(op.effect));
    }
    let read = json!({"id":"test","request":"R","arguments":{}}).to_string();
    let mut local = session.window("read_model", &read).unwrap();
    assert_eq!(local, host.call("read_model", &read).unwrap());
    assert_eq!(local["document"], json!(before.records()));
    local["document"]["project"]["id"] = json!("modified");
    assert_eq!(session.current().1.stored(), before.stored());
    assert!(session.window("save_report_package", &read).is_err());
    assert!(host.call("save_report_package", &read).is_err());
    assert_eq!(blank().records().records.len(), 0);
}

#[test]
fn every_operation_agrees_with_the_editor_only_at_the_held_revision() {
    let (path, list) = catalogue();
    let editor = Catalogue::discover(&path).unwrap();
    let first = representative();
    let mut ran = 0;
    // Why: An edit of the open pack counts another revision. tests/evaluate_rules.rs makes those.
    let of_the_model = || editor.operations().filter(|entry| !matches!(entry.effect, Action::Other { .. }));
    for definition in of_the_model() {
        let name = definition.name.as_str();
        let args = serde_json::to_value(&definition.example).unwrap();
        for actor in [Author::Person, Author::Assistant] {
            let session = Session::open(
                &list,
                first.clone(),
                (),
                inputs(),
                SolveJobRegistry::native().unwrap(),
                Bindings::new(),
            )
            .unwrap();
            let host = session.begin("model-test", "R").unwrap();
            let events = session.subscribe();
            let invoke = |name: &str, body: &Value| match actor {
                Author::Person => session.window(name, &body.to_string()),
                Author::Assistant => host.call(name, &body.to_string()),
            };
            let mut expected = Editor::new(&editor, first.clone(), ())
                .unwrap()
                .with_sources(inputs());
            let first_step = json!({"id":"initial","operation":"rename_node","arguments":{"target":"unused-node","values":{"name":"Before"}}});
            let initial = json!({"id":"initial","request":"R","expected":{"model":1},"arguments":first_step["arguments"]});
            invoke(first_step["operation"].as_str().unwrap(), &initial).unwrap();
            expected.apply(actor, "R", &first_step.to_string()).unwrap();
            assert_eq!(events.try_recv().unwrap()["event"], "change");
            assert_eq!(events.try_recv().unwrap()["event"], "view");
            let prior = session.current();
            assert_eq!(prior.0, 2);
            assert_eq!(prior.1.stored(), expected.model().stored());
            let read = json!({"id":"inspect","request":"R","arguments":{}});
            let history = invoke("read_history", &read).unwrap();
            assert_eq!(history["steps"].as_array().unwrap().len(), 1);
            let step = json!({"operation":name,"id":"check","arguments":args});
            let mut input = json!({"id":"check","request":"R","arguments":args});
            let mut batch =
                json!({"id":"group","request":"R","arguments":{"changes":[first_step,step]}});
            let unpaid = session.unsaved();
            for stale in [None, Some(0), Some(1), Some(3)] {
                if let Some(n) = stale {
                    input["expected"] = json!({"model":n});
                    batch["expected"] = json!({"model":n});
                }
                for (kind, request) in [(name, &input), ("apply_changes", &batch)] {
                    let reason = invoke(kind, request).unwrap_err();
                    assert!(reason.contains("revision"), "{name} {actor:?} {reason}");
                }
            }
            input["expected"] = json!({"model":prior.0});
            for bad in [Value::Null, json!([]), json!({})] {
                let mut invalid = input.clone();
                invalid["arguments"] = bad;
                assert!(invoke(name, &invalid).is_err(), "{name}");
            }
            let mut missing = input.clone();
            missing["arguments"]
                .as_object_mut()
                .unwrap()
                .remove("target")
                .unwrap();
            let mut wrong = input.clone();
            wrong["arguments"]["target"] = json!(42);
            for invalid in [missing, wrong] {
                assert!(
                    invoke(name, &invalid).is_err(),
                    "{name} {actor:?}: {invalid}"
                );
            }
            for pointer in record_arguments(&definition.effect, &args) {
                let mut invalid = input.clone();
                let id = invalid["arguments"].pointer_mut(&pointer).unwrap();
                assert!(
                    prior.1.get(id.as_str().unwrap()).is_some(),
                    "{name}: {pointer}"
                );
                *id = json!("no-such-record");
                assert!(
                    invoke(name, &invalid).is_err(),
                    "{name} {actor:?}: {pointer}"
                );
            }
            let unchanged = session.current();
            assert_eq!(unchanged.0, prior.0);
            assert_eq!(unchanged.1.stored(), prior.1.stored());
            assert_eq!(session.unsaved(), unpaid);
            assert_eq!(invoke("read_history", &read).unwrap(), history);
            assert!(events.try_recv().is_err());
            let changes = expected
                .apply(actor, "R", &step.to_string())
                .unwrap_or_else(|e| panic!("{name} {e}"));
            let actual = invoke(name, &input).unwrap_or_else(|e| panic!("{actor:?} {name} {e}"));
            assert_eq!(actual["changes"], json!(changes), "{name}");
            assert_eq!(actual["step"], 2, "{name}");
            let event = events.try_recv().unwrap();
            assert_eq!(event["change"], json!(changes[0]));
            let view = events.try_recv().unwrap();
            assert_eq!(view["event"], "view");
            let (revision, model) = session.current();
            assert_eq!(revision, 3);
            assert_eq!(
                model.stored(),
                expected.model().stored(),
                "{actor:?} {name}"
            );
            let reopened = Model::open(model.stored()).unwrap();
            assert_eq!(view["view"]["document"], json!(reopened.records()));
            assert_eq!(view["view"]["revision"], revision);
            assert_eq!(view["view"]["geometry"]["revision"], revision);
            geometry_matches(&reopened, &view["view"]["geometry"]);
            assert_eq!(view["view"]["state"], reopened.state_id());
            assert!(events.try_recv().is_err());
            for (action, at, restored) in [("undo", 3, &prior.1), ("redo", 4, &reopened)] {
                let packet =
                    json!({"id":"move","request":"R","arguments":{},"expected":{"model":at}});
                let answer = invoke(action, &packet)
                    .unwrap_or_else(|reason| panic!("{actor:?} {name} {action}: {reason}"));
                assert_eq!(answer["movement"]["author"], json!(actor));
                assert_eq!(answer["movement"]["steps"], json!([2]));
                assert_eq!(answer["movement"]["changes"], actual["changes"], "{name}");
                assert_eq!(answer["model"], at + 1);
                assert_eq!(answer["pack"], 1);
                let held = session.current();
                assert_eq!(held.0, at + 1);
                assert_eq!(held.1.stored(), restored.stored(), "{name} {action}");
                assert_eq!(events.try_recv().unwrap(), answer);
                let view = events.try_recv().unwrap();
                assert_eq!(view["view"]["revision"], at + 1);
                assert_eq!(view["view"]["geometry"]["revision"], at + 1);
                assert_eq!(view["view"]["document"], json!(restored.records()));
                let steps = invoke("read_history", &read).unwrap();
                assert_eq!(steps["steps"][1]["applied"], action == "redo");
                assert_eq!(steps["steps"][1]["request"], "R");
                assert_eq!(steps["steps"][1]["author"], json!(actor));
                assert!(events.try_recv().is_err());
            }
            ran += 1;
        }
    }
    assert_eq!(ran, 2 * of_the_model().count());
}

// Why: Only the session holds the input. The command may supply just the mode and revision.
pub(crate) fn solve_open_model(
    session: &Session<'_, ()>,
    revision: u64,
    mode: &str,
) -> Result<std::sync::Arc<SolveBytes>, String> {
    let call = |name, arguments| {
        let packet = json!({"id":"comparison", "request":"recorded",
            "expected":{"model":revision}, "arguments":arguments});
        session.window(name, &packet.to_string()).unwrap()
    };
    let reader = session.subscribe();
    let receipt = call("solve", json!({"mode":mode}));
    let id = receipt["job_id"].as_str().unwrap();
    assert_eq!(receipt["revision"], revision);
    let event = |name| {
        let message = reader
            .recv_timeout(std::time::Duration::from_secs(600))
            .unwrap();
        assert_eq!(message["event"], name);
        assert_eq!(message["revision"], revision);
        message
    };
    let progress = event("progress");
    assert_eq!(progress["solve"], id);
    assert_eq!(progress["state"], receipt["state"]);
    let outcome = event("outcome");
    assert_eq!(outcome["current"], true);
    let report = &outcome["report"];
    assert_eq!(report["job_id"], id);
    assert_eq!(report["revision"], revision);
    assert_eq!(report["resource"]["received"], true);
    let pid = report["resource"]["worker_pid"].as_u64().unwrap();
    assert!(pid > 0);
    assert_ne!(pid, u64::from(std::process::id()));
    let status = call("solve_status", json!({"solve":id}));
    assert_eq!(status["current"], true);
    assert_eq!(status["revision"], revision);
    assert_eq!(&status["report"], report);
    if !report["result_available"].as_bool().unwrap() {
        assert_eq!(report["state"], "failed", "{report:?}");
        assert!(session.solved(id, revision).is_err());
        return Err(report["error_message"].as_str().unwrap().to_owned());
    }
    let query = json!({"solve":id,"revision":revision});
    let result = call("read_results", query.clone());
    let saved = session.solved(id, revision).unwrap();
    assert_eq!(saved.revision, revision);
    assert_eq!(saved.job, id);
    assert_eq!(result["solve"], id);
    assert_eq!(result["current"], true);
    assert_eq!(result["revision"], revision);
    assert_eq!(result["state"], saved.state);
    assert_eq!(&result["report"], report);
    let discarded = call("discard_solve_preview", query);
    assert_eq!(discarded, event("preview_discarded"));
    assert_eq!(discarded["solve"], id);
    assert!(session.solved(id, revision).is_err());
    Ok(saved)
}

// Why: Negative controls that cannot open as a model still owe a worker refusal on the original input.
fn public_solve<T>(
    admission: &Result<swbpipe_case_solving::SolveInputChecks, String>,
    from_reopened_session: impl FnOnce() -> Result<T, String>,
    raw: impl FnOnce() -> Result<T, String>,
) -> (&'static str, Result<T, String>) {
    match admission {
        Ok(_) => ("reopened", from_reopened_session()),
        Err(reason) => {
            let Err(observed) = raw() else {
                panic!("The worker solved a request refused at admission");
            };
            assert_eq!(&observed, reason);
            ("refusal", Err(observed))
        }
    }
}

#[test]
fn a_malformed_input_still_has_to_reach_the_worker_and_fail_for_the_same_reason() {
    use swbpipe_case_solving::{
        LinearStaticPreviewRequest, PreviewSolverMode, run_linear_static_preview_value_with_mode,
    };
    let request = json!({"model":{"nodes":[{}]},"materials":[]});
    let check = LinearStaticPreviewRequest::solve_input_checks_value(request.clone());
    let (route, observed) = public_solve(
        &check,
        || panic!("Cannot open an incomplete record"),
        || {
            run_linear_static_preview_value_with_mode(request, PreviewSolverMode::SparseInteractive)
                .map(drop)
        },
    );
    assert_eq!(route, "refusal");
    assert_eq!(observed.unwrap_err(), "request: missing field `id`");
    for changed in [Ok(()), Err("other".to_owned())] {
        let outcome = std::panic::catch_unwind(|| public_solve(&check, || Ok(()), || changed));
        assert!(outcome.is_err());
    }
}

#[test]
fn an_admitted_request_must_keep_the_native_sessions_own_answer_or_refusal() {
    let admitted = Ok(swbpipe_case_solving::SolveInputChecks {
        before_formation: vec![],
        load_generation: vec![],
    });
    for reply in [Ok(17), Err("session refused".to_owned())] {
        let (route, actual) = public_solve(
            &admitted,
            || reply.clone(),
            || panic!("Bypassed the session"),
        );
        assert_eq!(route, "reopened");
        assert_eq!(actual, reply);
    }
}

// Why: This entry accepts the translator's IF-06 requests exclusively in the test binary.
#[test]
fn translated_request_comparison() {
    use crate::solve_command::start_preview_mechanics_job;
    use std::io::{BufRead, Write};
    use std::process::Command;
    use std::sync::mpsc;
    use swbpipe_case_solving::{LinearStaticPreviewRequest, PreviewSolverMode};
    use swbpipe_solve_process::{WORKER_FLAG, WorkerLauncher};

    struct Process(PathBuf, Option<&'static str>);
    impl WorkerLauncher for Process {
        fn command(&self) -> std::io::Result<Command> {
            if let Some(workload) = self.1 {
                // Why: libtest prints before the child starts. Preserve the protocol pipe on fd 3.
                let mut command = Command::new("/bin/sh");
                command
                    .args(["-c", r#"exec "$@" 3>&1 >/dev/null"#, "worker-test"])
                    .arg(&self.0)
                    .args([
                        "solve_worker::tests::worker_child_entry",
                        "--exact",
                        "--test-threads=1",
                        "--quiet",
                    ])
                    .env_clear()
                    .env("SWBPIPE_TEST_SOLVE_WORKER", "1")
                    .env("SWBPIPE_TEST_WORKER_OUT_FD", "3")
                    .env("SWBPIPE_TEST_WORKER_WORKLOAD", workload);
                return Ok(command);
            }
            let mut command = Command::new(&self.0);
            command.env_clear().arg(WORKER_FLAG);
            Ok(command)
        }
    }
    let Some(worker) = std::env::var_os("SWBPIPE_COMPARE_EXECUTABLE") else {
        assert!(blank().straight_static_input().is_err());
        assert!(
            !catalogue()
                .1
                .descriptions(crate::Layer::Window)
                .contains_key("translated_request_comparison")
        );
        return;
    };
    let typed = std::env::var_os("SWBPIPE_COMPARE_TYPED").is_some();
    let registry = |program: PathBuf, workload: Option<&'static str>| {
        let mut jobs = SolveJobRegistry::native()
            .unwrap()
            .process(Arc::new(Process(program, workload)));
        jobs.reference_output = workload.is_some();
        jobs
    };
    let native = registry(worker.into(), typed.then_some("typed"));
    let reference = (!typed).then(|| {
        registry(
            std::env::var_os("SWBPIPE_COMPARE_REFERENCE")
                .unwrap()
                .into(),
            Some("original"),
        )
    });
    let list = Capabilities::installed().unwrap();
    let kinds = published::kinds();
    let mut messages = 0;
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let (project, line) = match line.split_once('\t') {
            Some((route @ ("project" | "project-check" | "s6-value"), body)) => (Some(route), body),
            _ => (None, line.as_str()),
        };
        let (revision, mode, request): (u64, String, Value) =
            serde_json::from_str(line).unwrap();
        if project.is_some() {
            assert!(!typed);
            assert_eq!(mode, "sparse_interactive");
        }
        assert!(PreviewSolverMode::from_wire(&mode).is_some());
        assert_eq!(revision, messages + 1);
        let request = Arc::new(request);
        // Why: The oracle must not share the session's projection of the model.
        let start_comparison = |mut jobs: SolveJobRegistry| {
            let (finished, reader) = mpsc::channel();
            jobs.notify(move |status| finished.send(status).unwrap());
            let started = start_preview_mechanics_job(
                &jobs,
                revision,
                format!("request-{revision}"),
                &request,
                &mode,
            )
            .unwrap();
            move || {
                let report = reader
                    .recv_timeout(std::time::Duration::from_secs(600))
                    .unwrap();
                assert_eq!(started.job_id, report.job_id);
                assert_eq!(report.revision, revision);
                assert!(report.resource.received);
                assert_ne!(
                    report.resource.worker_pid.unwrap(),
                    std::process::id() as i32
                );
                if report.result_available {
                    let saved = jobs.result(&report.job_id).unwrap();
                    assert_eq!(saved.revision, revision);
                    assert!(jobs.dispose_result(&report.job_id).unwrap());
                    Ok(saved)
                } else {
                    assert!(
                        !typed,
                        "Typed comparison did not produce an envelope: {report:?}"
                    );
                    assert_eq!(report.state, "failed", "{report:?}");
                    Err(report.error_message.unwrap())
                }
            }
        };
        let (route, reply) = if let Some(oracle) = &reference {
            let check =
                LinearStaticPreviewRequest::solve_input_checks_value(request.as_ref().clone());
            // Why: Submit the original bytes before the round trip, independent of the reopened records.
            let original = start_comparison(oracle.clone());
            let mut reopened = None;
            let (route, actual) = public_solve(
                &check,
                || {
                    let (session, file) =
                        Session::reopened_translation(&list, &request, revision, native.clone())
                            .unwrap();
                    reopened = Some(file);
                    solve_open_model(&session, revision, &mode)
                },
                || start_comparison(native.clone())(),
            );
            assert_eq!(route == "reopened", check.is_ok());
            assert_eq!(check.is_ok(), reopened.is_some());
            let (route, published) = match (actual, original()) {
                (Ok(saved), Ok(prior)) => {
                    assert_eq!(saved.state, reopened.unwrap().state);
                    let text = published::compare(&saved, prior.context(), kinds.clone());
                    let (route, text) = if let Some(path) = project {
                        let reopened = project::compare(
                            &request, &saved, &native, kinds.clone(), &text, path == "project-check",
                        );
                        (path, reopened)
                    } else {
                        (route, text)
                    };
                    (route, format!("{{\"Ok\":{text}}}"))
                }
                (Err(error), Err(original)) => {
                    assert_eq!(error, original);
                    assert!(project.is_none(), "A recorded case failed to solve");
                    (route, serde_json::to_string(&Result::<(), _>::Err(error)).unwrap())
                }
                _ => panic!("The application and reference worker disagreed on publication"),
            };
            let inputs = check.map(|report| (report.before_formation, report.load_generation));
            (
                route,
                format!(
                    "[{},{}]",
                    serde_json::to_string(&inputs).unwrap(),
                    published
                ),
            )
        } else {
            (
                "typed",
                start_comparison(native.clone())()
                    .unwrap()
                    .context()
                    .to_owned(),
            )
        };
        // Why: The observer must distinguish a session solve from a direct refusal without changing result bytes.
        println!("SWBPIPE_OBSERVATION {revision} {route}\t{reply}");
        std::io::stdout().flush().unwrap();
        messages += 1;
    }
    assert!(messages > 0);
}

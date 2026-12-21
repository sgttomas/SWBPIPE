//! A native session owns its results and work in progress even when a host retains the registry.
pub mod support;

use std::sync::{Mutex, mpsc};
use std::time::Duration;
use support::*;

const WAIT: Duration = Duration::from_secs(20);

fn open(list: &Capabilities, jobs: SolveJobRegistry) -> Session<'_, ()> {
    let session = Session::open(
        list,
        properties(),
        (),
        Default::default(),
        jobs,
        Bindings::new(),
    )
    .unwrap();
    session
        .window("apply_changes", &construction().to_string())
        .unwrap();
    session
}

fn solve(session: &Session<'_, ()>) -> String {
    let input = request(json!({"mode":"sparse_interactive"}), 2).to_string();
    session.window("solve", &input).unwrap()["job_id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn only_the_last_session_handle_releases_the_held_result() {
    let catalogue = catalogue();
    let registry = jobs();
    let session = open(&catalogue, registry.clone());
    let events = session.subscribe();
    let id = solve(&session);
    assert_eq!(
        wait_for_job(&session, &id, &events, WAIT)["event"],
        "progress"
    );
    let completed = wait_for_job(&session, &id, &events, WAIT);
    assert_eq!(completed["report"]["job_id"], id);
    assert_eq!(completed["report"]["state"], "completed", "{completed}");
    let result = Arc::downgrade(&session.solved(&id, 2).unwrap());
    let reader = session.clone();
    let assistant = session.begin("trial", "R").unwrap();
    drop(session);
    assert!(result.upgrade().is_some());
    drop(reader);
    let read = request(json!({"solve":id,"revision":2}), 2);
    assert_eq!(
        assistant.call("read_results", &read.to_string()).unwrap()["current"],
        true
    );
    assistant.end("finished").unwrap();
    drop(assistant);
    assert!(result.upgrade().is_none());
    drop(registry);
}

#[test]
fn dropping_the_session_abandons_an_in_flight_child_without_publishing_its_result() {
    let catalogue = catalogue();
    let (arrived, ready) = mpsc::channel();
    let (release, resume) = mpsc::channel();
    let resume = Mutex::new(resume);
    let registry = jobs().receive(move |revision| {
        arrived.send(revision).unwrap();
        let _ = resume.lock().unwrap().recv_timeout(WAIT);
    });
    let session = open(&catalogue, registry.clone());
    let events = session.subscribe();
    let id = solve(&session);
    assert_eq!(wait_for_job(&session, &id, &events, WAIT)["solve"], id);
    assert_eq!(wait_for_job(&session, &id, &ready, WAIT), 2);
    drop(session);
    release.send(()).unwrap();
    let outcome = events.recv_timeout(WAIT).unwrap();
    assert_eq!(outcome["event"], "outcome");
    assert_eq!(outcome["revision"], 2);
    let report = &outcome["report"];
    assert_eq!(report["job_id"], id);
    assert_eq!(report["state"], "cancelled", "{report}");
    assert_eq!(report["result_available"], false);
    assert!(
        report["cancellation_status"]
            .as_str()
            .unwrap()
            .starts_with("abandoned_by_session_reset")
    );
    drop(registry);
}

#[test]
fn a_missing_notification_reports_the_job_and_still_fails() {
    let list = catalogue();
    let session = open(&list, jobs());
    let events = session.subscribe();
    let id = solve(&session);
    assert_eq!(
        wait_for_job(&session, &id, &events, WAIT)["event"],
        "progress"
    );
    let done = wait_for_job(&session, &id, &events, WAIT);
    assert_eq!(done["report"]["state"], "completed", "{done}");
    let failure = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        wait_for_job(&session, &id, &events, Duration::ZERO)
    }))
    .unwrap_err();
    let reason = failure.downcast_ref::<String>().unwrap();
    for field in [
        "Timeout",
        "job_id",
        id.as_str(),
        "completed",
        "resource_refusal",
        "queue_reason",
    ] {
        assert!(reason.contains(field), "{reason}");
    }
}

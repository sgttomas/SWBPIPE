//! Stop a request once the source reply is ready but still inside the project read.
use crate::{Bindings, Capabilities, Session, SolveJobRegistry, blank};
use serde_json::{Value, json};
use std::cell::Cell;
use std::fs;
use std::sync::mpsc;
use std::time::{Duration, Instant};

thread_local! {
    pub(super) static PAUSE: Cell<Option<Box<dyn FnOnce()>>> = const { Cell::new(None) };
}

#[test]
fn stop_retires_a_pending_read_before_a_later_request_or_save() {
    let limit = Duration::from_secs(10);
    let catalogue = Capabilities::installed().unwrap();
    let model = blank();
    let session = Session::open(
        &catalogue,
        model.clone(),
        (),
        Default::default(),
        SolveJobRegistry::native().unwrap(),
        Bindings::new(),
    )
    .unwrap();
    let packet = |arguments: Value| {
        json!({"id":"source","request":"R","expected":{"model":1},"arguments":arguments})
            .to_string()
    };
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).unwrap();
    let folder = std::env::temp_dir().join(format!("source-stop-{:x}", u128::from_ne_bytes(nonce)));
    fs::create_dir(&folder).unwrap();
    let path = folder.join("trial.swbpipe");
    let copy = path.with_extension("json");
    session
        .window_with_dialog("save_project", &packet(json!({})), &|_| {
            Ok(Some(path.clone()))
        })
        .unwrap();
    let bytes = fs::read(&path).unwrap();
    let request =
        packet(json!({"state":model.state_id(),"query":{"kind":"library","offset":0,"limit":4}}));
    let command = "read_project_sources";
    let expected = session.window(command, &request).unwrap();
    let first = session.begin("trial", "R").unwrap();
    let (ready, entered) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let (chosen, saving) = mpsc::channel();
    let (done, result) = mpsc::channel();
    let (wrote, saved) = mpsc::channel();
    std::thread::scope(|scope| {
        let read = &first;
        let args = &request;
        scope.spawn(move || {
            PAUSE.set(Some(Box::new(move || {
                ready.send(()).unwrap();
                wait.recv_timeout(limit).unwrap();
            })));
            done.send(read.call(command, args)).unwrap();
        });
        entered.recv_timeout(limit).unwrap();
        let start = Instant::now();
        let stopped = session
            .window("stop_request", &packet(json!(first.key())))
            .unwrap();
        let elapsed = start.elapsed();
        assert_eq!(stopped["event"], "ended");
        assert!(first.tools().is_err());
        assert!(result.try_recv().is_err());
        let next = session.begin("trial", "R").unwrap();
        scope.spawn(|| {
            wrote
                .send(
                    session.window_with_dialog("save_model", &packet(json!({})), &|_| {
                        chosen.send(()).unwrap();
                        Ok(Some(copy.clone()))
                    }),
                )
                .unwrap();
        });
        saving.recv_timeout(limit).unwrap();
        assert!(!copy.exists());
        let start = Instant::now();
        release.send(()).unwrap();
        assert_eq!(
            result.recv_timeout(limit).unwrap().unwrap_err(),
            "The assistant request has ended."
        );
        saved.recv_timeout(limit).unwrap().unwrap();
        eprintln!(
            "Stop {elapsed:?}, release through following save {:?}",
            start.elapsed()
        );
        assert_eq!(next.call(command, &request).unwrap(), expected);
        next.end("Done").unwrap();
    });
    assert_eq!(session.current().0, 1);
    assert_eq!(session.current().1.stored(), model.stored());
    assert!(session.unsaved().is_empty());
    assert_eq!(fs::read(&path).unwrap(), bytes);
    drop(session);
    fs::remove_file(copy).unwrap();
    fs::remove_file(path).unwrap();
    fs::remove_dir(folder).unwrap();
}

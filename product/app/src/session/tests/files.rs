//! Replacing the native document must be atomic even if a previous job finishes during cancellation.
use super::*;
use crate::services::{DocumentFile, Opened, Prompt, Snapshot, SourceDialog};

const REPLACE: DocumentFile = DocumentFile::Replace(
    SourceDialog {
        title: "Read local sample",
        filter: "Document",
        extension: "json",
        warning: "Replace sample?",
        message: "The unsaved sample will be discarded.",
        unavailable: "Use the window",
    },
    |path| {
        assert_eq!(path, std::path::Path::new("chosen.json"));
        Ok(Opened {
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
            let Prompt::Open { unsaved, .. } = prompt else {
                panic!("Expected a source")
            };
            assert_eq!(unsaved, dirty);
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
        assert_eq!(replace(&s, revision, false).unwrap_err(), reason);
        assert_eq!(s.current().0, revision);
        assert_eq!(s.current().1.state_id(), prior);
        assert!(receiver.try_recv().is_err());
    }
}

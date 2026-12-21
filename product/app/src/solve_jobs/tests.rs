//! Verify job receipts and result custody independently of the UI and solver timing.
#![cfg(test)]
use super::*;
use crate::memory_pool::test_host::ScriptedHost;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

type Task = Box<dyn FnOnce() + Send + 'static>;

fn pool() -> Arc<MemoryPool> {
    MemoryPool::new(ScriptedHost::normal())
}

fn queued() -> (SolveJobRegistry, Receiver<Task>) {
    let (send, take) = mpsc::channel();
    let registry = SolveJobRegistry::with_hooks(
        pool(),
        Arc::new(CurrentExeLauncher),
        Arc::new(move |job| {
            send.send(job).unwrap();
            Ok(())
        }),
    );
    (registry, take)
}

#[cfg(feature = "native-smoke")]
#[test]
fn supplying_a_table_never_enqueues_a_worker_or_announces_invalid_bytes() {
    let (jobs, tasks) = queued();
    let original = jobs.pool_status();
    let error = jobs
        .supply_table(1, "state".into(), vec![0; 128])
        .unwrap_err();
    assert_eq!(error, "The supplied result could not be published");
    assert!(tasks.try_recv().is_err());
    assert_eq!(jobs.table().counts().retained, 0);
    assert_eq!(jobs.pool_status().reserved_bytes, original.reserved_bytes);
    assert!(jobs.supplied_report("unknown").is_err());
}

#[cfg(feature = "native-smoke")]
#[test]
fn full_queue_refuses_the_table_and_releases_its_reservation() {
    let (jobs, tasks) = queued();
    for n in 0..MAX_QUEUED_JOBS {
        submit(&jobs, n as u64 + 1);
    }
    let used = jobs.pool().reserved_total();
    let refusal = jobs
        .supply_table(1, "source".into(), vec![0; 64])
        .unwrap_err();
    assert!(refusal.contains("queue"), "{refusal}");
    assert_eq!(jobs.pool().reserved_total(), used);
    assert_eq!(tasks.try_iter().count(), MAX_QUEUED_JOBS);
}

#[cfg(feature = "native-smoke")]
#[test]
fn the_fixture_waits_for_temporary_memory_pressure_to_clear() {
    use crate::memory_pool::test_host::{CountingHost, GIB};
    let host = ScriptedHost::normal();
    host.set(|sample| sample.headroom_bytes = Some(8));
    let meter = CountingHost::staged(host, 2, 64 * GIB);
    let jobs = SolveJobRegistry::new(MemoryPool::new(meter.clone())).unwrap();
    let data = swbpipe_results::reader::Builder::with_context(0, 64, "{}".into())
        .unwrap()
        .finish()
        .unwrap();
    let job = jobs.supply_table(1, "source".into(), data).unwrap();
    assert!(meter.samples() >= 3);
    assert!(job.result_available);
    assert!(job.resource.worker_pid.is_none());
}

fn submit(jobs: &SolveJobRegistry, revision: u64) -> SolveJobStartReceipt {
    jobs.start(
        b"{}",
        revision,
        format!("source-{revision}"),
        PreviewSolverMode::SparseInteractive,
    )
    .unwrap()
}

fn response(jobs: &SolveJobRegistry, revision: u64, data: &[u8]) -> WorkerOutcome<Lease> {
    WorkerOutcome::Completed {
        revision,
        result: match std::str::from_utf8(data) {
            Ok(label) => swbpipe_results::reader::Builder::with_context(0, 64, label.into())
                .unwrap()
                .finish()
                .unwrap(),
            Err(_) => data.to_vec(),
        },
        lease: jobs.pool().acquire(64, LeasePurpose::Result).unwrap(),
    }
}

#[test]
fn a_registry_entry_without_a_source_cannot_identify_rows() {
    let (jobs, queue) = queued();
    let first = jobs
        .start(
            b"{}",
            9,
            String::new(),
            PreviewSolverMode::SparseInteractive,
        )
        .unwrap();
    drop(queue.recv().unwrap());
    jobs.complete(first.job_id.clone(), 9, Ok(response(&jobs, 9, b"retained")));
    let record = jobs.result(&first.job_id).unwrap();
    let list = crate::Capabilities::installed().unwrap();
    assert!(record.with_reader(list.kinds.clone(), |_| Ok(())).is_err());
}

#[test]
fn unexpected_worker_exits_bound_the_terminal_history_while_the_session_is_open() {
    let (jobs, queue) = queued();
    let mut ids = Vec::new();
    for revision in 1..=MAX_TERMINAL_RECORDS as u64 + 2 {
        let id = submit(&jobs, revision).job_id;
        drop(queue.recv().unwrap());
        drop(WorkerExit {
            registry: jobs.clone(),
            job_id: id.clone(),
        });
        let status = jobs.status(&id).unwrap();
        assert_eq!(status.state, "failed");
        assert_eq!(status.revision, revision);
        assert!(
            status
                .error_message
                .unwrap()
                .contains("SOLVE-WORKER-EXITED")
        );
        ids.push(id);
        assert_eq!(
            jobs.table().records.len(),
            ids.len().min(MAX_TERMINAL_RECORDS)
        );
    }
    for (index, id) in ids.iter().enumerate() {
        assert_eq!(jobs.known(id), index >= 2);
    }
    jobs.dispose_all_results();
    assert_eq!(jobs.table().records.len(), MAX_TERMINAL_RECORDS);
    assert_eq!(jobs.pool().reserved_total(), 0);
}

#[test]
fn the_registry_keeps_the_bound_revision_through_all_terminal_states_and_releases_result_memory() {
    let (mut jobs, queue) = queued();
    assert!(jobs.cancel("unknown", "x").is_err());
    assert!(
        jobs.dispose_result("missing")
            .unwrap_err()
            .message()
            .contains("unknown solve job")
    );
    let first = submit(&jobs, 9);
    let id = first.job_id;
    drop(queue.recv().unwrap());
    assert_eq!(jobs.status(&id).unwrap().revision, 9);
    assert_eq!(jobs.status(&id).unwrap().state, "queued");
    assert!(!jobs.cancel(&id, "bad token").unwrap().accepted);
    jobs.complete(id.clone(), 9, Ok(response(&jobs, 9, b"retained")));
    let original = jobs.result(&id).unwrap();
    assert_eq!(original.revision, 9);
    assert_eq!(original.state, "source-9");
    assert_eq!(original.context(), "retained");
    assert_eq!(original.reserved(), 64);
    assert!(
        !jobs
            .cancel(&id, &first.backend_cancellation_token)
            .unwrap()
            .accepted
    );

    let mut waiting = None;
    let mut oldest = None;
    for i in 0..=MAX_TERMINAL_RECORDS {
        let rev = i as u64 + 10;
        let receipt = submit(&jobs, rev);
        drop(queue.recv().unwrap());
        let key = receipt.job_id;
        oldest.get_or_insert(key.clone());
        let (outcome, expected, fragment) = match i {
            0 => (
                Ok(response(&jobs, rev + 1, b"other")),
                "failed",
                "revision changed",
            ),
            1 => (
                Ok(response(&jobs, rev, &[255])),
                "failed",
                "Invalid solved table",
            ),
            2 => (
                Ok(WorkerOutcome::ResultTooLarge {
                    result_bytes: 88,
                    limit_bytes: 66,
                }),
                "refused",
                "88 bytes, limit 66",
            ),
            3 => (
                Err(Box::new("synthetic calculation failure") as Box<dyn std::any::Any + Send>),
                "failed",
                "synthetic calculation failure",
            ),
            4 => (
                Ok(WorkerOutcome::Refused(ResourceRefusal::HeadroomUnknown)),
                "refused",
                "",
            ),
            _ => (
                Ok(WorkerOutcome::Failed("unavailable".into())),
                "failed",
                "unavailable",
            ),
        };
        if i == MAX_TERMINAL_RECORDS {
            let pending = submit(&jobs, 900);
            let task = queue.recv().unwrap();
            assert_eq!(jobs.status(&pending.job_id).unwrap().state, "queued");
            waiting = Some((pending, task));
        }
        jobs.complete(key.clone(), rev, outcome);
        assert!(
            jobs.result(&key)
                .unwrap_err()
                .message()
                .contains("No results held")
        );
        let state = jobs.status(&key).unwrap();
        assert_eq!(state.state, expected);
        assert_eq!(state.revision, rev);
        assert!(!state.result_available);
        assert!(state.error_message.unwrap_or_default().contains(fragment));
        if i == 4 {
            assert_eq!(
                state.resource_refusal,
                Some(ResourceRefusal::HeadroomUnknown)
            );
        }
        let intake = waiting
            .as_ref()
            .map_or(0, |(item, _)| item.resource.ingress_reserved_bytes);
        assert_eq!(jobs.pool().reserved_total(), 64 + intake);
    }
    assert!(!jobs.known(&oldest.unwrap()));
    assert_eq!(jobs.table().records.len(), MAX_TERMINAL_RECORDS + 1);
    let (pending, task) = waiting.unwrap();
    assert_eq!(jobs.status(&pending.job_id).unwrap().revision, 900);
    assert!(
        jobs.cancel(&pending.job_id, &pending.backend_cancellation_token)
            .unwrap()
            .accepted
    );
    task();
    assert_eq!(jobs.status(&pending.job_id).unwrap().state, "cancelled");
    assert_eq!(jobs.result(&id).unwrap().context(), "retained");
    assert!(jobs.dispose_result(&id).unwrap());
    assert!(!jobs.dispose_result(&id).unwrap());
    let status = jobs.status(&id).unwrap();
    assert!(!status.result_available);
    assert!(status.result_bytes.is_none());
    assert_eq!(jobs.pool().reserved_total(), 64);
    drop(original);
    assert_eq!(jobs.pool().reserved_total(), 0);
    let (report, rx) = mpsc::channel();
    jobs.notify(move |event| report.send(event).unwrap());
    let ended = submit(&jobs, 74);
    let cancel = jobs
        .cancel(&ended.job_id, &ended.backend_cancellation_token)
        .unwrap();
    assert_eq!(cancel.revision, 74);
    assert!(cancel.accepted);
    assert!(!cancel.cancellation_success_claimed);
    queue.recv().unwrap()();
    assert_eq!(
        rx.recv_timeout(Duration::from_secs(2)).unwrap().state,
        "cancelled"
    );
    assert_eq!(jobs.pool().reserved_total(), 0);
    jobs.dispose_all_results();
    assert_eq!(jobs.table().counts().queued, 0);
}

#[test]
fn an_absent_job_receives_no_notification_and_a_broken_random_source_gives_no_handle() {
    let failed = SolveJobRegistry::new_with_tag_source(pool(), |_| Err("test failure"));
    assert!(
        failed
            .err()
            .unwrap()
            .contains("SOLVE-JOB-ISSUE-TAG-UNAVAILABLE")
    );
    let (mut jobs, queue) = queued();
    let receipt = submit(&jobs, 18);
    jobs.dispose_all_results();
    queue.recv().unwrap()();
    let state = jobs.status(&receipt.job_id).unwrap();
    assert_eq!(state.state, "cancelled");
    assert_eq!(state.cancellation_status, ABANDONED_BEFORE_START);
    assert_eq!(jobs.pool().reserved_total(), 0);
    jobs.input_received = Arc::new(|_| panic!("receipt without job"));
    jobs.notify(|_| panic!("outcome without job"));
    let mut hooks = JobHooks {
        registry: &jobs,
        job_id: "expired",
    };
    hooks.input_received(2);
    drop(WorkerExit {
        registry: jobs.clone(),
        job_id: "expired".into(),
    });
}

#[test]
fn retiring_a_live_job_terminates_its_child_and_waits_for_the_grant_to_be_released() {
    struct WaitingWorker;
    impl WorkerLauncher for WaitingWorker {
        fn command(&self) -> std::io::Result<std::process::Command> {
            let mut child = std::process::Command::new("/usr/bin/python3");
            child.env_clear().args([
                "-I",
                "-S",
                "-c",
                r#"
import os,struct,sys
body=sys.stdin.buffer
fields=struct.unpack('<4s6Q',body.read(52))
body.read(fields[-2])
os.write(1,struct.pack('<4s3Q',b'RDY!',0,0,fields[-1]))
body.read(28)
body.read(1)
"#,
            ]);
            Ok(child)
        }
    }
    let (acquired, rx) = mpsc::channel();
    let (done, events) = mpsc::channel();
    let mut jobs =
        SolveJobRegistry::with_hooks(pool(), Arc::new(WaitingWorker), Arc::new(thread_spawn))
            .receive(move |rev| acquired.send(rev).unwrap());
    jobs.notify(move |report| done.send(report).unwrap());
    let started = submit(&jobs, 37);
    assert_eq!(rx.recv_timeout(Duration::from_secs(10)).unwrap(), 37);
    let live = jobs.status(&started.job_id).unwrap();
    assert!(live.resource.received);
    assert!(
        live.resource
            .worker_pid
            .is_some_and(|pid| pid > 0 && pid != std::process::id() as i32)
    );
    assert!(jobs.pool().reserved_total() > 0);
    jobs.dispose_all_results();
    let report = events.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(report.revision, 37);
    assert_eq!(report.state, "cancelled");
    assert_eq!(report.cancellation_status, ABANDONED_AT_PUBLICATION);
    assert_eq!(jobs.pool().reserved_total(), 0);
    assert!(!report.result_available);
}

#[test]
fn the_session_tag_is_in_every_issued_identifier_and_reset_drops_held_bytes() {
    let pool = pool();
    let (send, take) = mpsc::channel();
    let mut jobs = SolveJobRegistry::new_with_tag_source(pool.clone(), |buffer| {
        buffer.fill(0x21);
        Ok::<_, String>(())
    })
    .unwrap();
    jobs.spawn = Arc::new(move |job| {
        send.send(job).unwrap();
        Ok(())
    });
    let first = submit(&jobs, 19);
    assert_eq!(first.job_id, "backend-solve-job-2121212121212121-1");
    assert!(!first.resource.received);
    assert!(first.resource.worker_pid.is_none());
    drop(take.recv().unwrap());
    jobs.complete(
        first.job_id.clone(),
        19,
        Ok(response(&jobs, 19, b"complete")),
    );
    assert_eq!(
        jobs.status(&first.job_id).unwrap().result_bytes,
        Some(24 + 4 + 8)
    );
    assert_eq!(pool.reserved_total(), 64);
    let second = submit(&jobs, 20);
    assert_eq!(second.job_id, "backend-solve-job-2121212121212121-2");
    jobs.dispose_all_results();
    let awaiting = jobs.status(&second.job_id).unwrap();
    assert_eq!(awaiting.cancellation_status, ABANDONED_AWAITING);
    assert!(awaiting.cancellation_requested);
    assert_eq!(jobs.status(&first.job_id).unwrap().result_bytes, None);
    assert!(jobs.result(&first.job_id).is_err());
    take.recv().unwrap()();
    assert_eq!(pool.reserved_total(), 0);
}

impl SolveJobRegistry {
    pub(crate) fn misplace_for_test(&self, source: &str, target: &str) {
        let frame = self.result(source).unwrap();
        self.table().records.get_mut(target).unwrap().result = Some(frame);
    }
}

#[test]
fn a_frame_cannot_be_read_under_a_different_job_at_the_same_revision() {
    let (jobs, queue) = queued();
    let first = submit(&jobs, 9).job_id;
    let second = submit(&jobs, 9).job_id;
    for id in [&first, &second] {
        drop(queue.recv().unwrap());
        jobs.complete(id.clone(), 9, Ok(response(&jobs, 9, id.as_bytes())));
        assert_eq!(jobs.result(id).unwrap().job, *id);
    }
    jobs.misplace_for_test(&first, &second);
    let status = jobs.status(&second).unwrap();
    assert!(!status.result_available);
    assert_eq!(status.result_bytes, None);
    assert_eq!(
        jobs.result(&second).unwrap_err().message(),
        "Result belongs to a different solve"
    );
    assert_eq!(jobs.result(&first).unwrap().context(), first);
    let status = jobs.status(&first).unwrap();
    assert!(status.result_available);
    assert_eq!(status.result_bytes, Some(jobs.result(&first).unwrap().bytes() as u64));

    jobs.table().records.get_mut(&first).unwrap().revision += 1;
    assert!(jobs.result(&first).is_err());
    assert!(!jobs.status(&first).unwrap().result_available);
}

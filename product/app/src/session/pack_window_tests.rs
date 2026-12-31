//! Pending window deliveries can outlive the command that queued them.
use super::*;
use std::sync::mpsc;
use std::time::Duration;

const WAIT: Duration = Duration::from_secs(3);

// Why: An extra reader independently prices one copy. Dropping it before publication also tests failed sends.
fn copy_price(s: &Desk<'_>, name: &str, raw: &str) -> u64 {
    let (_, prior) = quote(s, name, raw);
    let extra = s.subscribe();
    let (_, full) = quote(s, name, raw);
    drop(extra);
    full - prior
}

#[test]
fn attached_window_keeps_one_copy_through_nested_edits_and_history() {
    use tauri::test::{mock_builder, mock_context, noop_assets};
    use tauri::{Listener, WebviewWindowBuilder};

    let list = Box::leak(Box::new(Capabilities::installed().unwrap()));
    let write = write_pack(list);
    let set = set_limit(list);
    let update = load_edit(list);
    let s = open(list, WorkingPack::default());
    let pool = s.0.jobs.pool();
    let prior = admit_raw(&s.0.jobs, b"{}").unwrap();
    let base = prior.bytes();
    let builder = mock_builder();
    #[cfg(feature = "native-smoke")]
    let builder = builder.manage(crate::native_smoke::SmokeState::default());
    let app = builder.build(mock_context(noop_assets())).unwrap();
    let main = WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    let reader = s.subscribe();
    let nested = s.clone();
    let (tx, rx) = mpsc::channel();
    let (prices_tx, prices_rx) = mpsc::channel();
    main.listen("session-change", move |event| {
        let value: Value = serde_json::from_str(event.payload()).unwrap();
        let pool = nested.0.jobs.pool();
        let kind = value["event"].as_str().unwrap();
        tx.send((kind.to_owned(), pool.reserved_total())).unwrap();
        if kind == "started" {
            let mixed = json!({"changes":[load(update),step("set",set,limit("tight",81.))]});
            for (name, args) in [
                (write, whole(2)),
                ("undo", json!({})),
                ("redo", json!({})),
                ("apply_changes", mixed),
                ("undo", json!({})),
            ] {
                let raw = wire(&nested, &args);
                let copy = copy_price(&nested, name, &raw);
                nested.window(name, &raw).unwrap();
                prices_tx.send((copy, pool.reserved_total())).unwrap();
            }
        }
    });
    crate::attach(app.handle(), s.clone(), drop);
    let actor = s.begin("test", "R").unwrap();
    assert_eq!(pool.reserved_total(), base);
    actor.end("done").unwrap();
    s.disconnect();
    let mut expected = Vec::new();
    let mut held = base;
    for _ in 0..5 {
        let (copy, after) = prices_rx.recv_timeout(WAIT).unwrap();
        assert!(copy > 0);
        held += copy;
        assert_eq!(after, held);
        expected.push(copy);
    }
    let groups: &[&[&str]] = &[
        &["change", "pack"],
        &["history", "pack"],
        &["history", "pack"],
        &["change", "change", "view", "pack"],
        &["history", "view", "pack"],
    ];
    let next = |name: &str, charge| {
        let (kind, observed) = rx.recv_timeout(WAIT).unwrap();
        assert_eq!(kind, name);
        assert_eq!(observed, charge);
        assert_eq!(reader.recv_timeout(WAIT).unwrap()["event"], name);
    };
    next("started", base);
    for (group, copy) in groups.iter().zip(expected) {
        for name in *group {
            next(name, held);
        }
        held -= copy;
    }
    next("ended", base);
    assert_eq!(held, base);
    assert!(rx.try_recv().is_err());
    assert!(matches!(
        reader.try_recv(),
        Err(mpsc::TryRecvError::Disconnected)
    ));
    drop(prior);
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn pending_copy_counts_against_the_next_command_before_commit() {
    let list = Box::leak(Box::new(Capabilities::installed().unwrap()));
    let write = write_pack(list);
    let s = open(list, WorkingPack::default());
    let prior = admit_raw(&s.0.jobs, b"{}").unwrap();
    let base = prior.bytes();
    let nested = s.clone();
    s.connect(move |event| {
        if event["event"] != "started" {
            return;
        }
        let pool = nested.0.jobs.pool();
        let first = wire(&nested, &tiny(0));
        let copy = copy_price(&nested, write, &first);
        nested.window(write, &first).unwrap();
        let second = wire(&nested, &tiny(1));
        let (_, full) = quote(&nested, write, &second);
        let before = state(&nested);
        let pending = base + copy;
        for (capacity, budget) in [(POOL, 0), (POOL, full - 1), (pending + full - 1, full)] {
            pool.configure(capacity, budget, false).unwrap();
            assert!(
                nested
                    .window(write, &second)
                    .unwrap_err()
                    .contains("Memory unavailable")
            );
            assert_eq!(state(&nested), before);
            assert_eq!(pool.reserved_total(), pending);
            assert_eq!(nested.0.events.lock().unwrap().pending.len(), 2);
        }
        pool.configure(pending + full, full, false).unwrap();
        nested.window(write, &second).unwrap();
        assert_eq!(nested.0.events.lock().unwrap().pending.len(), 4);
        pool.configure(POOL, POOL, false).unwrap();
    });
    let actor = s.begin("test", "R").unwrap();
    assert_eq!(s.0.jobs.pool().reserved_total(), base);
    actor.end("done").unwrap();
    s.disconnect();
}

#[test]
fn disconnect_drops_pending_copies_but_keeps_the_in_flight_copy() {
    let list = Box::leak(Box::new(Capabilities::installed().unwrap()));
    let write = write_pack(list);
    let s = open(list, WorkingPack::default());
    let pool = s.0.jobs.pool();
    let nested = s.clone();
    let (tx, rx) = mpsc::channel();
    let (release, resume) = mpsc::channel();
    let resume = Mutex::new(resume);
    s.connect(move |event| match event["event"].as_str().unwrap() {
        "started" => {
            for i in 0..2 {
                let raw = wire(&nested, &tiny(i));
                let copy = copy_price(&nested, write, &raw);
                nested.window(write, &raw).unwrap();
                tx.send(copy).unwrap();
            }
        }
        "change" => {
            tx.send(0).unwrap();
            resume.lock().unwrap().recv_timeout(WAIT).unwrap();
        }
        _ => panic!("undelivered tail should have been discarded"),
    });
    let worker = s.clone();
    let writer = std::thread::spawn(move || worker.begin("test", "R").unwrap());
    let first = rx.recv_timeout(WAIT).unwrap();
    let second = rx.recv_timeout(WAIT).unwrap();
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), 0);
    let both = pool.reserved_total();
    s.disconnect();
    let held = pool.reserved_total();
    release.send(()).unwrap();
    let actor = writer.join().unwrap();
    assert!(actor.tools().is_err());
    assert_eq!(both, first + second);
    assert_eq!(held, first);
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn unwinding_the_last_callback_releases_the_copy_and_delivery_owner() {
    use std::panic::{AssertUnwindSafe, catch_unwind};
    let list = Capabilities::installed().unwrap();
    let write = write_pack(&list);
    let s = open(&list, WorkingPack::default());
    let pool = s.0.jobs.pool();
    let seen = pool.clone();
    let (attempt, observed) = mpsc::channel();
    s.connect(move |event| {
        if event["event"] == "pack" {
            attempt.send(seen.reserved_total()).unwrap();
            panic!("window callback failed");
        }
    });
    let raw = wire(&s, &tiny(0));
    let (_, full) = quote(&s, write, &raw);
    assert!(catch_unwind(AssertUnwindSafe(|| s.window(write, &raw))).is_err());
    assert_eq!(observed.recv_timeout(WAIT).unwrap(), full);
    assert_eq!(s.state().pack_revision, 2);
    assert_eq!(pool.reserved_total(), 0);
    let events = s.0.events.lock().unwrap();
    assert!(events.pending.is_empty());
    assert!(events.delivering.is_none());
}

#[test]
fn window_credit_cannot_be_spent_again_or_taken_from_another_class() {
    use crate::memory_pool::LeasePurpose;
    let pool = MemoryPool::new(ScriptedHost::normal());
    pool.configure(POOL, 8192, false).unwrap();
    let mut input = pool.acquire(1024, LeasePurpose::Ingress).unwrap();
    assert!(input.take_window_credit(1).is_none());
    drop(input);
    let mut command = pool.acquire_interactive(4096).unwrap();
    assert!(command.take_window_credit(4097).is_none());
    assert_eq!(command.bytes(), 4096);
    let credit = command.take_window_credit(3072).unwrap();
    assert_eq!(command.bytes(), 1024);
    assert_eq!(pool.reserved_total(), 4096);
    pool.configure(POOL, POOL, false).unwrap();
    assert!(command.grow_to(5121).is_err());
    command.grow_to(5120).unwrap();
    assert_eq!(pool.reserved_total(), 8192);
    drop(command);
    assert_eq!(pool.reserved_total(), 3072);
    drop(credit);
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn stop_revokes_a_pack_writer_while_the_window_is_delivering_its_change() {
    let list = Box::leak(Box::new(Capabilities::installed().unwrap()));
    let write = write_pack(list);
    let s = open(list, WorkingPack::default());
    let actor = Arc::new(s.begin("test", "R").unwrap());
    let stop = wire(&s, &json!(actor.key()));
    let (tx, rx) = mpsc::channel();
    let (resume, wait) = mpsc::channel();
    let wait = Mutex::new(wait);
    s.connect(move |event| {
        let kind = event["event"].as_str().unwrap();
        tx.send(kind.to_owned()).unwrap();
        if kind == "change" {
            wait.lock().unwrap().recv_timeout(WAIT).unwrap();
        }
    });
    let raw = wire(&s, &whole(2));
    let writer = actor.clone();
    let change = std::thread::spawn(move || writer.call(write, &raw));
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), "change");
    let joined = s.subscribe();
    let other = s.clone();
    let (done, reply) = mpsc::channel();
    let stopper =
        std::thread::spawn(move || done.send(other.window("stop_request", &stop)).unwrap());
    let ended = joined.recv_timeout(WAIT).unwrap();
    assert_eq!(ended["reason"], "Stopped by the person");
    assert!(actor.tools().is_err());
    assert!(matches!(reply.try_recv(), Err(mpsc::TryRecvError::Empty)));
    resume.send(()).unwrap();
    assert_eq!(reply.recv_timeout(WAIT).unwrap().unwrap(), ended);
    assert_eq!(change.join().unwrap().unwrap()["pack"], 2);
    stopper.join().unwrap();
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), "pack");
    assert_eq!(rx.recv_timeout(WAIT).unwrap(), "ended");
    assert_eq!(s.0.jobs.pool().reserved_total(), 0);
    s.disconnect();
}

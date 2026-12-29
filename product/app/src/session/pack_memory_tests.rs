//! Exercise the real outer grant, the draft still inside the request and the retained replay inputs.
use super::super::*;
use crate::services::{DocumentFile, Opened, Snapshot, SourceDialog};
use crate::{
    WorkingPack, blank,
    memory_pool::{MemoryPool, test_host::ScriptedHost},
};
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use swbpipe_solve_process::counting::measure;
#[path = "../../tests/support/example.rs"]
mod examples;
#[path = "../../tests/support/rule_pack.rs"]
mod sample;

const POOL: u64 = 128 << 20;
type Desk<'a> = Session<'a, WorkingPack>;

fn open(list: &Capabilities, pack: WorkingPack) -> Desk<'_> {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let jobs = SolveJobRegistry::new(pool).unwrap();
    jobs.configure_pool(POOL, POOL, false).unwrap();
    let s = Session::open(
        list,
        examples::properties(),
        pack,
        Default::default(),
        jobs,
        Bindings::new(),
    )
    .unwrap();
    s.window("apply_changes", &examples::construction().to_string())
        .unwrap();
    s
}

fn whole(slots: usize) -> Value {
    let mut doc = sample::pack();
    let held = doc["value_slots"].as_array_mut().unwrap();
    for i in 2..slots {
        let mut extra = held[0].clone();
        extra["slot_id"] = json!(format!("spare-{i}"));
        held.push(extra);
    }
    json!({"target":"rule_pack","values":{"text":doc.to_string()}})
}

fn limit(id: &str, n: f64) -> Value {
    json!({"target":id,"values":{"limit":examples::q(n,"mm")}})
}
fn step(id: &str, op: &str, args: Value) -> Value {
    json!({"id":id,"operation":op,"arguments":args})
}
fn load() -> Value {
    step(
        "force",
        "update_load",
        json!({"target":"pull","values":{"force_y":examples::q(900.,"N")}}),
    )
}
fn wire(s: &Desk<'_>, args: &Value) -> String {
    let o = s.state();
    json!({"id":"move","request":"R","expected":{"model":o.revision,"pack":o.pack_revision},"arguments":args})
        .to_string()
}
fn state(s: &Desk<'_>) -> Value {
    let o = s.state();
    let h = o.document.records().unwrap();
    json!([
        o.revision,
        o.pack_revision,
        h.model().stored(),
        h.other(),
        h.steps().collect::<Vec<_>>(),
        o.close.outstanding().into_iter().collect::<Vec<_>>()
    ])
}

fn quote(s: &Desk<'_>, name: &str, raw: &str) -> (u64, u64) {
    let request = Request::parse(&s.0.list.resolve(Layer::Window, name).unwrap(), raw).unwrap();
    let args = &request.arguments;
    let jobs = &s.0.jobs;
    let mut lease = admit_raw(jobs, raw.as_bytes()).unwrap();
    let outer = lease.bytes();
    let o = s.state();
    let h = o.document.records().unwrap();
    let travel = match name {
        "undo" => Some(Travel::Undo),
        "redo" => Some(Travel::Redo),
        "undo_request" => Some(Travel::UndoRequest(step_number(args).unwrap())),
        "undo_change" => Some(Travel::UndoStep(step_number(args).unwrap())),
        "redo_change" => Some(Travel::RedoStep(step_number(args).unwrap())),
        _ => None,
    };
    let cost = if let Some(action) = travel {
        super::travel(h, action, h.affected(action).unwrap().pack, "R").unwrap()
    } else {
        let direct = [step("move", name, args.clone())];
        let steps = args["changes"].as_array().map_or(&direct[..], Vec::as_slice);
        let (price, cost) = measure(|| super::edit(h.other(), steps, "R", name == "check_changes").unwrap());
        assert_eq!(cost.allocations, 0);
        price
    };
    drop(cost.reserve(&mut lease, jobs, &s.0.events).unwrap());
    (outer, lease.bytes())
}

#[test]
fn whole_limit_mixed_and_replay_share_one_cap() {
    crate::allocation_trial::run(
        "session::pack_memory::checks::whole_limit_mixed_and_replay_share_one_cap",
        trial,
    )
}
fn trial() {
    let list = Capabilities::installed().unwrap();
    for assistant in [false, true] {
        let s = open(&list, WorkingPack::default());
        let pool = s.0.jobs.pool();
        let actor = s.begin("draft", "R").unwrap();
        let published = Arc::new(AtomicU64::new(0));
        let observed = published.clone();
        let held = pool.clone();
        s.connect(move |_| observed.store(held.reserved_total(), Ordering::Relaxed));
        let run = |name: &str, args: Value, valid: bool, changes: bool| {
            let raw = wire(&s, &args);
            let before = state(&s);
            let (outer, full) = quote(&s, name, &raw);
            assert!(full > outer);
            if name == "write_rule_pack" {
                let text = args["values"]["text"].as_str().unwrap();
                let (tree, usage) = measure(|| serde_json::from_str::<Value>(text).unwrap());
                assert_eq!(tree["value_slots"].as_array().unwrap().len(), 64);
                assert!(usage.live_priced as u64 > outer);
                assert!(usage.peak_priced <= full - outer);
            }
            let invoke = |budget| {
                pool.configure(POOL, budget, false).unwrap();
                let result = if assistant {
                    actor.call(name, &raw)
                } else {
                    s.window(name, &raw)
                };
                assert_eq!(pool.reserved_total(), 0);
                result
            };
            let (refusal, short) = measure(|| invoke(full - 1).unwrap_err());
            assert!(refusal.contains("Memory unavailable"), "{name} {refusal}");
            assert_eq!(state(&s), before);
            assert_eq!(published.load(Ordering::Relaxed), 0);
            let (answer, cost) = measure(|| invoke(full));
            assert_eq!(answer.is_ok(), valid, "{name} {answer:?}");
            assert_eq!(published.swap(0, Ordering::Relaxed), if changes { full } else { 0 });
            assert_eq!(state(&s) != before, changes);
            assert!(cost.peak_priced <= full, "{name} {cost:?} {full}");
            if name == "write_rule_pack" || name == "set_rule_limit" {
                assert!(short.peak_priced < outer && outer < cost.peak_priced);
            }
            println!(
                "{name} assistant={assistant} outer={outer} full={full} measured={}",
                cost.peak_priced
            );
            pool.configure(POOL, POOL, false).unwrap();
            answer
        };
        let first = run("write_rule_pack", whole(64), true, true).unwrap()["step"].clone();
        run("set_rule_limit", limit("tight", 80.), true, true).unwrap();
        let invalid = json!({"target":"rule_pack","values":{"text":"{"}});
        run(
            "check_changes",
            json!({"changes":[load(),step("broken","write_rule_pack",invalid)]}),
            false,
            false,
        )
        .unwrap_err();
        let mixed = |id| json!({"changes":[load(),step("write","write_rule_pack",whole(65)),step("set","set_rule_limit",limit(id,81.))]});
        run("check_changes", mixed("tight"), true, false).unwrap();
        for name in ["check_changes", "apply_changes"] {
            assert!(
                run(name, mixed("missing"), false, false)
                    .unwrap_err()
                    .contains("missing")
            );
        }
        run("apply_changes", mixed("tight"), true, true).unwrap();
        run("undo", json!({}), true, true).unwrap();
        run("redo", json!({}), true, true).unwrap();
        run("undo_change", json!({"step":first}), false, false).unwrap_err();
        if assistant {
            run("undo_request", json!({"step":first}), true, true).unwrap();
            run("redo", json!({}), true, true).unwrap();
        }
    }
}

#[test]
fn evicted_edits_and_checkpoint_replay_stay_bounded() {
    let list = Capabilities::installed().unwrap();
    let s = open(&list, WorkingPack::default());
    let seed = whole(64);
    s.window("write_rule_pack", &wire(&s, &seed)).unwrap();
    let actor = s.begin("draft", "R").unwrap();
    let mut first = None;
    for i in 0..History::<WorkingPack>::MAX_DOCUMENT_COPIES * 2 + 1 {
        let edit = limit("tight", 100. + i as f64);
        let result = actor.call("set_rule_limit", &wire(&s, &edit)).unwrap();
        first.get_or_insert(result["step"].clone());
    }
    let other = Session::resume(
        s.checkpoint(),
        SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).unwrap(),
        Bindings::new(),
    )
    .unwrap();
    assert_eq!(state(&s), state(&other));
    let args = json!({"step":first.unwrap()});
    other.window("undo_request", &wire(&other, &args)).unwrap();
    let redo = wire(&other, &json!({}));
    let (_, full) = quote(&other, "redo", &redo);
    let pool = other.0.jobs.pool();
    pool.configure(POOL, full - 1, false).unwrap();
    let before = state(&other);
    assert!(other.window("redo", &redo).unwrap_err().contains("Memory unavailable"));
    assert_eq!(state(&other), before);
    pool.configure(POOL, full, false).unwrap();
    other.window("redo", &redo).unwrap();
    assert_eq!(state(&other)[3], state(&s)[3]);
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn replacing_history_keeps_the_seed_and_forgets_only_the_old_peak() {
    let list = Capabilities::installed().unwrap();
    let s = open(&list, WorkingPack::default());
    let big = whole(128);
    s.window("write_rule_pack", &wire(&s, &big)).unwrap();
    let carried = s.state().document.records().unwrap().other().clone();
    let seeded = open(&list, carried);
    let edit = limit("tight", 78.);
    let raw = wire(&seeded, &edit);
    let (_, large) = quote(&seeded, "set_rule_limit", &raw);
    seeded.0.jobs.pool().configure(POOL, large - 1, false).unwrap();
    let before = state(&seeded);
    assert!(
        seeded
            .window("set_rule_limit", &raw)
            .unwrap_err()
            .contains("Memory unavailable")
    );
    assert_eq!(state(&seeded), before);

    s.window("write_rule_pack", &wire(&s, &whole(2))).unwrap();
    let (_, small) = quote(&s, "set_rule_limit", &wire(&s, &edit));
    assert!(small < large);
    let ordinary = load()["arguments"].clone();
    let change = wire(&s, &ordinary);
    let outer = admit_raw(&s.0.jobs, change.as_bytes()).unwrap().bytes();
    s.0.jobs.pool().configure(POOL, outer, false).unwrap();
    s.window("update_load", &change).unwrap();
    s.0.jobs.pool().configure(POOL, POOL, false).unwrap();
    let before = state(&s);
    let replace = |path: &str| {
        let action = DocumentFile::Replace(
            SourceDialog {
                title: "Model",
                filter: "Model",
                extension: "json",
                warning: "Replace?",
                message: "Open",
                unavailable: "Unavailable",
            },
            |p| {
                if p.ends_with("bad.json") {
                    Err("unreadable".into())
                } else {
                    Ok(Opened {
                        snapshot: Snapshot { model: blank() },
                        receipt: Default::default(),
                    })
                }
            },
        );
        s.document_file(s.state(), action, Some(3), Some(&|_| Ok(Some(path.into()))))
    };
    assert_eq!(replace("bad.json").unwrap_err(), "unreadable");
    assert_eq!(state(&s), before);
    replace("new.json").unwrap();
    assert_eq!(state(&s)[3], before[3]);
    assert_eq!(s.state().document.records().unwrap().steps().count(), 0);
    s.0.jobs.pool().configure(POOL, small, false).unwrap();
    s.window("set_rule_limit", &wire(&s, &edit)).unwrap();
    assert_eq!(s.state().document.records().unwrap().steps().count(), 1);
    assert_eq!(s.0.jobs.pool().reserved_total(), 0);
}

#[test]
fn overflowing_costs_fail_before_growth() {
    let mut cost = super::Cost {
        local: u64::MAX.into(),
        events: 1,
    };
    assert!(cost.total(0, 0).is_err());
    cost.local = 0;
    cost.events = u64::MAX.into();
    assert!(cost.total(0, 1).is_err());
    cost.events += 1;
    assert!(cost.total(0, 0).is_err());
    let jobs = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).unwrap();
    let mut lease = admit_raw(&jobs, b"{}").unwrap();
    let original = lease.bytes();
    assert!(cost.preview(&mut lease, &jobs).is_err());
    assert_eq!(jobs.pool().reserved_total(), original);
}

#[test]
fn stale_stopped_or_closed_edits_do_not_request_draft_memory() {
    let list = Capabilities::installed().unwrap();
    let s = open(&list, WorkingPack::default());
    let actor = s.begin("draft", "R").unwrap();
    let args = whole(64);
    let raw = wire(&s, &args);
    let outer = admit_raw(&s.0.jobs, raw.as_bytes()).unwrap().bytes();
    s.window("write_rule_pack", &wire(&s, &whole(2))).unwrap();
    let pool = s.0.jobs.pool();
    pool.configure(POOL, outer, false).unwrap();
    let before = state(&s);
    assert!(actor.call("write_rule_pack", &raw).unwrap_err().contains("revision"));
    s.window("stop_request", &wire(&s, &json!(actor.key()))).unwrap();
    let now = wire(&s, &args);
    assert!(
        actor
            .call("write_rule_pack", &now)
            .unwrap_err()
            .contains("active assistant")
    );
    let read = wire(&s, &json!({}));
    let exact = admit_raw(&s.0.jobs, read.as_bytes()).unwrap().bytes();
    pool.configure(POOL, exact, false).unwrap();
    s.window("read_history", &read).unwrap();
    pool.configure(POOL, outer, false).unwrap();
    let CloseDecision::Ask {
        request_id, attempt, ..
    } = s.request_close(CloseKind::Quit)
    else {
        panic!()
    };
    assert_eq!(s.resolve_close(request_id, attempt, true), Some(CloseKind::Quit));
    assert!(s.window("write_rule_pack", &now).unwrap_err().contains("closing"));
    assert_eq!(state(&s), before);
    assert_eq!(pool.reserved_total(), 0);
}

fn tiny(i: usize) -> Value {
    let doc = json!({"metadata":{"name":format!("batch-{i}")}});
    json!({"target":"rule_pack","values":{"text":doc.to_string()}})
}

#[test]
fn batch_and_group_receipts_fit_the_grant_with_listeners() {
    crate::allocation_trial::run(
        "session::pack_memory::checks::batch_and_group_receipts_fit_the_grant_with_listeners",
        receipts,
    )
}
fn receipts() {
    let list = Capabilities::installed().unwrap();
    let mut misses = Vec::new();
    for listeners in [0, 1, 3] {
        let s = open(&list, WorkingPack::default());
        let readers: Vec<_> = (0..listeners).map(|_| s.subscribe()).collect();
        let pool = s.0.jobs.pool().clone();
        let actual = Arc::new(AtomicU64::new(0));
        let seen = actual.clone();
        s.connect(move |_| seen.store(pool.reserved_total(), Ordering::Relaxed));
        let mut run = |name: &str, args: Value| {
            let raw = wire(&s, &args);
            let (_, quoted) = quote(&s, name, &raw);
            actual.store(0, Ordering::Relaxed);
            let (answer, cost) = measure(|| s.window(name, &raw));
            let answer = answer.unwrap();
            let grant = actual.swap(0, Ordering::Relaxed);
            assert_eq!(grant, quoted);
            let peak = cost.peak_priced;
            println!("listeners={listeners} {name} grant={grant} peak={peak}");
            if peak > grant {
                misses.push((listeners, name.to_owned(), peak, grant));
            }
            for reader in &readers {
                assert!(reader.try_iter().count() > 0);
            }
            answer
        };
        let changes = (0..20)
            .map(|i| step(&format!("p{i}"), "write_rule_pack", tiny(i)))
            .collect::<Vec<_>>();
        run("apply_changes", json!({"changes":changes}));
        run("undo", json!({}));
        run("redo", json!({}));
        let actor = s.begin("test", "R").unwrap();
        let mut first = None;
        for i in 20..60 {
            let change = actor.call("write_rule_pack", &wire(&s, &tiny(i))).unwrap();
            first.get_or_insert(change["step"].clone());
        }
        actor.end("done").unwrap();
        let undone = run("undo_request", json!({"step":first.unwrap()}));
        assert_eq!(undone["movement"]["changes"].as_array().unwrap().len(), 40);
        run("redo", json!({}));
        if listeners == 1 {
            run("write_rule_pack", whole(2));
            let actor = s.begin("test", "R").unwrap();
            let mut first = None;
            for i in 0..300 {
                let change = actor
                    .call("set_rule_limit", &wire(&s, &limit("tight", 100. + i as f64)))
                    .unwrap();
                first.get_or_insert(change["step"].clone());
                for reader in &readers {
                    reader.try_iter().for_each(drop);
                }
            }
            actor.end("done").unwrap();
            let undone = run("undo_request", json!({"step":first.unwrap()}));
            assert_eq!(undone["movement"]["changes"].as_array().unwrap().len(), 300);
            run("redo", json!({}));
        }
    }
    assert!(misses.is_empty(), "{misses:?}");
}

#[test]
fn a_small_model_undo_does_not_reprice_a_large_pack() {
    let list = Capabilities::installed().unwrap();
    let mut doc: Value = serde_json::from_str(whole(500)["values"]["text"].as_str().unwrap()).unwrap();
    let rules = doc["check_definitions"].as_array_mut().unwrap();
    for i in 2..500 {
        let mut rule = rules[0].clone();
        let id = format!("spare-{i}");
        rule["check_id"] = json!(id);
        rule["value_slot_refs"][0]["ref_id"] = json!(id);
        rules.push(rule);
    }
    let large = json!({"target":"rule_pack","values":{"text":doc.to_string()}});
    for (draft, cap) in [(whole(64), 8 << 20), (large, POOL)] {
        let s = open(&list, WorkingPack::default());
        s.0.jobs.pool().configure(POOL, cap, false).unwrap();
        s.window("write_rule_pack", &wire(&s, &draft)).unwrap();
        s.window("set_rule_limit", &wire(&s, &limit("tight", 80.))).unwrap();
        let before = state(&s);
        s.window("update_load", &wire(&s, &load()["arguments"])).unwrap();
        let raw = wire(&s, &json!({}));
        let (outer, full) = quote(&s, "undo", &raw);
        assert_eq!(outer, full);
        s.window("undo", &raw).unwrap();
        assert_eq!(state(&s)[2], before[2]);
        assert_eq!(state(&s)[3], before[3]);
        s.window("undo", &wire(&s, &json!({}))).unwrap();
        s.window("redo", &wire(&s, &json!({}))).unwrap();
        assert_eq!(state(&s)[3], before[3]);
    }
}

#[test]
fn admitting_an_extra_reader_rechecks_without_holding_the_event_lock() {
    use crate::memory_pool::{HostMemory, HostSample};
    #[derive(Default)]
    struct Host {
        events: Mutex<Events>,
        joining: Mutex<Option<mpsc::Sender<Value>>>,
    }
    impl HostMemory for Host {
        fn sample(&self) -> HostSample {
            if let Some(sender) = self.joining.lock().unwrap().take() {
                self.events.try_lock().unwrap().readers.push(sender);
            }
            ScriptedHost::normal().sample()
        }
    }
    let host = Arc::new(Host::default());
    let jobs = SolveJobRegistry::new(MemoryPool::new(host.clone())).unwrap();
    let price = super::Cost {
        local: 2000,
        events: 9000,
    };
    let outer = admit_raw(&jobs, b"{}").unwrap().bytes();
    for short in [true, false] {
        let full = price.total(outer, 2).unwrap();
        jobs.pool().configure(POOL, full - u64::from(short), false).unwrap();
        let mut lease = admit_raw(&jobs, b"{}").unwrap();
        let (tx, _rx) = mpsc::channel();
        host.events.lock().unwrap().readers = vec![tx.clone()];
        *host.joining.lock().unwrap() = Some(tx);
        let result = price.reserve(&mut lease, &jobs, &host.events);
        if short {
            assert!(result.err().unwrap().contains("Memory unavailable"));
        } else {
            assert_eq!(result.unwrap().readers.len(), 2);
            assert_eq!(lease.bytes(), full);
        }
    }
}

#[test]
fn selective_replay_after_eviction_and_confirmation_fit_the_grant() {
    crate::allocation_trial::run(
        "session::pack_memory::checks::selective_replay_after_eviction_and_confirmation_fit_the_grant",
        selective,
    )
}
fn selective() {
    let list = Capabilities::installed().unwrap();
    let s = open(&list, WorkingPack::default());
    let pool = s.0.jobs.pool();
    let actual = Arc::new(AtomicU64::new(0));
    let held = pool.clone();
    let seen = actual.clone();
    s.connect(move |_| seen.store(held.reserved_total(), Ordering::Relaxed));
    let reader = s.subscribe();
    let actor = s.begin("draft", "R").unwrap();
    let n = History::<WorkingPack>::MAX_DOCUMENT_COPIES * 2;
    let seed = actor.call("write_rule_pack", &wire(&s, &whole(n + 2))).unwrap()["step"].clone();
    let first = actor.call("set_rule_limit", &wire(&s, &limit("tight", 81.))).unwrap()["step"].clone();
    for i in 2..n + 2 {
        actor
            .call("set_rule_limit", &wire(&s, &limit(&format!("spare-{i}"), 90.)))
            .unwrap();
        reader.try_iter().for_each(drop);
    }
    actor.end("done").unwrap();
    let run = |name: &str, args: Value, success: bool| {
        let raw = wire(&s, &args);
        let before = state(&s);
        let (_, full) = quote(&s, name, &raw);
        actual.store(0, Ordering::Relaxed);
        pool.configure(POOL, full - 1, false).unwrap();
        assert!(s.window(name, &raw).unwrap_err().contains("Memory unavailable"));
        assert_eq!(state(&s), before);
        assert_eq!(actual.load(Ordering::Relaxed), 0);
        pool.configure(POOL, full, false).unwrap();
        let (result, cost) = measure(|| s.window(name, &raw));
        println!("{name} grant={full} peak={}", cost.peak_priced);
        assert!(cost.peak_priced <= full, "{name} {cost:?} {full}");
        assert_eq!(result.is_ok(), success, "{result:?}");
        assert_eq!(actual.load(Ordering::Relaxed), if success { full } else { 0 });
        assert_eq!(state(&s) != before, success);
        assert_eq!(pool.reserved_total(), 0);
        pool.configure(POOL, POOL, false).unwrap();
        reader.try_iter().for_each(drop);
    };
    let before = state(&s);
    {
        let o = s.state();
        let plan = o
            .document
            .records()
            .unwrap()
            .travel_inputs(Travel::UndoStep(first.as_u64().unwrap()))
            .unwrap();
        assert_eq!(plan.selected().flatten().count(), 1);
        assert_eq!(
            plan.replayed().flatten().filter(|c| c.records.is_empty()).count(),
            n + 1
        );
        assert_eq!(serde_json::to_value(plan.seed).unwrap()["content"], Value::Null);
    }
    run("undo_change", json!({"step":first}), true);
    assert!(state(&s)[3]["limits"].get("tight").is_none());
    run("redo_change", json!({"step":first}), true);
    assert_eq!(state(&s)[3], before[3]);
    run(
        "set_rule_limit",
        json!({"target":"tight","values":{"confirm":true}}),
        true,
    );
    run(
        "write_rule_pack",
        json!({"target":"rule_pack","values":{"confirm":true}}),
        true,
    );
    assert_eq!(state(&s)[3]["limits"]["tight"]["pending"], false);
    assert_eq!(state(&s)[3]["text"]["pending"], false);
    run("undo_change", json!({"step":seed}), false);
}

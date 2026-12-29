//! Exercise the real outer grant, the draft still inside the request and the retained replay inputs.
use super::super::*;
use super::Replay;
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
fn state(s: &Desk<'_>) -> (Value, Replay) {
    let o = s.state();
    let h = o.document.records().unwrap();
    (
        json!([
            o.revision,
            o.pack_revision,
            h.model().stored(),
            h.other(),
            h.steps().collect::<Vec<_>>(),
            o.close.outstanding().into_iter().collect::<Vec<_>>()
        ]),
        o.pack_memory,
    )
}

fn quote(s: &Desk<'_>, name: &str, args: &Value, raw: &str) -> (u64, u64) {
    let jobs = &s.0.jobs;
    let mut lease = admit_raw(jobs, raw.as_bytes()).unwrap();
    let outer = lease.bytes();
    let o = s.state();
    if matches!(name, "undo" | "redo" | "undo_request" | "undo_change") {
        o.pack_memory.reserve::<WorkingPack>(&mut lease, jobs).unwrap();
    } else {
        let direct = [step("move", name, args.clone())];
        let steps = args["changes"].as_array().map_or(&direct[..], Vec::as_slice);
        let (_, cost) = measure(|| {
            o.pack_memory
                .edit(o.document.records().unwrap().other(), steps, &mut lease, jobs)
                .unwrap()
        });
        assert_eq!(cost.allocations, 0);
    }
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
            let (outer, full) = quote(&s, name, &args, &raw);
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
    let mut prior = None;
    for i in 0..History::<WorkingPack>::MAX_DOCUMENT_COPIES * 2 + 1 {
        let edit = limit("tight", 100. + i as f64);
        let result = actor.call("set_rule_limit", &wire(&s, &edit)).unwrap();
        first.get_or_insert(result["step"].clone());
        if i > 1 {
            let price = s.state().pack_memory;
            assert_eq!(*prior.get_or_insert(price), price);
        }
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
    let (_, full) = quote(&other, "redo", &json!({}), &redo);
    let pool = other.0.jobs.pool();
    pool.configure(POOL, full - 1, false).unwrap();
    let before = state(&other);
    assert!(other.window("redo", &redo).unwrap_err().contains("Memory unavailable"));
    assert_eq!(state(&other), before);
    pool.configure(POOL, full, false).unwrap();
    other.window("redo", &redo).unwrap();
    assert_eq!(state(&other).0[3], state(&s).0[3]);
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
    let (_, large) = quote(&seeded, "set_rule_limit", &edit, &raw);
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
    let (_, small) = quote(&s, "set_rule_limit", &edit, &wire(&s, &edit));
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
    assert_eq!(state(&s).0[3], before.0[3]);
    assert_eq!(s.state().pack_memory, Replay::default());
    s.0.jobs.pool().configure(POOL, small, false).unwrap();
    s.window("set_rule_limit", &wire(&s, &edit)).unwrap();
    let after = s.state().pack_memory;
    assert!(after.tree < before.1.tree);
    assert_eq!(s.0.jobs.pool().reserved_total(), 0);
}

#[test]
fn overflowing_costs_fail_before_growth() {
    let impossible = Replay {
        tree: u64::MAX,
        ..Default::default()
    };
    assert_eq!(impossible.price(2, 0), None);
    let unit = Replay {
        slots: 1,
        unit: Some(u64::MAX),
        ..Default::default()
    };
    assert_eq!(unit.price(1, 1), None);
    let jobs = SolveJobRegistry::new(MemoryPool::new(ScriptedHost::normal())).unwrap();
    let mut lease = admit_raw(&jobs, b"{}").unwrap();
    let original = lease.bytes();
    assert!(super::grow(&mut lease, &jobs, Some(u64::MAX)).is_err());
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

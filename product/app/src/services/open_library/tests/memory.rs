//! The allocator counts overlapping old and new blocks, including JSON escaping.
use super::*;
use crate::memory_pool::ledger_probe;
use std::{cell::Cell, rc::Rc};
use swbpipe_solve_process::counting::{live_priced, measure};

#[test]
fn full_inspection_and_serialization_fit_the_chosen_grant() {
    crate::allocation_trial::run(
        "services::open_library::tests::memory::full_inspection_and_serialization_fit_the_chosen_grant",
        exercise,
    );
}

fn exercise() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    // Why: A running desktop session has already loaded the model declarations.
    Library::read("stock.json", FILE.as_bytes()).unwrap();
    let section = r#"{"kind":"section","values":{"wall_thickness":{"value":0.25,"unit":"in","source":"note"}}}"#;
    let listing = |n: usize, row: &str| {
        let records = (0..n)
            .map(|i| format!(r#""Row{i}":{row}"#))
            .collect::<Vec<_>>()
            .join(",");
        format!(r#"{{"version":"A","records":{{{records}}}}}"#)
    };
    let mut failed = Vec::new();
    for (case, source, count, rejected) in [
        ("four kinds", FILE.into(), 4, 0),
        ("readable", listing(1000, section), 1000, 0),
        ("unreadable", listing(1000, "null"), 0, 1000),
        (
            "long note",
            listing(1, &section.replace("note", &"n".repeat(65536))),
            1,
            0,
        ),
        (
            "escaped note",
            listing(1, &section.replace("note", &"\\u0001".repeat(65536))),
            1,
            0,
        ),
        (
            "non-record array",
            listing(1, &format!("[{}0]", "0,".repeat(32000))),
            0,
            1,
        ),
        (
            "nested arrays",
            listing(1, &format!("[{}[]]", r#"["","","",""],"#.repeat(2000))),
            0,
            1,
        ),
    ] {
        let mut grant = pool.acquire_interactive_capped(256).unwrap();
        let mut input = source.as_bytes();
        let size = input.len() as u64;
        let high = Rc::new(Cell::new(0u64));
        let observed = high.clone();
        ledger_probe::set_pool(move |growth| {
            // Why: The grant must cover all live allocations before the next increase.
            assert!(live_priced() <= observed.get() as i64);
            observed.set(observed.get() + growth);
        });
        let (answer, seen) = measure(|| read(&mut input, "stock.json", size, &mut grant).unwrap());
        ledger_probe::clear();
        let (_, wire) = measure(|| serde_json::to_string(&answer).unwrap());
        assert!(input.is_empty());
        assert_eq!(answer["records"].as_array().unwrap().len(), count);
        assert_eq!(answer["unreadable"].as_array().unwrap().len(), rejected);
        let charged = grant.bytes() - 256;
        let reply = seen.live_priced as u64 + wire.peak_priced;
        assert!(wire.peak_priced > 0 && seen.live_priced > 0);
        let peak = high.get();
        eprintln!(
            "{case} grant {peak}, measured {}, retained plus wire {charged}, measured {reply}",
            seen.peak_priced
        );
        if seen.peak_priced > peak || reply > charged {
            failed.push((case, peak, seen.peak_priced, charged, reply));
        }
        drop(answer);
        drop(grant);
        assert_eq!(pool.reserved_total(), 0);
    }
    assert!(
        failed.is_empty(),
        "case, working grant, peak, final grant, reply plus wire: {failed:?}"
    );
}

#[test]
fn overflow_cannot_lower_the_workspace_reservation() {
    for (raw_len, materialization_bytes) in [(u64::MAX, 0), (0, u64::MAX), (1, u64::MAX / 8)] {
        assert_eq!(
            prices::working(ingress::IngressBound {
                raw_len,
                materialization_bytes
            }),
            None
        );
    }
}

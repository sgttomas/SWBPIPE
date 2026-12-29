//! Exercise real personal commands, including the raw IF-13 decoder and IPC serialization.
use super::*;
use crate::memory_pool::ledger_probe;
use std::{cell::Cell, rc::Rc};
use swbpipe_solve_process::counting::{live_priced, measure};

#[test]
fn measured_command_and_response_fit_one_lease() {
    crate::allocation_trial::run(
        "services::inspect_rule_source::tests::memory::measured_command_and_response_fit_one_lease",
        exercise,
    );
}

fn exercise() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let desktop = session(pool.clone());
    let folder = Folder::new();
    let raw = packet(json!({}));
    let request = request_bytes();
    let chosen = folder.0.join("sample.json");
    let choose =
        || desktop.window_with_reply(COMMAND, &raw, &|_| Ok(Some(chosen.clone())), &mut None);
    fs::write(&chosen, DEMO).unwrap();
    choose().unwrap();
    let long = "a".repeat(65537);
    let escaped = "\u{1}".repeat(32769);
    let unicode = "\u{feff}Δ\n\t\"".repeat(4097);
    for (case, bytes, success) in [
        ("demo", DEMO.to_vec(), true),
        ("absent", document(None), true),
        ("long", document(Some(&long)), true),
        ("escapes", document(Some(&escaped)), true),
        ("mixed", document(Some(&unicode)), true),
        ("malformed", b"{".to_vec(), false),
        ("short JSON", DEMO[..DEMO.len() / 2].to_vec(), false),
        ("invalid utf8", vec![255; 32769], false),
        ("empty", vec![], false),
    ] {
        fs::write(&chosen, &bytes).unwrap();
        let peak = decode_cost("sample.json", &bytes).unwrap().peak;
        let high = Rc::new(Cell::new(0u64));
        let seen = high.clone();
        ledger_probe::set_pool(move |growth| {
            if seen.get() > 0 {
                assert!(live_priced() <= seen.get() as i64);
            }
            seen.set(seen.get() + growth);
        });
        let mut held = None;
        let (answer, metrics) = measure(|| {
            desktop.window_with_reply(COMMAND, &raw, &|_| Ok(Some(chosen.clone())), &mut held)
        });
        ledger_probe::clear();
        let charged = held.as_ref().unwrap().bytes();
        assert_eq!(pool.reserved_total(), charged);
        assert_eq!(answer.is_ok(), success, "{case}");
        let (wire, wire_metrics) = measure(|| match &answer {
            Ok(v) => serde_json::to_string(v).unwrap(),
            Err(e) => serde_json::to_string(e).unwrap(),
        });
        let retained = metrics.live_priced;
        assert!(metrics.peak_priced > 0 && retained > 0 && wire_metrics.peak_priced > 0);
        let wire_peak = wire_metrics.peak_priced;
        eprintln!(
            "{case}: peak {}/{}, retained {retained}, wire {wire_peak}, combined {}/{charged}",
            metrics.peak_priced,
            high.get(),
            retained as u64 + wire_peak
        );
        assert!(metrics.peak_priced <= high.get());
        assert!(retained as u64 + wire_peak <= charged);
        if let Ok(value) = answer {
            let (object, serialization) = receipt_cost([
                "sample.json",
                value["name"].as_str().unwrap(),
                value["version"].as_str().unwrap(),
                value["content_sha256"].as_str().unwrap(),
            ])
            .unwrap();
            assert_eq!(high.get(), request + peak + object);
            assert_eq!(charged, request + object + serialization);
            assert!(retained as u64 <= object, "{case} receipt");
            assert!(wire_peak <= serialization, "{case} wire");
            assert_eq!(value["content_sha256"], sha256_hex(&bytes));
            let (body, ipc) = measure(|| value.body().unwrap());
            assert!(ipc.peak_priced <= serialization);
            assert_eq!(
                serde_json::from_str::<Value>(&wire).unwrap(),
                body.deserialize::<Value>().unwrap()
            );
        } else {
            assert_eq!(answer.unwrap_err(), REFUSED);
            assert_eq!(charged, request + peak);
            assert_eq!(high.get(), charged);
        }
        drop(held);
        assert_eq!(pool.reserved_total(), 0);
    }
    let mut held = None;
    let (cancelled, seen) =
        measure(|| desktop.window_with_reply(COMMAND, &raw, &|_| Ok(None), &mut held));
    assert!(cancelled.unwrap().is_null() && held.is_none());
    assert_eq!(pool.reserved_total(), 0);
    assert!(seen.peak_priced <= request);
    eprintln!(
        "cancelled: peak {}/{} and no reply lease",
        seen.peak_priced, request
    );
    for n in [DEMO.len() - 1, DEMO.len() + 1] {
        let mut grant = pool.acquire_interactive_capped(request).unwrap();
        let (answer, seen) = measure(|| read(&mut &DEMO[..], "sample.json", n as u64, &mut grant));
        let buffer = buffer_bytes(n as u64).unwrap();
        assert_eq!(answer.unwrap_err(), CHANGED);
        assert_eq!(grant.bytes(), request + buffer);
        assert!(seen.peak_priced >= buffer && seen.peak_priced <= grant.bytes());
        eprintln!("changed {n}: peak {}/{}", seen.peak_priced, grant.bytes());
    }
    assert_eq!(pool.reserved_total(), 0);
}

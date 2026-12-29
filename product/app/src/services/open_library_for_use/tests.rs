//! Keep the typed input and its grant under the same pin, independently of the webview reply.
use super::*;
use crate::memory_pool::{MemoryPool, ledger_probe, test_host::ScriptedHost};
use std::{cell::Cell, fs, rc::Rc};
use swbpipe_solve_process::counting::{live_priced, measure};

#[test]
fn retained_and_transient_costs_cover_the_measured_snapshot_and_wire() {
    crate::allocation_trial::run(
        "services::open_library_for_use::tests::retained_and_transient_costs_cover_the_measured_snapshot_and_wire",
        exercise,
    );
}

fn exercise() {
    let pool = MemoryPool::new(ScriptedHost::normal());
    let file = include_str!("../../../tests/fixtures/library-inspection.json");
    Library::read("Trial.json", file.as_bytes()).unwrap();
    let path = std::env::temp_dir().join(format!("Library-{}.json", std::process::id()));
    let entries = (0..1000).map(|i|format!(r#""Row{i}":{{"kind":"section","values":{{"wall_thickness":{{"value":1,"unit":"in","source":"Test"}}}}}}"#)).collect::<Vec<_>>();
    let many = format!(
        r#"{{"version":"Trial","records":{{{}}}}}"#,
        entries.join(",")
    );
    let long = file
        .replace("Finch", &"🪶".repeat(18000))
        .replace("Invented gauge E", &r#"\\\"\u0000"#.repeat(65536));
    for input in [file, &many, &long] {
        fs::write(&path, input).unwrap();
        // Why: A command enters the chooser with its request already admitted.
        let ingress = pool.acquire_interactive_capped(16384).unwrap();
        let max = Rc::new(Cell::new(ingress.bytes()));
        let observed = max.clone();
        ledger_probe::set_pool(move |delta| {
            assert!(
                live_priced() <= observed.get() as i64,
                "live {} before growth from {} by {delta}",
                live_priced(),
                observed.get()
            );
            observed.set(observed.get() + delta);
        });
        let mut state = State::default();
        let ((), cost) = measure(|| {
            let staged = prepare(&path, ingress).unwrap();
            let result = (staged.publish)(&mut state).unwrap();
            let wire = serde_json::to_string(&result).unwrap();
            assert!(live_priced() <= pool.reserved_total() as i64);
            drop((wire, result, staged.reply));
        });
        ledger_probe::clear();
        let held = pool.reserved_total();
        assert!(cost.peak_priced <= max.get());
        assert!(cost.live_priced > 0 && cost.live_priced <= held as i64);
        let open = state.get::<Libraries>();
        let pin = open.values().next().unwrap().clone();
        assert_eq!(pin._grant.bytes(), held);
        open.clear();
        assert_eq!(pool.reserved_total(), held);
        assert!(
            pin.library
                .records()
                .values()
                .all(|row| !row.values.is_empty())
        );
        assert!(
            pin.library
                .records()
                .keys()
                .all(|name| pin.named(name).is_some())
        );
        drop(pin);
        assert_eq!(pool.reserved_total(), 0);
        eprintln!(
            "input {} retained {}/{held}, peak {}/{}",
            input.len(),
            cost.live_priced,
            cost.peak_priced,
            max.get()
        );
    }
    fs::remove_file(path).unwrap();
}

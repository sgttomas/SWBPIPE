//! Check native command reservations, refusal before materialization and exact release.
#![cfg(test)]
use crate::{
    command_ingress, ingress,
    memory_pool::{self, MemoryPool, test_host::ScriptedHost},
    solve_jobs::SolveJobRegistry,
};

#[test]
fn each_interactive_command_reserves_before_decoding_and_releases_after_a_refusal() {
    let host = ScriptedHost::normal();
    let pool = MemoryPool::new(host);
    let registry = SolveJobRegistry::new(pool.clone()).unwrap();
    let input = br#"{"request":"R","id":"x","arguments":{"name":"test"}}"#;
    let bound = ingress::prescan(input).unwrap();
    let need = command_ingress::lease_bytes(
        bound,
        command_ingress::ArgsDecoding::Rebuilt { vec_expansion: 1 },
    )
    .unwrap();
    let (_, budget) = pool.settings();
    let physical = pool.settings().0;
    let reserved = command_ingress::admit_raw(&registry, input).unwrap();
    assert_eq!(reserved.bytes(), need);
    assert_eq!(pool.reserved_total(), need);
    drop(reserved);
    assert_eq!(pool.reserved_total(), 0);
    for invalid in [&b"no"[..], &b"{"[..], &b"{} {}"[..]] {
        let reason = command_ingress::admit_raw(&registry, invalid).unwrap_err();
        assert!(matches!(
            reason.refusal(),
            Some(memory_pool::ResourceRefusal::IngressInvalid { .. })
        ));
        assert_eq!(pool.reserved_total(), 0);
    }
    registry.configure_pool(physical, need - 1, false).unwrap();
    assert!(command_ingress::admit_raw(&registry, input).is_err());
    assert_eq!(pool.reserved_total(), 0);
    registry.configure_pool(physical, budget, false).unwrap();
    assert_eq!(registry.pool().settings(), (physical, budget));
}

#[test]
fn overflowing_decoding_and_frame_costs_are_refused_before_reserving_bytes() {
    use command_ingress::{ArgsDecoding::Rebuilt, lease_bytes, reserve};
    let pool = MemoryPool::new(ScriptedHost::normal());
    let registry = SolveJobRegistry::new(pool.clone()).unwrap();
    let bound = |raw_len, materialization_bytes| ingress::IngressBound {
        raw_len,
        materialization_bytes,
    };
    for invalid in [
        bound(u64::MAX, 1),
        bound(32, u64::MAX),
        bound(32, u64::MAX / 3),
        bound(32, (u64::MAX - 128) / 3),
    ] {
        let reason = reserve(&registry, invalid, Some(0)).unwrap_err().message();
        assert!(
            reason.contains("Request size overflows the memory estimate"),
            "{reason}"
        );
        assert_eq!(pool.reserved_total(), 0);
    }
    assert_eq!(
        lease_bytes(
            bound(2, 5),
            Rebuilt {
                vec_expansion: u64::MAX
            }
        ),
        None
    );
    assert_eq!(
        lease_bytes(bound(2, 5), Rebuilt { vec_expansion: 1 }),
        Some(16 + 15 + 4096)
    );
    assert_eq!(
        lease_bytes(bound(256, 50), Rebuilt { vec_expansion: 2 }),
        Some(256 + 200 + 4096)
    );
    for peak in [None, Some(u64::MAX)] {
        assert!(reserve(&registry, bound(33, 41), peak).is_err());
        assert_eq!(pool.reserved_total(), 0);
    }
    let space = reserve(&registry, bound(33, 41), Some(0)).unwrap();
    assert_eq!(space.bytes(), 64 + 123 + 4096);
    drop(space);
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn unreadable_directories_and_malformed_bundled_declarations_cannot_publish_a_partial_catalogue() {
    use crate::{
        Capabilities,
        resources::{Files, collect},
    };
    let path = std::path::PathBuf::from("incomplete.json");
    let bad = std::io::Error::other("directory entry unavailable");
    assert_eq!(
        collect([Err(bad)]).unwrap_err(),
        "directory entry unavailable"
    );
    let failed = Capabilities::from_bundle(
        [Files::from([(path, "{}".into())]), Files::new()],
        Vec::new(),
    );
    assert!(failed.is_err());
}

#[test]
fn the_native_decoders_refuse_bad_shapes_even_when_called_without_a_window() {
    use crate::capabilities::Capability;
    use crate::{Capabilities, Layer, blank, self_weight, views};
    use serde_json::json;
    let model = blank();
    let list = Capabilities::installed().unwrap();
    let query = list.resolve(Layer::Window, "read_model").unwrap();
    let Capability::Service(service) = &query else {
        panic!("expected a read")
    };
    assert_eq!(
        service.check(&json!([])).unwrap_err(),
        "Use named arguments"
    );
    assert_eq!(
        views::details(&model, 1, &json!({"revision":1})).unwrap_err(),
        "Supply a record identity"
    );
    assert!(self_weight::generate_self_weight_operation_plan(&model, json!({})).is_err());
    let mut packet = r#"{"id":"x","request":"R","arguments":{"extra":"#.to_owned();
    packet.push_str(&"[".repeat(140));
    packet.push_str(&"]".repeat(140));
    packet.push_str("}}");
    assert!(command_ingress::Request::parse(&query, &packet).is_err());
    let normal = r#"{"id":"x","request":"R","arguments":{}}"#;
    assert!(command_ingress::Request::parse(&query, normal).is_ok());
}

#[test]
fn the_packaged_reader_requires_available_utf8_json_and_preserves_the_source_text() {
    use crate::Capabilities;
    use std::borrow::Cow;
    let load = |bytes: Option<&'static [u8]>| {
        Capabilities::from_assets(
            [Cow::Borrowed("/page.html"), Cow::Borrowed("/entry.json")],
            |key| {
                assert_eq!(key, "/entry.json");
                bytes.map(Cow::Borrowed)
            },
        )
    };
    assert_eq!(
        load(None).unwrap_err(),
        "Unavailable application declaration"
    );
    for input in [
        &[255u8][..],
        b"{",
        br#"{"effect":{},"name":"one","name":"two"}"#,
    ] {
        assert!(load(Some(input)).is_err());
    }
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let actual = Capabilities::installed().unwrap();
    let from_files = Capabilities::discover(
        &root.join("../crates/operations/declarations"),
        &root.join("services"),
        &root.join("../crates/results/kinds"),
    )
    .unwrap();
    let declarations = |list: &Capabilities| {
        list.kinds
            .declarations()
            .map(crate::wire::value)
            .collect::<Vec<_>>()
    };
    assert_eq!(declarations(&actual), declarations(&from_files));
    let bundle = || {
        [
            crate::resources::read(&root.join("../crates/operations/declarations")).unwrap(),
            crate::resources::read(&root.join("services")).unwrap(),
        ]
    };
    assert!(
        Capabilities::from_bundle(bundle(), Vec::new())
            .unwrap_err()
            .contains("No result declarations")
    );
    let declaration = serde_json::to_string(actual.kinds.declarations().next().unwrap()).unwrap();
    assert!(
        Capabilities::from_bundle(bundle(), vec![declaration.clone(), declaration])
            .unwrap_err()
            .contains("Duplicate result kind")
    );
    for layer in [crate::Layer::Window, crate::Layer::Assistant] {
        assert_eq!(actual.descriptions(layer), from_files.descriptions(layer));
    }
}

#[test]
fn installed_result_examples() {
    use serde_json::json;
    use swbpipe_results::reader::{Builder, DisplayUnits, Frame, Held, Identity, Query};

    let kinds = crate::Capabilities::installed().unwrap().kinds;
    let query: Query = serde_json::from_value(json!({"offset": 0, "limit": 1})).unwrap();
    let mut observed = std::collections::BTreeMap::new();
    for kind in kinds.declarations() {
        let example = &kind.example;
        let mut frame = Builder::new(1).unwrap();
        frame.push(example.clone()).unwrap();
        let table = Held::new(
            Identity {
                solve: "trial".into(),
                revision: 1,
                state: "original".into(),
            },
            Frame::open(frame.finish().unwrap()).unwrap(),
            kinds.clone(),
        )
        .unwrap();
        let page = table.page(&query).unwrap();
        let array = table
            .array(example.basis_ref.as_ref().unwrap(), &kind.kind)
            .unwrap();
        assert_eq!(&page.rows[0].row, example);
        assert_eq!(&array.entries[0].row, example);
        let shown = table.table(&query, DisplayUnits::Stored).unwrap();
        let mut csv = Vec::new();
        assert_eq!(table.write_csv(&query, DisplayUnits::Stored, &mut csv).unwrap(), 1);
        observed.insert(
            &kind.kind,
            json!({"declaration": kind, "page": page, "array": array, "table": shown,
                   "csv": String::from_utf8(csv).unwrap()}),
        );
    }
    assert!(!observed.is_empty());
    println!("SWBPIPE_RESULT_EXAMPLES {}", json!(observed));
}

#[test]
fn the_worker_can_only_report_growth_that_the_pool_has_admitted() {
    use swbpipe_solve_process::Grant;
    let pool = MemoryPool::new(ScriptedHost::normal());
    let mut lease = pool
        .acquire(1024, memory_pool::LeasePurpose::Worker)
        .unwrap();
    let after = Grant::grow_resampling_with(
        &mut lease,
        &mut || vec![4096, 2048],
        &mut || panic!("unexpected wait"),
        &mut || false,
    )
    .unwrap();
    assert_eq!(after, 4096);
    assert_eq!(Grant::bytes(&lease), after);
    assert_eq!(pool.reserved_total(), 4096);
    drop(lease);
    assert_eq!(pool.reserved_total(), 0);
}

#[test]
fn initial_command_lease_covers_canonicalization_and_decoding() {
    crate::allocation_trial::run(
        "native_ledger_tests::initial_command_lease_covers_canonicalization_and_decoding",
        measure_commands,
    );
}

fn node_creation(list: &crate::Capabilities) -> &str {
    use open_pipe_stress_operation_applier::editor::{Action, RecordKinds};
    list.operations
        .operations()
        .find_map(|op| match &op.effect {
            Action::Create {
                record: RecordKinds::Fixed(kind),
                ..
            } if kind == "node" => Some(op.name.as_str()),
            _ => None,
        })
        .expect("The installed catalogue must offer node creation")
}

fn measure_commands() {
    use crate::{Capabilities, Layer, command_ingress::Request, ingress::counting::measure};
    use serde_json::json;
    let list = Capabilities::installed().unwrap();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let registry = SolveJobRegistry::new(pool.clone()).unwrap();
    // Why: Initialize the test pool's thread-local probe before counting the prescan.
    drop(command_ingress::admit_raw(&registry, b"{}").unwrap());
    let check = |name: &str, raw: &str, valid: bool| {
        let capability = list.resolve(Layer::Window, name).unwrap();
        let (lease, admission) =
            measure(|| command_ingress::admit_raw(&registry, raw.as_bytes()).unwrap());
        assert_eq!(admission.allocations, 0);
        let (parsed, usage) = measure(|| Request::parse(&capability, raw));
        assert_eq!(parsed.is_ok(), valid);
        let buffered = ingress::allocation_envelope(raw.len() as u64).unwrap();
        assert!(
            buffered + usage.peak_priced <= lease.bytes(),
            "{name} body {} buffered {buffered} parsing {usage:?} lease {}",
            raw.len(),
            lease.bytes()
        );
        assert_eq!(pool.reserved_total(), lease.bytes());
        drop(parsed);
        drop(lease);
        assert_eq!(pool.reserved_total(), 0);
    };
    for bytes in [
        16_383, 16_384, 16_385, 32_767, 32_768, 32_769, 65_535, 65_536, 65_537, 131_071, 131_072,
        131_073, 262_142, 262_143, 262_144, 262_145,
    ] {
        for text in ["x", "É", "😃", "\"", "\\", "\n"] {
            let count = if text == "\n" { bytes - 1 } else { bytes };
            let mut request = text.repeat(count / text.len());
            request.push_str(&"x".repeat(bytes - request.len()));
            assert_eq!(request.len(), bytes);
            let raw = json!({"id":"move","request":request, "expected":{"model":2,"pack":2},"arguments":{}});
            check("undo", &raw.to_string(), true);
        }
    }
    let create = node_creation(&list);
    for item in [
        "0",
        "[]",
        "[0]",
        r#""""#,
        r#"{"a":0}"#,
        "1.1e80",
        "null",
        "true",
        r#"["x",0,[],null,4.5,true]"#,
    ] {
        let data = format!("[{}0]", format!("{item},").repeat(4096));
        check(
            create,
            &format!(r#"{{"id":"x","request":"R","arguments":{{"data":{data}}}}}"#),
            true,
        );
    }
    let key = "k".repeat(65_536);
    let nested = format!("{}0{}", "[".repeat(125), "]".repeat(125));
    check(
        create,
        &format!(r#"{{"id":"x","request":"R","arguments":{{"{key}":{nested}}}}}"#),
        true,
    );
    let escaped = "\\u0001".repeat(16_384);
    let mixed = format!(
        r#"{{"id":"x","request":"R","expected":{{"model":18446744073709551615}},"arguments":{{"position":1e2,"{key}":["{escaped}",1e80,-0,{{}}]}}}}"#
    );
    check(create, &mixed, true);
    check(create, &mixed.replace("1e2", "1.00000000000000001"), false);
    check(create, &mixed.replace("1e80", "1e999"), false);
    check("undo", &format!(r#"{{"{key}":0}}"#), false);
    check("undo", &format!(r#"{{"{key}":0,"{key}":1}}"#), false);
    check(
        "undo",
        &format!(r#"{{"expected":{{"model":{}}}}}"#, "9".repeat(65_536)),
        false,
    );
}

#[test]
fn one_byte_short_refuses_before_parsing_and_preserves_the_undo_step() {
    crate::allocation_trial::run(
        "native_ledger_tests::one_byte_short_refuses_before_parsing_and_preserves_the_undo_step",
        exercise_undo,
    );
}

fn exercise_undo() {
    use crate::{Bindings, Capabilities, Session, blank, ingress::counting::measure};
    use serde_json::json;
    let list = Capabilities::installed().unwrap();
    let pool = MemoryPool::new(ScriptedHost::normal());
    let registry = SolveJobRegistry::new(pool.clone()).unwrap();
    let session = Session::open(
        &list,
        blank(),
        (),
        Default::default(),
        registry.clone(),
        Bindings::new(),
    )
    .unwrap();
    let original = session.current().1.state_id().to_owned();
    let edit = json!({"id":"add","request":"edit","expected":{"model":1},
        "arguments":{"target":"tip","position":0,"values":{"x":{"value":1,"unit":"m"},
        "y":{"value":2,"unit":"m"},"z":{"value":3,"unit":"m"}}}});
    let create = node_creation(&list);
    session.window(create, &edit.to_string()).unwrap();
    let before = session.current();
    let unsaved = session.unsaved();
    let events = session.subscribe();
    let raw =
        json!({"id":"move","request":"x".repeat(65_536),"expected":{"model":2},"arguments":{}})
            .to_string();
    let need = command_ingress::admit_raw(&registry, raw.as_bytes())
        .unwrap()
        .bytes();
    let capability = list.resolve(crate::Layer::Window, "undo").unwrap();
    let (_, parsing) = measure(|| command_ingress::Request::parse(&capability, &raw).unwrap());
    assert!(need >= ingress::allocation_envelope(raw.len() as u64).unwrap() + parsing.peak_priced);
    let physical = pool.settings().0;
    let malformed = format!("{}!", raw);
    let (result, invalid) = measure(|| session.window("undo", &malformed));
    assert!(result.unwrap_err().contains("IngressInvalid"));
    assert!(invalid.peak_priced < command_ingress::ARGS_ERROR_ALLOWANCE_BYTES);
    registry.configure_pool(physical, need - 1, false).unwrap();
    let (result, usage) = measure(|| session.window("undo", &raw));
    let refusal = result.unwrap_err();
    assert!(refusal.contains("IngressExceedsBudget"), "{refusal}");
    assert!(usage.peak_priced < command_ingress::ARGS_ERROR_ALLOWANCE_BYTES, "{usage:?}");
    assert_eq!(pool.reserved_total(), 0);
    assert_eq!(session.current().0, before.0);
    assert_eq!(session.current().1.state_id(), before.1.state_id());
    assert_eq!(session.unsaved(), unsaved);
    assert!(events.try_recv().is_err());
    registry.configure_pool(physical, need, false).unwrap();
    session.window("undo", &raw).unwrap();
    assert_eq!(session.current().0, 3);
    assert_eq!(session.current().1.state_id(), original);
    assert!(events.try_recv().is_ok());
    assert_eq!(pool.reserved_total(), 0);
}

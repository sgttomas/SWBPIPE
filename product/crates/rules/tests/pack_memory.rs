//! Exercise the actual IF-13 reader, including what survives dropping the file bytes.
//! Only this test binary installs the counter. It measures the calling thread
//! and rounds requests independently using the application pool's convention.
//! The default reallocation keeps both blocks live during growth.
mod common;

use common::*;
use serde_json::{Value, json};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use swbpipe_rules::pack_file::{Pack, Unreadable, buffer_bytes, decode, decode_cost, encode};
use swbpipe_rules::rule_pack_lifecycle::sha256_hex;

#[derive(Clone, Copy, Debug, Default)]
struct Usage {
    peak: u64,
    live: u64,
    requested: u64,
}

thread_local! {
    static COUNT: Cell<Option<Usage>> = const { Cell::new(None) };
}

fn record(size: usize, added: bool) {
    let _ = COUNT.try_with(|cell| {
        if let Some(mut used) = cell.get() {
            // Why: Accounting errors must never unwind through the global allocator.
            let price = (size as u64)
                .max(16)
                .checked_next_power_of_two()
                .unwrap_or(u64::MAX);
            if added {
                used.requested = used.requested.saturating_add(size as u64);
                used.live = used.live.saturating_add(price);
                used.peak = used.peak.max(used.live);
            } else {
                used.live = used.live.checked_sub(price).unwrap_or(u64::MAX);
            }
            cell.set(Some(used));
        }
    });
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;
struct Counting;

// SAFETY: System allocates and frees every block with its original layout.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let block = unsafe { System.alloc(layout) };
        if !block.is_null() {
            record(layout.size(), true);
        }
        block
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        record(layout.size(), false);
        unsafe { System.dealloc(block, layout) };
    }
}

fn measure<T>(act: impl FnOnce() -> T) -> (T, Usage) {
    COUNT.set(Some(Usage::default()));
    let result = act();
    (result, COUNT.take().unwrap())
}

fn read_file(file: &str, raw: &[u8]) -> (Result<Pack, Unreadable>, Usage) {
    let (buffer, first) = measure(|| buffer_bytes(raw.len() as u64).unwrap());
    assert_eq!(first.requested, 0);
    let (cost, scan) = measure(|| decode_cost(file, raw).unwrap());
    assert_eq!(scan.requested, 0);
    let ((result, buffered), used) = measure(|| {
        let bytes = raw.to_vec();
        let buffered = COUNT.get().unwrap().peak;
        let result = decode(file, &bytes);
        drop(bytes);
        (result, buffered)
    });
    assert_eq!(buffered, buffer);
    assert!(cost.peak >= buffer + cost.retained);
    assert!(used.peak <= cost.peak, "{cost:?} {used:?}");
    assert!(used.live <= cost.retained, "{cost:?} {used:?}");
    (result, used)
}

fn document(formula: Value) -> Value {
    let rule = Rule {
        formula,
        reads: vec![],
        ..stress_rule("upper", 11.0, &[On::Case("A")])
    };
    pack("Invented", vec![], &[rule])
}

fn raw(document: &Value) -> Vec<u8> {
    format!(r#"{{"swbpipe_rule_pack_v1":{document}}}"#).into_bytes()
}

#[test]
fn nul_diagnostics_fit_the_read_budget_and_keep_the_complete_entry_name() {
    for (ch, count) in [('\u{7f}', 175_000), ('\u{80}', 11_000), ('\u{80}', 175_000)] {
        for list in [
            "check_definitions",
            "required_inputs",
            "required_load_cases",
        ] {
            let mut doc = document(literal(1., "MPa", "stress"));
            let mut id = ch.to_string().repeat(count);
            if list != "required_load_cases" {
                id.push('\0');
            }
            id.push('x');
            let field = match list {
                "check_definitions" => {
                    doc[list][0]["check_id"] = json!(id);
                    "check_id"
                }
                "required_inputs" => {
                    doc[list] = json!([{"input_id":id,"source_kind":"private_library_value",
                        "quantity_intent":{"dimension":"stress","unit_ref":"MPa"}}]);
                    "input_id"
                }
                _ => {
                    doc[list][0]["required_load_case_id"] = json!(id);
                    doc[list][0]["basis_ref"]["ref_id"] = json!("A\0B");
                    "basis_ref.ref_id"
                }
            };
            let error = read_file("long.json", &raw(&doc)).0.unwrap_err();
            assert_eq!(error.file.as_deref(), Some("long.json"));
            assert_eq!(error.entries.len(), 1);
            let name = format!("\"{}\"", id.replace('\0', r"\0"));
            let entry = &error.entries[0];
            assert!(entry.contains(&name));
            assert!(entry.contains(&format!("{list}[0]")));
            assert!(entry.contains(field) && entry.contains("remove NUL"));
            assert!(!entry.contains('\0'));
        }
    }
}

#[test]
fn one_bad_table_names_its_formula_once_even_when_every_pair_is_reversed() {
    for kind in ["lookup", "interpolate"] {
        let mut formula = json!({
            "node": kind, "argument": literal(1.0, "MPa", "stress"),
            "table": {
                "table_id": "T".repeat(8191),
                "argument_dimension":"stress", "argument_unit_ref":"MPa",
                "result_dimension":"stress", "result_unit_ref":"MPa",
                "rows": (0..512).map(|i| json!({"argument":i,"result":10})).collect::<Vec<_>>()
            }
        });
        if kind == "lookup" {
            formula["mode"] = json!("exact");
        }
        let good = document(formula.clone());
        assert_eq!(
            read_file("table.json", &encode(&good).unwrap())
                .0
                .unwrap()
                .document(),
            &good
        );

        let bad = |reverse: bool| {
            let mut changed = formula.clone();
            let rows = changed["table"]["rows"].as_array_mut().unwrap();
            if reverse {
                rows.reverse();
            } else {
                rows.swap(510, 511);
            }
            let (result, usage) = read_file("table.json", &raw(&document(changed)));
            assert_eq!(result.unwrap_err().entries, ["formula_declarations: upper"]);
            usage.requested
        };
        let one = bad(false);
        let all = bad(true);
        assert!(
            all <= one + 8192,
            "one bad pair requested {one}, all requested {all}"
        );
    }
}

#[test]
fn the_file_buffer_and_working_document_have_different_lifetimes() {
    assert_eq!(buffer_bytes(0), Some(0));
    assert_eq!(buffer_bytes(1), Some(16));
    assert_eq!(buffer_bytes(17), Some(32));
    assert_eq!(buffer_bytes(isize::MAX as u64 + 1), None);
    assert_eq!(buffer_bytes(u64::MAX), None);
    let leaf = "limits.json";
    let example = include_bytes!("../examples/invented_demo.json");
    let plain = read_file(leaf, example).0.unwrap();
    let retained = decode_cost(leaf, example).unwrap().retained;
    for size in [(1 << 20) - 1, 1 << 20, (1 << 20) + 1] {
        let mut padded = example.to_vec();
        padded.resize(size, b' ');
        let cost = decode_cost(leaf, &padded).unwrap();
        assert_eq!(cost.retained, retained);
        let opened = read_file(leaf, &padded).0.unwrap();
        assert_eq!(opened.source().content_sha256(), sha256_hex(&padded));
        assert_eq!(
            opened.source().working_sha256,
            plain.source().working_sha256
        );
        assert_eq!(opened.document(), plain.document());
    }
}

#[test]
fn the_price_walk_cannot_change_which_expressions_are_readable() {
    let leaf = "expression.json";
    let literal = literal(10.0, "MPa", "stress");
    let mut formula = literal.clone();
    for _ in 0..63 {
        formula = json!({"node":"aggregate", "function":"min", "operands":[formula]});
    }
    for formula in [
        formula,
        json!({"node":"aggregate","function":"max","operands":vec![literal;9999]}),
    ] {
        let good = document(formula);
        let bytes = encode(&good).unwrap();
        assert_eq!(read_file(leaf, &bytes).0.unwrap().document(), &good);
    }
}

#[test]
fn strings_and_dotted_fields_are_charged_even_when_escaped() {
    let model = model_input(
        "wall",
        "length",
        json!({"record_ref":"pipe","field":"x.".repeat(16384)}),
    );
    let mut good = pack("Invented", vec![model], &[]);
    good["metadata"]["name"] = json!(format!("Sky {} end", " \"\\[{,]}\t☁".repeat(4096)));
    good["metadata"]["rule_pack_version"] = json!("V".repeat(65537));
    let leaf = "F".repeat(8193);
    let plain = raw(&good);
    let escaped = std::str::from_utf8(&plain).unwrap().replace('.', r"\u002e");
    for bytes in [&plain[..], escaped.as_bytes()] {
        assert_eq!(read_file(&leaf, bytes).0.unwrap().document(), &good);
    }
}

#[test]
fn malformed_input_keeps_the_readers_file_and_entry_diagnostics() {
    let name = "clouds.json";
    let mut invalid = pack("Invented", vec![], &[]);
    let ids: Vec<_> = (0..2048).map(|i| format!("missing-{i}")).collect();
    invalid["check_definitions"] = json!(
        ids.iter()
            .map(|id| json!({"check_id":id}))
            .collect::<Vec<_>>()
    );
    let refusal = read_file(name, &raw(&invalid)).0.unwrap_err();
    assert_eq!(refusal.file.as_deref(), Some(name));
    assert_eq!(
        refusal.entries,
        ids.iter()
            .map(|id| format!("check_definitions: {id}"))
            .collect::<Vec<_>>()
    );

    for bad in [
        vec![],
        vec![0xff],
        br#"{"k":1,"\u006b":2}"#.to_vec(),
        br#"{"\u0024serde_json::private::RawValue":"1"}"#.to_vec(),
        b"1e-999".to_vec(),
        b"[] []".to_vec(),
        vec![b'[', b'"', b'\\'],
        vec![b'['; 50_000],
        format!("[{}0]", "[],".repeat(32767)).into_bytes(),
    ] {
        let error = read_file(name, &bad).0.unwrap_err();
        assert_eq!(error.file.as_deref(), Some(name));
        assert!(!error.entries.is_empty());
    }
}

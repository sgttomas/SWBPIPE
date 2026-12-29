//! DEL-08-02 VER-001. Reopen an invented pack and compare it with the author's inputs.

mod common;

use common::*;
use serde_json::json;
use std::fs;
use std::io::Write;
use std::time::{SystemTime, UNIX_EPOCH};
use swbpipe_rules::pack_file;

#[test]
fn reopening_a_pack_preserves_every_entry_and_the_exact_numbers() {
    let mut offset = mpa(0.17);
    offset["input_id"] = json!("offset");
    offset["source_kind"] = json!("user_supplied_rule_value");
    // Why: A writer that shortens decimals can change one third while preserving 2.75.
    let magnitude = Rule {
        formula: json!({
            "node": "root", "degree": 2,
            "operand": binary("multiply", read("stress"), read("stress"))
        }),
        ..stress_rule("magnitude", 1.0 / 3.0, &[On::Case("Blue")])
    };
    let shifted = Rule {
        id: "shifted",
        formula: binary("add", read("stress"), read("offset")),
        reads: vec!["stress", "offset"],
        relation: Some("less_than"),
        limit: Some(number(2.75, "ksi", "stress")),
        on: vec![On::Category("Green runs")],
    };
    let mut original = pack(
        "Invented checks",
        vec![of_every_pipe(), offset],
        &[magnitude, shifted],
    );
    original["metadata"]["rule_pack_version"] = json!("1.2.3");

    let bytes = pack_file::encode(&original).unwrap();
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let name = format!("swbpipe-pack-{}-{stamp}.json", std::process::id());
    let path = std::env::temp_dir().join(&name);
    let written = fs::File::create_new(&path).unwrap().write_all(&bytes);
    let reopened = written.and_then(|()| fs::read(&path));
    fs::remove_file(&path).unwrap();
    let pack = pack_file::decode(&name, &reopened.unwrap()).unwrap();
    let actual = pack.document();

    for path in [
        "/value_slots/0/supplied_value/value",
        "/value_slots/1/supplied_value/value",
        "/required_inputs/1/supplied_value/value",
    ] {
        let before = original.pointer(path).unwrap().as_f64().unwrap();
        let after = actual.pointer(path).unwrap().as_f64().unwrap();
        assert_eq!(after.to_bits(), before.to_bits(), "{path}");
    }
    assert_eq!(actual, &original);
}

#[test]
fn one_file_selects_by_name_and_category_again_in_another_model() {
    use swbpipe_rules::rule_check_runner::Standing::{Exceeding, Within};
    let rules = [
        stress_rule("by name", 20.0, &[On::Case("Shared")]),
        stress_rule("by category", 30.0, &[On::Category("Blue")]),
    ];
    let bytes = pack_file::encode(&pack("Invented", vec![of_every_pipe()], &rules)).unwrap();
    for (first, second, shared, blue, combined) in
        [("A", "B", 20.0, 35.0, 25.0), ("C", "D", 21.0, 30.0, 40.0)]
    {
        let opened = pack_file::decode("colours.json", &bytes).unwrap();
        assert_eq!(opened.source().version, None);
        let model = model(vec![
            case("case", "Shared", "Other"),
            case("case", first, "Blue"),
            case("combination", second, "Blue"),
            case("case", "Outside", "Blue sky"),
        ]);
        let results = held(
            &model,
            &[
                stress("Shared", "pipe", shared),
                stress(first, "pipe", blue),
                on_combination(second, "pipe", combined),
                stress("Outside", "pipe", 50.0),
            ],
        );
        let run = opened.evaluate(&model, &results, &[]).unwrap();
        let found: Vec<_> = run
            .evaluation
            .evaluations
            .iter()
            .map(|one| {
                let basis = one.basis.as_ref().unwrap();
                (
                    one.rule_id.as_str(),
                    basis.ref_type.as_str(),
                    basis.ref_id.as_str(),
                    outcome(one).standing,
                )
            })
            .collect();
        let compare = |reading, limit| if reading <= limit { Within } else { Exceeding };
        assert_eq!(
            found,
            [
                ("by name", "load_case", "Shared", compare(shared, 20.0)),
                ("by category", "load_case", first, compare(blue, 30.0)),
                (
                    "by category",
                    "combination",
                    second,
                    compare(combined, 30.0)
                ),
            ]
        );
    }
}

#[test]
fn limits_keep_the_bits_at_the_edges_of_binary64() {
    let mut document = pack(
        "Edges",
        vec![of_every_pipe()],
        &[stress_rule("upper", 1.0, &[On::Case("A")])],
    );
    for value in [
        -0.0,
        f64::from_bits(1),
        f64::MIN_POSITIVE,
        1.0_f64.next_up(),
        f64::MAX,
    ] {
        document["value_slots"][0]["supplied_value"]["value"] = json!(value);
        let bytes = pack_file::encode(&document).unwrap();
        let opened = pack_file::decode("edges.json", &bytes).unwrap();
        let actual = opened.document()["value_slots"][0]["supplied_value"]["value"]
            .as_f64()
            .unwrap();
        assert_eq!(actual.to_bits(), value.to_bits());
    }
}

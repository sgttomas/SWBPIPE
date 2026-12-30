//! The file must carry every permitted expression depth and preserve the numbers it reads.

mod common;

use common::*;
use serde_json::{Value, json};
use swbpipe_rules::pack_file::{decode, encode};
use swbpipe_rules::rule_check_runner::Standing::Within;

fn nested_minima(count: usize) -> Value {
    let mut formula = literal(10.0, "MPa", "stress");
    // Why: Each minimum adds two JSON containers but only one expression node.
    for _ in 0..count {
        formula = json!({"node": "aggregate", "function": "min", "operands": [formula]});
    }
    let rule = Rule {
        formula,
        reads: Vec::new(),
        ..stress_rule("minimum", 11.0, &[On::Case("A")])
    };
    pack("Invented", Vec::new(), &[rule])
}

fn raw_file(document: &Value) -> String {
    format!(r#"{{"swbpipe_rule_pack_v1":{document}}}"#)
}

#[test]
fn a_literal_at_depth_64_keeps_its_value_and_outcome_after_reopening() {
    let document = nested_minima(63);
    let model = model(vec![case("case", "A", "Blue")]);
    let results = held(&model, &[]);
    let working = run(&document, &model, &results);
    assert_eq!(working.evaluations.len(), 1);
    let found = outcome(&working.evaluations[0]);
    assert_eq!(found.standing, Within);
    let value = found.value.as_ref().unwrap();
    let limit = found.limit.as_ref().unwrap();
    assert_eq!((value.value, value.unit.as_str()), (10.0, "MPa"));
    assert_eq!((limit.value, limit.unit.as_str()), (11.0, "MPa"));

    let opened = decode("deep.json", &encode(&document).unwrap()).unwrap();
    assert_eq!(opened.document(), &document);
    let saved = opened.evaluate(&model, &results, &[]).unwrap();
    assert_eq!(saved.evaluation, working);
}

#[test]
fn a_literal_at_depth_65_has_no_outcome_and_cannot_be_written_or_read() {
    let document = nested_minima(64);
    let model = model(vec![case("case", "A", "Blue")]);
    let working = run(&document, &model, &held(&model, &[]));
    assert_eq!(working.evaluations.len(), 1);
    assert_eq!(
        reasons(&working.evaluations[0]),
        [("ExpressionTooLarge", "minimum")]
    );
    assert_eq!(
        encode(&document).unwrap_err().entries,
        ["formula_declarations: minimum"]
    );
    let problem = decode("deep.json", raw_file(&document).as_bytes()).unwrap_err();
    assert_eq!(problem.file.as_deref(), Some("deep.json"));
}

// Why: Parsing the limit before constructing the file would lose its original spelling.
fn raw_limit(token: &str) -> String {
    let mut document = nested_minima(0);
    document["value_slots"][0]["supplied_value"]["value"] = json!("raw limit");
    raw_file(&document).replace(r#""raw limit""#, token)
}

#[test]
fn the_reader_refuses_extreme_nesting_inside_a_pack() {
    let nested = format!("{}0{}", "[".repeat(50_000), "]".repeat(50_000));
    let problem = decode("deep.json", raw_limit(&nested).as_bytes()).unwrap_err();
    assert_eq!(problem.file.as_deref(), Some("deep.json"));
}

#[test]
fn raw_limits_keep_the_sign_of_zero_and_round_to_the_nearest_binary64() {
    for (token, expected) in [
        ("-0", -0.0_f64),
        ("-0.0", -0.0),
        ("9007199254740993", 9_007_199_254_740_992.0),
    ] {
        let opened = decode("limits.json", raw_limit(token).as_bytes()).unwrap();
        let limit = opened.document()["value_slots"][0]["supplied_value"]["value"]
            .as_f64()
            .unwrap();
        assert_eq!(limit.to_bits(), expected.to_bits(), "{token}");
    }
}

#[test]
fn only_the_pack_reader_extends_json_depth_and_it_still_rejects_bad_structure() {
    let raw = raw_file(&nested_minima(63));
    assert!(serde_json::from_str::<Value>(&raw).is_err());
    assert!(decode("deep.json", raw.as_bytes()).is_ok());
    assert!(serde_json::from_str::<Value>(&raw).is_err());
    for bad in [
        raw[..raw.len() - 1].to_owned(),
        format!("{raw} []"),
        raw_limit(&"[".repeat(50_000)),
        raw_limit(r#"{"$serde_json::private::RawValue":"11.0"}"#),
        raw_limit(&format!("{}0{}", "[".repeat(120), "]".repeat(120))),
    ] {
        assert!(decode("broken.json", bad.as_bytes()).is_err());
    }
}

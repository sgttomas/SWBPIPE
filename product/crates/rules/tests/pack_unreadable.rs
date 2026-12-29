//! Fail a read by name, without replacing a bad entry or accepting a partial pack.

mod common;

use common::*;
use serde_json::{Value, json};
use swbpipe_rules::pack_file::{decode, encode};

fn invented() -> Value {
    pack(
        "Clouds",
        vec![of_every_pipe()],
        &[
            stress_rule("upper", 17.25, &[On::Category("Blue")]),
            stress_rule("other", 18.0, &[On::Case("A")]),
        ],
    )
}

// Write independently of the product so malformed input actually reaches the reader.
fn bytes(document: &Value) -> Vec<u8> {
    serde_json::to_vec(&json!({"swbpipe_rule_pack_v1": document})).unwrap()
}

#[test]
fn the_reader_names_each_bad_declaration_and_accepts_the_control() {
    let name = "clouds.json";
    let control = invented();
    assert_eq!(decode(name, &bytes(&control)).unwrap().document(), &control);
    for (path, replacement, entry) in [
        (
            "/value_slots/0/supplied_value/value",
            json!("many"),
            "value_slots: upper",
        ),
        (
            "/value_slots/1/supplied_value/unit_ref",
            json!("mm"),
            "value_slots: other",
        ),
        (
            "/value_slots/1/slot_id",
            json!("upper"),
            "value_slots: upper",
        ),
        (
            "/required_inputs/0/solver_result_ref",
            json!({}),
            "required_inputs: stress",
        ),
        (
            "/formula_declarations/1/declaration_payload/expression_ast/node",
            json!("unknown"),
            "formula_declarations: other",
        ),
        (
            "/required_load_cases/0/model_category",
            json!(null),
            "required_load_cases: upper-0",
        ),
        (
            "/load_case_mappings/0/required_load_case_refs",
            json!([]),
            "load_case_mappings: upper",
        ),
        (
            "/check_definitions/1/acceptability_relation",
            json!("unknown"),
            "check_definitions: other",
        ),
    ] {
        let mut document = control.clone();
        *document.pointer_mut(path).unwrap() = replacement;
        let problem = decode(name, &bytes(&document)).unwrap_err();
        assert_eq!(problem.file.as_deref(), Some(name));
        assert_eq!(problem.entries, [entry], "{path}");
        assert_eq!(encode(&document).unwrap_err().entries, [entry]);
    }
    let mut broken = control;
    broken["value_slots"][0]["supplied_value"] = Value::Null;
    broken["value_slots"][1]["supplied_value"] = json!({"value":18.0});
    assert_eq!(
        decode(name, &bytes(&broken)).unwrap_err().entries,
        ["value_slots: upper", "value_slots: other"]
    );
}

#[test]
fn a_file_that_cannot_be_read_is_named_and_no_folder_can_be_recorded() {
    let document = invented();
    let good = String::from_utf8(bytes(&document)).unwrap();
    for bad in [
        "{".to_string(),
        document.to_string(),
        format!("[{document}]"),
        format!(r#"{{"swbpipe_rule_pack_v1":{document},"extra":true}}"#),
        good.replace("swbpipe_rule_pack_v1", "swbpipe_rule_pack_v2"),
        good.replace("17.25", "1e-9999"),
        good.replace("17.25", "1e9999"),
        good.replace("\"value\":17.25", "\"value\":9,\"value\":17.25"),
    ] {
        let problem = decode("broken.json", bad.as_bytes()).unwrap_err();
        assert_eq!(problem.file.as_deref(), Some("broken.json"));
    }
    for path in [
        "",
        ".",
        "..",
        " .. ",
        "folder/pack.json",
        r"folder\pack.json",
        "C:pack.json",
    ] {
        assert!(decode(path, good.as_bytes()).is_err());
    }
}

#[test]
fn an_absent_label_is_distinct_from_an_invalid_one_and_the_earlier_format_is_refused() {
    let mut document = invented();
    let read = |value: &Value| decode("labels.json", &bytes(value));
    assert_eq!(read(&document).unwrap().source().version, None);
    for label in [json!(""), json!("  "), json!(7), Value::Null] {
        document["metadata"]["rule_pack_version"] = label;
        assert_eq!(
            read(&document).unwrap_err().entries,
            ["metadata.rule_pack_version"]
        );
    }
    let old = include_bytes!("../../../../examples/rule_packs/invented_demo.yaml");
    assert!(decode("invented_demo.yaml", old).is_err());
    let document: Value = serde_json::from_slice(old).unwrap();
    assert!(read(&document).is_err());
    assert!(encode(&document).is_err());
}

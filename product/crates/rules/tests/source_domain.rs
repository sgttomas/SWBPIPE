//! IF-13 pack fields used to identify a source in recorded history.
mod common;

use common::*;
use serde_json::{Value, json};
use swbpipe_rules::pack_file::{Pack, decode, encode};
use swbpipe_rules::rule_pack_lifecycle::sha256_hex;

fn sample() -> Value {
    let input = json!({"input_id":"stress","source_kind":"private_library_value",
        "quantity_intent":{"dimension":"stress","unit_ref":"MPa"}});
    pack(
        "Blue",
        vec![input],
        &[stress_rule("upper", 100., &[On::Case("A")])],
    )
}

fn raw(doc: &Value) -> Vec<u8> {
    format!(r#"{{"swbpipe_rule_pack_v1":{doc}}} "#).into_bytes()
}

fn reject(doc: &Value, entries: &[&str]) {
    let good = Pack::draft(&sample()).unwrap();
    let issue = decode("limits.json", &raw(doc)).unwrap_err();
    assert_eq!(issue.file.as_deref(), Some("limits.json"));
    for problem in [
        issue,
        encode(doc).unwrap_err(),
        Pack::draft(doc).unwrap_err(),
        good.edited(doc).unwrap_err(),
    ] {
        assert_eq!(problem.entries, entries);
        assert!(!problem.to_string().contains('\0'));
    }
}

fn name_input(doc: &mut Value, id: &str) {
    doc["required_inputs"][0]["input_id"] = json!(id);
    doc["check_definitions"][0]["required_input_refs"][0]["ref_id"] = json!(id);
    doc["formula_declarations"][0]["input_refs"][0]["ref_id"] = json!(id);
    doc["formula_declarations"][0]["declaration_payload"]["expression_ast"]["variable_id"] =
        json!(id);
}

#[test]
fn each_unusable_history_field_is_named_before_recording() {
    for basis in ["load_case", "combination"] {
        let mut doc = sample();
        doc["metadata"]["name"] = json!("A\0B");
        doc["metadata"]["rule_pack_version"] = json!("3\0x");
        name_input(&mut doc, "read\0this");
        doc["required_load_cases"][0]["basis_ref"] = json!({"ref_type":basis,"ref_id":"A\0B"});
        doc["check_definitions"][0]["check_id"] = json!("cap\0one");
        reject(
            &doc,
            &[
                "metadata.name (remove NUL)",
                "metadata.rule_pack_version (remove NUL)",
                r#"required_inputs[0].input_id "read\0this" (remove NUL)"#,
                r#"required_load_cases[0] "upper-0" (remove NUL from basis_ref.ref_id)"#,
                r#"check_definitions[0].check_id "cap\0one" (remove NUL)"#,
            ],
        );
    }
}

#[test]
fn nul_and_literal_escape_text_have_different_identities() {
    let mut doc = sample();
    doc["check_definitions"][0]["check_id"] = json!(r"cap\u0000one");
    let bytes = encode(&doc).unwrap();
    assert_eq!(decode("limits.json", &bytes).unwrap().document(), &doc);
    let leaf = decode("limits\0.json", &bytes).unwrap_err();
    assert_eq!(leaf.file, None);
    assert_eq!(leaf.entries, ["file name"]);
    let text = String::from_utf8(bytes).unwrap();
    let raw_nul = text.replace(r"\\u0000", "\0");
    assert_ne!(text, raw_nul);
    let file = decode("limits.json", raw_nul.as_bytes()).unwrap_err();
    assert_eq!(file.file.as_deref(), Some("limits.json"));
    assert!(!file.to_string().contains('\0'));
    doc["check_definitions"][0]["check_id"] = json!(" A\0B ");
    reject(
        &doc,
        &[r#"check_definitions[0].check_id " A\0B " (remove NUL)"#],
    );
    doc["check_definitions"][0]["check_id"] = json!(" \0 ");
    reject(
        &doc,
        &[r#"check_definitions[0].check_id " \0 " (remove NUL)"#],
    );
    doc["check_definitions"][0]["check_id"] = json!("x\\0\"\n\u{8}\u{c}\0");
    reject(
        &doc,
        &[r#"check_definitions[0].check_id "x\\0\"\n\b\f\0" (remove NUL)"#],
    );
}

#[test]
fn a_duplicate_or_bad_case_choice_cannot_hide_the_offending_reference() {
    let mut doc = sample();
    let mut case = doc["required_load_cases"][0].clone();
    case["basis_ref"]["ref_id"] = json!("A\0B");
    doc["required_load_cases"] = json!([case, doc["required_load_cases"][0]]);
    reject(
        &doc,
        &[
            r#"required_load_cases[0] "upper-0" (remove NUL from basis_ref.ref_id)"#,
            "required_load_cases: upper-0",
        ],
    );
    let mut first = case.clone();
    first["basis_ref"] = Value::Null;
    doc["required_load_cases"] = json!([first, case]);
    reject(
        &doc,
        &[
            "required_load_cases: upper-0",
            r#"required_load_cases[1] "upper-0" (remove NUL from basis_ref.ref_id) (duplicate ID)"#,
        ],
    );
    let mut shadow = case.clone();
    shadow["model_category"] = json!("Blue");
    case["basis_ref"]["ref_type"] = json!("wrong");
    for bad in [shadow, case] {
        doc["required_load_cases"] = json!([bad]);
        reject(
            &doc,
            &[concat!(
                r#"required_load_cases[0] "upper-0" (remove NUL from basis_ref.ref_id"#,
                " and give one valid case choice)",
            )],
        );
    }
}

#[test]
fn malformed_local_ids_are_displayed_without_raw_nul() {
    let mut doc = sample();
    let mut input = of_every_pipe();
    input["input_id"] = json!("res\0id");
    input["solver_result_ref"] = json!({});
    doc["required_inputs"] = json!([input]);
    reject(&doc, &[r#"required_inputs: "res\0id""#]);
}

#[test]
fn history_fields_keep_nonblank_unicode_and_internal_whitespace() {
    for text in ["\u{feff}", "A\u{85}B", "A\nB"] {
        let mut doc = sample();
        doc["metadata"]["name"] = json!(text);
        doc["check_definitions"][0]["check_id"] = json!(text);
        doc["required_load_cases"][0]["basis_ref"]["ref_id"] = json!(text);
        name_input(&mut doc, text);
        let bytes = encode(&doc).unwrap();
        assert_eq!(decode("limits.json", &bytes).unwrap().document(), &doc);
        assert_eq!(Pack::draft(&doc).unwrap().document(), &doc);
    }
}

#[test]
fn omitted_versions_and_permitted_text_retain_their_exact_identity() {
    for version in [
        None,
        Some(" 3 "),
        Some("\u{feff}"),
        Some("A\u{85}B"),
        Some("A\nB"),
    ] {
        let mut doc = sample();
        doc["metadata"]["name"] = json!("A\u{85}B");
        if let Some(text) = version {
            doc["metadata"]["rule_pack_version"] = json!(text);
        }
        let written = encode(&doc).unwrap();
        let padded = raw(&doc);
        let first = decode("limits.json", &written).unwrap();
        let other = decode("limits.json", &padded).unwrap();
        assert_eq!(first.document(), &doc);
        assert_eq!(first.source().version.as_deref(), version);
        assert_eq!(first.source().name, "A\u{85}B");
        assert_eq!(first.source().working_sha256, other.source().working_sha256);
        assert_eq!(first.source().content_sha256(), sha256_hex(&written));
        assert_eq!(other.source().content_sha256(), sha256_hex(&padded));
        assert_ne!(
            first.source().content_sha256(),
            other.source().content_sha256()
        );
    }
    for value in [
        Value::Null,
        json!(0),
        json!(""),
        json!(" \t"),
        json!("\u{85}"),
    ] {
        let mut doc = sample();
        doc["metadata"]["rule_pack_version"] = value;
        reject(&doc, &["metadata.rule_pack_version"]);
    }
    let mut doc = sample();
    doc["metadata"].as_object_mut().unwrap().remove("name");
    reject(&doc, &["metadata.name"]);
}

#[test]
fn internal_ids_and_rule_display_names_keep_their_text() {
    let mut doc = pack(
        "Blue",
        vec![of_every_pipe()],
        &[stress_rule("upper", 100., &[On::Case("A")])],
    );
    doc["metadata"]["rule_pack_id"] = json!("A\0B");
    doc["check_definitions"][0]["name"] = json!("note\0body");
    name_input(&mut doc, "stress\0value");
    let saved = decode("limits.json", &encode(&doc).unwrap()).unwrap();
    assert_eq!(saved.document(), &doc);
    let model = model(vec![case("case", "A", "Blue")]);
    let result = saved
        .evaluate(&model, &held(&model, &[stress("A", "pipe", 90.)]), &[])
        .unwrap();
    let row = &result.evaluation.evaluations[0];
    assert!(row.result.is_ok());
    assert_eq!(row.readings[0].input_id, "stress\0value");
}

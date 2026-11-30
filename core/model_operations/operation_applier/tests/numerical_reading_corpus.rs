//! DEL-07-05 REQ-023, the native twin of `numericalReadingCorpus.test.ts`: every committed result
//! document on the ordinary routes (`fixtures/results/numerical_reading_corpus.json`) is read through
//! the reader the native host calls (`reader_dispatch_json`, `native_verdict.rs`; and under each
//! recorded table that reads it, `reader_verdict::dispatch_recorded`, as a restored run's recorded
//! dispatch is read, `stored_custody.rs`) with its model and without one. The findings the reading
//! without a model raises beyond the reading with its model are exactly the two a reading without a
//! model raises of itself (`numericalHealth.ts` `READING_WITHOUT_MODEL_FINDINGS`,
//! `result_summary_tables.rs` `READING_WITHOUT_MODEL_FINDINGS`); a third fails this test.
use open_pipe_stress_operation_applier::reader_dispatch_json;
use open_pipe_stress_product_physics::result_export::reader_verdict::dispatch_recorded;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::PathBuf;

const READING_WITHOUT_MODEL_FINDINGS: [&str; 2] = ["NUMERICAL_CASE_COVERAGE_INCOMPLETE", "REQUESTED_NUMERICAL_BASIS_UNAVAILABLE"];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}
fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}
fn findings(standing: &Value) -> Vec<String> {
    standing["findings"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect()
}
fn beyond(without: &[String], with: &[String]) -> BTreeSet<String> {
    without.iter().filter(|f| !with.contains(f)).cloned().collect()
}

#[test]
fn a_reading_without_a_model_raises_exactly_two_findings_of_itself() {
    let corpus: Value = serde_json::from_str(&read("fixtures/results/numerical_reading_corpus.json")).unwrap();
    let expected: BTreeSet<String> = READING_WITHOUT_MODEL_FINDINGS.iter().map(|f| f.to_string()).collect();
    let bindings = corpus["recorded_bindings"].as_array().unwrap();
    let (mut documents, mut recorded) = (0, 0);
    for entry in corpus["documents"].as_array().unwrap() {
        let path = entry["result"].as_str().unwrap();
        let text = read(path);
        let source: Value = serde_json::from_str(&text).unwrap();
        let model: Value = match &entry["model"] {
            Value::Null => json!({"load_cases": source["numerical_quality"]["cases"].as_array().unwrap().iter()
                .map(|c| json!({"id": c["basis_ref"]["ref_id"]})).collect::<Vec<_>>()}),
            m => {
                let whole: Value = serde_json::from_str(&read(m["path"].as_str().unwrap())).unwrap();
                let pointer = m["pointer"].as_str().unwrap();
                if pointer.is_empty() { whole } else { whole.pointer(pointer).unwrap().clone() }
            }
        };
        let model_text = serde_json::to_string(&model).unwrap();
        let dispatch = |model: Option<&str>| -> Value { serde_json::from_str(&reader_dispatch_json(&text, model, None).unwrap()).unwrap() };
        let (with, without) = (dispatch(Some(&model_text)), dispatch(None));
        assert!(["preview_physics", "pressure"].contains(&with["route"].as_str().unwrap()), "{path}: {}", with["route"]);
        let (with, without) = (findings(&with["standing"]), findings(&without["standing"]));
        assert_eq!(beyond(&without, &with), expected, "{path}: with {with:?}, without {without:?}");
        documents += 1;
        for binding in bindings.iter().filter(|b| b["id"] == source["producer"]["semantic_contract_id"]) {
            let without = dispatch_recorded(&source, binding, None, None);
            if without["ok"] != true {
                continue;
            }
            let with = dispatch_recorded(&source, binding, Some(&model), None);
            let (with, without) = (findings(&with["standing"]), findings(&without["standing"]));
            assert_eq!(beyond(&without, &with), expected, "{path} under {binding}: with {with:?}, without {without:?}");
            recorded += 1;
        }
    }
    println!("documents {documents}; recorded readings {recorded}");
    assert_eq!(documents, corpus["documents"].as_array().unwrap().len());
    assert!(recorded > 0);
}

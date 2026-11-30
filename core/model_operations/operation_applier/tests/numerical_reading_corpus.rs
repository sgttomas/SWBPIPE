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

/// A corpus entry's model: the committed one with the members its `set` names, or one naming exactly
/// the document's own load cases.
fn corpus_model(entry: &Value, source: &Value) -> Value {
    let mut model = match &entry["model"] {
        Value::Null => json!({"load_cases": source["numerical_quality"]["cases"].as_array().unwrap().iter()
            .map(|c| json!({"id": c["basis_ref"]["ref_id"]})).collect::<Vec<_>>()}),
        m => {
            let whole: Value = serde_json::from_str(&read(m["path"].as_str().unwrap())).unwrap();
            let pointer = m["pointer"].as_str().unwrap();
            if pointer.is_empty() { whole } else { whole.pointer(pointer).unwrap().clone() }
        }
    };
    if let Some(set) = entry.get("set").and_then(Value::as_object) {
        for (key, value) in set { model[key] = value.clone(); }
    }
    model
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
        let model = corpus_model(entry, &source);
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

/// The given documents of DEL-07-05 REQ-023, each the committed demo result altered in one
/// way, built the same way by `numericalReadingCorpus.test.ts`: C1, reader E's (its aggregate
/// status sensitive while both cases are checks passed); C2, every case's evidence refs replaced
/// by an id the document does not emit; M, the first case's only.
pub fn given_documents() -> Vec<(&'static str, Value)> {
    let demo: Value = serde_json::from_str(&read("fixtures/product_preview/invented_demo_result_preview_physics_1_sparse.json")).unwrap();
    let mut c1 = demo.clone();
    c1["numerical_quality"]["status"] = json!("sensitive");
    let mut c2 = demo.clone();
    for case in c2["numerical_quality"]["cases"].as_array_mut().unwrap() {
        case["evidence_refs"] = json!(["diagnostic:absent"]);
    }
    let mut m = demo.clone();
    m["numerical_quality"]["cases"][0]["evidence_refs"] = json!(["diagnostic:absent"]);
    vec![("C1", c1), ("C2", c2), ("M", m)]
}

/// The parity of the wasm build and the native reader (DEL-07-05 REQ-023, form A): for every
/// corpus document and the three given ones, read with its model, the reader's findings and
/// the numerical health projection the native host forms (`reader_dispatch_json`,
/// `numerical_health_json`; with each case's `record_eligible`, the reader's case check) are
/// committed in `fixtures/results/numerical_health_parity.json` (NUMERICAL_HEALTH_PARITY_WRITE=1
/// rewrites it); `numericalReadingCorpus.test.ts` reads the same through the wasm build and
/// compares.
#[test]
fn the_native_reader_and_projection_are_the_committed_parity_record() {
    use open_pipe_stress_operation_applier::numerical_health_json;
    let corpus: Value = serde_json::from_str(&read("fixtures/results/numerical_reading_corpus.json")).unwrap();
    let demo_model = read("fixtures/product_preview/invented_demo_model.json");
    let mut readings: Vec<(String, String, String)> = Vec::new();
    for entry in corpus["documents"].as_array().unwrap() {
        let path = entry["result"].as_str().unwrap();
        let text = read(path);
        let source: Value = serde_json::from_str(&text).unwrap();
        let model = corpus_model(entry, &source);
        readings.push((path.to_string(), text, serde_json::to_string(&model).unwrap()));
    }
    for (name, document) in given_documents() {
        readings.push((name.to_string(), serde_json::to_string(&document).unwrap(), demo_model.clone()));
    }
    let mut documents = Vec::new();
    for (name, text, model) in readings {
        let dispatched: Value = serde_json::from_str(&reader_dispatch_json(&text, Some(&model), None).unwrap()).unwrap();
        let findings = dispatched["standing"]["findings"].clone();
        let health: Value = serde_json::from_str(&numerical_health_json(&text, Some(&serde_json::to_string(&findings).unwrap())).unwrap()).unwrap();
        documents.push(json!({"document": name, "eligible": dispatched["standing"]["eligible"], "findings": findings, "health": health}));
    }
    let record = json!({
        "document_kind": "swbpipe.desktop.numerical_health_parity",
        "note": "Written by core/model_operations/operation_applier/tests/numerical_reading_corpus.rs (NUMERICAL_HEALTH_PARITY_WRITE=1) from the native reader and projection; numericalReadingCorpus.test.ts compares the wasm build's with it. Each document of numerical_reading_corpus.json and the given documents C1, C2 and M, read with its model.",
        "documents": documents,
    });
    let written = format!("{}\n", serde_json::to_string_pretty(&record).unwrap());
    let target = root().join("fixtures/results/numerical_health_parity.json");
    if std::env::var_os("NUMERICAL_HEALTH_PARITY_WRITE").is_some() {
        std::fs::write(&target, &written).unwrap();
    }
    let committed = std::fs::read_to_string(&target).unwrap_or_default();
    if committed != written {
        // Name the first difference: the document, the JSON path, the committed value and the value got
        // (a number with its bits, so a difference in the last place shows).
        fn first_difference(path: String, committed: &Value, got: &Value) -> Option<String> {
            match (committed, got) {
                (Value::Object(a), Value::Object(b)) => a.keys().chain(b.keys().filter(|k| !a.contains_key(*k))).find_map(|k| match (a.get(k), b.get(k)) {
                    (Some(x), Some(y)) => first_difference(format!("{path}/{k}"), x, y),
                    (x, y) => Some(format!("{path}/{k}: committed {x:?}, got {y:?}")),
                }),
                (Value::Array(a), Value::Array(b)) if a.len() == b.len() => a.iter().zip(b).enumerate().find_map(|(i, (x, y))| first_difference(format!("{path}/{i}"), x, y)),
                (Value::Number(x), Value::Number(y)) if x != y => Some(format!("{path}: committed {x} (bits {:016x}), got {y} (bits {:016x})", x.as_f64().unwrap().to_bits(), y.as_f64().unwrap().to_bits())),
                (x, y) if x != y => Some(format!("{path}: committed {x}, got {y}")),
                _ => None,
            }
        }
        let committed_record: Value = serde_json::from_str(&committed).unwrap_or(Value::Null);
        let differences: Vec<String> = record["documents"].as_array().unwrap().iter().enumerate().filter_map(|(i, got)| {
            let was = &committed_record["documents"][i];
            first_difference(String::new(), was, got).map(|d| format!("{}: {d}", got["document"]))
        }).collect();
        panic!("the committed parity record is the native reader's (NUMERICAL_HEALTH_PARITY_WRITE=1 rewrites it); {} document(s) differ; the first difference of each: {}",
            differences.len(), if differences.is_empty() { "none in the documents (the record's text differs)".to_string() } else { differences.join("; ") });
    }
}

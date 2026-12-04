//! DEL-04-11 REQ-014 (PR #688): an exact-route result solved before a variable spring hanger
//! carried its cold load as preload is refused, read with its model, in words that tell the person
//! to solve again (`SOURCE_SPRING_PRELOAD_RETIRED`), and only where the marker holds: the model has
//! an applying spring, the result publishes no spring applied-load row, and it carries the warning
//! the preload law retired. Spring applied-load rows that otherwise differ from the model's cold loads
//! are refused as `SOURCE_PHYSICS_COMBINATION_MODEL_SPRING_PRELOAD`, in words that claim neither cause (a
//! cold load edited after the solve, or a result that is not the model's). The binding compares the
//! applied-load rows only, so a spring's rate edited after the solve is not detected. The pressure-free
//! reader is not changed.
use open_pipe_stress_result_export::reader_verdict as rv;
use open_pipe_stress_result_export::semantic_contract as sc;
use serde_json::{json, Value};

const RETIRED_CODE: &str = "SOURCE_SPRING_PRELOAD_RETIRED";
const BINDING_CODE: &str = "SOURCE_PHYSICS_COMBINATION_MODEL_SPRING_PRELOAD";
const SPRING_ROW: &str = "variable_spring_hanger_applied_load";

fn read(path: &str) -> Value {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../");
    let text = std::fs::read_to_string(format!("{root}{path}")).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap()
}
/// The connector corpus's first case (a variable spring in its model): the current envelope and
/// the model it solved.
fn current_case() -> (Value, Value) {
    let corpus = read("fixtures/results/pressure_v3_connector_reader_corpus.json");
    let case = &corpus["cases"][0];
    assert_eq!(case["label"], "U3-SYS-DEMO-CONNECTOR-001 sparse_interactive");
    let model = case["document"]["model"].clone();
    assert!(model["supports"].as_array().unwrap().iter().any(|s| s["hanger"]["hanger_type"] == "variable_spring_hanger"), "the model carries a variable spring");
    (case["envelope"].clone(), model)
}
fn spring_rows(envelope: &Value) -> usize {
    envelope["results"].as_array().unwrap().iter().filter(|r| r["kind"] == SPRING_ROW).count()
}
fn without_spring_rows(envelope: &Value) -> Value {
    let mut stripped = envelope.clone();
    stripped["results"].as_array_mut().unwrap().retain(|r| r["kind"] != SPRING_ROW);
    stripped
}
fn with_retired_warning(envelope: &Value) -> Value {
    let mut marked = envelope.clone();
    marked["diagnostics"].as_array_mut().unwrap().push(json!({
        "id": "diagnostic:support:SH-1:spring-load-not-applied-as-preload", "code": sc::RETIRED_SPRING_PRELOAD_WARNING,
        "severity": "warning", "message": "the spring's entered load is not applied as preload", "entity_refs": []}));
    marked
}
fn findings(standing: &Value) -> Vec<String> {
    standing["findings"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect()
}

/// `main`'s stored result (before PR #688), read with its model, is refused as retired, in words.
#[test]
fn a_result_stored_before_the_preload_law_is_refused_in_words() {
    let stored = read("fixtures/results/recorded_pre_688/connector_demo_001_sparse.envelope.json");
    let (_, model) = current_case();
    assert_eq!(spring_rows(&stored), 0, "recorded before the preload law: no spring applied-load row");
    assert!(stored["diagnostics"].as_array().unwrap().iter().any(|d| d["code"] == sc::RETIRED_SPRING_PRELOAD_WARNING));
    let standing = rv::standing(&stored, Some(&model), None);
    assert_eq!((&standing["status"], &standing["eligible"]), (&json!("needs_recompute"), &json!(false)));
    assert_eq!(findings(&standing), [sc::SOURCE_SPRING_PRELOAD_RETIRED_TEXT]);
    assert_eq!(sc::SOURCE_SPRING_PRELOAD_RETIRED_TEXT,
        "SOURCE_SPRING_PRELOAD_RETIRED: This result was solved before spring hangers carried their preload and is no longer read. Solve the model again.");
    let validated = rv::validate("pressure", &stored, Some(&model), None);
    assert_eq!(validated["error"], json!({"code": RETIRED_CODE, "detail": sc::SOURCE_SPRING_PRELOAD_RETIRED_TEXT}));
    // Without its model the reader cannot know the model's springs, and refuses nothing for them.
    assert!(!findings(&rv::standing(&stored, None, None)).iter().any(|f| f.starts_with(RETIRED_CODE)));
}

/// A fresh solve with a variable spring is read as before: eligible with its model.
#[test]
fn a_fresh_result_with_a_variable_spring_is_still_eligible() {
    let (envelope, model) = current_case();
    assert!(spring_rows(&envelope) > 0);
    let standing = rv::standing(&envelope, Some(&model), None);
    assert_eq!((&standing["status"], &standing["eligible"], findings(&standing).len()), (&json!("solver_checks_passed"), &json!(true), 0));
}

/// A fresh result whose spring rows are missing, without the retired warning, is the binding's
/// refusal, not the retired one: the retired words are only for a result the marker shows was
/// solved before the law.
#[test]
fn missing_spring_rows_without_the_retired_warning_are_the_binding_refusal() {
    let (envelope, model) = current_case();
    let stripped = without_spring_rows(&envelope);
    assert_eq!(findings(&rv::standing(&stripped, Some(&model), None)), [sc::MODEL_SPRING_PRELOAD_TEXT]);
    // A spring row present beside the retired warning is not the marker either.
    let marked = with_retired_warning(&envelope);
    assert!(spring_rows(&marked) > 0);
    assert_eq!(rv::standing(&marked, Some(&model), None)["eligible"], true, "the warning alone does not refuse");
    // Both together are the marker.
    assert_eq!(findings(&rv::standing(&with_retired_warning(&stripped), Some(&model), None)), [sc::SOURCE_SPRING_PRELOAD_RETIRED_TEXT]);
}

/// The pressure-free reader is not changed: a preview statement carrying the marker is never
/// refused as retired.
#[test]
fn the_pressure_free_reader_is_unchanged() {
    let demo = read("fixtures/product_preview/invented_demo_result_preview_physics_1_sparse.json");
    let model = read("fixtures/product_preview/invented_demo_model.json");
    let model = if model.get("model").is_some() { model["model"].clone() } else { model };
    let marked = with_retired_warning(&without_spring_rows(&demo));
    assert_eq!(rv::route(&marked).map(|r| r.0), Ok("preview_physics"));
    let standing = rv::standing(&marked, Some(&model), None);
    assert!(!findings(&standing).iter().any(|f| f.starts_with(RETIRED_CODE)), "{standing}");
}

/// Point 8 (PR #688): a result read with a model whose variable spring is not the one it was solved
/// with is refused in words that tell the person to solve again, and claim neither cause.
#[test]
fn a_spring_that_differs_from_the_solved_one_is_refused_in_words() {
    assert_eq!(sc::MODEL_SPRING_PRELOAD_TEXT,
        "SOURCE_PHYSICS_COMBINATION_MODEL_SPRING_PRELOAD: The model's variable spring hangers differ from those this result was solved with. Solve the model again.");
    let (envelope, model) = current_case();
    // As solved: eligible.
    assert_eq!(rv::standing(&envelope, Some(&model), None)["eligible"], true);
    // The cold load edited after the solve.
    let mut edited = model.clone();
    for s in edited["supports"].as_array_mut().unwrap().iter_mut().filter(|s| s["hanger"]["hanger_type"] == "variable_spring_hanger") {
        let cold = s["hanger"]["cold_load"]["value"].as_f64().unwrap();
        s["hanger"]["cold_load"]["value"] = json!(2.0 * cold);
    }
    let standing = rv::standing(&envelope, Some(&edited), None);
    assert_eq!((&standing["eligible"], findings(&standing)), (&json!(false), vec![sc::MODEL_SPRING_PRELOAD_TEXT.to_string()]));
    assert_eq!(rv::validate("pressure", &envelope, Some(&edited), None)["error"], json!({"code": BINDING_CODE, "detail": sc::MODEL_SPRING_PRELOAD_TEXT}));
    // The spring rows removed, or changed.
    assert_eq!(findings(&rv::standing(&without_spring_rows(&envelope), Some(&model), None)), [sc::MODEL_SPRING_PRELOAD_TEXT]);
    let mut changed = envelope.clone();
    for r in changed["results"].as_array_mut().unwrap().iter_mut().filter(|r| r["kind"] == SPRING_ROW) {
        r["value"] = json!(r["value"].as_f64().unwrap() + 1.0);
    }
    assert_eq!(findings(&rv::standing(&changed, Some(&model), None)), [sc::MODEL_SPRING_PRELOAD_TEXT]);
}

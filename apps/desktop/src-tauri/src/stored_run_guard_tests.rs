//! The stored-run rule (DEL-02-05 REQ-028, AC-007, VER-005) through the
//! store's own create and save (`create_local_project`'s and
//! `save_local_project`'s store functions), on a real store. Every refusal is
//! shown by the two run columns and the digest of the store's files, each
//! compared with a copy taken before the write.
//!
//! The three routes by which a save that carries no result lost a stored run:
//! - **A**: a save in place of the unchanged model while a re-solve runs, or
//!   after it failed or was cancelled (the session then holds no result, sends
//!   the right base and no result);
//! - **B**: File > Save as New Local Project on a project whose run the session
//!   does not hold, then Replace (a create with the confirmed revision);
//! - **C**: an Open Model Document, an autosave recovery or an MBF adopt with
//!   the stored project's id, then Save and Replace (a save with no base, then
//!   with the confirmed revision).
//!
//! The data are invented (the bundled preview model under an invented id).

use super::*;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const ID: &str = "project:invented-stored-run-guard";
const BASE: &str = "sha256:invented-guard-base";

fn scratch(label: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "swbpipe-stored-run-guard-{label}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    std::fs::create_dir_all(&root).unwrap();
    let store = root.join(crate::PROJECT_STORE_FILE);
    drop(crate::open_project_store(&store).unwrap());
    store
}

fn model() -> Value {
    let mut model = crate::load_preview_model().unwrap();
    model["project"]["id"] = json!(ID);
    model["project"]["name"] = json!("Invented guard");
    model
}

/// The model after a real edit (its name; the stored run no longer describes it).
fn edited() -> Value {
    let mut model = model();
    model["project"]["name"] = json!("Invented guard, edited");
    model
}

fn result_of(run: &str) -> Value {
    json!({"run_id": run, "rows": [1, 2, 3]})
}

fn record_of(run: &str) -> Value {
    json!({"analysis_run": {"run_id": run}})
}

/// The stored project of `model` holding the run `run`, as a session's save left it.
fn seed(store: &Path, model: &Value, run: &str) {
    let (mut connection, _) = crate::open_project_store(store).unwrap();
    crate::upsert_project(&mut connection, ID, "Invented guard", model, &json!([]), &Value::Null, &Value::Null, &result_of(run), &record_of(run),
        &json!({"value": "sha256:invented-model"}), &json!({"value": BASE})).unwrap();
}

/// The two run columns as stored.
fn run_columns(store: &Path) -> (String, String) {
    let connection = rusqlite::Connection::open(store).unwrap();
    connection
        .query_row("SELECT mechanics_result_json, analysis_run_json FROM local_projects WHERE project_id = ?1", [ID], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
}

/// The SHA-256 of the store's files as they are on disk (the database and, if
/// present, its write-ahead log).
fn digest(store: &Path) -> String {
    let mut hasher = Sha256::new();
    for path in [store.to_path_buf(), PathBuf::from(format!("{}-wal", store.display()))] {
        if let Ok(bytes) = std::fs::read(&path) {
            hasher.update(&bytes);
        }
    }
    hasher.finalize().iter().map(|byte| format!("{byte:02x}")).collect()
}

/// What a refused write must leave: the run columns and the store's digest.
fn snapshot(store: &Path) -> ((String, String), String) {
    (run_columns(store), digest(store))
}

fn name(store: &Path) -> Option<StoredRunName> {
    let (connection, _) = crate::open_project_store(store).unwrap();
    stored_run_name(&connection, ID).unwrap()
}

fn revision(store: &Path) -> String {
    let (connection, _) = crate::open_project_store(store).unwrap();
    let entry = crate::stored_project_entry(&connection, ID).unwrap().unwrap();
    crate::stored_revision(&connection, &entry).unwrap()
}

/// `save_local_project` on the store, as the window sends it.
fn save(store: &Path, model: &Value, result: Value, expected_base: Option<&str>, confirmed: Option<String>, held: Option<&StoredRunName>) -> Result<crate::LocalProjectEnvelope, String> {
    let record = if result.is_null() { Value::Null } else { record_of("run:new") };
    crate::save_project_in_store(store.to_path_buf(), crate::SaveLocalProjectRequest::from_value(json!({
        "project_id": model["project"]["id"], "project_name": "Invented guard", "model": model,
        "mechanics_result": result, "analysis_run": record,
        "model_hash": crate::computed_model_hash(model, ID), "project_envelope_hash": {"value": BASE}, "expected_base": expected_base,
        "confirmed_revision": confirmed, "held_run": held
    })).unwrap())
}

/// `create_local_project` on the store, as the window sends it.
fn create(store: &Path, model: &Value, confirmed: Option<String>, held: Option<&StoredRunName>) -> Result<crate::LocalProjectEnvelope, String> {
    crate::create_project_in_store_within(store.to_path_buf(), model.clone(), None, None, None, None, None, None, None, confirmed, held, &stored_read::UnmeteredReadMemory)
}

/// The two refusals word for word, as decided, for what the save lacks (`no result` or `no analysis-run record`).
fn not_replaced_words(missing: &str) -> String {
    format!("STORED-RUN-NOT-REPLACED: Not saved. Project `{ID}` holds a stored run of this same model, and this save carries {missing} to put in its place. The stored run is kept unchanged. Run mechanics and save when it has finished; to store this model under a new project id, choose File > Save as New Local Project and, in the prompt it opens, \"Save as a new project\".")
}

/// The same refusal where the stored model could not be read to compare (it counts as the same model).
fn not_replaced_unreadable_words(missing: &str) -> String {
    format!("STORED-RUN-NOT-REPLACED: Not saved. Project `{ID}` holds a stored run, and its stored model could not be read to compare with this one; this save carries {missing} to put in its place. The stored run is kept unchanged. Run mechanics and save when it has finished; to store this model under a new project id, choose File > Save as New Local Project and, in the prompt it opens, \"Save as a new project\".")
}

fn not_held_words(missing: &str) -> String {
    format!("STORED-RUN-NOT-HELD: Not saved. Project `{ID}` holds a stored run that is not the run this session holds, and this save carries {missing} to put in its place. The stored run is kept unchanged. Model edits can be kept with File > Save Model Document…; a new solve replaces the stored run when the project is saved; to store this model under a new project id, choose File > Save as New Local Project and, in the prompt it opens, \"Save as a new project\".")
}

fn assert_code(outcome: Result<crate::LocalProjectEnvelope, String>, code: &str) -> String {
    let error = outcome.map(|_| ()).unwrap_err();
    assert!(error.starts_with(&format!("{code}: Not saved. Project `{ID}` holds a stored ")), "{error}");
    error
}

/// Route A: a save in place of the unchanged model with no result and the
/// right base, while a re-solve runs and again after it failed or was
/// cancelled (the same request), is refused as the same model's run and
/// writes nothing.
#[test]
fn route_a_a_save_in_place_of_the_unchanged_model_with_no_result_keeps_the_stored_run() {
    let store = scratch("route-a");
    seed(&store, &model(), "run:stored");
    let before = snapshot(&store);
    for when in ["while the re-solve runs", "after it failed or was cancelled"] {
        let error = assert_code(save(&store, &model(), Value::Null, Some(BASE), None, None), STORED_RUN_NOT_REPLACED);
        assert_eq!(error, not_replaced_words("no result"), "{when}");
        assert_eq!(snapshot(&store), before, "{when}: the stored run and the store are unchanged");
    }
    // Naming the run changes nothing for the same model.
    let held = name(&store).unwrap();
    assert_code(save(&store, &model(), Value::Null, Some(BASE), None, Some(&held)), STORED_RUN_NOT_REPLACED);
    assert_eq!(snapshot(&store), before);
    // A save that carries the finished solve's result replaces the run, as any save does.
    let saved = save(&store, &model(), result_of("run:new"), Some(BASE), None, None).unwrap();
    assert_eq!(run_columns(&store), (serde_json::to_string(&result_of("run:new")).unwrap(), serde_json::to_string(&record_of("run:new")).unwrap()));
    assert_eq!(saved.stored_run_name, name(&store), "the reply names the run the store now holds");
    assert!(saved.stored_run_name.is_some());
}

/// Route B: Save as New Local Project under the stored id. The create carries
/// no expected base, so the store answers PROJECT-ID-EXISTS before the run is
/// looked at (the window's Replace prompt opens); the Replace (the confirmed
/// revision) of the unedited model is refused as the same model's run, and of
/// an edited model that names no run as a run not held. The copy under a new
/// id is written.
#[test]
fn route_b_save_as_new_under_the_stored_id_then_replace_keeps_the_stored_run() {
    let store = scratch("route-b");
    seed(&store, &model(), "run:stored");
    let before = snapshot(&store);
    for request in [model(), edited()] {
        let asked = create(&store, &request, None, None).map(|_| ()).unwrap_err();
        assert!(asked.starts_with("PROJECT-ID-EXISTS: "), "the prompt opens first: {asked}");
        assert_eq!(snapshot(&store), before);
    }
    assert_code(create(&store, &model(), Some(revision(&store)), None), STORED_RUN_NOT_REPLACED);
    assert_eq!(snapshot(&store), before, "unedited: the stored run is kept");
    let error = assert_code(create(&store, &edited(), Some(revision(&store)), None), STORED_RUN_NOT_HELD);
    assert_eq!(error, not_held_words("no result"));
    assert_eq!(snapshot(&store), before, "edited: the stored run is kept");
    // "Save as a new project": the same document under an unused id.
    let mut copy = edited();
    copy["project"]["id"] = json!(format!("{ID}:copy-invented"));
    let created = create(&store, &copy, None, None).unwrap();
    assert_eq!(created.summary.project_id, format!("{ID}:copy-invented"));
    assert!(created.stored_run_name.is_none());
    assert_eq!(run_columns(&store), before.0, "the stored project's run is untouched");
}

/// Route C: a document with the stored project's id (an Open Model Document,
/// an autosave recovery or an MBF adopt) has no base, so Save asks first; its
/// Replace with no result keeps the stored run, whether the document equals the
/// stored model or differs from it.
#[test]
fn route_c_a_document_with_the_stored_id_then_save_and_replace_keeps_the_stored_run() {
    let store = scratch("route-c");
    seed(&store, &model(), "run:stored");
    let before = snapshot(&store);
    for (document, code) in [(model(), STORED_RUN_NOT_REPLACED), (edited(), STORED_RUN_NOT_HELD)] {
        let asked = save(&store, &document, Value::Null, None, None, None).map(|_| ()).unwrap_err();
        assert!(asked.starts_with("PROJECT-ID-EXISTS: "), "{asked}");
        assert_code(save(&store, &document, Value::Null, None, Some(revision(&store)), None), code);
        assert_eq!(snapshot(&store), before, "{code}: the stored run is kept");
    }
}

/// The legitimate saves: an edited model that names the run its session held
/// replaces it (the stale run is dropped); a wrong name, and the name of a run
/// another writer has since replaced, are refused; a first save and a new id
/// pass; a save carrying a result passes.
#[test]
fn an_edited_model_naming_the_held_run_replaces_it_and_no_other_name_does() {
    let store = scratch("named");
    // A first save (no row) passes and names what it stored.
    let first = save(&store, &model(), result_of("run:first"), None, None, None).unwrap();
    let held = first.stored_run_name.clone().unwrap();
    assert_eq!(Some(&held), name(&store).as_ref());
    let base = Some(BASE);
    // A wrong name is refused.
    let before = snapshot(&store);
    let wrong = StoredRunName { result_sha256: "0".repeat(64), record_sha256: held.record_sha256.clone() };
    assert_code(save(&store, &edited(), Value::Null, base, None, Some(&wrong)), STORED_RUN_NOT_HELD);
    assert_eq!(snapshot(&store), before);
    // Another writer replaces the run: the name this session held no longer matches.
    let other = save(&store, &model(), result_of("run:other-writer"), base, None, None).unwrap();
    let before = snapshot(&store);
    assert_code(save(&store, &edited(), Value::Null, base, None, Some(&held)), STORED_RUN_NOT_HELD);
    assert_eq!(snapshot(&store), before, "a run another writer stored is kept");
    // The name of the run the store holds now replaces it, and the stale run is dropped.
    let current = other.stored_run_name.clone().unwrap();
    let saved = save(&store, &edited(), Value::Null, base, None, Some(&current)).unwrap();
    assert_eq!(run_columns(&store), ("null".to_string(), "null".to_string()));
    assert!(saved.stored_run_name.is_none(), "the reply says the store holds no run");
    // With no run stored, a save with no result needs no name.
    save(&store, &model(), Value::Null, base, None, None).expect("no stored run to keep");
    // A new id passes.
    let mut renamed = edited();
    renamed["project"]["id"] = json!("project:invented-stored-run-guard-other");
    create(&store, &renamed, None, None).expect("a new id");
}

/// A stored run over the display limit is held to the rule as any other: an
/// edited model that names no run is refused as not held (with or without a
/// confirmed revision); a held and named run over it is replaced by an edited
/// model; the same model is refused as the same model's run.
#[test]
fn a_stored_run_over_the_display_limit_is_replaced_only_by_its_name() {
    let store = scratch("over-limit");
    seed(&store, &model(), "run:stored");
    // The run as seeded (under the limit): the size of a stored run never enters the rule.
    let held = name(&store).unwrap();
    let (connection_store, before) = (store.clone(), snapshot(&store));
    let (mut connection, _) = crate::open_project_store(&connection_store).unwrap();
    let transaction = crate::immediate_transaction(&mut connection).unwrap();
    let guard = |model: &Value, held: Option<&StoredRunName>| refuse_dropping_stored_run(&transaction, ID, &Value::Null, &Value::Null, RequestModel::Value(model), held, &stored_read::UnmeteredReadMemory);
    assert_eq!(guard(&edited(), None), Err(not_held_words("no result")));
    assert!(guard(&model(), None).unwrap_err().starts_with(STORED_RUN_NOT_REPLACED));
    assert!(guard(&model(), Some(&held)).unwrap_err().starts_with(STORED_RUN_NOT_REPLACED));
    assert_eq!(guard(&edited(), Some(&held)), Ok(()), "held and named: an edited model replaces it");
    drop(transaction);
    drop(connection);
    assert_eq!(snapshot(&store), before);
    // Through the save, over the product limit: with a confirmed revision and no name, not held.
    let mut big = model();
    big["project"]["id"] = json!(ID);
    let (mut connection, _) = crate::open_project_store(&store).unwrap();
    let huge = json!("x".repeat(crate::solve_jobs::MAX_DISPLAYABLE_RESULT_BYTES as usize));
    crate::upsert_project(&mut connection, ID, "Invented guard", &big, &json!([]), &Value::Null, &Value::Null, &huge, &Value::Null,
        &json!({"value": "sha256:invented-model"}), &json!({"value": BASE})).unwrap();
    drop(connection);
    let before = snapshot(&store);
    let error = save(&store, &edited(), Value::Null, None, Some(revision(&store)), None).map(|_| ()).unwrap_err();
    assert_eq!(error, not_held_words("no result"));
    assert_eq!(snapshot(&store), before, "the oversize run is kept");
    // Held and named, the edited model replaces it.
    let held = name(&store).unwrap();
    let saved = save(&store, &edited(), Value::Null, None, Some(revision(&store)), Some(&held)).unwrap();
    assert!(saved.stored_run_name.is_none());
    assert_eq!(run_columns(&store), ("null".to_string(), "null".to_string()));
}

/// The same model by value where the stored bytes differ: minus zero against
/// zero (both ways), another key order, and 1 against 1.0 are each the same
/// model (refused with no result, the store unchanged); after a real edit the
/// held name passes. A stored model text that cannot be parsed counts as the
/// same model.
#[test]
fn the_same_model_is_judged_by_value_where_the_stored_bytes_differ() {
    let text = serde_json::to_string(&model()).unwrap();
    assert!(text.contains(":0,") && text.contains(":1,"), "the invented model holds a 0 and a 1");
    // The stored text with its top-level members in reverse order (serde_json writes them sorted).
    let reversed = {
        let Value::Object(members) = model() else { unreachable!() };
        let parts: Vec<String> = members.iter().rev().map(|(key, value)| format!("{}:{}", serde_json::to_string(key).unwrap(), serde_json::to_string(value).unwrap())).collect();
        format!("{{{}}}", parts.join(","))
    };
    let negative_zero_request = {
        // The request carries -0.0 where the stored text has 0.
        let mut value: Value = serde_json::from_str(&text.replacen(":0,", ":-0.0,", 1)).unwrap();
        value["project"]["id"] = json!(ID);
        value
    };
    let cases: [(&str, String, Value); 4] = [
        ("stored -0.0, request 0", text.replacen(":0,", ":-0.0,", 1), model()),
        ("stored 0, request -0.0", text.clone(), negative_zero_request),
        ("another key order", reversed, model()),
        ("stored 1.0, request 1", text.replacen(":1,", ":1.0,", 1), model()),
    ];
    for (label, stored_text, request) in cases {
        let store = scratch("by-value");
        seed(&store, &model(), "run:stored");
        rusqlite::Connection::open(&store).unwrap().execute("UPDATE local_projects SET model_json = ?1 WHERE project_id = ?2", rusqlite::params![stored_text, ID]).unwrap();
        assert_ne!(stored_text, serde_json::to_string(&request).unwrap(), "{label}: the bytes differ");
        let before = snapshot(&store);
        assert_code(save(&store, &request, Value::Null, Some(BASE), None, None), STORED_RUN_NOT_REPLACED);
        assert_eq!(snapshot(&store), before, "{label}");
        let held = name(&store).unwrap();
        save(&store, &edited(), Value::Null, Some(BASE), None, Some(&held)).unwrap_or_else(|error| panic!("{label}: an edit with the name passes: {error}"));
    }
}

/// A stored model text that cannot be read (not JSON) counts as the same
/// model: a save with no result, or with a result and no record, is refused,
/// named or not, by the sentence that says the stored model could not be read
/// to compare, and the store is unchanged.
#[test]
fn a_stored_model_that_cannot_be_read_keeps_the_run_and_says_so() {
    let store = scratch("unparseable");
    seed(&store, &model(), "run:stored");
    rusqlite::Connection::open(&store).unwrap().execute("UPDATE local_projects SET model_json = '{not json' WHERE project_id = ?1", [ID]).unwrap();
    let held = name(&store).unwrap();
    let before = snapshot(&store);
    for named in [None, Some(&held)] {
        let error = save(&store, &edited(), Value::Null, Some(BASE), None, named).map(|_| ()).unwrap_err();
        assert_eq!(error, not_replaced_unreadable_words("no result"));
        assert_eq!(snapshot(&store), before);
    }
    let error = crate::save_project_in_store(store.to_path_buf(), crate::SaveLocalProjectRequest::from_value(json!({
        "project_id": ID, "project_name": "Invented guard", "model": edited(),
        "mechanics_result": result_of("run:new"), "analysis_run": Value::Null,
        "model_hash": crate::computed_model_hash(&edited(), ID), "project_envelope_hash": {"value": BASE},
        "expected_base": BASE, "held_run": held
    })).unwrap()).map(|_| ()).unwrap_err();
    assert_eq!(error, not_replaced_unreadable_words("no analysis-run record"));
    assert_eq!(snapshot(&store), before);
}

#[test]
fn values_compare_as_the_same_model_only_where_they_are() {
    assert!(same_value(&json!({"a": 1, "b": [0, -0.0]}), &json!({"b": [-0.0, 0.0], "a": 1.0})));
    assert!(same_value(&json!(u64::MAX), &json!(u64::MAX)));
    assert!(!same_value(&json!(9_007_199_254_740_993u64), &json!(9_007_199_254_740_992u64)), "integers compare exactly");
    assert!(!same_value(&json!({"a": 1}), &json!({"a": 1, "b": null})));
    assert!(!same_value(&json!([1, 2]), &json!([2, 1])));
    assert!(!same_value(&json!("1"), &json!(1)));
    assert!(!same_value(&json!(0.1), &json!(0.2)));
}

/// A save with no result over a row that holds no run, and a row that does not
/// exist, pass the rule: there is nothing to keep.
#[test]
fn a_row_without_a_run_has_nothing_to_keep() {
    let store = scratch("no-run");
    let (mut connection, _) = crate::open_project_store(&store).unwrap();
    crate::upsert_project(&mut connection, ID, "Invented guard", &model(), &json!([]), &Value::Null, &Value::Null, &Value::Null, &Value::Null,
        &json!({"value": "sha256:invented-model"}), &json!({"value": BASE})).unwrap();
    let transaction = crate::immediate_transaction(&mut connection).unwrap();
    let model = model();
    assert_eq!(refuse_dropping_stored_run(&transaction, ID, &Value::Null, &Value::Null, RequestModel::Value(&model), None, &stored_read::UnmeteredReadMemory), Ok(()));
    assert_eq!(refuse_dropping_stored_run(&transaction, "project:absent", &Value::Null, &Value::Null, RequestModel::Value(&model), None, &stored_read::UnmeteredReadMemory), Ok(()));
    assert_eq!(stored_run_name(&transaction, ID), Ok(None));
}

/// The comparison's reservations come from the command's memory: where the
/// product's memory (`PoolReadMemory`, the create's and the plain save's) does
/// not admit them, the write is refused by name in the words that memory
/// gives, and nothing is written. Both the stored text's reservation (equal
/// lengths, compared as bytes) and the parse's (the bytes differ, compared as
/// values) are shown.
#[test]
fn the_comparison_is_refused_by_name_when_its_memory_is_not_admitted() {
    use crate::command_ingress::test_support::registry;
    use crate::memory_pool::test_host::ScriptedHost;
    let pool_of = |budget: u64| {
        let pool = registry(ScriptedHost::normal());
        pool.configure_pool(budget * 4, budget, false).unwrap();
        pool
    };
    let text = serde_json::to_string(&model()).unwrap();
    let length = text.len() as u64;
    // The stored text's reservation, refused.
    let store = scratch("memory");
    seed(&store, &model(), "run:stored");
    let before = snapshot(&store);
    let pool = pool_of(1024);
    let refused = crate::create_project_in_store_within(store.clone(), model(), None, None, None, None, None, None, None, Some(revision(&store)), None, &stored_read::PoolReadMemory::unseeded(&pool)).map(|_| ()).unwrap_err();
    assert_eq!(refused, format!(
        "STORE-READ-MEMORY-UNAVAILABLE: reading the stored model's text, to compare it needs {} bytes in all, above the per-invocation budget of 1024 bytes; nothing more was read.",
        length * stored_read::SQLITE_WORKING_SET_FACTOR
    ));
    assert_eq!(snapshot(&store), before);
    // The parse's reservation, refused: the stored text in another key order (the same length).
    let reversed = {
        let Value::Object(members) = model() else { unreachable!() };
        let parts: Vec<String> = members.iter().rev().map(|(key, value)| format!("{}:{}", serde_json::to_string(key).unwrap(), serde_json::to_string(value).unwrap())).collect();
        format!("{{{}}}", parts.join(","))
    };
    assert_eq!(reversed.len() as u64, length);
    rusqlite::Connection::open(&store).unwrap().execute("UPDATE local_projects SET model_json = ?1 WHERE project_id = ?2", rusqlite::params![reversed, ID]).unwrap();
    let before = snapshot(&store);
    let budget = length * stored_read::SQLITE_WORKING_SET_FACTOR;
    let pool = pool_of(budget);
    let refused = crate::create_project_in_store_within(store.clone(), model(), None, None, None, None, None, None, None, Some(revision(&store)), None, &stored_read::PoolReadMemory::unseeded(&pool)).map(|_| ()).unwrap_err();
    assert_eq!(refused, format!(
        "STORE-READ-MEMORY-UNAVAILABLE: reading the stored model, parsed to compare it needs {} bytes in all, above the per-invocation budget of {budget} bytes; nothing more was read.",
        budget + stored_read::parse_bytes(&reversed).unwrap()
    ));
    assert_eq!(snapshot(&store), before);
}

/// Column by column: a write that puts nothing where the store holds something
/// in either run column is held to the rule. A record with no result over a
/// stored result, and a result with no record over a stored record, are each
/// refused (the same model) or need the name (another model); a record with no
/// result over a row whose stored result is already `null` replaces nothing
/// with nothing and is written.
#[test]
fn either_run_column_written_empty_over_a_stored_one_is_held_to_the_rule() {
    let raw = |store: &Path, model: &Value, result: Value, record: Value, expected_base: Option<&str>, held: Option<&StoredRunName>| {
        crate::save_project_in_store(store.to_path_buf(), crate::SaveLocalProjectRequest::from_value(json!({
            "project_id": ID, "project_name": "Invented guard", "model": model,
            "mechanics_result": result, "analysis_run": record,
            "model_hash": crate::computed_model_hash(model, ID), "project_envelope_hash": {"value": BASE},
            "expected_base": expected_base, "held_run": held
        })).unwrap())
    };
    let store = scratch("by-column");
    seed(&store, &model(), "run:stored");
    let before = snapshot(&store);
    let held = name(&store).unwrap();
    // A record and no result over the stored result; a result and no record over the stored record.
    // Each sentence names what the save lacks: the result (with or without the record), or only the record.
    for (result, record, missing) in [(Value::Null, record_of("run:new"), "no result"), (result_of("run:new"), Value::Null, "no analysis-run record")] {
        let error = raw(&store, &model(), result.clone(), record.clone(), Some(BASE), None).map(|_| ()).unwrap_err();
        assert_eq!(error, not_replaced_words(missing));
        let error = raw(&store, &edited(), result.clone(), record.clone(), Some(BASE), None).map(|_| ()).unwrap_err();
        assert_eq!(error, not_held_words(missing));
        assert_eq!(snapshot(&store), before, "the stored run is kept");
    }
    raw(&store, &edited(), result_of("run:new"), Value::Null, Some(BASE), Some(&held)).expect("an edited model naming the run writes it");
    // A stored run with a record and no result: a write carrying a record over it replaces nothing with nothing.
    let store = scratch("by-column-record-only");
    let (mut connection, _) = crate::open_project_store(&store).unwrap();
    crate::upsert_project(&mut connection, ID, "Invented guard", &model(), &json!([]), &Value::Null, &Value::Null, &Value::Null, &record_of("run:stored"),
        &json!({"value": "sha256:invented-model"}), &json!({"value": BASE})).unwrap();
    drop(connection);
    let saved = raw(&store, &model(), Value::Null, record_of("run:stored"), Some(BASE), None).expect("nothing is replaced with nothing");
    assert_eq!(saved.stored_run_name, name(&store));
}

/// DEL-02-05 REQ-028 with the window's re-send (`invokeWithIngress`): the only
/// refusal the window re-sends is the pool's typed `headroom_insufficient`, and
/// in each project write command it is made at admission, before the command
/// reads its arguments or calls its store. Under 1024 bytes of host headroom
/// each of the four entry points (the create, the plain save with or without
/// the kept proposal, the native save and the restored save) is refused that
/// way, its store closure is never called and the store's file is unchanged; so
/// a request the window retires between re-sends wrote nothing. With headroom,
/// the plain create reaches its store (the probe is live).
#[test]
fn a_headroom_refusal_of_a_project_write_never_reaches_the_store() {
    use crate::command_ingress::test_support::{headers, registry};
    use crate::command_ingress::{CommandError, INGRESS_ARGS_JSON_V1};
    use crate::memory_pool::test_host::{ScriptedHost, GIB};
    use crate::memory_pool::{PressureLevel, ResourceRefusal};
    use crate::solve_jobs::SolveJobError;
    use std::cell::Cell;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    let store = scratch("headroom");
    seed(&store, &model(), "run:stored");
    let before = snapshot(&store);
    let host = ScriptedHost::with(Some(16 * GIB), Some(1024), PressureLevel::Normal);
    let pool = registry(host.clone());
    let headers = headers(Some(INGRESS_ARGS_JSON_V1));
    let body = |args: Value| tauri::ipc::InvokeBody::Raw(serde_json::to_vec(&args).unwrap());
    let headroom = |label: &str, error: &SolveJobError| {
        assert!(matches!(error, SolveJobError::ResourceUnavailable { refusal: ResourceRefusal::HeadroomInsufficient { .. }, .. }), "{label}: {error:?}");
        // What the window reads and re-sends (nativeIngress.ts): the typed code and the refusal's kind.
        let sent = serde_json::to_value(error).unwrap();
        assert_eq!((&sent["code"], &sent["refusal"]["kind"]), (&json!("RESOURCE_UNAVAILABLE"), &json!("headroom_insufficient")), "{label}");
    };
    let plain = |label: &str, error: CommandError| match error {
        CommandError::Ingress(error) => headroom(label, &error),
        other => panic!("{label}: not a typed refusal: {other:?}"),
    };
    let create_args = json!({"model": model(), "confirmedRevision": null});
    let save_args = |keep: bool| json!({"request": {
        "project_id": ID, "project_name": "Invented guard", "model": edited(), "mechanics_result": null, "analysis_run": null,
        "model_hash": crate::computed_model_hash(&edited(), ID), "project_envelope_hash": {"value": BASE}, "expected_base": BASE,
        "confirmed_revision": null, "keep_stored_proposal": keep
    }});
    // The plain create and save (in place, and keeping the stored proposal).
    let called = Cell::new(false);
    let reached = || { called.set(true); Ok(store.clone()) };
    plain("create", crate::create_local_project_ingress(&pool, &body(create_args.clone()), &headers, reached).map(|_| ()).unwrap_err());
    for keep in [false, true] {
        let reached = || { called.set(true); Ok(store.clone()) };
        plain("save", crate::save_local_project_ingress(&pool, &body(save_args(keep)), &headers, reached).map(|_| ()).unwrap_err());
    }
    assert!(!called.get(), "no plain write called its store");
    // The native save of a fresh solve and the restored save.
    let native_args = json!({"jobId": "job:invented", "mode": "save", "projectId": ID, "projectName": "Invented guard", "model": edited(), "expectedBase": BASE});
    for (label, restored) in [("native save", false), ("restored save", true)] {
        let flag = Arc::new(AtomicBool::new(false));
        let (flag_in, path) = (flag.clone(), store.clone());
        let reached = move || { flag_in.store(true, Ordering::SeqCst); Ok(path) };
        let outcome = tauri::async_runtime::block_on(async {
            if restored {
                crate::stored_save::save_project(&pool, reached, &body(native_args.clone()), &headers).await
            } else {
                crate::native_persistence::save_project(&pool, reached, &body(native_args.clone()), &headers).await
            }
        });
        match outcome.map(|_| ()).unwrap_err() {
            CommandError::Ingress(error) => headroom(label, &error),
            other => panic!("{label}: not a typed refusal: {other:?}"),
        }
        assert!(!flag.load(Ordering::SeqCst), "{label}: its store was not called");
    }
    assert_eq!(snapshot(&store), before, "nothing was written");
    // With headroom, the same create reaches its store (the probe is live) and is refused there by the store.
    host.set(|script| script.headroom_bytes = Some(64 * GIB));
    let called = Cell::new(false);
    let reached = || { called.set(true); Ok(store.clone()) };
    let _ = crate::create_local_project_ingress(&pool, &body(create_args), &headers, reached);
    assert!(called.get(), "with headroom the create reaches its store");
    assert_eq!(snapshot(&store), before);
}

/// The rule's order (module docs), branch 1: a write that carries a member for
/// every member the store holds passes before anything else is looked at:
/// another model, naming no run, over a stored result above the display limit,
/// carrying a result and a record, is written.
#[test]
fn a_write_carrying_every_stored_member_passes_before_anything_else() {
    let store = scratch("carried");
    let (mut connection, _) = crate::open_project_store(&store).unwrap();
    let huge = json!("x".repeat(crate::solve_jobs::MAX_DISPLAYABLE_RESULT_BYTES as usize));
    crate::upsert_project(&mut connection, ID, "Invented guard", &model(), &json!([]), &Value::Null, &Value::Null, &huge, &record_of("run:stored"),
        &json!({"value": "sha256:invented-model"}), &json!({"value": BASE})).unwrap();
    drop(connection);
    let saved = save(&store, &edited(), result_of("run:new"), Some(BASE), None, None).expect("a write carrying both members passes");
    assert_eq!(run_columns(&store), (serde_json::to_string(&result_of("run:new")).unwrap(), serde_json::to_string(&record_of("run:new")).unwrap()));
    assert_eq!(saved.stored_run_name, name(&store));
}

/// The rule's order, branch 5, with round two's witness (reader D): another
/// model, naming no run, over a stored run whose record is above the display
/// limit, carrying a result and no record, is refused as not held with "no
/// analysis-run record" (it carries a result), whatever the stored run's size;
/// both columns and the store's file are unchanged. The open still withholds
/// that run by its record's length (`load_project_within`).
#[test]
fn another_model_naming_no_run_is_not_held_at_any_size_and_names_what_it_lacks() {
    let store = scratch("not-held-any-size");
    let (mut connection, _) = crate::open_project_store(&store).unwrap();
    let over = json!("x".repeat(crate::solve_jobs::MAX_DISPLAYABLE_RESULT_BYTES as usize));
    crate::upsert_project(&mut connection, ID, "Invented guard", &model(), &json!([]), &Value::Null, &Value::Null, &result_of("run:stored"), &over,
        &json!({"value": "sha256:invented-model"}), &json!({"value": BASE})).unwrap();
    drop(connection);
    let before = snapshot(&store);
    let (connection, _) = crate::open_project_store(&store).unwrap();
    let opened = crate::load_project(&connection, Some(ID)).unwrap().unwrap();
    assert!(opened.withheld.is_some(), "the open withholds the run by its record's length");
    drop(connection);
    let error = crate::save_project_in_store(store.to_path_buf(), crate::SaveLocalProjectRequest::from_value(json!({
        "project_id": ID, "project_name": "Invented guard", "model": edited(),
        "mechanics_result": result_of("run:new"), "analysis_run": Value::Null,
        "model_hash": crate::computed_model_hash(&edited(), ID), "project_envelope_hash": {"value": BASE},
        "expected_base": BASE, "confirmed_revision": null, "held_run": null
    })).unwrap()).map(|_| ()).unwrap_err();
    assert_eq!(error, not_held_words("no analysis-run record"));
    assert_eq!(snapshot(&store), before, "both columns and the store's file are unchanged");
    // With no result and no record, the same: not held, "no result".
    assert_eq!(save(&store, &edited(), Value::Null, Some(BASE), None, None).map(|_| ()).unwrap_err(), not_held_words("no result"));
    assert_eq!(snapshot(&store), before);
}

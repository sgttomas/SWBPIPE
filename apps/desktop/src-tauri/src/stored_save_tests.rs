//! C1 slice 6's save continuity (`stored_save`): a project's saved run,
//! reopened into native custody, re-saved from its restored handle.
//!
//! - **The legacy session's rows, byte for byte.** The oracle is the
//!   unchanged submitted path (`save_project_in_store` /
//!   `create_project_in_store`) given what the legacy session sent: the
//!   stored texts `JSON.parse`d and `JSON.stringify`d (`result_js_text`'s
//!   `JSON.stringify` writer, matched to the TypeScript's own texts in
//!   `persistence_forms.json`), read by serde_json; the historical model hash
//!   evidence; and `computeProjectEnvelopeHash` over them (an independent
//!   RFC 8785 writer, `computed_project_envelope_hash`), or the stored
//!   evidence when that payload hash is the historical one. Every
//!   persistence case saved natively, reset, reopened and re-saved (Save in
//!   place unchanged and edited, Create over it with the confirmed revision);
//!   stored texts in another form (JavaScript's member order and negative
//!   zeros, as Record Run writes a result; integral floats, unsorted keys,
//!   escapes, non-ASCII); and every saved case of the TypeScript reopen
//!   oracle (0.7/0.8-era records, unknown bases, broken checksums), whose
//!   findings stay the TypeScript's after the re-save.
//! - **Limits, guards and lifetimes**: SQLite's exact row boundary (saved,
//!   the model-only save, the no-save refusal), the withheld-run guard, the
//!   old 64 MiB display seam lowered, binding refusals with nothing written,
//!   the pool's refusal of a parse, a disposal or reset during a pending
//!   save, concurrent saves, and the actual command off the async executor.
use super::*;
pub(crate) use crate::native_verdict::tests::gate as command_gate;
use crate::command_ingress::test_support::headers;
use crate::command_ingress::INGRESS_ARGS_JSON_V1;
use crate::memory_pool::test_host::ScriptedHost;
use crate::native_persistence::tests::{body, cases as persistence_cases, dump, frozen_seconds, held, native_save, no_fts_sidecar, same_rows, scratch, stored_row_record, text_of, unlimited, Case};
use crate::native_verdict::tests::gated;
use crate::result_js_text::{self, NegativeZero};
use crate::solve_jobs::ResultCustody;
use crate::stored_custody::tests::{builder_cases, native_open, native_read, reopen_cases, saved_run};
use rusqlite::Connection;
use serde_json::json;
use std::path::Path;

const SKIP_TIMES: [&str; 2] = ["created_at_unix", "updated_at_unix"];

/// The native re-save's two steps in this thread; its reply as the webview reads it.
pub(crate) fn native_resave(registry: &SolveJobRegistry, path: &Path, args: &Value, limits: &SaveLimits) -> Result<Value, String> {
    let (raw, lease) = persistence::reserve(registry, &body(args), &headers(Some(INGRESS_ARGS_JSON_V1)), COMMAND).map_err(text_of)?;
    let path = path.to_path_buf();
    run_save(registry, move || Ok(path), raw, lease, limits, &frozen_seconds).map(|reply| serde_json::from_str(reply.text()).unwrap()).map_err(text_of)
}

/// The session's project fields after the open (`opened`'s own, as the session adopts them).
pub(crate) fn opened_fields(opened: &Value) -> Value {
    json!({
        "model": opened["model"],
        "editorIntents": if opened["editor_intents"].is_null() { json!([]) } else { opened["editor_intents"].clone() },
        "proposal": opened["proposal"],
        "selectedReviewTarget": opened["selected_review_target"],
    })
}

/// The re-save request the session sends for the reopened project `opened`
/// with its fields `fields` (`opened_fields`, edited or not).
pub(crate) fn resave_args(opened: &Value, fields: &Value, mode: &str, expected_base: Value, confirmed: Value) -> Value {
    let run = &opened["stored_run"];
    let model = &fields["model"];
    json!({
        "jobId": run["handle"],
        "expectedSource": run["source"],
        "envelopeBasis": {"payload_sha256": run["findings"]["envelope_payload_hash"], "evidence": opened["project_envelope_hash"]},
        "mode": mode,
        "projectId": if mode == "save" { model["project"]["id"].clone() } else { Value::Null },
        "projectName": if mode == "save" { json!(model["project"]["name"].as_str().map_or_else(|| crate::project_name_from_model(model), str::to_string)) } else { Value::Null },
        "model": model,
        "editorIntents": fields["editorIntents"],
        "proposal": fields["proposal"],
        "selectedReviewTarget": fields["selectedReviewTarget"],
        "confirmedRevision": confirmed,
        "expectedBase": expected_base,
    })
}

/// `JSON.parse` then `JSON.stringify` of a stored text, read by serde_json:
/// what the legacy session's request carried for it.
fn as_legacy_sent(text: &str) -> Value {
    let mut out = Vec::new();
    result_js_text::write(text, NegativeZero::AsZero, &mut out).unwrap();
    serde_json::from_slice(&out).unwrap()
}

/// The legacy session's re-save of `args` through the unchanged submitted
/// path on the store at `path` (module docs).
fn legacy_resave(path: &Path, stored_result: &str, stored_record: &str, opened: &Value, args: &Value) -> Result<crate::LocalProjectEnvelope, String> {
    let result = as_legacy_sent(stored_result);
    let record = as_legacy_sent(stored_record);
    let model_hash = as_legacy_sent(&serde_json::to_string(&opened["model_hash"]).unwrap());
    let model = args["model"].clone();
    let project_id = crate::project_id_from_model(&model);
    let computed = crate::computed_project_envelope_hash(&project_id, &model, &args["editorIntents"], &args["proposal"], &args["selectedReviewTarget"], &result, &record, &model_hash);
    // Derive the historical payload independently from the legacy session's
    // JavaScript readings, never from the native reopen's findings.
    let prior = as_legacy_sent(&serde_json::to_string(opened).unwrap());
    let prior_payload = crate::computed_project_envelope_hash(
        &project_id, &prior["model"],
        &if prior["editor_intents"].is_null() { json!([]) } else { prior["editor_intents"].clone() },
        &prior["proposal"], &prior["selected_review_target"], &result, &record, &model_hash,
    );
    let envelope = if computed["value"] == prior_payload["value"] {
        as_legacy_sent(&serde_json::to_string(&opened["project_envelope_hash"]).unwrap())
    } else {
        computed
    };
    let confirmed = args["confirmedRevision"].as_str().map(str::to_string);
    if args["mode"] == "create" {
        crate::create_project_in_store(path.to_path_buf(), model, Some(args["editorIntents"].clone()), Some(args["proposal"].clone()), Some(args["selectedReviewTarget"].clone()), Some(result), Some(record), Some(model_hash), Some(envelope), confirmed)
    } else {
        crate::save_project_in_store(
            path.to_path_buf(),
            crate::SaveLocalProjectRequest {
                project_id: args["projectId"].as_str().unwrap().to_string(),
                project_name: args["projectName"].as_str().unwrap().to_string(),
                model,
                editor_intents: args["editorIntents"].clone(),
                proposal: args["proposal"].clone(),
                selected_review_target: args["selectedReviewTarget"].clone(),
                mechanics_result: result,
                analysis_run: record,
                model_hash,
                project_envelope_hash: envelope,
                confirmed_revision: confirmed,
                expected_base: args["expectedBase"].as_str().map(str::to_string),
                held_run: None,
            },
        )
    }
}

fn column(path: &Path, sql: &str) -> String {
    Connection::open(path).unwrap().query_row(sql, [], |row| row.get(0)).unwrap()
}

fn stored_texts(path: &Path, project_id: &str) -> (String, String) {
    let connection = Connection::open(path).unwrap();
    connection
        .query_row("SELECT mechanics_result_json, analysis_run_json FROM local_projects WHERE project_id = ?1", [project_id], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
}

fn file_digest(path: &Path) -> String {
    hex(&sha256_in_place(&std::fs::read(path).unwrap()))
}

fn revision(path: &Path, project_id: &str) -> String {
    let (connection, _) = crate::open_project_store(path).unwrap();
    let entry = crate::stored_project_entry(&connection, project_id).unwrap().unwrap();
    crate::stored_revision(&connection, &entry).unwrap()
}

/// Re-saves `args` natively on `path` and through the legacy oracle on a copy
/// of it made first; the two stores' project rows must be equal
/// (but the save times), the reply must report what was stored, and its
/// findings must be what the native reopen of the stored project gives.
pub(crate) fn resave_matches_legacy(registry: &SolveJobRegistry, path: &Path, opened: &Value, args: &Value, id: &str) -> Value {
    let project_id = crate::project_id_from_model(&args["model"]);
    // The legacy session's copy was of the texts the handle holds.
    let handle = args["jobId"].as_str().unwrap();
    let (stored_result, stored_record) = (registry.held_result(handle).unwrap().text().to_string(), registry.restored_record(handle).unwrap().text().to_string());
    let legacy_path = path.with_extension(format!("legacy-{}.sqlite", args["mode"].as_str().unwrap()));
    std::fs::copy(path, &legacy_path).unwrap();
    let legacy = legacy_resave(&legacy_path, &stored_result, &stored_record, opened, args);
    let native = native_resave(registry, path, args, &unlimited());
    let (legacy, reply) = match (legacy, native) {
        (Ok(legacy), Ok(reply)) => (legacy, reply),
        (Err(legacy), Err(native)) => {
            assert_eq!(native, legacy, "{id}: the same refusal");
            std::fs::remove_file(&legacy_path).unwrap();
            return Value::Null;
        }
        (legacy, native) => panic!("{id}: legacy {:?}, native {:?}", legacy.map(|_| "saved"), native),
    };
    same_rows(&legacy_path, path, "local_projects", &SKIP_TIMES, id);
    no_fts_sidecar(&legacy_path, id);
    no_fts_sidecar(path, id);
    let legacy_json = serde_json::to_value(&legacy).unwrap();
    assert_eq!(reply["project_envelope_hash"], legacy_json["project_envelope_hash"], "{id}: the envelope hash stored");
    assert_eq!(reply["model_hash"], legacy_json["model_hash"], "{id}: the historical model hash evidence");
    assert_eq!(reply["stored_run_name"], legacy_json["stored_run_name"], "{id}: the stored run's name (DEL-02-05 REQ-028)");
    let mut summary = reply["summary"].clone();
    let mut expected = legacy_json["summary"].clone();
    for value in [&mut summary, &mut expected] {
        value.as_object_mut().unwrap().remove("database_path");
    }
    assert_eq!(summary, expected, "{id}: the summary");
    let (written_result, written_record) = stored_texts(path, &project_id);
    assert_eq!(reply["result"], json!({"outcome": "saved", "run_id": legacy.summary.persisted_analysis_run_ref, "result_bytes": written_result.len(), "record_bytes": written_record.len()}), "{id}");
    // Nothing row-scale comes back.
    for absent in ["model", "mechanics_result", "analysis_run", "editor_intents"] {
        assert!(reply.get(absent).is_none(), "{id}: the reply carries no {absent}");
    }
    assert!(serde_json::to_string(&reply).unwrap().len() < 64 * 1024, "{id}: the reply is small");
    let restored = &reply["restored"];
    assert_eq!(restored["handle"], opened["stored_run"]["handle"], "{id}: the handle stays held");
    assert_eq!(restored["source"], opened["stored_run"]["source"], "{id}: its stored source is unchanged");
    assert_eq!(restored["origin"], "restored_saved_run");
    assert_eq!(restored["envelope_basis_kept"], json!(reply["project_envelope_hash"] == opened["project_envelope_hash"] && restored["envelope_payload_hash"] == opened["stored_run"]["findings"]["envelope_payload_hash"]), "{id}");
    // The findings are those of the project as stored, as its native reopen reads it.
    let reopened = native_open(registry, path, Some(&project_id)).unwrap();
    assert_eq!(restored["findings"], reopened["stored_run"]["findings"], "{id}: the reply's findings are the stored project's");
    assert_eq!(restored["envelope_payload_hash"], reopened["stored_run"]["findings"]["envelope_payload_hash"], "{id}");
    assert!(registry.dispose_result(reopened["stored_run"]["handle"].as_str().unwrap()).unwrap().released);
    std::fs::remove_file(&legacy_path).unwrap();
    reply
}

/// The handle still holds exactly the texts it was reopened with.
fn still_held(registry: &SolveJobRegistry, handle: &str, result: &str, record: &str) {
    assert_eq!(registry.held_result(handle).unwrap().text(), result, "the held result is never rewritten");
    assert_eq!(registry.restored_record(handle).unwrap().text(), record, "the held record is never rewritten");
}

/// Every persistence case: the native Save, a reset, the native reopen, then
/// the re-save from the restored handle (unchanged, edited, Create over it,
/// and again from the reply's basis) stores the legacy session's rows.
#[test]
fn a_reopened_saved_run_is_resaved_as_the_legacy_session_stored_it() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("resave");
    for case in &persistence_cases() {
        let name = case.id.replace(|c: char| !c.is_ascii_alphanumeric(), "-");
        let path = dir.join(format!("{name}.sqlite"));
        let job = held(&registry, &gate, &case.text, &case.intake, &case.mode, ResultCustody::Native);
        native_save(&registry, &path, &case.save_args(&job, "create", Value::Null, Value::Null), &unlimited()).unwrap_or_else(|e| panic!("{}: {e}", case.id));
        registry.dispose_all_results();
        assert_eq!(registry.pool().reserved_total(), 0);
        let project_id = case.project_id().to_string();
        let opened = native_open(&registry, &path, Some(&project_id)).unwrap();
        let handle = opened["stored_run"]["handle"].as_str().unwrap().to_string();
        let (original_result, original_record) = stored_texts(&path, &project_id);
        let held_bytes = registry.pool().reserved_total();
        // Unchanged: the stored envelope evidence is kept, the rows are the legacy session's.
        let fields = opened_fields(&opened);
        let base = opened["project_envelope_hash"]["value"].clone();
        let reply = resave_matches_legacy(&registry, &path, &opened, &resave_args(&opened, &fields, "save", base, Value::Null), &format!("{} unchanged", case.id));
        assert_eq!(reply["restored"]["envelope_basis_kept"], true, "{}", case.id);
        still_held(&registry, &handle, &original_result, &original_record);
        assert_eq!(registry.pool().reserved_total(), held_bytes, "{}: only the handle's leases remain", case.id);
        // Edited (the proposal and the model's name): a computed envelope hash, the historical model hash kept.
        let mut edited = fields.clone();
        edited["proposal"] = json!({"proposal_id": "proposal:invented-edit", "summary": "Invented edit.", "operations": []});
        edited["model"]["project"]["name"] = json!("Invented renamed project – é");
        let after_unchanged = reply["project_envelope_hash"]["value"].clone();
        // The session now holds the reply's basis (the reopen's is still established).
        let mut session_view = opened.clone();
        session_view["project_envelope_hash"] = reply["project_envelope_hash"].clone();
        session_view["stored_run"]["findings"] = reply["restored"]["findings"].clone();
        let reply = resave_matches_legacy(&registry, &path, &session_view, &resave_args(&session_view, &edited, "save", after_unchanged, Value::Null), &format!("{} edited", case.id));
        assert_eq!(reply["restored"]["envelope_basis_kept"], false, "{}", case.id);
        assert!(reply["restored"]["findings"]["findings"].as_array().unwrap().contains(&json!("HISTORICAL_MODEL_HASH_MISMATCH")), "{}: the historical model hash no longer matches the edited model", case.id);
        // Create over it, with the user's confirmed Replace.
        session_view["project_envelope_hash"] = reply["project_envelope_hash"].clone();
        session_view["stored_run"]["findings"] = reply["restored"]["findings"].clone();
        let confirmed = json!(revision(&path, &project_id));
        resave_matches_legacy(&registry, &path, &session_view, &resave_args(&session_view, &edited, "create", Value::Null, confirmed), &format!("{} create", case.id));
        // Again from the reply's basis: the same bytes (the stored writer is idempotent).
        let before = dump(&path, "local_projects", &SKIP_TIMES);
        let base = column(&path, "SELECT json_extract(project_envelope_hash_json, '$.value') FROM local_projects");
        native_resave(&registry, &path, &resave_args(&session_view, &edited, "save", json!(base), Value::Null), &unlimited()).unwrap();
        assert_eq!(dump(&path, "local_projects", &SKIP_TIMES), before, "{}: a second re-save stores the same rows", case.id);
        still_held(&registry, &handle, &original_result, &original_record);
        assert!(registry.dispose_result(&handle).unwrap().released);
        assert_eq!(registry.pool().reserved_total(), 0, "{}: every lease ended", case.id);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A stored run in other forms than the store's own: a result and record in
/// JavaScript's member order with negative zeros kept (as Record Run writes a
/// result), and in a raw form with integral floats, `-0.0`, unsorted keys,
/// escapes, non-ASCII and integers beyond binary64. The re-save stores them
/// as the legacy session did (normalized), never as copied text; the
/// persistence forms' edge texts read the same through the stored writer.
#[test]
fn stored_texts_in_other_forms_are_resaved_as_the_legacy_session_normalized_them() {
    // The TypeScript's own `JSON.stringify` texts of the edge texts, read by serde_json.
    let forms = crate::result_js_text::tests::forms();
    for edge in forms["edges"].as_array().unwrap() {
        let (Ok(value), Ok(sent)) = (serde_json::from_str::<Value>(edge["text"].as_str().unwrap()), serde_json::from_str::<Value>(edge["stringify_text"].as_str().unwrap())) else {
            continue; // JavaScript reads it (an infinity); serde_json does not, so no restored handle holds it.
        };
        assert_eq!(stored_text(&value), serde_json::to_string(&sent).unwrap(), "edge {}", edge["text"]);
    }
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("resave-forms");
    let probe = r#""edge_probe":{"z":[-0,-0.0,1.0,1e21,1e-7,2.5E-3,9007199254740993,123456789012345678901234567890,"é😀 ","é😀"],"b":1,"a":2,"10":3,"2":4},"#;
    for case in persistence_cases().iter().take(3) {
        for form in ["raw", "javascript"] {
            let name = format!("{}-{form}", case.id.replace(|c: char| !c.is_ascii_alphanumeric(), "-"));
            let path = dir.join(format!("{name}.sqlite"));
            let job = held(&registry, &gate, &case.text, &case.intake, &case.mode, ResultCustody::Native);
            native_save(&registry, &path, &case.save_args(&job, "create", Value::Null, Value::Null), &unlimited()).unwrap();
            registry.dispose_all_results();
            let project_id = case.project_id().to_string();
            let (result, record) = stored_texts(&path, &project_id);
            let inject = |text: &str| format!("{{{probe}{}", &text[1..]);
            let reform = |text: String| match form {
                "raw" => text,
                _ => {
                    let mut out = Vec::new();
                    result_js_text::write(&text, NegativeZero::Keep, &mut out).unwrap();
                    String::from_utf8(out).unwrap()
                }
            };
            let (result, record) = (reform(inject(&result)), reform(inject(&record)));
            assert!(result.contains("-0"), "{name}: a negative zero is stored");
            Connection::open(&path).unwrap().execute("UPDATE local_projects SET mechanics_result_json = ?1, analysis_run_json = ?2", [&result, &record]).unwrap();
            let opened = native_open(&registry, &path, Some(&project_id)).unwrap();
            assert_eq!(opened["stored_run"]["state"], "restored", "{name}");
            let handle = opened["stored_run"]["handle"].as_str().unwrap().to_string();
            let base = opened["project_envelope_hash"]["value"].clone();
            let reply = resave_matches_legacy(&registry, &path, &opened, &resave_args(&opened, &opened_fields(&opened), "save", base, Value::Null), &name);
            assert_eq!(reply["restored"]["envelope_basis_kept"], true, "{name}: unchanged raw numbers preserve evidence");
            assert_eq!(reply["project_envelope_hash"], opened["project_envelope_hash"], "{name}");
            assert!(reply["restored"]["findings"]["findings"].as_array().unwrap().contains(&json!("HISTORICAL_ENVELOPE_HASH_MISMATCH")), "{name}: stale evidence remains advisory");
            let (written, _) = stored_texts(&path, &project_id);
            assert_ne!(written, result, "{name}: the stored text is the normalized form, not the copied text");
            // Negative zeros `0`, integral floats integers, JavaScript's binary64 values and number
            // texts, serde_json's member order.
            assert!(written.contains(r#""edge_probe":{"10":3,"2":4,"a":2,"b":1,"z":[0,0,1,1e+21,1e-7,0.0025,9007199254740992,1.2345678901234568e+29,"#), "{name}: {}", &written[..written.len().min(300)]);
            still_held(&registry, &handle, &result, &record);
            assert!(registry.dispose_result(&handle).unwrap().released);
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// Every saved case of the TypeScript reopen oracle (records of every route,
/// 0.7/0.8-era and unknown load bases, broken checksums and references,
/// retired and unsupported record versions) stored, reopened and re-saved
/// unchanged: the legacy session's rows, and the TypeScript's findings still.
#[test]
fn historical_cases_are_resaved_with_their_findings_unchanged() {
    let host = ScriptedHost::normal();
    let (registry, _gate) = gated(&host);
    let dir = scratch("resave-historical");
    let builder = builder_cases();
    let mut resaved = 0;
    for case in reopen_cases().iter().filter(|case| case["kind"] == "saved") {
        let id = case["id"].as_str().unwrap();
        if case["expected"].get("absent").is_some() {
            continue;
        }
        let (result, record) = saved_run(case, &builder);
        let project = crate::stored_custody::tests::saved_project(case);
        let path = dir.join(format!("{}.sqlite", id.replace(|c: char| !c.is_ascii_alphanumeric(), "-")));
        let project_id = crate::project_id_from_model(&project["model"]);
        {
            let (mut connection, _) = crate::open_project_store(&path).unwrap();
            crate::upsert_project(
                &mut connection,
                &project_id,
                &crate::project_name_from_model(&project["model"]),
                &project["model"],
                &project["editor_intents"],
                &project["proposal"],
                &project["selected_review_target"],
                &result,
                &record,
                &project["model_hash"],
                &project["project_envelope_hash"],
            )
            .unwrap();
        }
        let opened = match native_open(&registry, &path, Some(&project_id)) {
            Ok(opened) => opened,
            Err(native) => {
                let legacy = crate::open_project_in_store(path.clone(), Some(&project_id)).err();
                assert_eq!(Some(native), legacy, "{id}: refused as the legacy open refuses");
                continue;
            }
        };
        if opened["stored_run"]["state"] != "restored" {
            continue;
        }
        // The old webview read small project fields through JavaScript too.
        let opened = as_legacy_sent(&serde_json::to_string(&opened).unwrap());
        let expected = &case["expected"];
        assert_eq!(opened["stored_run"]["findings"]["findings"], expected["findings"], "{id}: the reopen's findings are the TypeScript's");
        let handle = opened["stored_run"]["handle"].as_str().unwrap().to_string();
        let base = match opened["project_envelope_hash"]["value"].as_str() {
            Some(value) if !value.is_empty() => json!(value),
            _ => Value::Null,
        };
        let confirmed = if base.is_null() { json!(revision(&path, &project_id)) } else { Value::Null };
        let reply = resave_matches_legacy(&registry, &path, &opened, &resave_args(&opened, &opened_fields(&opened), "save", base, confirmed), id);
        if !reply.is_null() {
            assert_eq!(reply["restored"]["findings"]["findings"], expected["findings"], "{id}: the TypeScript's findings after the re-save");
            resaved += 1;
        }
        assert!(registry.dispose_result(&handle).unwrap().released);
    }
    assert!(resaved >= 100, "{resaved} historical cases re-saved");
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// The first persistence case saved natively, the session reset, the project reopened.
fn reopened(registry: &SolveJobRegistry, gate: &crate::solve_worker::test_support::Gate, path: &Path) -> (Case, Value) {
    reopened_case(registry, gate, path, persistence_cases().into_iter().next().unwrap())
}

pub(crate) fn reopened_case(registry: &SolveJobRegistry, gate: &crate::solve_worker::test_support::Gate, path: &Path, case: Case) -> (Case, Value) {
    let job = held(registry, gate, &case.text, &case.intake, &case.mode, ResultCustody::Native);
    native_save(registry, path, &case.save_args(&job, "create", Value::Null, Value::Null), &unlimited()).unwrap();
    registry.dispose_all_results();
    let opened = native_open(registry, path, Some(case.project_id())).unwrap();
    assert_eq!(opened["stored_run"]["state"], "restored");
    (case, opened)
}

pub(crate) fn in_place(opened: &Value) -> Value {
    resave_args(opened, &opened_fields(opened), "save", opened["project_envelope_hash"]["value"].clone(), Value::Null)
}

/// Each binding refusal is `NATIVE-PERSISTENCE-CUSTODY` with nothing written:
/// an unknown, a solve's, a recorded run's or a disposed handle; another
/// stored source (kind, project, either digest); an envelope basis the host
/// did not establish. The destination's guard is the save's own.
#[test]
fn a_handle_that_does_not_bind_is_refused_with_nothing_written() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("resave-binding");
    let path = dir.join("store.sqlite");
    let (case, opened) = reopened(&registry, &gate, &path);
    let args = in_place(&opened);
    let before = file_digest(&path);
    let refused = |args: &Value, why: &str| {
        let text = native_resave(&registry, &path, args, &unlimited()).unwrap_err();
        assert!(text.starts_with(CUSTODY) && text.contains("nothing was written"), "{why}: {text}");
        assert_eq!(file_digest(&path), before, "{why}: nothing was written");
        text
    };
    let mut other = args.clone();
    other["jobId"] = json!("restored-stored-result-999");
    assert!(refused(&other, "unknown").contains("not held"));
    // A solve's handle, whatever the request names.
    let job = held(&registry, &gate, &case.text, &case.intake, &case.mode, ResultCustody::Native);
    other["jobId"] = json!(job);
    assert!(refused(&other, "solve").contains("is a solve"));
    registry.dispose_result(&job).unwrap();
    for (member, value) in [("kind", json!("recorded_run")), ("project_id", json!("project:other")), ("result_sha256", json!("0".repeat(64))), ("record_sha256", json!("f".repeat(64)))] {
        let mut altered = args.clone();
        altered["expectedSource"][member] = value;
        assert!(refused(&altered, member).contains("is not the one"), "{member}");
    }
    let mut altered = args.clone();
    altered["envelopeBasis"]["evidence"]["hash_status"] = json!("invented");
    assert!(refused(&altered, "evidence").contains("envelope basis"));
    let mut altered = args.clone();
    altered["envelopeBasis"]["payload_sha256"] = json!(format!("sha256:{}", "1".repeat(64)));
    assert!(refused(&altered, "payload").contains("envelope basis"));
    // No model hash or envelope hash the request names is used.
    let mut named = args.clone();
    named["modelHash"] = json!({"value": "sha256:invented"});
    named["projectEnvelopeHash"] = json!({"value": "sha256:invented"});
    let landed = native_resave(&registry, &path, &named, &unlimited()).unwrap();
    assert_eq!(landed["model_hash"], opened["model_hash"]);
    assert_eq!(landed["project_envelope_hash"], opened["project_envelope_hash"]);
    // The destination's guard: a moved base, no base, a stale confirmation.
    let before = file_digest(&path);
    let mut moved = args.clone();
    moved["expectedBase"] = json!("sha256:invented-old-base");
    assert!(native_resave(&registry, &path, &moved, &unlimited()).unwrap_err().starts_with("PROJECT-BASE-MOVED"));
    moved["expectedBase"] = Value::Null;
    assert!(native_resave(&registry, &path, &moved, &unlimited()).unwrap_err().starts_with("PROJECT-ID-EXISTS"));
    moved["confirmedRevision"] = json!("invented-revision");
    assert!(native_resave(&registry, &path, &moved, &unlimited()).unwrap_err().starts_with("PROJECT-BASE-MOVED"));
    assert_eq!(file_digest(&path), before);
    // A recorded run's handle: no session path saves a recorded run into a project.
    let base = opened["project_envelope_hash"]["value"].clone();
    let mut request = crate::native_persistence::tests::native_request(None);
    request["expected_base"] = base;
    let job = held(&registry, &gate, &case.text, &case.intake, &case.mode, ResultCustody::Native);
    let recorded = crate::native_persistence::tests::native_record(&registry, &path, &case.record_args(&job, request), None).unwrap();
    registry.dispose_result(&job).unwrap();
    let read = native_read(&registry, &path, case.project_id(), recorded["run"]["recording_id"].as_str().unwrap()).unwrap();
    let mut from_record = args.clone();
    from_record["jobId"] = read["restored"]["handle"].clone();
    from_record["expectedSource"] = read["restored"]["source"].clone();
    let before = file_digest(&path);
    assert!(refused_at(&registry, &path, &from_record).contains("restored recorded run"));
    assert_eq!(file_digest(&path), before);
    // Disposed: refused.
    let handle = opened["stored_run"]["handle"].as_str().unwrap();
    registry.dispose_result(handle).unwrap();
    assert!(refused_at(&registry, &path, &args).contains("no longer held"));
    // The fresh routes still refuse a restored handle (`stored_custody_tests::check_restored`); this
    // route grants it no solve custody.
    let reopened_again = native_open(&registry, &path, Some(case.project_id())).unwrap();
    let again = reopened_again["stored_run"]["handle"].as_str().unwrap();
    assert!(registry.custody_binding(again).is_none());
    let refused_fresh = native_save(&registry, &path, &case.save_args(again, "save", Value::Null, Value::Null), &unlimited()).unwrap_err();
    assert!(refused_fresh.starts_with(CUSTODY) && refused_fresh.contains("restored"), "{refused_fresh}");
    registry.dispose_all_results();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

fn refused_at(registry: &SolveJobRegistry, path: &Path, args: &Value) -> String {
    let text = native_resave(registry, path, args, &unlimited()).unwrap_err();
    assert!(text.starts_with(CUSTODY), "{text}");
    text
}

/// SQLite's exact boundary on the actual store: at the row's size the run is
/// saved; one byte lower (the result and the record each fit, their row does
/// not) the model-only save, its envelope hash over what was stored and no
/// findings, the handle still held; below the model-only row nothing is saved
/// and the transaction rolls back. The model-only save goes through the
/// stored-run rule (DEL-02-05 REQ-028): over the stored run of the same model it
/// is refused, confirmed or not and at any size; of an edited model it needs the
/// run's name, and without it is refused as not held, whatever the stored run's
/// size.
#[test]
fn the_resave_keeps_the_saves_limits_and_guards() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("resave-limits");
    let path = dir.join("store.sqlite");
    let (case, opened) = reopened(&registry, &gate, &path);
    let handle = opened["stored_run"]["handle"].as_str().unwrap().to_string();
    let project_id = case.project_id().to_string();
    let reference = dir.join("reference.sqlite");
    std::fs::copy(&path, &reference).unwrap();
    native_resave(&registry, &reference, &in_place(&opened), &unlimited()).unwrap();
    let row_with = stored_row_record(&reference, "local_projects");
    let at = |limit: u64, args: &Value| {
        let target = dir.join(format!("at-{limit}.sqlite"));
        std::fs::copy(&path, &target).unwrap();
        let outcome = native_resave(&registry, &target, args, &SaveLimits { sqlite_length: Some(limit as i32) });
        (target, outcome)
    };
    let (target, saved) = at(row_with, &in_place(&opened));
    assert_eq!(saved.unwrap()["result"]["outcome"], "saved", "SQLite writes the row at its computed size");
    same_rows(&reference, &target, "local_projects", &SKIP_TIMES, "at the row's size");
    // The unchanged model one byte under: its own stored run is kept (the rule), nothing written.
    let (target, refused) = at(row_with - 1, &in_place(&opened));
    assert!(refused.unwrap_err().starts_with("STORED-RUN-NOT-REPLACED: Not saved."));
    assert_eq!(file_digest(&target), file_digest(&path), "the stored run of the same model is kept");
    // An edited model that names the run its session held: the model-only save.
    let mut fields = opened_fields(&opened);
    fields["model"]["project"]["name"] = json!("Invented, edited");
    let source = &opened["stored_run"]["source"];
    let held = json!({"result_sha256": source["result_sha256"], "record_sha256": source["record_sha256"]});
    let edited = |expected_base: Value, confirmed: Value, named: bool| {
        let mut args = resave_args(&opened, &fields, "save", expected_base, confirmed);
        if named {
            args["heldRun"] = held.clone();
        }
        args
    };
    let edited_reference = dir.join("edited-reference.sqlite");
    std::fs::copy(&path, &edited_reference).unwrap();
    native_resave(&registry, &edited_reference, &edited(opened["project_envelope_hash"]["value"].clone(), Value::Null, true), &unlimited()).unwrap();
    let row_with = stored_row_record(&edited_reference, "local_projects");
    let in_place_edited = edited(opened["project_envelope_hash"]["value"].clone(), Value::Null, true);
    let (target, fallback) = at(row_with - 1, &in_place_edited);
    let fallback = fallback.unwrap();
    let result = &fallback["result"];
    assert_eq!(result["outcome"], "not_saved", "{fallback}");
    assert_eq!(result["code"], crate::native_persistence::PROJECT_SAVE_RESULT_TOO_LARGE);
    assert_eq!(result["refused"]["what"], "project row");
    assert!(result["result_bytes"].as_u64().unwrap() < row_with - 1 && result["record_bytes"].as_u64().unwrap() < row_with - 1, "each fits alone");
    assert!(fallback["restored"]["findings"].is_null() && fallback["restored"]["handle"] == json!(handle), "{fallback}");
    let model_hash = &opened["model_hash"];
    let expected = crate::computed_project_envelope_hash(&project_id, &fields["model"], &fields["editorIntents"], &fields["proposal"], &fields["selectedReviewTarget"], &Value::Null, &Value::Null, model_hash);
    assert_eq!(fallback["project_envelope_hash"], expected, "the envelope hash of what was stored");
    assert_eq!(column(&target, "SELECT mechanics_result_json FROM local_projects"), "null");
    assert_eq!(column(&target, "SELECT analysis_run_json FROM local_projects"), "null");
    let row_without = stored_row_record(&target, "local_projects");
    let (target, refused) = at(row_without - 1, &in_place_edited);
    let text = refused.unwrap_err();
    assert!(text.starts_with(crate::native_persistence::PROJECT_SAVE_TOO_LARGE) && text.contains("even without the result"), "{text}");
    assert_eq!(file_digest(&target), file_digest(&path), "nothing was saved");
    // An edited model that names no run is refused as not held, confirmed or not (the stored run's size never
    // enters the rule); named, the confirmed Replace saves without the run.
    let revision = json!(revision(&path, &project_id));
    let not_held = format!("STORED-RUN-NOT-HELD: Not saved. Project `{project_id}` holds a stored run that is not the run this session holds, and this save carries no result to put in its place. The stored run is kept unchanged. Model edits can be kept with File > Save Model Document…; a new solve replaces the stored run when the project is saved; to store this model under a new project id, choose File > Save as New Local Project and, in the prompt it opens, \"Save as a new project\".");
    for args in [edited(opened["project_envelope_hash"]["value"].clone(), Value::Null, false), edited(Value::Null, revision.clone(), false)] {
        let (target, refused) = at(row_with - 1, &args);
        assert_eq!(refused.unwrap_err(), not_held);
        assert_eq!(file_digest(&target), file_digest(&path), "the stored run is kept");
    }
    let (_, replaced) = at(row_with - 1, &edited(Value::Null, revision, true));
    assert_eq!(replaced.unwrap()["result"]["outcome"], "not_saved", "the named, confirmed Replace saves without the run");
    // The handle is untouched by all of it; a model-only save establishes no basis.
    // An unchanged re-save keeps the reopen's basis (nothing new); a model-only save establishes none; the
    // edited model's reference re-save (which stored the run) established the one other.
    assert_eq!(registry.restored_basis(&handle).unwrap().envelopes.len(), 2);
    assert!(registry.dispose_result(&handle).unwrap().released);
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// The old 64 MiB display limit lowered: the C2 copy the legacy re-save took
/// is refused, the native restore and re-save complete with the exact bytes.
#[test]
fn a_run_above_the_lowered_display_limit_is_resaved_without_a_webview_copy() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("resave-display");
    let path = dir.join("store.sqlite");
    let (case, opened) = reopened(&registry, &gate, &path);
    let handle = opened["stored_run"]["handle"].as_str().unwrap().to_string();
    let lowered = 16;
    assert!(opened["stored_run"]["result_bytes"].as_u64().unwrap() > lowered && opened["stored_run"]["record_bytes"].as_u64().unwrap() > lowered);
    let copy = registry.copy_result_within(&handle, lowered).unwrap_err();
    assert!(format!("{copy:?}").contains(crate::solve_jobs::RESULT_DETAIL_WEBVIEW_LIMIT_CODE), "the legacy re-save's copy is refused: {copy:?}");
    assert!(registry.copy_restored_record_within(&handle, lowered).is_err());
    let (result, record) = stored_texts(&path, case.project_id());
    let reply = resave_matches_legacy(&registry, &path, &opened, &in_place(&opened), "lowered display limit");
    assert_eq!(reply["result"]["outcome"], "saved");
    // The stored form of a store-written run is itself: the exact bytes.
    assert_eq!(stored_texts(&path, case.project_id()), (result, record));
    // The size of a stored run never holds back a save that carries the run.
    let again = native_resave(&registry, &path, &resave_args(&opened, &opened_fields(&opened), "save", reply["project_envelope_hash"]["value"].clone(), Value::Null), &SaveLimits { sqlite_length: None });
    assert_eq!(again.unwrap()["result"]["outcome"], "saved");
    registry.dispose_all_results();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// The pool refuses a held text's parse (admitted before it): the pool's
/// typed refusal, nothing written, the handle still held; every lease ends.
#[test]
fn a_pool_refusal_of_the_parse_writes_nothing_and_keeps_the_handle() {
    use crate::memory_pool::PressureLevel;
    const GIB: u64 = 1 << 30;
    let host = ScriptedHost::with(Some(256 * GIB), Some(1024 * GIB), PressureLevel::Normal);
    let (registry, gate) = gated(&host);
    registry.configure_pool(192 * GIB, 64 * GIB, false).unwrap();
    let dir = scratch("resave-pool");
    let path = dir.join("store.sqlite");
    let largest = persistence_cases().into_iter().max_by_key(|case| case.text.len()).unwrap();
    let (case, opened) = reopened_case(&registry, &gate, &path, largest);
    let handle = opened["stored_run"]["handle"].as_str().unwrap().to_string();
    let (result, _) = stored_texts(&path, case.project_id());
    let parse = crate::ingress::prescan(result.as_bytes()).unwrap().materialization_bytes;
    let args = in_place(&opened);
    let arguments = crate::ingress::allocation_envelope(serde_json::to_vec(&args).unwrap().len() as u64).unwrap();
    let budget = (parse - 1).max(arguments * 4);
    assert!(budget < parse, "a budget the arguments fit and the parse does not");
    registry.configure_pool(192 * GIB, budget, false).unwrap();
    let held_bytes = registry.pool().reserved_total();
    let before = file_digest(&path);
    let refused = native_resave(&registry, &path, &args, &unlimited()).unwrap_err();
    assert!(refused.starts_with(crate::stored_read::STORE_READ_MEMORY_UNAVAILABLE) && refused.contains("parsing the stored result"), "the pool's named refusal: {refused}");
    assert_eq!(file_digest(&path), before, "nothing was written");
    assert_eq!(registry.pool().reserved_total(), held_bytes, "only the handle's leases remain");
    assert!(registry.held_result(&handle).is_ok(), "the handle is still held");
    registry.configure_pool(192 * GIB, 64 * GIB, false).unwrap();
    registry.dispose_all_results();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// A disposal or a session reset while a bound re-save is pending: the save
/// completes from its share of the held texts (as an in-flight legacy save
/// completed), and the texts and their leases are released once, when the
/// share drops. Two concurrent re-saves from one base: one lands, the other
/// is the replacement guard's refusal.
#[test]
fn disposal_reset_and_concurrency_during_a_pending_resave() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("resave-lifecycle");
    for ending in ["dispose", "reset"] {
        let path = dir.join(format!("{ending}.sqlite"));
        let (_, opened) = reopened(&registry, &gate, &path);
        let handle = opened["stored_run"]["handle"].as_str().unwrap().to_string();
        let held = command_gate::hold(&registry, "stored_save:bound", false);
        let worker = {
            let (registry, path, args) = (registry.clone(), path.clone(), in_place(&opened));
            std::thread::spawn(move || native_resave(&registry, &path, &args, &unlimited()))
        };
        assert!(held.0.wait_entered(1, std::time::Duration::from_secs(30)));
        let reserved = registry.pool().reserved_total();
        if ending == "dispose" {
            assert!(registry.dispose_result(&handle).unwrap().released);
        } else {
            registry.dispose_all_results();
        }
        assert_eq!(registry.pool().reserved_total(), reserved, "{ending}: the pending save still shares the texts");
        held.0.open();
        let reply = worker.join().unwrap().unwrap();
        assert_eq!(reply["result"]["outcome"], "saved", "{ending}");
        drop(held);
        assert_eq!(registry.pool().reserved_total(), 0, "{ending}: released once, when the share dropped");
        assert!(registry.held_result(&handle).is_err(), "{ending}: no disposed handle resurrects");
    }
    // Concurrent: one write lock; the second sees the first's row.
    let path = dir.join("concurrent.sqlite");
    let (_, opened) = reopened(&registry, &gate, &path);
    let args = in_place(&opened);
    let workers: Vec<_> = (0..2)
        .map(|_| {
            let (registry, path, args) = (registry.clone(), path.clone(), args.clone());
            std::thread::spawn(move || native_resave(&registry, &path, &args, &unlimited()))
        })
        .collect();
    let outcomes: Vec<_> = workers.into_iter().map(|worker| worker.join().unwrap()).collect();
    // Unchanged fields store the same base again, so both may land; a moved base would refuse.
    assert!(outcomes.iter().all(|outcome| outcome.as_ref().map_or_else(|text| text.starts_with("PROJECT-BASE-MOVED"), |reply| reply["result"]["outcome"] == "saved")), "{outcomes:?}");
    let mut edited = opened_fields(&opened);
    edited["proposal"] = json!({"proposal_id": "proposal:invented-race", "summary": "Invented.", "operations": []});
    let edited_args = resave_args(&opened, &edited, "save", opened["project_envelope_hash"]["value"].clone(), Value::Null);
    let base = column(&path, "SELECT json_extract(project_envelope_hash_json, '$.value') FROM local_projects");
    let mut from_base = edited_args.clone();
    from_base["expectedBase"] = json!(base);
    let workers: Vec<_> = (0..2)
        .map(|index| {
            let (registry, path) = (registry.clone(), path.clone());
            let mut args = from_base.clone();
            args["proposal"]["summary"] = json!(format!("Invented {index}."));
            std::thread::spawn(move || native_resave(&registry, &path, &args, &unlimited()))
        })
        .collect();
    let outcomes: Vec<_> = workers.into_iter().map(|worker| worker.join().unwrap()).collect();
    assert_eq!(outcomes.iter().filter(|outcome| outcome.is_ok()).count(), 1, "{outcomes:?}");
    assert!(outcomes.iter().any(|outcome| outcome.as_ref().is_err_and(|text| text.starts_with("PROJECT-BASE-MOVED"))), "{outcomes:?}");
    registry.dispose_all_results();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// The actual command's futures, more than the runtime's workers, held at
/// the blocking part while another async task completes.
#[test]
fn the_resave_runs_off_the_async_executor() {
    use crate::native_verdict::tests::runtime_workers;
    use std::time::Duration;
    let host = ScriptedHost::normal();
    let (registry, _) = gated(&host);
    let commands = runtime_workers() * 2 + 2;
    let held = command_gate::hold(&registry, COMMAND, false);
    let tasks: Vec<_> = (0..commands)
        .map(|_| {
            let registry = registry.clone();
            tauri::async_runtime::spawn(async move {
                let args = json!({"jobId": "restored-stored-result-1", "mode": "save"});
                let store = || Err("TEST-RESAVE-STORE-UNAVAILABLE".to_string());
                save_project(&registry, store, &body(&args), &headers(Some(INGRESS_ARGS_JSON_V1))).await
            })
        })
        .collect();
    let all_entered = held.0.wait_entered(commands, Duration::from_secs(30));
    let (sender, receiver) = std::sync::mpsc::channel();
    tauri::async_runtime::spawn(async move {
        let _ = sender.send(());
    });
    let probe = receiver.recv_timeout(Duration::from_secs(5));
    held.0.open();
    for task in tasks {
        assert!(tauri::async_runtime::block_on(task).unwrap().is_err());
    }
    assert!(all_entered, "admission occupied the async executor");
    assert!(probe.is_ok(), "no other async task could run");
    drop(held);
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// Issue 519, the re-save of a reopened saved run: with `keepStoredProposal`
/// the stored proposal's text is byte identical after a save in place, the
/// envelope hash is computed over it as read, and the product's own reopen
/// checks the stored claim and passes (no `HISTORICAL_ENVELOPE_HASH_MISMATCH`),
/// for an ordinary stored proposal and for the number forms JavaScript reads
/// otherwise (`-0` as 0, 9007199254740993 as 9007199254740992), both on an
/// unchanged re-save when the stored claim matches what was stored and on an
/// edited re-save that computes a fresh claim over the kept text; an unchanged
/// re-save of a stale stored claim preserves the historical basis instead of
/// rewriting it. The reopen gives the same proposal. No reply carries the stored
/// proposal. Without the member the re-save replaces it as before. Refused by
/// name, nothing written: the member with a proposal, a value other than true,
/// on a create. A re-save that fails after the row's update leaves the text as
/// stored.
#[test]
fn a_resave_in_place_keeps_the_stored_proposal_text_as_stored() {
    use crate::native_persistence::tests::{edited, fail_after_project_row_update, set_stored_proposal, stored_proposal_text, webview_reading, ODD_PROPOSAL_TEXT};
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("resave-keep-proposal");
    let case = persistence_cases().into_iter().next().unwrap();
    let parsed = webview_reading(ODD_PROPOSAL_TEXT);
    let read: Value = serde_json::from_str(ODD_PROPOSAL_TEXT).unwrap();
    let reopened_with = |name: &str, text: &str, valid_claim: bool| {
        let path = dir.join(name);
        let job = held(&registry, &gate, &case.text, &case.intake, &case.mode, ResultCustody::Native);
        let first = native_save(&registry, &path, &edited(&case.save_args(&job, "create", Value::Null, Value::Null), |args| { args.insert("proposal".into(), Value::Null); }), &unlimited()).unwrap();
        set_stored_proposal(&path, text);
        if valid_claim {
            native_save(&registry, &path, &edited(&case.save_args(&job, "save", first["project_envelope_hash"]["value"].clone(), Value::Null), |args| {
                args.insert("proposal".into(), Value::Null);
                args.insert("keepStoredProposal".into(), json!(true));
            }), &unlimited()).unwrap();
            assert_eq!(stored_proposal_text(&path), text, "{name}: kept while seeding valid stored claim");
        }
        registry.dispose_all_results();
        let opened = native_open(&registry, &path, Some(case.project_id())).unwrap();
        assert_eq!(opened["stored_run"]["state"], "restored");
        let expected_read: Value = serde_json::from_str(text).unwrap();
        assert_eq!(opened["proposal"], expected_read, "the open sends serde_json's reading");
        if valid_claim {
            assert!(!opened["stored_run"]["findings"]["findings"].as_array().unwrap().iter().any(|finding| finding == "HISTORICAL_ENVELOPE_HASH_MISMATCH"), "{name}: {}", opened["stored_run"]["findings"]);
        }
        (path, opened)
    };
    let keeping = |opened: &Value, keep: Option<Value>, proposal: Value| edited(&in_place(opened), |args| {
        args.insert("proposal".into(), proposal);
        if let Some(keep) = keep {
            args.insert("keepStoredProposal".into(), keep);
        }
    });

    // The product's own reopen of a kept save: its check of the stored envelope claim passes.
    let reopen_passes = |path: &Path, reply: &Value, what: &str| {
        let again = native_open(&registry, path, Some(case.project_id())).unwrap();
        let findings = &again["stored_run"]["findings"];
        assert_eq!(findings["envelope_payload_hash"], reply["restored"]["envelope_payload_hash"], "{what}: a reopen recomputes the same hash");
        assert_eq!(again["project_envelope_hash"]["value"], findings["envelope_payload_hash"], "{what}: the stored claim is the recomputed hash");
        assert!(!findings["findings"].as_array().unwrap().iter().any(|finding| finding == "HISTORICAL_ENVELOPE_HASH_MISMATCH"), "{what}: {findings}");
        again
    };
    let (kept, opened) = reopened_with("kept.sqlite", ODD_PROPOSAL_TEXT, true);
    let reply = native_resave(&registry, &kept, &keeping(&opened, Some(json!(true)), Value::Null), &unlimited()).unwrap();
    assert_eq!(stored_proposal_text(&kept), ODD_PROPOSAL_TEXT, "byte identical");
    assert_eq!(reply["proposal"], Value::Null, "no reply carries the stored proposal");
    assert_ne!(parsed, read, "JavaScript reads these numbers otherwise");
    // The opened values re-saved as they are: the basis is kept and its findings are the reopen's.
    assert_eq!(reply["restored"]["envelope_basis_kept"], true);
    assert_eq!(reply["restored"]["envelope_payload_hash"], opened["stored_run"]["findings"]["envelope_payload_hash"]);
    registry.dispose_all_results();
    let again = reopen_passes(&kept, &reply, "the odd number forms unchanged");
    assert_eq!(again["proposal"], read);
    // Editing another field computes a fresh envelope claim over the kept odd-number proposal text.
    let mut fields = opened_fields(&again);
    fields["model"]["project"]["name"] = json!("Invented kept-proposal rename");
    let base = again["project_envelope_hash"]["value"].clone();
    let edited_reply = native_resave(&registry, &kept, &edited(&resave_args(&again, &fields, "save", base, Value::Null), |args| {
        args.insert("proposal".into(), Value::Null);
        args.insert("keepStoredProposal".into(), json!(true));
    }), &unlimited()).unwrap();
    assert_eq!(stored_proposal_text(&kept), ODD_PROPOSAL_TEXT, "byte identical after edited re-save");
    assert_eq!(edited_reply["proposal"], Value::Null, "no reply carries the stored proposal");
    assert_eq!(edited_reply["restored"]["envelope_basis_kept"], false, "fresh envelope claim computed over kept text");
    registry.dispose_all_results();
    let again_edited = reopen_passes(&kept, &edited_reply, "the odd number forms edited");
    assert_eq!(again_edited["proposal"], read);
    registry.dispose_all_results();

    // Unchanged re-save of a project whose stored envelope claim was stale preserves historical evidence as advisory.
    let (stale, opened) = reopened_with("stale.sqlite", ODD_PROPOSAL_TEXT, false);
    let reply = native_resave(&registry, &stale, &keeping(&opened, Some(json!(true)), Value::Null), &unlimited()).unwrap();
    assert_eq!(stored_proposal_text(&stale), ODD_PROPOSAL_TEXT, "byte identical on stale claim");
    assert_eq!(reply["restored"]["envelope_basis_kept"], true);
    assert_eq!(reply["project_envelope_hash"], opened["project_envelope_hash"]);
    assert!(reply["restored"]["findings"]["findings"].as_array().unwrap().contains(&json!("HISTORICAL_ENVELOPE_HASH_MISMATCH")));
    registry.dispose_all_results();

    // An ordinary stored proposal: kept, and the reopen's check passes unchanged and edited.
    const ORDINARY: &str = "{\"proposal_id\":\"proposal:ordinary\",\"rationale\":\"Invented.\",\"weight\":1.5}";
    let (ordinary_path, opened) = reopened_with("ordinary.sqlite", ORDINARY, true);
    let reply = native_resave(&registry, &ordinary_path, &keeping(&opened, Some(json!(true)), Value::Null), &unlimited()).unwrap();
    assert_eq!(stored_proposal_text(&ordinary_path), ORDINARY, "byte identical");
    assert_eq!(reply["restored"]["envelope_basis_kept"], true);
    registry.dispose_all_results();
    let again = reopen_passes(&ordinary_path, &reply, "an ordinary stored proposal unchanged");
    assert_eq!(again["proposal"], serde_json::from_str::<Value>(ORDINARY).unwrap());
    let mut fields = opened_fields(&again);
    fields["model"]["project"]["name"] = json!("Invented ordinary kept rename");
    let base = again["project_envelope_hash"]["value"].clone();
    let edited_reply = native_resave(&registry, &ordinary_path, &edited(&resave_args(&again, &fields, "save", base, Value::Null), |args| {
        args.insert("proposal".into(), Value::Null);
        args.insert("keepStoredProposal".into(), json!(true));
    }), &unlimited()).unwrap();
    assert_eq!(stored_proposal_text(&ordinary_path), ORDINARY, "byte identical after edited re-save");
    assert_eq!(edited_reply["restored"]["envelope_basis_kept"], false);
    registry.dispose_all_results();
    let again_edited = reopen_passes(&ordinary_path, &edited_reply, "an ordinary stored proposal edited");
    assert_eq!(again_edited["proposal"], serde_json::from_str::<Value>(ORDINARY).unwrap());
    registry.dispose_all_results();

    let (plain, opened) = reopened_with("plain.sqlite", ODD_PROPOSAL_TEXT, true);
    native_resave(&registry, &plain, &keeping(&opened, None, Value::Null), &unlimited()).unwrap();
    assert_eq!(stored_proposal_text(&plain), "null", "without the member, as before");
    registry.dispose_all_results();

    for (name, keep, proposal, mode, expected) in [
        ("both", json!(true), json!({"proposal_id": "proposal:own"}), "save", "carries both"),
        ("false", json!(false), Value::Null, "save", "it was false"),
        ("string", json!("true"), Value::Null, "save", "it was a string"),
        ("create", json!(true), Value::Null, "create", "a create has no stored proposal"),
    ] {
        let (path, opened) = reopened_with(&format!("refused-{name}.sqlite"), ODD_PROPOSAL_TEXT, true);
        let before = dump(&path, "local_projects", &[]);
        let args = edited(&keeping(&opened, Some(keep), proposal), |args| { args.insert("mode".into(), json!(mode)); });
        let error = native_resave(&registry, &path, &args, &unlimited()).unwrap_err();
        assert!(error.starts_with(crate::STORED_PROPOSAL_KEEP_REFUSED) && error.contains(expected), "{name}: {error}");
        assert_eq!(dump(&path, "local_projects", &[]), before, "{name}: every column unchanged");
        registry.dispose_all_results();
    }

    // A Replace never keeps the stored proposal: refused before the stored revision is read, so a
    // confirmed revision that no longer matches is not reported as a moved base.
    {
        let (path, opened) = reopened_with("refused-confirmed.sqlite", ODD_PROPOSAL_TEXT, true);
        let before = dump(&path, "local_projects", &[]);
        let args = edited(&keeping(&opened, Some(json!(true)), Value::Null), |args| { args.insert("confirmedRevision".into(), json!("sha256:stale")); });
        let error = native_resave(&registry, &path, &args, &unlimited()).unwrap_err();
        assert!(error.starts_with(crate::STORED_PROPOSAL_KEEP_REFUSED) && error.contains("cannot confirm replacing"), "{error}");
        assert_eq!(dump(&path, "local_projects", &[]), before, "every column unchanged");
        registry.dispose_all_results();
    }

    let (failing, opened) = reopened_with("failing.sqlite", ODD_PROPOSAL_TEXT, true);
    fail_after_project_row_update(&failing);
    let before = dump(&failing, "local_projects", &[]);
    let error = native_resave(&registry, &failing, &keeping(&opened, Some(json!(true)), Value::Null), &unlimited()).unwrap_err();
    assert!(error.contains("INVENTED-FAILURE"), "{error}");
    assert_eq!(dump(&failing, "local_projects", &[]), before);
    assert_eq!(stored_proposal_text(&failing), ODD_PROPOSAL_TEXT);
    registry.dispose_all_results();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// Issue 519 review, the re-save of a reopened saved run: a stored proposal
/// above the command's allowance is refused by name and the row is unchanged.
#[test]
fn a_resave_refuses_a_kept_proposal_above_its_allowance() {
    use crate::memory_pool::PressureLevel;
    use crate::native_persistence::tests::{a_kept_proposal_above_the_allowance_is_refused, edited, set_stored_proposal};
    const GIB: u64 = 1 << 30;
    let host = ScriptedHost::with(Some(256 * GIB), Some(1024 * GIB), PressureLevel::Normal);
    let (registry, gate) = gated(&host);
    registry.configure_pool(192 * GIB, 64 * GIB, false).unwrap();
    let dir = scratch("resave-keep-proposal-allowance");
    let case = persistence_cases().into_iter().next().unwrap();
    let opened_by_path = std::cell::RefCell::new(std::collections::HashMap::<std::path::PathBuf, Value>::new());
    let seed = |name: &str, text: &str| {
        registry.dispose_all_results();
        let path = dir.join(name);
        let job = held(&registry, &gate, &case.text, &case.intake, &case.mode, ResultCustody::Native);
        native_save(&registry, &path, &edited(&case.save_args(&job, "create", Value::Null, Value::Null), |args| { args.insert("proposal".into(), Value::Null); }), &unlimited()).unwrap();
        assert!(registry.dispose_result(&job).unwrap().released);
        set_stored_proposal(&path, text);
        let opened = native_open(&registry, &path, Some(case.project_id())).unwrap();
        assert_eq!(opened["stored_run"]["state"], "restored");
        opened_by_path.borrow_mut().insert(path.clone(), opened);
        path
    };
    let save = |path: &Path| {
        let opened = opened_by_path.borrow()[path].clone();
        let args = edited(&in_place(&opened), |args| {
            args.insert("proposal".into(), Value::Null);
            args.insert("keepStoredProposal".into(), json!(true));
        });
        native_resave(&registry, path, &args, &unlimited())
    };
    a_kept_proposal_above_the_allowance_is_refused(&registry, &seed, &save);
    registry.dispose_all_results();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(registry.pool().reserved_total(), 0);
}

/// The stored run's name (`stored_run_guard`): the name a save's reply gives is
/// the name the guard computes from the store is the name a later restore of
/// the same row reports as its source, for a fresh save and for a restored
/// run's re-save.
#[test]
fn the_runs_name_in_a_saves_reply_is_the_guards_and_the_restores() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("run-name");
    let path = dir.join("store.sqlite");
    let case = persistence_cases().into_iter().next().unwrap();
    let job = held(&registry, &gate, &case.text, &case.intake, &case.mode, ResultCustody::Native);
    let created = native_save(&registry, &path, &case.save_args(&job, "create", Value::Null, Value::Null), &unlimited()).unwrap();
    let guards = |path: &Path| {
        let (connection, _) = crate::open_project_store(path).unwrap();
        serde_json::to_value(crate::stored_run_guard::stored_run_name(&connection, case.project_id()).unwrap().unwrap()).unwrap()
    };
    let named = created["stored_run_name"].clone();
    assert!(named["result_sha256"].as_str().is_some_and(|hash| hash.len() == 64), "{created}");
    assert_eq!(named, guards(&path), "the reply's name is the guard's");
    registry.dispose_all_results();
    let opened = native_open(&registry, &path, Some(case.project_id())).unwrap();
    let source = &opened["stored_run"]["source"];
    assert_eq!((&source["result_sha256"], &source["record_sha256"]), (&named["result_sha256"], &named["record_sha256"]), "the restore reports the same name");
    // The restored run's re-save: its reply names what it stored, and so does the next restore.
    let resaved = native_resave(&registry, &path, &in_place(&opened), &unlimited()).unwrap();
    assert_eq!(resaved["stored_run_name"], guards(&path));
    registry.dispose_all_results();
    let reopened = native_open(&registry, &path, Some(case.project_id())).unwrap();
    let source = &reopened["stored_run"]["source"];
    assert_eq!((&source["result_sha256"], &source["record_sha256"]), (&resaved["stored_run_name"]["result_sha256"], &resaved["stored_run_name"]["record_sha256"]));
    assert!(registry.dispose_result(&reopened["stored_run"]["handle"].as_str().unwrap().to_string()).unwrap().released);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The model-only save of a restored run's re-save goes through the
/// stored-run rule: of an edited model it replaces the stored run only when the
/// request names it (`heldRun`); with no name it is refused with nothing written.
#[test]
fn the_model_only_resave_of_an_edited_model_needs_the_runs_name() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("resave-named");
    let path = dir.join("store.sqlite");
    let (case, opened) = reopened(&registry, &gate, &path);
    let mut fields = opened_fields(&opened);
    fields["model"]["project"]["name"] = json!("Invented, edited");
    let args = |held: Value| {
        let mut args = resave_args(&opened, &fields, "save", opened["project_envelope_hash"]["value"].clone(), Value::Null);
        args["heldRun"] = held;
        args
    };
    let reference = dir.join("reference.sqlite");
    std::fs::copy(&path, &reference).unwrap();
    native_resave(&registry, &reference, &args(Value::Null), &unlimited()).unwrap();
    let squeezed = SaveLimits { sqlite_length: Some((stored_row_record(&reference, "local_projects") - 1) as i32) };
    let before = file_digest(&path);
    let refused = native_resave(&registry, &path, &args(Value::Null), &squeezed).unwrap_err();
    assert!(refused.starts_with(&format!("STORED-RUN-NOT-HELD: Not saved. Project `{}`", case.project_id())), "{refused}");
    assert_eq!(file_digest(&path), before, "nothing written");
    let source = &opened["stored_run"]["source"];
    let named = json!({"result_sha256": source["result_sha256"], "record_sha256": source["record_sha256"]});
    let saved = native_resave(&registry, &path, &args(named), &squeezed).unwrap();
    assert_eq!(saved["result"]["outcome"], "not_saved", "{saved}");
    assert!(saved.get("stored_run_name").is_none(), "the store holds no run: {saved}");
    assert_eq!(column(&path, "SELECT mechanics_result_json FROM local_projects"), "null");
    assert!(registry.dispose_result(&opened["stored_run"]["handle"].as_str().unwrap().to_string()).unwrap().released);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A stored run with one run column `null` (a result with no record, and a
/// record with no result), restored: the name its restore reports (the
/// SHA-256 of each stored text, `null`'s included) is the store's name, the
/// window can send it as `held_run`, and an edited model's save that names it
/// replaces the run.
#[test]
fn a_restored_run_with_one_column_null_round_trips_its_name() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("one-column-null");
    let case = persistence_cases().into_iter().next().unwrap();
    for column in ["analysis_run_json", "mechanics_result_json"] {
        let path = dir.join(format!("{column}.sqlite"));
        let job = held(&registry, &gate, &case.text, &case.intake, &case.mode, ResultCustody::Native);
        native_save(&registry, &path, &case.save_args(&job, "create", Value::Null, Value::Null), &unlimited()).unwrap();
        registry.dispose_all_results();
        Connection::open(&path).unwrap().execute(&format!("UPDATE local_projects SET {column} = 'null'"), []).unwrap();
        let opened = native_open(&registry, &path, Some(case.project_id())).unwrap();
        assert_eq!(opened["stored_run"]["state"], "restored", "{column} null: {}", opened["stored_run"]);
        let source = &opened["stored_run"]["source"];
        let named = json!({"result_sha256": source["result_sha256"], "record_sha256": source["record_sha256"]});
        let stored = {
            let (connection, _) = crate::open_project_store(&path).unwrap();
            serde_json::to_value(crate::stored_run_guard::stored_run_name(&connection, case.project_id()).unwrap().unwrap()).unwrap()
        };
        assert_eq!(named, stored, "{column} null: the restore's name is the store's");
        let mut model = opened["model"].clone();
        model["project"]["name"] = json!("Invented, edited");
        let save = |held: Value| crate::save_project_in_store(path.clone(), crate::SaveLocalProjectRequest::from_value(json!({
            "project_id": case.project_id(), "project_name": "Invented, edited", "model": model,
            "model_hash": opened["model_hash"], "project_envelope_hash": opened["project_envelope_hash"],
            "expected_base": opened["project_envelope_hash"]["value"], "held_run": held
        })).unwrap());
        let before = file_digest(&path);
        assert!(save(Value::Null).map(|_| ()).unwrap_err().starts_with("STORED-RUN-NOT-HELD: "), "{column} null");
        assert_eq!(file_digest(&path), before);
        let saved = save(named).unwrap_or_else(|error| panic!("{column} null: the named save: {error}"));
        assert!(saved.stored_run_name.is_none(), "{column} null: the store holds no run");
        registry.dispose_all_results();
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A restored run with one member `null`, re-saved by Replace over a complete
/// run another writer stored since: the re-save would put `null` where the
/// store holds a result (or a record), so the stored-run rule judges it like
/// any save. Of the same model it is refused (STORED-RUN-NOT-REPLACED), of an
/// edited model that names no run likewise (STORED-RUN-NOT-HELD), the store's
/// file unchanged; re-saved over its own row (a stored `null` replaced by
/// `null`) it is written.
#[test]
fn a_partial_restored_run_never_puts_null_over_another_writers_run() {
    let host = ScriptedHost::normal();
    let (registry, gate) = gated(&host);
    let dir = scratch("partial-resave");
    let case = persistence_cases().into_iter().next().unwrap();
    for column in ["mechanics_result_json", "analysis_run_json"] {
        let path = dir.join(format!("{column}.sqlite"));
        let job = held(&registry, &gate, &case.text, &case.intake, &case.mode, ResultCustody::Native);
        native_save(&registry, &path, &case.save_args(&job, "create", Value::Null, Value::Null), &unlimited()).unwrap();
        registry.dispose_all_results();
        Connection::open(&path).unwrap().execute(&format!("UPDATE local_projects SET {column} = 'null'"), []).unwrap();
        let opened = native_open(&registry, &path, Some(case.project_id())).unwrap();
        assert_eq!(opened["stored_run"]["state"], "restored", "{column} null");
        // Over its own row: the stored `null` is replaced by `null`, the other member by its own text.
        let own = dir.join(format!("{column}-own.sqlite"));
        std::fs::copy(&path, &own).unwrap();
        native_resave(&registry, &own, &in_place(&opened), &unlimited()).unwrap_or_else(|error| panic!("{column} null over its own row: {error}"));
        // Another writer stores a complete run for the project.
        {
            let (mut connection, _) = crate::open_project_store(&path).unwrap();
            crate::upsert_project(&mut connection, case.project_id(), "Another writer", &opened["model"], &json!([]), &Value::Null, &Value::Null,
                &json!({"run_id": "run:another-writer"}), &json!({"analysis_run": {"run_id": "run:another-writer"}}), &opened["model_hash"], &json!({"value": "sha256:another-writer"})).unwrap();
        }
        let before = file_digest(&path);
        let confirmed = json!(revision(&path, case.project_id()));
        let refused = native_resave(&registry, &path, &resave_args(&opened, &opened_fields(&opened), "save", Value::Null, confirmed.clone()), &unlimited()).unwrap_err();
        assert!(refused.starts_with("STORED-RUN-NOT-REPLACED: Not saved."), "{column} null, same model: {refused}");
        let mut edited = opened_fields(&opened);
        edited["model"]["project"]["name"] = json!("Invented, edited");
        let refused = native_resave(&registry, &path, &resave_args(&opened, &edited, "save", Value::Null, confirmed), &unlimited()).unwrap_err();
        assert!(refused.starts_with("STORED-RUN-NOT-HELD: Not saved."), "{column} null, edited model: {refused}");
        assert_eq!(file_digest(&path), before, "{column} null: the other writer's run is kept");
        assert_eq!(stored_texts(&path, case.project_id()), (r#"{"run_id":"run:another-writer"}"#.to_string(), r#"{"analysis_run":{"run_id":"run:another-writer"}}"#.to_string()));
        registry.dispose_all_results();
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

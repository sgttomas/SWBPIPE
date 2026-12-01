//! C1 native custody, slice 2 (DEL-04-05 `c1-native-custody-plan.md`;
//! design `result-volume-design.md` §3.1, §4.1): S, the summary of a
//! retained solve result, built in this process from the held bytes, so the
//! webview's panels and viewport can later read it without holding the
//! envelope (the switch is slice 4; nothing reads S yet).
//!
//! - **The command** `read_preview_mechanics_job_summary`, raw args body
//!   `{jobId, modelJson, standing}`: `modelJson` is the model text the panels
//!   show (the builders' `model`); `standing` is `null` (no reader standing)
//!   or `{eligible, findings}`, the reader's numerical standing and findings
//!   the session holds for the result (`resultsSessionState.ts`). The reply
//!   is one binary response: S's JSON header and its little-endian f64
//!   planes (`result_planes`).
//! - **What S carries.** The envelope's identity, status, summary, numerical
//!   quality, formulation basis, professional boundary and diagnostics; its
//!   `contract_evidence` without the per-row combination evidence
//!   (`exact_combinations[].rows`, `.recoveries`, `.missing_sources`, counted
//!   in `combination_evidence_counts`); the diagnostics
//!   presentation facts of the same held bytes (`diagnostics_presentation`,
//!   source-only, bound to the share S read); the names of any other
//!   top-level member; the row count and distinct units; the numerical health
//!   (`operation_applier::numerical_health_json` with the standing's
//!   findings, or `null` without a standing); the tables of
//!   `result_summary_tables`; and the planes. S's JSON part grows with the
//!   model's entities and the result's sets, not with its station rows:
//!   those are plane cells.
//! - **Admission and memory**. Every lease is pool-admitted before
//!   what it covers is allocated, and none exceeds the per-invocation budget
//!   or, whatever budget is configured, the owner-adopted 12 GiB default:
//!   - the args lease, as `native_verdict`'s: the raw body's copy, grown by
//!     the args' admission bound and by the model text's priced parse;
//!   - a diagnostic lease for each text parsed to find a refusal
//!     (`native_verdict::prescan_in_order`);
//!   - the parse lease ([`SolveJobRegistry::acquire_result_parse`]) of the
//!     held text's `Value` materialization M, the prescan's bound. It covers
//!     the numerical health's parse of the held text and then S's own parse,
//!     one after the other: `numerical_health_json` takes the text, and its
//!     `&Value` entry is private to the engine crate, so S cannot hand it the
//!     same parse (a desktop-only C1 cannot change that API);
//!   - the response lease (`acquire_result_parse` again, its own cap) of the
//!     response's exact length, admitted after the counting pass and before
//!     the response is allocated; the planes are then written into it in place.
//!     This lease covers construction and ends when the command returns.
//! - **Off the executor.** As `native_verdict`: on the async runtime only the
//!   header check, the copy's reservation and the copy; everything else in a
//!   blocking task.
//! - **Residuals, unpriced** (for slice 7's measurement): the
//!   numerical health's working memory; the support-state confirmations'
//!   reader standing, readability and standing record (`support_confirmations`,
//!   read from the parsed source and model in place); the tables' and the value table's
//!   `Value`s and the header text (bounded by entities × sets, not rows); the
//!   ids the intensified-bending rows name and their rows' ordinals; and
//!   the returned response buffer and Tauri's copies during delivery after
//!   the command returns, including concurrent replies.
use crate::command_ingress::{self, ArgsDecoding, CommandError};
use crate::ingress;
use crate::memory_pool::Lease;
use crate::diagnostics_presentation;
use crate::native_verdict;
use crate::result_planes;
use crate::result_summary_tables::{self as tables, Standing};
use crate::solve_jobs::SolveJobRegistry;
use crate::analysis_run_v03_validate::RecordedTable;
use open_pipe_stress_result_export::{reader_verdict as rv, recorded_tables, semantic_contract};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use tauri::http::HeaderMap;
use tauri::ipc::InvokeBody;

/// The command's name, as `command_ingress` reports it.
pub(crate) const COMMAND: &str = "read_preview_mechanics_job_summary";
/// The blocking read ended without an outcome (it panicked).
pub(crate) const SUMMARY_READ_FAILED: &str = "RESULT-SUMMARY-READ-FAILED";
pub(crate) const DOCUMENT_KIND: &str = "swbpipe.desktop.result_summary";
pub(crate) const VERSION: u64 = 1;

/// The envelope's top-level members S carries.
const ENVELOPE_MEMBERS: [&str; 13] = [
    "document_kind",
    "schema_version",
    "producer",
    "run_id",
    "model_ref",
    "accepted_model_state_mutated",
    "status",
    "summary",
    "numerical_quality",
    "formulation_basis",
    "professional_boundary",
    "diagnostics",
    "contract_evidence",
];
/// The per-row members of each `contract_evidence.exact_combinations` record.
const PER_ROW_COMBINATION_EVIDENCE: [&str; 3] = ["rows", "recoveries", "missing_sources"];

/// The caller's standing: the reader's numerical eligibility and findings, and whether they were
/// read without a model (`withoutModel`, a restored run; absent: false): the findings that reading
/// raises of itself are then the reading's, not the result's (DEL-07-05 REQ-023).
#[derive(Debug, Deserialize)]
pub(crate) struct StandingArg {
    pub(crate) eligible: bool,
    pub(crate) findings: Vec<String>,
    #[serde(default, rename = "withoutModel")]
    pub(crate) without_model: bool,
}

/// The executor's part: O(1) checks, the copy's reservation and the copy
/// (`native_verdict::reserve`'s steps under this command's name).
pub(crate) fn reserve(registry: &SolveJobRegistry, body: &InvokeBody, headers: &HeaderMap) -> Result<(Vec<u8>, Lease), CommandError<String>> {
    let raw = command_ingress::raw_args_body(body, headers, COMMAND)?;
    let lease = registry.acquire_interactive_ingress_capped(ingress::allocation_envelope(raw.len() as u64).unwrap_or(u64::MAX))?;
    Ok((raw.to_vec(), lease))
}

/// The command: [`reserve`] on the caller's executor, then [`run`] in a
/// blocking task that owns the copy, its lease and a registry handle.
pub(crate) async fn summary(registry: &SolveJobRegistry, body: &InvokeBody, headers: &HeaderMap) -> Result<Vec<u8>, CommandError<String>> {
    let (raw, lease) = reserve(registry, body, headers)?;
    let registry = registry.clone();
    tauri::async_runtime::spawn_blocking(move || open_pipe_stress_result_export::recorded_tables::entry_scope(move || run(registry, raw, lease)))
        .await
        .unwrap_or_else(|_| Err(CommandError::Command(SUMMARY_READ_FAILED.into())))
}

/// The blocking part: the arguments' admission, then S.
pub(crate) fn run(registry: SolveJobRegistry, raw: Vec<u8>, copy: Lease) -> Result<Vec<u8>, CommandError<String>> {
    #[cfg(test)]
    tests::gate::pass(tests::gate::key(&registry, "admit"));
    let call = native_verdict::diagnostic_call();
    let copy_bytes = copy.bytes();
    let (mut args, mut lease) = native_verdict::diagnostic_phase(call, "args_admit", raw.len() as u64, || command_ingress::admit_raw(&registry, &raw, COMMAND, ArgsDecoding::Moved, |bytes| {
        let mut lease = copy;
        lease.grow_to(copy_bytes.saturating_add(bytes)).map_err(|refusal| registry.refuse(refusal))?;
        Ok(lease)
    }))?;
    drop(raw);
    let job_id: String = args.decode("jobId")?;
    let model_json: String = args.decode("modelJson")?;
    let standing: Option<StandingArg> = args.decode("standing")?;
    // Release exit criterion 18: `"confirmations"` reads the model for the support-state
    // confirmations only (a restored run); absent, it is S's model for every table.
    let model_use: Option<String> = args.decode("modelUse")?;
    drop(args);
    let confirmations_only = match model_use.as_deref() {
        None => false,
        Some("confirmations") => true,
        Some(_) => return Err(CommandError::Command(format!("{SUMMARY_READ_FAILED}: modelUse is not \"confirmations\""))),
    };
    let held = registry.held_result(&job_id)?;
    let texts = [("source", Some(held.text())), ("model", Some(model_json.as_str()))];
    let bounds = native_verdict::diagnostic_phase(call, "source_prescan", held.text().len() as u64, || native_verdict::prescan_in_order(&registry, &texts))?;
    let (source_bound, _) = bounds[0].expect("the source is always prescanned");
    let model_bytes = command_ingress::text_parse_bytes(&model_json, ArgsDecoding::Moved)
        .map_err(|invalid| CommandError::Command(native_verdict::prescan_refusal("model", invalid)))?;
    // Capped as the args lease was admitted (`acquire_interactive_capped`).
    native_verdict::diagnostic_phase(call, "inputs_admit", model_bytes, || lease
        .grow_to(lease.bytes().saturating_add(model_bytes))
        .map_err(|refusal| CommandError::Ingress(registry.refuse(refusal))))?;
    let reading = native_verdict::diagnostic_phase(call, "source_admit", source_bound.materialization_bytes, || registry.acquire_result_parse(source_bound.materialization_bytes))?;
    #[cfg(test)]
    tests::gate::pass(tests::gate::key(&registry, "read"));
    // The health parses the held text itself; its `Value` is gone before S's parse.
    let health = match &standing {
        Some(standing) => {
            let findings = serde_json::to_string(&standing.findings).expect("strings");
            let text = native_verdict::diagnostic_phase(call, "summary_health", held.text().len() as u64, || open_pipe_stress_operation_applier::numerical_health_json(held.text(), Some(&findings))).map_err(CommandError::Command)?;
            serde_json::from_str::<Value>(&text).map_err(|error| CommandError::Command(format!("{SUMMARY_READ_FAILED}: numerical health: {error}")))?
        }
        None => Value::Null,
    };
    let source = native_verdict::diagnostic_phase(call, "source_parse", held.text().len() as u64, || parse("source", held.text()))?;
    let model = native_verdict::diagnostic_phase(call, "inputs_parse", model_json.len() as u64, || parse("model", &model_json))?;
    // DEL-07-05 REQ-023: a standing read without a model (a restored run) raises findings of itself
    // that are the reading's, not the result's; the tables state the result's findings.
    let standing = standing.map(|s| {
        let findings = if s.without_model {
            s.findings.into_iter().filter(|f| !tables::READING_WITHOUT_MODEL_FINDINGS.contains(&f.as_str())).collect()
        } else {
            s.findings
        };
        Standing { eligible: s.eligible, health: tables::health_view(&health), findings }
    });
    let (response, written) = native_verdict::diagnostic_phase(call, "summary_build", 0, || {
        // The diagnostics presentation facts of this share's bytes (`diagnostics_presentation`),
        // from S's own parse, under its current tables, with the share's cache.
        let presentation = diagnostics_presentation::facts(held.text(), &source, held.recorded_table(), Some(held.presentation()));
        let no_model = Value::Null;
        let tables_model = if confirmations_only { &no_model } else { &model };
        build_with_models(&job_id, &source, tables_model, &model, standing.as_ref(), &health, held.recorded_table(), &presentation, |bytes| registry.acquire_result_parse(bytes))
    })?;
    native_verdict::diagnostic_phase(call, "source_drop", 0, || { drop((written, source, model, reading, held, lease)); Ok::<_, CommandError<String>>(()) })?;
    Ok(response)
}

/// A text the prescan admitted, parsed; the reader's refusal text when
/// serde_json refuses it (a number beyond binary64).
fn parse(label: &str, text: &str) -> Result<Value, CommandError<String>> {
    serde_json::from_str(text).map_err(|error| CommandError::Command(format!("{}: {label} is not valid JSON: {error}", native_verdict::INPUT_JSON_INVALID)))
}

/// `countResultFamilies(result.results, semanticLabels(result))`: each row's
/// family from its signature under the source's table, read as
/// `reader_verdict::row_semantics` reads it (the table of `reader_verdict::route`,
/// the signature of `semantic_contract::signature_in`), with no outcome
/// materialized per row. A source without a table, a refused row, a row
/// without a signature, or one not a physical quantity is `other`.
pub(crate) fn family_counts(source: &Value, recorded: Option<RecordedTable>) -> Value {
    let rows = tables::rows(source);
    let table = route_table(source, recorded);
    tables::family_counts(rows.len(), rows.iter().map(|row| row_family(table, row)))
}

/// The table a held result's rows are read under: its route's
/// (`reader_verdict::route`). RT-A4 §10.4: under a restored run's held
/// recorded table (`semanticLabels(result, recordedTableRead)`), the route's
/// inside the recorded read (`recorded_tables::read_recorded`), and none when
/// that read refuses the binding, as `recordedReaderRowSemantics` refuses every
/// row; it never falls back to the current table.
pub(crate) fn route_table(source: &Value, recorded: Option<RecordedTable>) -> Option<&'static Value> {
    let Some(table) = recorded else { return rv::route(source).ok().map(|(_, table)| table) };
    let id = source["producer"]["semantic_contract_id"].as_str().unwrap_or_default();
    let current = rv::current_binding(id).map(|sha| (id, sha));
    recorded_tables::read_recorded(&table.binding(), source, current, || rv::route(source).ok().map(|(_, table)| table)).ok().flatten()
}

/// A row's family under the source's table (`semanticLabels(result).family`),
/// as [`family_counts`] reads it; the results detail filter reads it too.
pub(crate) fn row_family(table: Option<&'static Value>, row: &Value) -> &'static str {
    match table.map(|table| semantic_contract::signature_in(table, row)) {
        Some(Ok(Some(signature))) if signature["category"] == "physical_quantity" => signature["family"].as_str().unwrap_or("other"),
        _ => "other",
    }
}

/// The envelope members S carries, the per-row combination evidence counted
/// rather than copied, and the names of the members it leaves out.
fn envelope(source: &Value) -> (Value, Value, Value) {
    let mut carried = Map::new();
    let mut counts = Vec::new();
    for member in ENVELOPE_MEMBERS {
        let Some(value) = source.get(member) else { continue };
        if member != "contract_evidence" {
            carried.insert(member.into(), value.clone());
            continue;
        }
        // Filter the borrowed evidence before cloning any member. The omitted
        // per-row arrays must never become a second row-scale Value tree.
        let evidence = match value.as_object() {
            Some(members) => Value::Object(members.iter().map(|(name, value)| {
                let projected = if name == "exact_combinations" {
                    match value.as_array() {
                        Some(records) => Value::Array(records.iter().map(|record| {
                            let Some(fields) = record.as_object() else { return record.clone() };
                            let mut count = Map::new();
                            count.insert("combination_id".into(), record.get("combination_id").cloned().unwrap_or(Value::Null));
                            for key in PER_ROW_COMBINATION_EVIDENCE {
                                if let Some(rows) = record.get(key) {
                                    count.insert(key.into(), json!(rows.as_array().map_or(0, Vec::len)));
                                }
                            }
                            counts.push(Value::Object(count));
                            Value::Object(fields.iter()
                                .filter(|(key, _)| !PER_ROW_COMBINATION_EVIDENCE.contains(&key.as_str()))
                                .map(|(key, value)| (key.clone(), value.clone())).collect())
                        }).collect()),
                        None => value.clone(),
                    }
                } else {
                    value.clone()
                };
                (name.clone(), projected)
            }).collect()),
            None => value.clone(),
        };
        carried.insert(member.into(), evidence);
    }
    let omitted: Vec<&String> = source
        .as_object()
        .map(|o| o.keys().filter(|key| key.as_str() != "results" && !ENVELOPE_MEMBERS.contains(&key.as_str())).collect())
        .unwrap_or_default();
    (Value::Object(carried), json!(omitted), Value::Array(counts))
}

/// Each load case's support-state confirmation outcome and its quoted detail,
/// `[{case_id, outcome, detail}]` (`detail`: the solver's reason for
/// `not_established_detail_quoted`, null otherwise), for the desktop's support-state line
/// (release exit criterion 18). It is given exactly where the browser path gives one
/// (`reader_report_standing_json`, `standaloneNumericalHealth`): today's reader standing
/// (`reader_verdict::standing`, with the confirmations model and no invocation), its
/// readability (`reader_readability::readability`), and, only for a result that standing reads
/// as readable and solved, the standing record derived under it
/// (`report_standing::historical_standing_record`, `cases[].confirmation`). As on the browser path,
/// the table a restored run is held under does not decide: today's reader does, so a run recorded
/// under an older table that today's reader reads has its confirmations, and one it refuses (a run
/// recorded before RT-A4) has none. None (the header then has no `support_confirmations` member,
/// which the desktop reads as null and states as not read here) for a result today's reader does
/// not read or whose mechanics are not solved, and a record the reader refuses; and none with no
/// model (a null model: a restored run's plain read, whose tables are read with no model), for
/// which the reader is not run. It reads the parsed source and model in place, inside the summary's build,
/// under the parse lease that covers the source; its working memory is unpriced, as the
/// numerical health's is.
fn support_confirmations(source: &Value, model: &Value) -> Option<Value> {
    use open_pipe_stress_report_standing::{reader_readability, report_standing};
    if model.is_null() {
        return None;
    }
    let standing = rv::standing(source, Some(model), None);
    let readability = reader_readability::readability(source, &standing);
    if readability["readable"] != true || readability["solved"] != true {
        return None;
    }
    let record = report_standing::historical_standing_record(source, model, &standing).ok()?;
    Some(Value::Array(
        record["cases"].as_array()?.iter().map(|case| json!({"case_id": case["case_id"], "outcome": case["confirmation"]["outcome"], "detail": case["confirmation"]["detail"]})).collect(),
    ))
}

/// S's bytes for a parsed source and model, the caller's standing and the
/// numerical health, after `reserve` admits the response's exact length
/// (whose guard is returned with them).
/// `recorded`: a restored run's held recorded table, under which
/// its rows' families are read ([`route_table`]). `presentation`: the
/// diagnostics presentation facts of the same bytes
/// ([`diagnostics_presentation::facts`]), carried as S's
/// `diagnostics_presentation`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build<R, E>(
    job_id: &str,
    source: &Value,
    model: &Value,
    standing: Option<&Standing>,
    health: &Value,
    recorded: Option<RecordedTable>,
    presentation: &Value,
    reserve: impl FnOnce(u64) -> Result<R, E>,
) -> Result<(Vec<u8>, R), E> {
    build_with_models(job_id, source, model, model, standing, health, recorded, presentation, reserve)
}

/// [`build`] with the support-state confirmations read under their own model:
/// a restored run's S (`modelUse: "confirmations"`) reads every table with no
/// model and its confirmations with the saved model it is read with (release
/// exit criterion 18), so the support-state line shows on a reopened result.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_with_models<R, E>(
    job_id: &str,
    source: &Value,
    model: &Value,
    confirmations_model: &Value,
    standing: Option<&Standing>,
    health: &Value,
    recorded: Option<RecordedTable>,
    presentation: &Value,
    reserve: impl FnOnce(u64) -> Result<R, E>,
) -> Result<(Vec<u8>, R), E> {
    let rows = tables::rows(source);
    let cases = tables::support_load_cases(model, source);
    let overlay_cases = tables::overlay_cases(model, source);
    let groups = tables::stress_groups(source, &cases, standing);
    let support_summaries = tables::support_load_summaries(model, source, &cases, standing);
    let selection = result_planes::select(source, &cases, &groups, standing);
    let (planes, planes_bytes) = result_planes::descriptors(&selection);
    let (carried, omitted, combination_counts) = envelope(source);
    let key_results = tables::key_results(model, source, &overlay_cases, &support_summaries);
    let units: Vec<Value> = {
        let mut seen = std::collections::HashSet::new();
        rows.iter().map(|row| row.get("unit")).filter(|unit| seen.insert(tables::js_key(*unit))).map(|unit| unit.cloned().unwrap_or(Value::Null)).collect()
    };
    let mut header = json!({
        "document_kind": DOCUMENT_KIND,
        "version": VERSION,
        "job_id": job_id,
        "envelope": carried,
        "omitted_members": omitted,
        "combination_evidence_counts": combination_counts,
        "row_count": rows.len(),
        "units": units,
        "numerical_health": health,
        diagnostics_presentation::MEMBER: presentation,
        "standing": standing.map(|s| json!({"eligible": s.eligible, "health_view": s.health.is_some()})),
        "tables": {
            "results_panel": {
                "family_counts": family_counts(source, recorded),
                "frame_counts": tables::frame_counts(source),
                "navigator_cases": tables::navigator_cases(source),
            },
            "support_load_cases": cases.iter().map(|case| {
                let mut value = json!({"key": case.key, "basis": case.basis, "label": case.label, "envelope": case.envelope});
                // RT-A4: `...(note ? { note } : {})`.
                if let Some(note) = case.note {
                    value["note"] = json!(note);
                }
                value
            }).collect::<Vec<_>>(),
            "overlay_cases": overlay_cases,
            "displacement_extremes": tables::displacement_extremes(model, source, &cases, standing),
            "support_load_summaries": support_summaries,
            "stress_ratio": tables::stress_ratio(source, &groups),
            "component_bodies": tables::component_bodies(source),
            "key_results": key_results,
            "support_state_row_standings": tables::support_state_row_standings(source, standing),
            "colour_quantities": tables::colour_quantities(model, source),
        },
        "display": {"rows": selection.display_count(), "source_refs": selection.source_count()},
        "stress": {"rows": selection.stress_count()},
        "values": selection.values.as_slice(),
        "planes": planes,
        "planes_bytes": planes_bytes,
    });
    // Release exit criterion 18: present only where the reader's record gives the confirmations; absent
    // otherwise (no standing, no model, a run today's reader does not read), so a read without them is
    // byte for byte what it was before they were added. The desktop reads an absent member as null.
    if let Some(confirmations) = standing.and_then(|_| support_confirmations(source, confirmations_model)) {
        header.as_object_mut().expect("S's header is an object").insert("support_confirmations".into(), confirmations);
    }
    let header = serde_json::to_vec(&header).expect("S serializes");
    let len = result_planes::response_len(header.len(), planes_bytes);
    let guard = reserve(len as u64)?;
    let mut out = Vec::with_capacity(len);
    result_planes::write(&mut out, &header, source, &cases, &selection, standing);
    debug_assert!(out.len() == len);
    Ok((out, guard))
}

#[cfg(test)]
#[path = "result_summary_tests.rs"]
pub(crate) mod tests;

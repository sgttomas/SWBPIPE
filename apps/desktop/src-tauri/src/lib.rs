//! The desktop shell. `unsafe` code is denied here and in every module but
//! the fourteen that carry `#[allow(unsafe_code)]` on their `mod` line, a list the
//! user-release reach scan pins (DEL-08-01 Design `report-user-release.md`
//! §2.8, "Symbol-level FFI"; code review r9 at #1682).
#![deny(unsafe_code)]

mod atomic_report_package_save;
#[allow(unsafe_code)]
mod autosave;
mod autosave_commands;
#[allow(unsafe_code)]
mod backup;
mod close_guard;
mod command_ingress;
mod command_webview;
mod embedded_agent;
mod exact_source_binding;
mod export_disposition_screen;
#[allow(unsafe_code)]
mod handoff_package;
#[allow(unsafe_code)]
mod handoff_package_publish;
#[allow(unsafe_code)]
mod host_memory;
#[allow(unsafe_code)]
mod ingress;
mod mbf_export;
mod mbf_import;
mod mbf_worker;
mod hanger_sizing_job;
mod memory_pool;
mod model_document_file;
mod model_document_save;
mod model_document_shape;
mod model_document_version;
mod model_states;
mod analysis_runs;
mod analysis_run_v03_build;
mod analysis_run_v03_validate;
mod native_persistence;
mod result_js_text;
#[allow(unsafe_code)]
mod stored_read;
mod stored_custody;
mod stored_save;
mod stored_run_guard;
#[allow(unsafe_code)]
mod stored_model_document_export;
#[cfg(feature = "native-smoke")]
mod native_smoke;
#[cfg(feature = "native-smoke")]
mod native_smoke_inject;
#[cfg(test)]
mod native_smoke_reach_scan_tests;
mod native_csv_stream;
mod native_result_download;
mod native_verdict;
mod diagnostics_presentation;
mod result_planes;
mod result_detail;
mod result_summary;
mod result_summary_tables;
#[cfg(test)]
#[path = "native_replay_tests.rs"]
mod native_replay_tests;
#[cfg(test)]
#[path = "native_ledger_tests.rs"]
mod native_ledger_tests;
#[cfg(test)] #[path = "after_worker_perf_tests.rs"] mod after_worker_perf_tests;
mod report_package_bridge;
mod report_package_save;
mod report_session_diagnostics;
#[cfg(test)]
mod report_session_diagnostics_tests;
mod report_render_exact;
mod rendered_report_print;
mod rendered_report_routes;
mod report_view;
#[cfg(test)]
mod report_render_exact_tests;
#[cfg(test)]
mod report_render_pf_timoshenko_tests;
#[cfg(test)]
mod report_standing_package_tests;
#[cfg(test)]
mod object_form_tests;
mod rule_solver_selection;
mod saved_package_entries;
mod result_text_digest;
mod solve_attestation;
#[allow(unsafe_code)]
mod solve_jobs;
#[allow(unsafe_code)]
mod solve_worker;
mod user_release_admission;
#[cfg(test)]
mod user_release_reach_scan;
#[cfg(test)]
mod user_release_reach_scan_tests;
#[cfg(test)]
mod user_release_save_tests;
#[allow(unsafe_code)]
mod worker_alloc;
#[cfg(test)]
mod rule_check_object_form_tests;
#[cfg(test)]
mod rule_check_handle_tests;

#[cfg(all(target_os = "macos", feature = "native-smoke"))]
pub fn run_agent_session_fixture() -> i32 { embedded_agent::session_fixture::run() }

pub use solve_worker::{run_solve_worker, WORKER_FLAG as SOLVE_WORKER_FLAG};

use command_ingress::{respond, Args, ArgsDecoding, CommandError, NoCommandError};
use model_document_version::{evaluate_model_document, ModelDocumentVersionStatus};
use report_package_save::ReportPackageSaveCommandError;
use open_pipe_stress_library_import_document as library_import_document;
use open_pipe_stress_operation_applier::{apply_operation, validate_operation};
use open_pipe_stress_product_physics::PreviewSolverMode;
#[cfg(test)]
use open_pipe_stress_product_physics::{run_linear_static_preview_with_mode, LinearStaticPreviewRequest};
use open_pipe_stress_rule_check_runner as rule_check_runner;
use open_pipe_stress_rule_pack_document as rule_pack_document;
use open_pipe_stress_units::{catalog_definitions, UnitDefinition};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::menu::{AboutMetadataBuilder, CheckMenuItemBuilder, MenuBuilder, MenuItemBuilder, MenuItemKind, SubmenuBuilder};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;

const PROJECT_STORE_FILE: &str = "openpipestress-projects.sqlite3";

#[tauri::command]
// `blocking_save_file` may not execute on Tauri's main thread. The admission,
// the save dialog and the write run on a blocking worker, which leaves the
// native modal responsive.
async fn save_report_package(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<report_package_save::SaveCommandError>> {
    // Before the route is known, only the ingress layer refuses.
    let (mut request, mut lease) = decode_report_package_save(&registry, invoke.body(), invoke.headers())?;
    // The lease is held through the growth, admission (which may grow it,
    // W-18b route 010), the save dialog, the write, the route's one exit and
    // the response, except after a worker panic: its unwind drops the lease
    // moved into the worker, and the fixed worker-failure error leaves with
    // none. Every later outcome leaves through that exit
    // (`report_package_save::SaveRoute::exit`): route 010's refusals bounded,
    // whatever stage refused, and route 009's unchanged.
    let route = report_package_save::SaveRoute::of(&request);
    let (outcome, lease) = match grow_report_package_save_lease(&registry, &mut request, &mut lease) {
        Ok(()) => save_report_package_decoded(app, request, lease, registry.inner().clone()).await,
        Err(error) => (Err(error), Some(lease)),
    };
    let response = respond(route.exit(outcome));
    drop(lease);
    response
}

/// The save's arguments (the canonical texts and two structs of scalars),
/// moved out of the admitted body.
fn decode_report_package_save(
    registry: &SolveJobRegistry,
    body: &tauri::ipc::InvokeBody,
    headers: &tauri::http::HeaderMap,
) -> Result<(report_package_save::ReportPackageSaveRequest, memory_pool::Lease), solve_jobs::SolveJobError> {
    let (mut args, lease) = command_ingress::admit_body(registry, body, headers, "save_report_package", ArgsDecoding::Moved)?;
    let request = report_package_save::save_report_package_args(&mut args)?;
    drop(args);
    Ok((request, lease))
}

/// The evidence, the size caps and the priced parse of the texts, by which
/// the lease grows before any is parsed (DEL-08-01 Design
/// `report-package-current-results.md` §2.6 items 1-3), within the
/// per-invocation budget (`memory_pool::Lease::grow_to`). The growth is
/// route-aware (`report_package_save::ingress_lease_bytes`; W-18b, DEL-08-01
/// Design `report-user-release.md` §2.5, "The outer command"): route 010
/// refuses the exact texts before they are priced.
///
/// Route 009's optional run record (DEL-08-01 REQ-023) never refuses the
/// save: the raw body, record included, is admitted and capped as before,
/// but if the growth is refused while the request holds a record, the record
/// is dropped (admission then records the entry as not checked), the lease
/// shrinks by the share the raw ingress priced for its decoded text, never
/// below what the request's remaining texts hold, and the growth is asked
/// again; only that refusal refuses the save.
fn grow_report_package_save_lease(
    registry: &SolveJobRegistry,
    request: &mut report_package_save::ReportPackageSaveRequest,
    lease: &mut memory_pool::Lease,
) -> Result<(), CommandError<ReportPackageSaveCommandError>> {
    let growth = report_package_save::ingress_lease_bytes(request).map_err(CommandError::Command)?;
    let refusal = match lease.grow_to(lease.bytes().saturating_add(growth)) {
        Ok(()) => return Ok(()),
        Err(refusal) => refusal,
    };
    let Some(share) = request.drop_route_009_record_for_memory() else {
        return Err(CommandError::Ingress(registry.refuse(refusal)));
    };
    lease.shrink_to(lease.bytes().saturating_sub(share).max(request.texts_bytes()));
    lease.grow_to(lease.bytes().saturating_add(growth)).map_err(|refusal| CommandError::Ingress(registry.refuse(refusal)))
}

/// The save's ingress ([`decode_report_package_save`] and
/// [`grow_report_package_save_lease`]), as the command runs it, for its
/// regressions.
#[cfg(test)]
fn admit_report_package_save(
    registry: &SolveJobRegistry,
    body: &tauri::ipc::InvokeBody,
    headers: &tauri::http::HeaderMap,
) -> Result<(report_package_save::ReportPackageSaveRequest, memory_pool::Lease), CommandError<ReportPackageSaveCommandError>> {
    let (mut request, mut lease) = decode_report_package_save(registry, body, headers)?;
    grow_report_package_save_lease(registry, &mut request, &mut lease)?;
    Ok((request, lease))
}

/// Admission, the dialog and the write on a blocking worker, with the
/// command's lease (route 010 grows it) and the registry (its attested
/// solves); returns the lease so the outcome leaves the route's exit and the
/// response is serialized while it is held.
async fn save_report_package_decoded(
    app: AppHandle,
    request: report_package_save::ReportPackageSaveRequest,
    mut lease: memory_pool::Lease,
    registry: SolveJobRegistry,
) -> (Result<report_package_save::ReportPackageSaveReceipt, CommandError<ReportPackageSaveCommandError>>, Option<memory_pool::Lease>) {
    let info = app.package_info();
    let software = report_package_save::ExpectedSoftware { name: info.name.clone(), version: info.version.to_string() };
    tauri::async_runtime::spawn_blocking(move || {
        let mut lookup = library_store_lookup(&app);
        let custody = |job: &str| registry.custody_binding(job);
        let outcome = {
            let mut session = report_package_save::UserReleaseSession { registry: &registry, lease: &mut lease };
            // DEL-08-01 REQ-023: a published package's entry, kept in the
            // project store from the save's own outcome, or held by the
            // session under the holder the page presents while the store
            // does not hold the project.
            let held = app.state::<saved_package_entries::SessionHeldEntries>();
            let holder = request.saved_package_entry_holder.clone();
            let mut keep = |published: &saved_package_entries::PublishedPackage| {
                saved_package_entries::keep_or_hold_in(|| app_store_path(&app), &held, holder.as_deref(), published)
            };
            report_package_save::save_report_package_session(
                request,
                &software,
                &mut lookup,
                &custody,
                &mut session,
                |file_name| choose_report_package_save_path(&app, file_name),
                &mut keep,
            )
        };
        let outcome = outcome.map_err(|refusal| match refusal {
            report_package_save::SaveRefusal::Command(error) => CommandError::Command(error),
            report_package_save::SaveRefusal::Resource(refusal) => CommandError::Ingress(registry.refuse(refusal)),
        });
        (outcome, Some(lease))
    })
    .await
    .unwrap_or_else(|_| {
        (
            Err(CommandError::Command(ReportPackageSaveCommandError::bridge(format!(
                "{}: the save's worker did not complete; the destination may be unchanged.",
                report_package_save::WORKER_FAILED
            )))),
            None,
        )
    })
}

/// The file type the report package saves' chooser names: the file is a
/// report package, not the project's portable package (issue 509).
const REPORT_PACKAGE_FILE_TYPE: &str = "SWBPIPE Report Package";

fn choose_report_package_save_path(app: &AppHandle, file_name: &str) -> Option<Result<PathBuf, String>> {
    #[cfg(feature = "native-smoke")]
    if let Some(path) = native_smoke::take_chosen_path(app, "choose_report_package_save_path") {
        return Some(Ok(path));
    }
    app.dialog()
        .file()
        .set_file_name(file_name)
        .add_filter(REPORT_PACKAGE_FILE_TYPE, &["opsproj"])
        .blocking_save_file()
        .map(|selected| selected.into_path().map_err(|error| error.to_string()))
}

/// The save after argument decoding: the native admission
/// (`report_package_save::admit_report_package_in`, with the registry's
/// custody lookup for an exact-route request's native source binding, W-11),
/// then the save dialog and the atomic write. `choose` is the save dialog (a
/// counting seam in tests).
#[cfg(test)]
fn save_report_package_with_picker(
    request: report_package_save::ReportPackageSaveRequest,
    software: &report_package_save::ExpectedSoftware,
    lookup: &mut model_document_save::LibraryLookup<'_>,
    custody: &report_package_save::CustodyLookup<'_>,
    choose: impl FnOnce(&str) -> Option<Result<PathBuf, String>>,
) -> Result<report_package_save::ReportPackageSaveReceipt, ReportPackageSaveCommandError> {
    let admitted = report_package_save::admit_report_package_in(request, software, lookup, custody)?;
    report_package_save::save_admitted_report_package_in(admitted, custody, choose)
}

/// The local library store as Save Report Package reads it (W-18): opened
/// only when a library is first referenced, as `open_local_library` opens it,
/// with the identities trimmed as it normalizes them. A read error is an `Err`.
/// Save Model Document and Save Handoff read it within their memory instead
/// (`stored_model_document_export::StoreLibraryReads`).
fn library_store_lookup(app: &AppHandle) -> impl FnMut(&str, &str, &str) -> Result<Option<Value>, String> + '_ {
    let mut connection: Option<Connection> = None;
    move |project_id: &str, library_kind: &str, library_id: &str| {
        if connection.is_none() {
            connection = Some(open_project_store(&app_store_path(app)?)?.0);
        }
        let connection = connection.as_ref().expect("opened above");
        load_library(connection, project_id.trim(), library_kind.trim(), library_id.trim()).map(|row| row.map(|row| row.document))
    }
}

/// The bundled invented demo model and its design knowledge, compiled into the
/// binary (F-PIP-1: invented bundled fixtures only). The app starts on the demo;
/// any other model document reaches the session through `open_model_document_file`.
const BUNDLED_DEMO_MODEL: &str =
    include_str!("../../../../fixtures/product_preview/invented_demo_model.json");
const BUNDLED_DESIGN_KNOWLEDGE: &str =
    include_str!("../../../../fixtures/product_preview/invented_design_knowledge.json");

fn bundled_document(text: &str) -> Result<Value, String> {
    serde_json::from_str(text).map_err(|error| error.to_string())
}

/// Test-only reader for committed fixtures, resolved from this crate's manifest
/// directory rather than the process working directory.
#[cfg(test)]
fn read_fixture(file_name: &str) -> Result<Value, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/product_preview")
        .join(file_name);
    let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_str(&text).map_err(|error| error.to_string())
}

#[derive(Debug, Serialize)]
struct UnitCatalogResponse {
    schema_version: &'static str,
    catalog_id: &'static str,
    decision_basis: &'static str,
    calculation_basis: &'static str,
    storage_convention: &'static str,
    entry_count: usize,
    entries: Vec<UnitCatalogEntry>,
    boundary: UnitCatalogBoundary,
}

#[derive(Debug, Serialize)]
struct UnitCatalogEntry {
    unit_id: &'static str,
    symbol: &'static str,
    dimension_id: &'static str,
    canonical: bool,
    transform_kind: &'static str,
    factor_representation: &'static str,
    offset_representation: Option<&'static str>,
    provenance: &'static str,
    review_status: &'static str,
}

#[derive(Debug, Serialize)]
struct UnitCatalogBoundary {
    source: &'static str,
    protected_content_included: bool,
    private_project_data_included: bool,
    professional_approval_claimed: bool,
    code_compliance_claimed: bool,
}

fn unit_transform_kind(definition: &UnitDefinition) -> &'static str {
    if definition.canonical {
        "identity"
    } else {
        definition.transform_to_canonical.kind.as_schema_value()
    }
}

fn unit_catalog_entry(definition: UnitDefinition) -> UnitCatalogEntry {
    UnitCatalogEntry {
        unit_id: definition.id.catalog_id(),
        symbol: definition.symbol,
        dimension_id: definition.dimension.as_str(),
        canonical: definition.canonical,
        transform_kind: unit_transform_kind(&definition),
        factor_representation: definition.factor_representation,
        offset_representation: definition.offset_representation,
        provenance: definition.provenance.as_schema_value(),
        review_status: definition.review_status.as_schema_value(),
    }
}

fn desktop_unit_catalog() -> UnitCatalogResponse {
    let entries = catalog_definitions()
        .map(unit_catalog_entry)
        .collect::<Vec<_>>();
    UnitCatalogResponse {
        schema_version: "0.1.0",
        catalog_id: "unit-system:dec-018-si-dual-display",
        decision_basis: "DEC-018",
        calculation_basis: "si_canonical",
        storage_convention: "entered_units_preserved",
        entry_count: entries.len(),
        entries,
        boundary: UnitCatalogBoundary {
            source: "core/units open_pipe_stress_units catalog",
            protected_content_included: false,
            private_project_data_included: false,
            professional_approval_claimed: false,
            code_compliance_claimed: false,
        },
    }
}

#[derive(Debug, Serialize)]
struct StorageCapability {
    engine: &'static str,
    bundled: bool,
    fts5_available: bool,
    network_required: bool,
    daemon_required: bool,
    telemetry_enabled: bool,
    path_policy: &'static str,
    large_file_policy: &'static str,
    database_path: String,
    compile_options: Vec<String>,
    migration_framework: &'static str,
    migration_status: String,
    store_schema_version: i64,
    store_schema_target_version: i64,
    migrations_applied_on_open: Vec<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct LocalProjectSummary {
    project_id: String,
    project_name: String,
    database_path: String,
    storage_mode: &'static str,
    migration_status: String,
    migration_framework: &'static str,
    store_schema_version: i64,
    store_schema_target_version: i64,
    migrations_applied_on_open: Vec<String>,
    /// False: no project is search-indexed since store schema v14 retired the
    /// FTS sidecar. The field keeps the reply's shape.
    fts_indexed: bool,
    copied_external_files: bool,
    editor_intent_count: usize,
    proposal_count: usize,
    selected_review_target_count: usize,
    selected_review_target_ref: String,
    persisted_mechanics_result_count: usize,
    persisted_analysis_run_count: usize,
    persisted_analysis_run_ref: String,
    persisted_model_hash_count: usize,
    persisted_model_hash_ref: String,
    persisted_project_envelope_hash_count: usize,
    persisted_project_envelope_hash_ref: String,
    unit_round_trip_status: String,
    unit_round_trip_checked_ref_count: usize,
    unit_round_trip_signature: String,
    message: String,
}

#[derive(Debug, Serialize)]
struct LocalProjectIndexEntry {
    project_id: String,
    project_name: String,
    storage_mode: &'static str,
    created_at_unix: i64,
    updated_at_unix: i64,
}

#[derive(Debug, Serialize)]
struct LocalProjectEnvelope {
    summary: LocalProjectSummary,
    model: Value,
    editor_intents: Value,
    proposal: Value,
    selected_review_target: Value,
    mechanics_result: Value,
    analysis_run: Value,
    model_hash: Value,
    project_envelope_hash: Value,
    /// The document's version status (DEL-02-05 CLM-003): always `current` for an
    /// envelope the store returns, since every other version is refused.
    model_document_version: Value,
    /// Set at open when the stored run was withheld for its size
    /// (`mechanics_result` and `analysis_run` are then null); absent otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    stored_result_withheld: Option<StoredResultWithheld>,
    /// A save's or a create's reply: the name of the run the store holds for
    /// the project after the write (`stored_run_guard::StoredRunName`), computed
    /// from the stored texts; absent when it holds none, and on an open.
    #[serde(skip_serializing_if = "Option::is_none")]
    stored_run_name: Option<stored_run_guard::StoredRunName>,
}

/// A project's stored run (its result and analysis-run record) withheld at open
/// because a stored column exceeds [`solve_jobs::MAX_DISPLAYABLE_RESULT_BYTES`]
/// (RT-U4). Judged by the stored byte lengths before either column is loaded;
/// the stored row is never changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct StoredResultWithheld {
    code: &'static str,
    result_bytes: u64,
    analysis_run_bytes: u64,
    limit_bytes: u64,
}

impl StoredResultWithheld {
    /// The stored lengths, if either exceeds `limit`.
    pub(crate) fn over(result_bytes: u64, analysis_run_bytes: u64, limit: u64) -> Option<Self> {
        (result_bytes > limit || analysis_run_bytes > limit).then_some(Self {
            code: solve_jobs::STORED_RESULT_TOO_LARGE_CODE,
            result_bytes,
            analysis_run_bytes,
            limit_bytes: limit,
        })
    }

    /// The refusal of a save in place that would replace the withheld run with no result.
    pub(crate) fn save_refusal(&self, project_id: &str) -> String {
        format!(
            "{}: Not saved. Project `{}` holds a stored result of {} (its analysis-run record {}), above the desktop's display limit of {}, so it was not opened, and saving the project in place would replace it with no result. The stored result is kept unchanged. Model edits can be kept with File > Save Model Document…; a new solve within the limit replaces the stored result when the project is saved.",
            self.code,
            stored_read::shown(project_id),
            solve_jobs::display_size(self.result_bytes),
            solve_jobs::display_size(self.analysis_run_bytes),
            solve_jobs::display_size(self.limit_bytes)
        )
    }
}

/// The `save_local_project` request. Decoded by
/// [`SaveLocalProjectRequest::from_value`], which moves the documents it
/// carries out of the parsed body instead of rebuilding them.
#[derive(Debug)]
struct SaveLocalProjectRequest {
    project_id: String,
    project_name: String,
    model: Value,
    editor_intents: Value,
    proposal: Value,
    selected_review_target: Value,
    mechanics_result: Value,
    analysis_run: Value,
    model_hash: Value,
    project_envelope_hash: Value,
    /// The stored revision the user chose to Replace in the prompt, if any.
    /// See `refuse_unconfirmed_replacement`.
    confirmed_revision: Option<String>,
    /// The stored envelope hash value this session last opened or saved, sent
    /// when the session is that stored project (an ordinary save in place).
    expected_base: Option<String>,
    /// The stored run this session held for the project, by name
    /// (`stored_run_guard`): a save of another model with no result replaces
    /// the stored run only when it names it.
    held_run: Option<stored_run_guard::StoredRunName>,
}

impl SaveLocalProjectRequest {
    /// The serde semantics the derived decoding had (required `project_id`,
    /// `project_name` and `model`; every other field defaults to `null` or
    /// `None`; unknown fields ignored), with every field moved.
    fn from_value(value: Value) -> Result<Self, command_ingress::ArgsError> {
        let mut fields = command_ingress::Fields::of(value, "struct SaveLocalProjectRequest")?;
        Ok(Self {
            project_id: fields.required("project_id")?,
            project_name: fields.required("project_name")?,
            model: fields.required_value("model")?,
            editor_intents: fields.value_or_null("editor_intents"),
            proposal: fields.value_or_null("proposal"),
            selected_review_target: fields.value_or_null("selected_review_target"),
            mechanics_result: fields.value_or_null("mechanics_result"),
            analysis_run: fields.value_or_null("analysis_run"),
            model_hash: fields.value_or_null("model_hash"),
            project_envelope_hash: fields.value_or_null("project_envelope_hash"),
            confirmed_revision: fields.optional("confirmed_revision")?,
            expected_base: fields.optional("expected_base")?,
            held_run: fields.optional("held_run")?,
        })
    }
}

#[derive(Debug, Deserialize)]
struct SelectedReviewTarget {
    target_type: String,
    id: String,
}

fn app_store_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|error| error.to_string())?;
    fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    // DEC-101 persistence compatibility: the bundle identifier was renamed, and
    // the local data directory is keyed by it. Carry a store left under the
    // former identifier forward once. A failed carry-forward never blocks
    // startup: the product falls through to an empty store at the new location.
    if let Err(error) = carry_forward_legacy_project_store(&dir) {
        eprintln!("legacy project store was not carried forward: {error}");
    }
    Ok(dir.join(PROJECT_STORE_FILE))
}

/// The bundle identifier the product carried before the DEC-101 rename.
const LEGACY_BUNDLE_IDENTIFIER: &str = "org.openpipestress.technical-preview";
const STORE_SIDECAR_SUFFIXES: [&str; 2] = ["-wal", "-shm"];

fn store_sidecar_path(store: &Path, suffix: &str) -> PathBuf {
    let mut name = store.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// Pure decision over paths: the legacy store to copy from, or `None`.
/// `None` when the new location already holds a store (never overwritten),
/// when the new directory has no parent, when the new directory is itself the
/// legacy directory, or when no legacy store exists. The legacy directory is
/// the new directory's sibling named by the former identifier, so no platform
/// path is hard-coded.
fn legacy_project_store_source(new_dir: &Path) -> Option<PathBuf> {
    if new_dir.join(PROJECT_STORE_FILE).exists() {
        return None;
    }
    let legacy_dir = new_dir.parent()?.join(LEGACY_BUNDLE_IDENTIFIER);
    if legacy_dir == new_dir {
        return None;
    }
    let legacy_store = legacy_dir.join(PROJECT_STORE_FILE);
    legacy_store.is_file().then_some(legacy_store)
}

const CARRY_FORWARD_TEMPORARY_SUFFIX: &str = ".carry-forward-partial";

/// Carries a legacy store forward when `legacy_project_store_source` says so.
/// The legacy store is opened read-only and SQLite writes one consistent copy
/// with `VACUUM INTO` a temporary sibling, which is then renamed into place.
/// The read takes a proper lock, so a store in WAL mode (including one the
/// former app still has open) is carried with its committed, uncheckpointed
/// rows, and no sidecar file is ever copied. The legacy store is never moved,
/// deleted or modified, and its journal mode is not changed. A store already
/// at the new location is never overwritten. Returns whether a store was
/// carried forward.
fn carry_forward_legacy_project_store(new_dir: &Path) -> Result<bool, String> {
    let Some(legacy_store) = legacy_project_store_source(new_dir) else {
        return Ok(false);
    };
    let new_store = new_dir.join(PROJECT_STORE_FILE);
    let temporary = store_sidecar_path(&new_store, CARRY_FORWARD_TEMPORARY_SUFFIX);

    // Leftovers of a killed earlier attempt. No main store exists at the new
    // location (the decision function checked), so a temporary file or a
    // sidecar here is never user data, and a stale sidecar must not be paired
    // with the fresh main file.
    let mut leftovers = vec![temporary.clone()];
    for suffix in STORE_SIDECAR_SUFFIXES {
        leftovers.push(store_sidecar_path(&new_store, suffix));
        leftovers.push(store_sidecar_path(&temporary, suffix));
    }
    leftovers.push(store_sidecar_path(&temporary, "-journal"));
    for leftover in &leftovers {
        if leftover.exists() {
            fs::remove_file(leftover).map_err(|error| error.to_string())?;
        }
    }

    let outcome = (|| -> Result<(), String> {
        let legacy = Connection::open_with_flags(
            &legacy_store,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .map_err(|error| error.to_string())?;
        legacy
            .busy_timeout(std::time::Duration::from_secs(5))
            .map_err(|error| error.to_string())?;
        let target = temporary
            .to_str()
            .ok_or_else(|| "the new store path is not valid UTF-8".to_string())?;
        legacy
            .execute("VACUUM INTO ?1", [target])
            .map_err(|error| error.to_string())?;
        drop(legacy);
        if new_store.exists() {
            return Err("a store appeared at the new location during the copy".to_string());
        }
        fs::rename(&temporary, &new_store).map_err(|error| error.to_string())
    })();
    if let Err(error) = outcome {
        // Remove only what this attempt created; the legacy store and any store
        // at the new location are never touched.
        for leftover in &leftovers {
            if leftover != &store_sidecar_path(&new_store, "-wal")
                && leftover != &store_sidecar_path(&new_store, "-shm")
            {
                let _ = fs::remove_file(leftover);
            }
        }
        return Err(error);
    }
    Ok(true)
}

const STORE_SCHEMA_TARGET_VERSION: i64 = 15;
const STORE_MIGRATION_FRAMEWORK: &str = "versioned_sqlite_user_version_migration_ledger";

struct StoreMigration {
    version: i64,
    migration_id: &'static str,
    /// This build reads and writes the store correctly without the step. If
    /// the step fails it is rolled back and the open goes on at the version
    /// before it, with the step reported pending. The next open retries it.
    /// Any other step's failure refuses the open.
    deferrable: bool,
    apply: fn(&Connection) -> Result<(), String>,
}

#[derive(Debug, Clone, Serialize)]
struct StoreMigrationEvidence {
    migration_framework: &'static str,
    store_schema_version_before_open: i64,
    store_schema_version: i64,
    store_schema_target_version: i64,
    migrations_applied_on_open: Vec<String>,
    pending_migration_count: i64,
    migration_status: String,
}

fn store_migrations() -> Vec<StoreMigration> {
    vec![
        StoreMigration {
            version: 1,
            migration_id: "store-v1-base-project-and-fts-tables",
            deferrable: false,
            apply: migrate_v1_base_tables,
        },
        StoreMigration {
            version: 2,
            migration_id: "store-v2-editor-intents-column",
            deferrable: false,
            apply: |connection| {
                ensure_column(
                    connection,
                    "editor_intents_json",
                    "ALTER TABLE local_projects ADD COLUMN editor_intents_json TEXT NOT NULL DEFAULT '[]'",
                )
            },
        },
        StoreMigration {
            version: 3,
            migration_id: "store-v3-proposal-column",
            deferrable: false,
            apply: |connection| {
                ensure_column(
                    connection,
                    "proposal_json",
                    "ALTER TABLE local_projects ADD COLUMN proposal_json TEXT NOT NULL DEFAULT 'null'",
                )
            },
        },
        StoreMigration {
            version: 4,
            migration_id: "store-v4-selected-review-target-column",
            deferrable: false,
            apply: |connection| {
                ensure_column(
                    connection,
                    "selected_review_target_json",
                    "ALTER TABLE local_projects ADD COLUMN selected_review_target_json TEXT NOT NULL DEFAULT 'null'",
                )
            },
        },
        StoreMigration {
            version: 5,
            migration_id: "store-v5-mechanics-result-column",
            deferrable: false,
            apply: |connection| {
                ensure_column(
                    connection,
                    "mechanics_result_json",
                    "ALTER TABLE local_projects ADD COLUMN mechanics_result_json TEXT NOT NULL DEFAULT 'null'",
                )
            },
        },
        StoreMigration {
            version: 6,
            migration_id: "store-v6-analysis-run-column",
            deferrable: false,
            apply: |connection| {
                ensure_column(
                    connection,
                    "analysis_run_json",
                    "ALTER TABLE local_projects ADD COLUMN analysis_run_json TEXT NOT NULL DEFAULT 'null'",
                )
            },
        },
        StoreMigration {
            version: 7,
            migration_id: "store-v7-model-hash-column",
            deferrable: false,
            apply: |connection| {
                ensure_column(
                    connection,
                    "model_hash_json",
                    "ALTER TABLE local_projects ADD COLUMN model_hash_json TEXT NOT NULL DEFAULT 'null'",
                )
            },
        },
        StoreMigration {
            version: 8,
            migration_id: "store-v8-project-envelope-hash-column",
            deferrable: false,
            apply: |connection| {
                ensure_column(
                    connection,
                    "project_envelope_hash_json",
                    "ALTER TABLE local_projects ADD COLUMN project_envelope_hash_json TEXT NOT NULL DEFAULT 'null'",
                )
            },
        },
        // Evidence-only ledger of applied model-document migrations (DEC-019).
        // The model-document schema *version* authority stays in-document.
        StoreMigration {
            version: 9,
            migration_id: "store-v9-model-document-migration-ledger-column",
            deferrable: false,
            apply: |connection| {
                ensure_column(
                    connection,
                    "model_migration_ledger_json",
                    "ALTER TABLE local_projects ADD COLUMN model_migration_ledger_json TEXT NOT NULL DEFAULT '[]'",
                )
            },
        },
        // Local, user-controlled rule-pack documents (Phase C2). Private rule
        // packs stay in this local store and are never committed to the
        // repository or transmitted (OPS-K-PRIV-1).
        StoreMigration {
            version: 10,
            migration_id: "store-v10-local-rule-packs-table",
            deferrable: false,
            apply: |connection| {
                connection
                    .execute_batch(
                        "
                        CREATE TABLE IF NOT EXISTS local_rule_packs (
                            project_id TEXT NOT NULL,
                            rule_pack_id TEXT NOT NULL,
                            document_json TEXT NOT NULL,
                            created_at_unix INTEGER NOT NULL,
                            updated_at_unix INTEGER NOT NULL,
                            PRIMARY KEY (project_id, rule_pack_id)
                        );
                        ",
                    )
                    .map_err(|error| error.to_string())
            },
        },
        // Local, user-controlled imported private libraries (Phase C3). Only
        // accepted (PRIVATE_LOCAL_ONLY) material/section/component imports are
        // written here; suspected-protected or blocked imports are never
        // stored. Private libraries stay in this local store and are never
        // committed to the repository or transmitted (OPS-K-PRIV-1, PRD §13.5).
        StoreMigration {
            version: 11,
            migration_id: "store-v11-local-libraries-table",
            deferrable: false,
            apply: |connection| {
                connection
                    .execute_batch(
                        "
                        CREATE TABLE IF NOT EXISTS local_libraries (
                            project_id TEXT NOT NULL,
                            library_kind TEXT NOT NULL,
                            library_id TEXT NOT NULL,
                            document_json TEXT NOT NULL,
                            created_at_unix INTEGER NOT NULL,
                            updated_at_unix INTEGER NOT NULL,
                            PRIMARY KEY (project_id, library_kind, library_id)
                        );
                        ",
                    )
                    .map_err(|error| error.to_string())
            },
        },
        // Named immutable model states and their labels (W-12 S1, DEL-14-01
        // Design `desktop-states-runs-comparison.md` §2).
        StoreMigration {
            version: 12,
            migration_id: "store-v12-model-states-tables",
            deferrable: false,
            apply: model_states::migrate_v12_model_states,
        },
        // Analysis runs recorded against model states, and their labels (W-12
        // S2, the same design §3).
        StoreMigration {
            version: 13,
            migration_id: "store-v13-analysis-runs-tables",
            deferrable: false,
            apply: analysis_runs::migrate_v13_analysis_runs,
        },
        // The FTS sidecar v1 created is retired (RT-U4). No product reader
        // queried it, and saves no longer write it. Deferrable: this build
        // never touches the table, so a store left at v13 with it is read and
        // written correctly.
        StoreMigration {
            version: 14,
            migration_id: "store-v14-retire-project-fts-sidecar",
            deferrable: true,
            apply: migrate_v14_retire_project_fts,
        },
        // The project's saved-package entries (DEL-08-01 REQ-023, DEL-02-05
        // REQ-039): the record that a report package was saved from it.
        StoreMigration {
            version: 15,
            migration_id: "store-v15-saved-package-entries-table",
            deferrable: false,
            apply: saved_package_entries::migrate_v15_saved_package_entries,
        },
    ]
}

/// Drops `local_project_fts` and with it FTS5's shadow tables (`_data`,
/// `_idx`, `_content`, `_docsize`, `_config`). Their pages go to SQLite's
/// freelist; nothing is vacuumed. No canonical table or column is touched.
fn migrate_v14_retire_project_fts(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch("DROP TABLE IF EXISTS local_project_fts;")
        .map_err(|error| error.to_string())
}

fn migrate_v1_base_tables(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(
            "
            CREATE TABLE IF NOT EXISTS local_projects (
                project_id TEXT PRIMARY KEY,
                project_name TEXT NOT NULL,
                model_json TEXT NOT NULL,
                created_at_unix INTEGER NOT NULL,
                updated_at_unix INTEGER NOT NULL
            );
            CREATE VIRTUAL TABLE IF NOT EXISTS local_project_fts USING fts5(
                project_id UNINDEXED,
                project_name,
                model_text
            );
            ",
        )
        .map_err(|error| error.to_string())
}

fn store_user_version(connection: &Connection) -> Result<i64, String> {
    connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| error.to_string())
}

fn open_project_store(path: &Path) -> Result<(Connection, StoreMigrationEvidence), String> {
    let connection = Connection::open(path).map_err(|error| error.to_string())?;
    // A second writer waits this long for the store's write lock, then fails
    // visibly ("database is locked") rather than writing.
    connection
        .busy_timeout(std::time::Duration::from_secs(5))
        .map_err(|error| error.to_string())?;
    let migration = apply_store_migrations(&connection)?;
    Ok((connection, migration))
}

/// One current store version: a store whose `user_version` is above this build's
/// target was written by a newer build. It is refused by name before anything
/// is written (no pragma that writes, no migration), never opened as current.
fn refuse_newer_store(version: i64) -> Result<(), String> {
    refuse_store_newer_than(version, STORE_SCHEMA_TARGET_VERSION)
}

/// [`refuse_newer_store`] for a build whose target is `target`.
fn refuse_store_newer_than(version: i64, target: i64) -> Result<(), String> {
    if version > target {
        return Err(format!(
            "STORE-SCHEMA-NEWER: the local project store is at store schema v{version}, newer than this build's v{target}; it was written by a newer SWBPIPE build. Nothing was read or written; open it with that build."
        ));
    }
    Ok(())
}

// Each migration step is idempotent (IF NOT EXISTS / column probes), so legacy
// stores written before the user_version ledger existed reconcile cleanly from
// version 0 without data loss.
fn apply_store_migrations(connection: &Connection) -> Result<StoreMigrationEvidence, String> {
    apply_store_migrations_to(connection, STORE_SCHEMA_TARGET_VERSION, &store_migrations())
}

/// [`apply_store_migrations`] for a build whose target is `target` and whose
/// steps are `migrations` (tests open a store as an older build would, or with
/// a step that fails).
fn apply_store_migrations_to(
    connection: &Connection,
    target: i64,
    migrations: &[StoreMigration],
) -> Result<StoreMigrationEvidence, String> {
    refuse_store_newer_than(store_user_version(connection)?, target)?;
    connection
        .execute_batch(
            "
            PRAGMA foreign_keys = ON;
            PRAGMA journal_mode = WAL;
            ",
        )
        .map_err(|error| error.to_string())?;
    let version_before = store_user_version(connection)?;
    let mut migrations_applied = Vec::new();
    let mut deferred = None;
    for migration in migrations {
        if migration.version > version_before {
            match apply_store_migration(connection, migration) {
                Ok(()) => migrations_applied.push(migration.migration_id.to_string()),
                Err(error) if migration.deferrable => {
                    deferred = Some((migration.migration_id, error));
                    break;
                }
                Err(error) => return Err(error),
            }
        }
    }
    let version_after = store_user_version(connection)?;
    let migration_status = match deferred {
        Some((migration_id, error)) => format!(
            "migration_pending_store_schema_v{version_after}_of_v{target}: {migration_id} failed and was rolled back ({error}); the store stays at v{version_after} and the next open retries it"
        ),
        None if migrations_applied.is_empty() => {
            format!("current_store_schema_v{version_after}_no_pending_migrations")
        }
        None => format!("migrated_on_open_store_schema_v{version_before}_to_v{version_after}"),
    };
    Ok(StoreMigrationEvidence {
        migration_framework: STORE_MIGRATION_FRAMEWORK,
        store_schema_version_before_open: version_before,
        store_schema_version: version_after,
        store_schema_target_version: target,
        migrations_applied_on_open: migrations_applied,
        pending_migration_count: target - version_after,
        migration_status,
    })
}

/// One step and its `user_version` in one write transaction (BEGIN
/// IMMEDIATE ... COMMIT): both commit or, on any failure (the step's, the
/// pragma's or the commit's), neither does.
fn apply_store_migration(connection: &Connection, migration: &StoreMigration) -> Result<(), String> {
    let transaction = rusqlite::Transaction::new_unchecked(connection, rusqlite::TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())?;
    (migration.apply)(&transaction)?;
    transaction
        .pragma_update(None, "user_version", migration.version)
        .map_err(|error| error.to_string())?;
    transaction.commit().map_err(|error| error.to_string())
}

fn ensure_column(
    connection: &Connection,
    column_name: &str,
    alter_sql: &str,
) -> Result<(), String> {
    let mut statement = connection
        .prepare("PRAGMA table_info(local_projects)")
        .map_err(|error| error.to_string())?;
    let column_names = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    if !column_names.iter().any(|name| name == column_name) {
        connection
            .execute(alter_sql, [])
            .map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn sqlite_compile_options(connection: &Connection) -> Result<Vec<String>, String> {
    let mut statement = connection
        .prepare("PRAGMA compile_options")
        .map_err(|error| error.to_string())?;
    let options = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    Ok(options)
}

fn fts5_available(connection: &Connection) -> bool {
    connection
        .execute_batch(
            "
            CREATE VIRTUAL TABLE IF NOT EXISTS temp.openpipestress_fts_probe USING fts5(value);
            DROP TABLE temp.openpipestress_fts_probe;
            ",
        )
        .is_ok()
}

fn now_unix_seconds() -> Result<i64, String> {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?;
    Ok(duration.as_secs() as i64)
}

fn project_name_from_model(model: &Value) -> String {
    model
        .get("project")
        .and_then(|project| project.get("name"))
        .and_then(Value::as_str)
        .filter(|name| !name.trim().is_empty())
        .unwrap_or("Untitled SWBPIPE Project")
        .trim()
        .to_string()
}

fn project_id_from_model(model: &Value) -> String {
    model
        .get("project")
        .and_then(|project| project.get("id"))
        .and_then(Value::as_str)
        .filter(|id| !id.trim().is_empty())
        .unwrap_or("project:untitled-local")
        .trim()
        .to_string()
}

/// Write one project row (unguarded). Used by tests, the
/// packaged self-test and the smoke harness; the app's commands write through
/// `guarded_write_project_rows` on their own `BEGIN IMMEDIATE` transaction.
fn upsert_project(
    connection: &mut Connection,
    project_id: &str,
    project_name: &str,
    model: &Value,
    editor_intents: &Value,
    proposal: &Value,
    selected_review_target: &Value,
    mechanics_result: &Value,
    analysis_run: &Value,
    model_hash: &Value,
    project_envelope_hash: &Value,
) -> Result<(), String> {
    let transaction = immediate_transaction(connection)?;
    write_project_rows(&transaction, project_id, project_name, model, editor_intents, proposal, selected_review_target,
        mechanics_result, analysis_run, model_hash, project_envelope_hash)?;
    transaction.commit().map_err(|error| error.to_string())
}

/// The replacement check and the write, on a transaction the caller opened
/// with `BEGIN IMMEDIATE` (HELP_HUMAN rulings 2026-10-10). The store's write lock
/// is held from before the caller's preparation reads through the check and the
/// write, so two writers (two windows or processes) cannot both pass the check
/// for the same id: the second waits, then sees the first's row and is refused.
/// [`guarded_write_project_rows_naming`] with no named run, unmetered (tests).
#[cfg(test)]
fn guarded_write_project_rows(
    transaction: &rusqlite::Transaction<'_>,
    confirmed_revision: Option<&str>,
    expected_base: Option<&str>,
    project_id: &str,
    project_name: &str,
    model: &Value,
    editor_intents: &Value,
    proposal: &Value,
    selected_review_target: &Value,
    mechanics_result: &Value,
    analysis_run: &Value,
    model_hash: &Value,
    project_envelope_hash: &Value,
) -> Result<(), String> {
    guarded_write_project_rows_naming(transaction, confirmed_revision, expected_base, None, &stored_read::UnmeteredReadMemory, project_id, project_name, model,
        editor_intents, proposal, selected_review_target, mechanics_result, analysis_run, model_hash, project_envelope_hash).map(|_| ())
}

/// The replacement check, the stored-run rule (`stored_run_guard`: the request's
/// model text is made first, and compared under `memory`; `held_run` is the run
/// the request names) and the write; then the name of the run the store holds
/// after the write, from the stored texts (none when it holds none).
#[allow(clippy::too_many_arguments)]
fn guarded_write_project_rows_naming(
    transaction: &rusqlite::Transaction<'_>,
    confirmed_revision: Option<&str>,
    expected_base: Option<&str>,
    held_run: Option<&stored_run_guard::StoredRunName>,
    memory: &dyn stored_read::ReadMemory,
    project_id: &str,
    project_name: &str,
    model: &Value,
    editor_intents: &Value,
    proposal: &Value,
    selected_review_target: &Value,
    mechanics_result: &Value,
    analysis_run: &Value,
    model_hash: &Value,
    project_envelope_hash: &Value,
) -> Result<Option<stored_run_guard::StoredRunName>, String> {
    refuse_unconfirmed_replacement(transaction, project_id, confirmed_revision, expected_base)?;
    let model_json = serde_json::to_string(model).map_err(|error| error.to_string())?;
    stored_run_guard::refuse_dropping_stored_run(transaction, project_id, mechanics_result, analysis_run, stored_run_guard::RequestModel::Text { value: model, text: &model_json },
        held_run, solve_jobs::MAX_DISPLAYABLE_RESULT_BYTES, memory)?;
    write_project_texts_of(transaction, project_id, project_name, &model_json, editor_intents, proposal, selected_review_target,
        mechanics_result, analysis_run, model_hash, project_envelope_hash)?;
    stored_run_guard::stored_run_name(transaction, project_id)
}

fn immediate_transaction(connection: &mut Connection) -> Result<rusqlite::Transaction<'_>, String> {
    connection
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|error| error.to_string())
}

fn write_project_rows(
    transaction: &rusqlite::Transaction<'_>,
    project_id: &str,
    project_name: &str,
    model: &Value,
    editor_intents: &Value,
    proposal: &Value,
    selected_review_target: &Value,
    mechanics_result: &Value,
    analysis_run: &Value,
    model_hash: &Value,
    project_envelope_hash: &Value,
) -> Result<(), String> {
    let model_json = serde_json::to_string(model).map_err(|error| error.to_string())?;
    write_project_texts_of(transaction, project_id, project_name, &model_json, editor_intents, proposal, selected_review_target,
        mechanics_result, analysis_run, model_hash, project_envelope_hash)
}

/// [`write_project_rows`] with the model's text already made.
#[allow(clippy::too_many_arguments)]
fn write_project_texts_of(
    transaction: &rusqlite::Transaction<'_>,
    project_id: &str,
    project_name: &str,
    model_json: &str,
    editor_intents: &Value,
    proposal: &Value,
    selected_review_target: &Value,
    mechanics_result: &Value,
    analysis_run: &Value,
    model_hash: &Value,
    project_envelope_hash: &Value,
) -> Result<(), String> {
    let editor_intents_json =
        serde_json::to_string(editor_intents).map_err(|error| error.to_string())?;
    let proposal_json = serde_json::to_string(proposal).map_err(|error| error.to_string())?;
    let selected_review_target_json =
        serde_json::to_string(selected_review_target).map_err(|error| error.to_string())?;
    let mechanics_result_json =
        serde_json::to_string(mechanics_result).map_err(|error| error.to_string())?;
    let analysis_run_json =
        serde_json::to_string(analysis_run).map_err(|error| error.to_string())?;
    let model_hash_json = serde_json::to_string(model_hash).map_err(|error| error.to_string())?;
    let project_envelope_hash_json =
        serde_json::to_string(project_envelope_hash).map_err(|error| error.to_string())?;
    let texts = ProjectTexts {
        model_json,
        editor_intents_json: &editor_intents_json,
        proposal_json: &proposal_json,
        selected_review_target_json: &selected_review_target_json,
        mechanics_result_json: &mechanics_result_json,
        analysis_run_json: &analysis_run_json,
        model_hash_json: &model_hash_json,
        project_envelope_hash_json: &project_envelope_hash_json,
    };
    upsert_project_texts(transaction, project_id, project_name, &texts, now_unix_seconds()?).map_err(|error| error.to_string())
}

/// A project row's stored texts: each slot's `serde_json::to_string`, as
/// [`write_project_rows`] writes them (the native Save Project,
/// `native_persistence`, writes the result and record slots from the held
/// result in the same forms).
pub(crate) struct ProjectTexts<'t> {
    pub(crate) model_json: &'t str,
    pub(crate) editor_intents_json: &'t str,
    pub(crate) proposal_json: &'t str,
    pub(crate) selected_review_target_json: &'t str,
    pub(crate) mechanics_result_json: &'t str,
    pub(crate) analysis_run_json: &'t str,
    pub(crate) model_hash_json: &'t str,
    pub(crate) project_envelope_hash_json: &'t str,
}

/// The project row, from its texts, at `now` (unix seconds): its upsert.
/// SQLite's own errors are returned as they are, so a caller can name a row
/// SQLite refused as too big.
pub(crate) fn upsert_project_texts(
    transaction: &rusqlite::Transaction<'_>,
    project_id: &str,
    project_name: &str,
    texts: &ProjectTexts<'_>,
    now: i64,
) -> Result<(), rusqlite::Error> {
    let ProjectTexts {
        model_json,
        editor_intents_json,
        proposal_json,
        selected_review_target_json,
        mechanics_result_json,
        analysis_run_json,
        model_hash_json,
        project_envelope_hash_json,
    } = *texts;
    transaction
        .execute(
            "
            INSERT INTO local_projects (project_id, project_name, model_json, editor_intents_json, proposal_json, selected_review_target_json, mechanics_result_json, analysis_run_json, model_hash_json, project_envelope_hash_json, created_at_unix, updated_at_unix)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11)
            ON CONFLICT(project_id) DO UPDATE SET
                project_name = excluded.project_name,
                model_json = excluded.model_json,
                editor_intents_json = excluded.editor_intents_json,
                proposal_json = excluded.proposal_json,
                selected_review_target_json = excluded.selected_review_target_json,
                mechanics_result_json = excluded.mechanics_result_json,
                analysis_run_json = excluded.analysis_run_json,
                model_hash_json = excluded.model_hash_json,
                project_envelope_hash_json = excluded.project_envelope_hash_json,
                updated_at_unix = excluded.updated_at_unix
            ",
            params![
                project_id,
                project_name,
                model_json,
                editor_intents_json,
                proposal_json,
                selected_review_target_json,
                mechanics_result_json,
                analysis_run_json,
                model_hash_json,
                project_envelope_hash_json,
                now
            ],
        )?;
    Ok(())
}

/// Issue 519: the refusal of a save that asks the store to keep the stored
/// proposal (`keepStoredProposal`, `keep_stored_proposal` in the plain save's
/// request) when it cannot: a value other than `true`, a request carrying a
/// proposal or an envelope hash of its own, a create, or no stored project.
/// Nothing is written.
pub(crate) const STORED_PROPOSAL_KEEP_REFUSED: &str = "STORED-PROPOSAL-KEEP-REFUSED";

/// Issue 519: a save's keep-stored-proposal member, closed: present and
/// `true`, or absent. A save keeping the stored proposal is an unconfirmed
/// save in place that carries no proposal of its own; a create has nothing
/// stored to keep, and a Replace (`confirmed_revision`) never keeps it, so it
/// is refused here, before the stored revision is read.
/// `proposal` is the request's proposal as sent (absent or `null` is none).
pub(crate) fn keep_stored_proposal(member: &str, value: Option<Value>, create: bool, proposal: Option<&Value>, confirmed_revision: Option<&str>) -> Result<bool, String> {
    let kind = |value: &Value| match value {
        Value::Null => "null",
        Value::Bool(_) => "false",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "an array",
        Value::Object(_) => "an object",
    };
    match value {
        None => Ok(false),
        Some(Value::Bool(true)) if create => Err(format!(
            "{STORED_PROPOSAL_KEEP_REFUSED}: `{member}` keeps a stored project's proposal in a save in place; a create has no stored proposal to keep. Nothing was saved."
        )),
        Some(Value::Bool(true)) if proposal.is_some_and(|proposal| !proposal.is_null()) => Err(format!(
            "{STORED_PROPOSAL_KEEP_REFUSED}: a save with `{member}` carries no proposal of its own; this one carries both. Nothing was saved."
        )),
        Some(Value::Bool(true)) if confirmed_revision.is_some() => Err(format!(
            "{STORED_PROPOSAL_KEEP_REFUSED}: a save with `{member}` cannot confirm replacing the stored project; Replace does not keep the stored proposal. Nothing was saved."
        )),
        Some(Value::Bool(true)) => Ok(true),
        Some(other) => Err(format!("{STORED_PROPOSAL_KEEP_REFUSED}: `{member}` is true or absent; it was {}. Nothing was saved.", kind(&other))),
    }
}

/// Issue 519: the stored proposal a save keeps, read in the save's own
/// transaction: its text as stored, never rewritten, and JavaScript's reading
/// of it (each number as the webview reads it), which the envelope hash is
/// computed over, as every open verifies it (the webview's recomputation and
/// the native reopen's findings alike). The value is read only for the hash
/// and the summary's count; no reply carries it. It lives under the command's
/// own reservations, made before each step: SQLite's copy of the value, the
/// loaded text, its parse at the ingress prescan's bound
/// ([`stored_read::parse_bytes`]) and the canonical writer's key-order scratch
/// while the hash is computed over it.
pub(crate) struct KeptProposal {
    pub(crate) text: String,
    pub(crate) value: Value,
    _reservations: [stored_read::ReadReservation; 4],
}

pub(crate) fn read_kept_proposal(transaction: &rusqlite::Transaction<'_>, project_id: &str, memory: &dyn stored_read::ReadMemory) -> Result<KeptProposal, String> {
    let length: Option<i64> = transaction
        .query_row("SELECT octet_length(proposal_json) FROM local_projects WHERE project_id = ?1", params![project_id], |row| row.get(0))
        .optional()
        .map_err(|error| stored_read::sql_error(&error))?;
    let Some(length) = length else {
        return Err(format!(
            "{STORED_PROPOSAL_KEEP_REFUSED}: project `{}` is not stored, so it has no stored proposal to keep. Nothing was saved.",
            stored_read::shown(project_id)
        ));
    };
    let refused = |what: &str, why: String| format!("{STORED_PROPOSAL_KEEP_REFUSED}: project `{}`'s stored proposal {what} ({why}). Nothing was saved.", stored_read::shown(project_id));
    let sqlite = stored_read::reserve_sqlite_value(memory, "the stored proposal's text", length).map_err(|why| refused("could not be read", why))?;
    let bytes = u64::try_from(length).unwrap_or(0);
    let loaded = memory.reserve("the stored proposal's text", stored_read::loaded_text_bytes(bytes)).map_err(|why| refused("could not be read", why))?;
    let text: String = transaction
        .query_row("SELECT proposal_json FROM local_projects WHERE project_id = ?1", params![project_id], |row| row.get(0))
        .map_err(|error| stored_read::sql_error(&error))?;
    let parse = stored_read::parse_bytes(&text).map_err(|why| refused("is not JSON this app reads", why))?;
    let parsed = memory.reserve("parsing the stored proposal", parse).map_err(|why| refused("could not be read", why))?;
    let mut value = serde_json::from_str::<Value>(&text).map_err(|error| refused("is not JSON this app reads", stored_read::json_error(&error)))?;
    crate::analysis_run_v03_build::js_numbers(&mut value);
    let scratch = memory
        .reserve("hashing the stored proposal", crate::analysis_run_v03_build::sort_scratch_bytes(&value))
        .map_err(|why| refused("could not be read", why))?;
    Ok(KeptProposal { text, value, _reservations: [sqlite, loaded, parsed, scratch] })
}

/// The project row's update for a save that keeps the stored proposal: every
/// column [`upsert_project_texts`] writes except `proposal_json`, which the
/// statement does not name, so its stored text is left exactly as it is.
/// `texts.proposal_json` is not written. The row must exist.
pub(crate) fn update_project_texts_keeping_proposal(
    transaction: &rusqlite::Transaction<'_>,
    project_id: &str,
    project_name: &str,
    texts: &ProjectTexts<'_>,
    now: i64,
) -> Result<(), rusqlite::Error> {
    let ProjectTexts { model_json, editor_intents_json, proposal_json: _, selected_review_target_json, mechanics_result_json, analysis_run_json, model_hash_json, project_envelope_hash_json } = *texts;
    let changed = transaction.execute(
        "
        UPDATE local_projects SET
            project_name = ?2,
            model_json = ?3,
            editor_intents_json = ?4,
            selected_review_target_json = ?5,
            mechanics_result_json = ?6,
            analysis_run_json = ?7,
            model_hash_json = ?8,
            project_envelope_hash_json = ?9,
            updated_at_unix = ?10
        WHERE project_id = ?1
        ",
        params![project_id, project_name, model_json, editor_intents_json, selected_review_target_json, mechanics_result_json, analysis_run_json, model_hash_json, project_envelope_hash_json, now],
    )?;
    if changed == 1 {
        Ok(())
    } else {
        Err(rusqlite::Error::QueryReturnedNoRows)
    }
}

/// The row write of a save: the upsert, or with a kept stored proposal the
/// update that leaves `proposal_json` as stored.
pub(crate) fn write_project_texts(
    transaction: &rusqlite::Transaction<'_>,
    project_id: &str,
    project_name: &str,
    texts: &ProjectTexts<'_>,
    now: i64,
    keep_stored_proposal: bool,
) -> Result<(), rusqlite::Error> {
    if keep_stored_proposal {
        update_project_texts_keeping_proposal(transaction, project_id, project_name, texts, now)
    } else {
        upsert_project_texts(transaction, project_id, project_name, texts, now)
    }
}

/// `computeProjectEnvelopeHash`'s evidence for the plain save that keeps the
/// stored proposal: the payload hash over the request's members and the
/// stored proposal as read, in RFC 8785's order and forms.
fn kept_proposal_envelope_hash(
    model: &Value,
    editor_intents: &Value,
    proposal: &Value,
    selected_review_target: &Value,
    mechanics_result: &Value,
    analysis_run: &Value,
    model_hash: &Value,
) -> Value {
    use crate::analysis_run_v03_build::{Sink, Style, Writer};
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    let members: [(&str, &Value); 7] = [
        ("analysis_run", analysis_run),
        ("editor_intents", editor_intents),
        ("mechanics_result", mechanics_result),
        ("model", model),
        ("model_hash", model_hash),
        ("proposal", proposal),
        ("selected_review_target", selected_review_target),
    ];
    for (index, (key, value)) in members.into_iter().enumerate() {
        hasher.put(if index == 0 { b"{\"" } else { b",\"" });
        hasher.put(key.as_bytes());
        hasher.put(b"\":");
        Writer::new(&mut hasher, Style::Canonical).value(value);
    }
    hasher.put(b"}");
    json!({
        "algorithm": "sha256",
        "canonicalization": "rfc8785_jcs",
        "payload_scope": "project_envelope_payload",
        "payload_excludes": "storage_summary_and_envelope_hash_carrier_fields",
        "payload_ref": model.pointer("/project/id").cloned().unwrap_or(Value::Null),
        "value": format!("sha256:{}", crate::analysis_run_v03_build::hex(&hasher.finalize())),
        "hash_status": "computed_local_preview"
    })
}

struct StoredProjectRecord {
    project_id: String,
    project_name: String,
    model: Value,
    editor_intents: Value,
    proposal: Value,
    selected_review_target: Value,
    mechanics_result: Value,
    analysis_run: Value,
    model_hash: Value,
    project_envelope_hash: Value,
    /// Set when the stored run was withheld for its size: `mechanics_result`
    /// and `analysis_run` are then null and were never loaded.
    withheld: Option<StoredResultWithheld>,
}

fn load_project(
    connection: &Connection,
    project_id: Option<&str>,
) -> Result<Option<StoredProjectRecord>, String> {
    load_project_within(connection, project_id, solve_jobs::MAX_DISPLAYABLE_RESULT_BYTES)
}

/// [`load_project`] with the displayable-result limit given (tests lower it).
/// The stored run's columns are compared by their stored byte lengths
/// (`octet_length`) in the query itself; above `limit` the query returns
/// `null` in their place, so their bytes are never loaded.
fn load_project_within(
    connection: &Connection,
    project_id: Option<&str>,
    limit: u64,
) -> Result<Option<StoredProjectRecord>, String> {
    let limit_sql = i64::try_from(limit).unwrap_or(i64::MAX);
    type StoredRow = (
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        String,
        i64,
        i64,
    );
    fn stored_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<StoredRow> {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, String>(4)?,
            row.get::<_, String>(5)?,
            row.get::<_, String>(6)?,
            row.get::<_, String>(7)?,
            row.get::<_, String>(8)?,
            row.get::<_, String>(9)?,
            row.get::<_, i64>(10)?,
            row.get::<_, i64>(11)?,
        ))
    }
    let row = match project_id {
        Some(id) => connection
            .query_row(
                &format!(
                    "SELECT {STORED_PROJECT_COLUMNS} FROM local_projects WHERE project_id = ?1"
                ),
                params![id, limit_sql],
                stored_row,
            )
            .optional()
            .map_err(|error| error.to_string())?,
        None => connection
            .query_row(
                &format!(
                    "SELECT {STORED_PROJECT_COLUMNS} FROM local_projects ORDER BY updated_at_unix DESC, project_id ASC LIMIT 1"
                )
                .replace("?2", "?1"),
                params![limit_sql],
                stored_row,
            )
            .optional()
            .map_err(|error| error.to_string())?,
    };
    row.map(
        |(
            id,
            name,
            model_json,
            editor_intents_json,
            proposal_json,
            selected_review_target_json,
            mechanics_result_json,
            analysis_run_json,
            model_hash_json,
            project_envelope_hash_json,
            result_length,
            run_length,
        )| {
            let length = |value: i64| u64::try_from(value).unwrap_or(0);
            let withheld = StoredResultWithheld::over(length(result_length), length(run_length), limit);
            let model =
                serde_json::from_str::<Value>(&model_json).map_err(|error| error.to_string())?;
            let editor_intents = serde_json::from_str::<Value>(&editor_intents_json)
                .map_err(|error| error.to_string())?;
            let proposal =
                serde_json::from_str::<Value>(&proposal_json).map_err(|error| error.to_string())?;
            let selected_review_target =
                serde_json::from_str::<Value>(&selected_review_target_json)
                    .map_err(|error| error.to_string())?;
            let mechanics_result = serde_json::from_str::<Value>(&mechanics_result_json)
                .map_err(|error| error.to_string())?;
            let analysis_run = serde_json::from_str::<Value>(&analysis_run_json)
                .map_err(|error| error.to_string())?;
            let model_hash = serde_json::from_str::<Value>(&model_hash_json)
                .map_err(|error| error.to_string())?;
            let project_envelope_hash = serde_json::from_str::<Value>(&project_envelope_hash_json)
                .map_err(|error| error.to_string())?;
            Ok(StoredProjectRecord {
                project_id: id,
                project_name: name,
                model,
                editor_intents,
                proposal,
                selected_review_target,
                mechanics_result,
                analysis_run,
                model_hash,
                project_envelope_hash,
                withheld,
            })
        },
    )
    .transpose()
}

/// The stored project columns `load_project_within` reads, with `?2` the
/// displayable-result limit: the stored run's two columns read `null` when
/// either one's stored length exceeds it, and their lengths follow.
const STORED_PROJECT_COLUMNS: &str = "project_id, project_name, model_json, editor_intents_json, proposal_json, selected_review_target_json, \
    CASE WHEN octet_length(mechanics_result_json) > ?2 OR octet_length(analysis_run_json) > ?2 THEN 'null' ELSE mechanics_result_json END, \
    CASE WHEN octet_length(mechanics_result_json) > ?2 OR octet_length(analysis_run_json) > ?2 THEN 'null' ELSE analysis_run_json END, \
    model_hash_json, project_envelope_hash_json, octet_length(mechanics_result_json), octet_length(analysis_run_json)";

fn list_projects(connection: &Connection) -> Result<Vec<LocalProjectIndexEntry>, String> {
    let mut statement = connection
        .prepare(
            "
            SELECT project_id, project_name, created_at_unix, updated_at_unix
            FROM local_projects
            ORDER BY updated_at_unix DESC, project_id ASC
            ",
        )
        .map_err(|error| error.to_string())?;
    let entries = statement
        .query_map([], |row| {
            Ok(LocalProjectIndexEntry {
                project_id: row.get::<_, String>(0)?,
                project_name: row.get::<_, String>(1)?,
                storage_mode: "local_sqlite",
                created_at_unix: row.get::<_, i64>(2)?,
                updated_at_unix: row.get::<_, i64>(3)?,
            })
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    Ok(entries)
}

fn stored_project_entry(connection: &Connection, project_id: &str) -> Result<Option<LocalProjectIndexEntry>, String> {
    Ok(list_projects(connection)?.into_iter().find(|entry| entry.project_id == project_id))
}

/// The stored project's envelope hash value, "" when it records none.
fn stored_envelope_hash_value(connection: &Connection, project_id: &str) -> Result<String, String> {
    let text: Option<String> = connection
        .query_row(
            "SELECT project_envelope_hash_json FROM local_projects WHERE project_id = ?1",
            params![project_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| error.to_string())?;
    let hash: Value = text
        .map(|text| serde_json::from_str(&text).unwrap_or(Value::Null))
        .unwrap_or(Value::Null);
    Ok(hash.get("value").and_then(Value::as_str).unwrap_or("").to_string())
}

/// The stored revision of a project as the replace prompt shows it: its
/// envelope hash and its last-saved time. A Replace confirms exactly this.
/// The stored row's content fingerprint is part of the revision, so two writes
/// in one second differ unless they stored identical bytes, which loses nothing.
/// FNV-1a 64 (a fixed, stable function), not a security hash.
fn stored_revision(connection: &Connection, entry: &LocalProjectIndexEntry) -> Result<String, String> {
    let row: String = connection
        .query_row(
            "SELECT model_json || char(31) || editor_intents_json || char(31) || proposal_json || char(31) ||
                    selected_review_target_json || char(31) || mechanics_result_json || char(31) ||
                    analysis_run_json || char(31) || model_hash_json || char(31) ||
                    project_envelope_hash_json
             FROM local_projects WHERE project_id = ?1",
            params![entry.project_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    let fingerprint = row.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    Ok(format!(
        "{}@{}@{fingerprint:016x}",
        stored_envelope_hash_value(connection, &entry.project_id)?,
        entry.updated_at_unix
    ))
}

/// HELP_HUMAN rulings (2026-10-10): the app never silently replaces a stored
/// project. A write onto a stored `project_id` is admitted when
/// - `confirmed_revision` equals the stored revision: the user chose Replace in
///   a prompt that showed this revision; or
/// - `expected_base` equals the stored envelope hash: the session is that stored
///   project, at the revision it last opened or saved (an ordinary save in place).
/// Otherwise it is refused: `PROJECT-BASE-MOVED` when the revision the user or
/// the session last saw is no longer the stored one (another window or process
/// saved that id since), `PROJECT-ID-EXISTS` for any other stored project.
/// Callers run it inside the write's `BEGIN IMMEDIATE` transaction.
fn refuse_unconfirmed_replacement(
    connection: &Connection,
    project_id: &str,
    confirmed_revision: Option<&str>,
    expected_base: Option<&str>,
) -> Result<(), String> {
    let Some(entry) = stored_project_entry(connection, project_id)? else {
        return Ok(());
    };
    // The stored name is quoted as every message quotes stored names (at most
    // 120 characters, `stored_read::shown`); the decision is unchanged.
    let stored = format!(
        "project `{}` (\"{}\", last saved at unix {})",
        stored_read::shown(&entry.project_id),
        stored_read::shown(&entry.project_name),
        entry.updated_at_unix
    );
    if let Some(confirmed) = confirmed_revision {
        return if confirmed == stored_revision(connection, &entry)? {
            Ok(())
        } else {
            Err(format!(
                "PROJECT-BASE-MOVED: {stored} changed after the replace prompt showed it; replacing it needs the user's confirmation."
            ))
        };
    }
    match expected_base {
        // A row without an envelope hash has no revision to compare: it asks.
        Some(base) if !base.is_empty() && base == stored_envelope_hash_value(connection, project_id)? => Ok(()),
        Some(_) => Err(format!(
            "PROJECT-BASE-MOVED: {stored} changed after this session opened or saved it; replacing it needs the user's confirmation."
        )),
        None => Err(format!(
            "PROJECT-ID-EXISTS: {stored} is already stored; replacing it needs the user's confirmation."
        )),
    }
}

#[derive(Debug, Serialize)]
struct StoredProjectEntry {
    #[serde(flatten)]
    entry: LocalProjectIndexEntry,
    /// What a Replace of this project confirms (`stored_revision`).
    revision: String,
    /// The saved model states attached to this project id; a Replace keeps
    /// them, and the prompt says how many (W-12 §2).
    saved_state_count: i64,
    /// The recorded analysis runs attached to this project id; a Replace keeps
    /// them too, and the prompt counts them (W-12 §3).
    recorded_run_count: i64,
}

/// The stored project with this id, if any, and its revision, for the replace prompt.
#[tauri::command]
fn find_local_project(app: AppHandle, project_id: String) -> Result<Option<StoredProjectEntry>, String> {
    let path = app_store_path(&app)?;
    let (connection, _migration) = open_project_store(&path)?;
    stored_project_entry(&connection, &project_id)?
        .map(|entry| {
            Ok(StoredProjectEntry {
                revision: stored_revision(&connection, &entry)?,
                saved_state_count: model_states::saved_state_count(&connection, &entry.project_id)?,
                recorded_run_count: analysis_runs::recorded_run_count(&connection, &entry.project_id)?,
                entry,
            })
        })
        .transpose()
}

fn normalized_editor_intents(editor_intents: Option<Value>) -> Value {
    match editor_intents {
        Some(value) if value.is_array() => value,
        _ => json!([]),
    }
}

fn normalized_proposal(proposal: Option<Value>) -> Value {
    match proposal {
        Some(value) if value.is_object() => value,
        _ => Value::Null,
    }
}

fn normalized_selected_review_target(selected_review_target: Option<Value>) -> Value {
    match selected_review_target {
        Some(value) if value.is_object() => value,
        _ => Value::Null,
    }
}

fn proposal_count(proposal: &Value) -> usize {
    if proposal.is_object() {
        1
    } else {
        0
    }
}

fn editor_intent_count(editor_intents: &Value) -> usize {
    editor_intents.as_array().map_or(0, Vec::len)
}

fn selected_review_target_count(selected_review_target: &Value) -> usize {
    if selected_review_target.is_object() {
        1
    } else {
        0
    }
}

fn object_count(value: &Value) -> usize {
    if value.is_object() {
        1
    } else {
        0
    }
}

fn persisted_analysis_run_ref(analysis_run: &Value, mechanics_result: &Value) -> String {
    analysis_run
        .get("analysis_run")
        .and_then(|run| run.get("run_id"))
        .and_then(Value::as_str)
        .or_else(|| mechanics_result.get("run_id").and_then(Value::as_str))
        .map(str::to_string)
        .unwrap_or_else(|| "not_persisted".to_string())
}

fn persisted_model_hash_ref(model_hash: &Value) -> String {
    model_hash
        .get("value")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| "not_persisted".to_string())
}

fn persisted_project_envelope_hash_ref(project_envelope_hash: &Value) -> String {
    project_envelope_hash
        .get("value")
        .and_then(Value::as_str)
        .map(str::to_string)
        .unwrap_or_else(|| "not_persisted".to_string())
}

fn selected_review_target_ref(selected_review_target: &Value) -> String {
    let Some(target) = selected_review_target.as_object() else {
        return "not_selected".to_string();
    };
    let target_type = target
        .get("target_type")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    let id = target
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("unknown");
    format!("{target_type}: {id}")
}

fn unit_round_trip_summary(model: &Value) -> (String, usize, String) {
    let mut unit_refs: Vec<String> = Vec::new();
    let mut missing_refs: Vec<String> = Vec::new();
    if let Some(units) = model
        .get("project")
        .and_then(|project| project.get("units"))
        .and_then(Value::as_object)
    {
        for (dimension, unit) in units {
            match unit.as_str().filter(|value| !value.is_empty()) {
                Some(unit) => unit_refs.push(format!("project.units.{dimension}={unit}")),
                None => missing_refs.push(format!("project.units.{dimension}")),
            }
        }
    }
    if let Some(materials) = model.get("materials").and_then(Value::as_array) {
        for material in materials {
            let material_id = value_id(material);
            collect_quantity_unit(
                &mut unit_refs,
                &mut missing_refs,
                format!("materials.{material_id}.elastic_modulus"),
                material.get("elastic_modulus"),
            );
            collect_quantity_unit(
                &mut unit_refs,
                &mut missing_refs,
                format!("materials.{material_id}.shear_modulus"),
                material.get("shear_modulus"),
            );
            collect_quantity_unit(
                &mut unit_refs,
                &mut missing_refs,
                format!("materials.{material_id}.poisson_ratio"),
                material.get("poisson_ratio"),
            );
            if let Some(points) = material.get("temperature_points").and_then(Value::as_array) {
                for point in points {
                    let point_id = value_id(point);
                    for field in ["temperature", "elastic_modulus", "shear_modulus", "poisson_ratio", "thermal_expansion_coefficient"] {
                        collect_quantity_unit(
                            &mut unit_refs,
                            &mut missing_refs,
                            format!("materials.{material_id}.temperature_points.{point_id}.{field}"),
                            point.get(field),
                        );
                    }
                }
            }
            collect_quantity_unit(
                &mut unit_refs,
                &mut missing_refs,
                format!("materials.{material_id}.thermal_expansion_coefficient"),
                material.get("thermal_expansion_coefficient"),
            );
        }
    }
    if let Some(sections) = model.get("sections").and_then(Value::as_array) {
        for section in sections {
            let section_id = value_id(section);
            if let Some(properties) = section.get("properties").and_then(Value::as_object) {
                for (field, quantity) in properties {
                    collect_quantity_unit(
                        &mut unit_refs,
                        &mut missing_refs,
                        format!("sections.{section_id}.{field}"),
                        Some(quantity),
                    );
                }
            }
        }
    }
    if let Some(segments) = model.get("pipe_segments").and_then(Value::as_array) {
        for segment in segments {
            let segment_id = value_id(segment);
            if let Some(section) = segment.get("section").and_then(Value::as_object) {
                for (field, quantity) in section {
                    collect_quantity_unit(
                        &mut unit_refs,
                        &mut missing_refs,
                        format!("pipe_segments.{segment_id}.section.{field}"),
                        Some(quantity),
                    );
                }
            }
        }
    }
    if let Some(load_cases) = model.get("load_cases").and_then(Value::as_array) {
        for load_case in load_cases {
            let load_case_id = value_id(load_case);
            if let Some(regions) = load_case.get("pressure_regions").and_then(Value::as_array) {
                for region in regions {
                    let region_id = value_id(region);
                    collect_quantity_unit(
                        &mut unit_refs,
                        &mut missing_refs,
                        format!("load_cases.{load_case_id}.pressure_regions.{region_id}.pressure"),
                        region.get("pressure"),
                    );
                }
            }
            if let Some(primitive_loads) =
                load_case.get("primitive_loads").and_then(Value::as_array)
            {
                for primitive_load in primitive_loads {
                    let primitive_id = value_id(primitive_load);
                    collect_quantity_unit(
                        &mut unit_refs,
                        &mut missing_refs,
                        format!(
                            "load_cases.{load_case_id}.primitive_loads.{primitive_id}.magnitude"
                        ),
                        primitive_load.get("magnitude"),
                    );
                }
            }
        }
    }
    unit_refs.sort();
    let signature = if unit_refs.is_empty() {
        "no_unit_metadata".to_string()
    } else {
        unit_refs.join("|")
    };
    let status = if !unit_refs.is_empty() && missing_refs.is_empty() {
        "unit_metadata_preserved_in_local_project_envelope"
    } else {
        "unit_metadata_missing_review_required"
    };
    (status.to_string(), unit_refs.len(), signature)
}

fn collect_quantity_unit(
    unit_refs: &mut Vec<String>,
    missing_refs: &mut Vec<String>,
    reference: String,
    value: Option<&Value>,
) {
    let Some(value) = value else {
        return;
    };
    if let Some(unit) = value
        .get("unit")
        .and_then(Value::as_str)
        .filter(|unit| !unit.is_empty())
    {
        unit_refs.push(format!("{reference}={unit}"));
    } else if value.get("value").is_some() {
        missing_refs.push(reference);
    }
}

fn value_id(value: &Value) -> String {
    value
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("unidentified")
        .to_string()
}

fn project_summary(
    project_id: String,
    project_name: String,
    model: &Value,
    database_path: PathBuf,
    migration: &StoreMigrationEvidence,
    editor_intents: &Value,
    proposal: &Value,
    selected_review_target: &Value,
    mechanics_result: &Value,
    analysis_run: &Value,
    model_hash: &Value,
    project_envelope_hash: &Value,
    message: String,
) -> LocalProjectSummary {
    let (unit_round_trip_status, unit_round_trip_checked_ref_count, unit_round_trip_signature) =
        unit_round_trip_summary(model);
    LocalProjectSummary {
        project_id,
        project_name,
        database_path: database_path.display().to_string(),
        storage_mode: "local_sqlite",
        migration_status: migration.migration_status.clone(),
        migration_framework: migration.migration_framework,
        store_schema_version: migration.store_schema_version,
        store_schema_target_version: migration.store_schema_target_version,
        migrations_applied_on_open: migration.migrations_applied_on_open.clone(),
        fts_indexed: false,
        copied_external_files: false,
        editor_intent_count: editor_intent_count(editor_intents),
        proposal_count: proposal_count(proposal),
        selected_review_target_count: selected_review_target_count(selected_review_target),
        selected_review_target_ref: selected_review_target_ref(selected_review_target),
        persisted_mechanics_result_count: object_count(mechanics_result),
        persisted_analysis_run_count: object_count(analysis_run),
        persisted_analysis_run_ref: persisted_analysis_run_ref(analysis_run, mechanics_result),
        persisted_model_hash_count: object_count(model_hash),
        persisted_model_hash_ref: persisted_model_hash_ref(model_hash),
        persisted_project_envelope_hash_count: object_count(project_envelope_hash),
        persisted_project_envelope_hash_ref: persisted_project_envelope_hash_ref(
            project_envelope_hash,
        ),
        unit_round_trip_status,
        unit_round_trip_checked_ref_count,
        unit_round_trip_signature,
        message,
    }
}

#[tauri::command]
fn get_unit_catalog() -> UnitCatalogResponse {
    desktop_unit_catalog()
}

/// Model-sized commands take their arguments as a raw body admitted under an
/// interactive ingress lease (`command_ingress`): header
/// `x-swbpipe-ingress: args-json-v1`, body = the UTF-8 JSON object of the
/// camelCase arguments. Each command's arguments are decoded by its `*_args`
/// function; the response is serialized while the lease is held.
///
/// W-11 slice (b) (DEL-08-01 Design `exact-route-report-sections.md` §3.6):
/// the render runs on a blocking worker thread, as the save does, because an
/// exact input's native source binding parses and re-derives under the held
/// lease; every other input renders there unchanged.
#[tauri::command]
async fn render_calculation_report(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError> {
    let (mut args, mut lease) = command_ingress::admit(&registry, &invoke, "render_calculation_report", ArgsDecoding::Moved)?;
    // DEL-08-01 REQ-022: the request takes its ticket at entry, for the report
    // source number and request ordinal it names; an unregistered or retired
    // source, and an ordinal at or below the entry watermark, are refused, and
    // the ticket retires the current render (`rendered_report_routes`). Its
    // completion is recorded only while the ticket and the source are current.
    let source: rendered_report_routes::SourceMark = args.decode("source")?;
    let ordinal: u64 = args.decode("request")?;
    let ticket = rendered_report_routes::begin_render(rendered_report_routes::RenderRequest { source, ordinal }).map_err(CommandError::Command)?;
    let registry = registry.inner().clone();
    // The render's document, when it is recorded, is reserved from the native
    // memory pool for as long as the desktop keeps it.
    let pool = std::sync::Arc::clone(registry.pool());
    tauri::async_runtime::spawn_blocking(move || {
        let outcome = rendered_report_routes::with_render_ticket(ticket, pool, || render_calculation_report_args(&mut args, &registry, &mut lease));
        // The response is serialized while the lease is still held.
        let response = respond(outcome);
        drop(lease);
        response
    })
    .await
    .unwrap_or_else(|_| Err(CommandError::Command("RENDER-WORKER-FAILED: the render's worker did not complete.".to_string())))
}

/// The render's production root (W-11, DEL-08-01 Design
/// `exact-route-report-sections.md` §3.6 step 0, §5.5): the production
/// admitted set, which admits pressure-2 and pressure-source-1 since the owner
/// opened exact-route report outputs (§5.1; 2026-10-26).
fn render_calculation_report_args(args: &mut Args, registry: &SolveJobRegistry, lease: &mut memory_pool::Lease) -> Result<Value, CommandError> {
    report_render_exact::render_calculation_report_args_in(args, registry, lease, report_render_exact::PRODUCTION)
}

/// The render command's refusal of a user-released input (W-18b, DEL-08-01
/// Design `report-user-release.md` §2.8): a user-released document is
/// produced only inside route 010's admission, through the report package's
/// one admitting entry.
pub(crate) const RENDER_USER_RELEASE_PACKAGE_ONLY: &str = "RENDER-USER-RELEASE-PACKAGE-ONLY";

/// Refuses, before the input is decoded or rendered, an input whose
/// `report_context.export_context` is `user_released_report`, and,
/// independently, one whose `report_context` has a `user_release` member,
/// whatever its context or value. It reads those two members by key; a
/// positional input is refused earlier by the object-form check.
pub(crate) fn refuse_user_release_render(input: &Value) -> Result<(), String> {
    let context = input.get("report_context");
    let named = context.and_then(|context| context.get("export_context")).and_then(Value::as_str) == Some("user_released_report");
    let record = context.and_then(Value::as_object).is_some_and(|context| context.contains_key("user_release"));
    if named || record {
        return Err(format!(
            "{RENDER_USER_RELEASE_PACKAGE_ONLY}: a user-released report is rendered only inside Save Shareable Report Package (route DREP-PACKAGE-USER-RELEASE-010); this render carries {}.",
            if named { "the user_released_report export context" } else { "a user_release record" }
        ));
    }
    Ok(())
}

fn render_calculation_report_value(input: Value) -> Result<Value, String> {
    refuse_user_release_render(&input)?;
    let export_context = input.pointer("/report_context/export_context").and_then(Value::as_str).map(str::to_string);
    // DEC-021 (A7): deterministic hash-bound HTML rendering with the
    // three-point protected-content gates evaluated in the renderer crate.
    // The derived print view is non-hash-bound and names the canonical hash.
    // The decode refusal names the JSON path and the error kind, never the
    // offending value (W-11 slice (c), Codex review round 3 of #1639).
    let renderable = open_pipe_stress_report_renderer::decode_renderable_report_input(input)?;
    let outcome = open_pipe_stress_report_renderer::render_calculation_report(&renderable);
    // The desktop's record of this render, which keeps its canonical HTML (one
    // reserved copy, none for a blocked or withheld render) for the HTML save
    // and the print, which name it (`rendered_report_routes`). A completion
    // superseded by a later request, a retirement or a source change, or whose
    // document's reservation is refused, is refused by name.
    rendered_report_routes::record_render(export_context.as_deref(), &outcome.html, &outcome.sha256_hex, outcome.export_blocked, outcome.content_withheld)?;
    // W-11 slice (c) (DEL-08-01 Design `exact-route-report-sections.md` §6.2):
    // a render refused for its provenance records is metadata-only, so no
    // print view is derived from it either.
    let derived_print_html = if outcome.content_withheld {
        String::new()
    } else {
        open_pipe_stress_report_renderer::derived_print_view(&outcome.html, &outcome.sha256_hex)
    };
    let mut payload = serde_json::to_value(&outcome).map_err(|error| error.to_string())?;
    payload["derived_print_html"] = Value::String(derived_print_html);
    Ok(payload)
}

/// The default session model: the valid demo (no retired legacy pressure, no
/// refused joint), which the product solves.
#[tauri::command]
fn load_preview_model() -> Result<Value, String> {
    bundled_document(BUNDLED_DEMO_MODEL)
}

#[tauri::command]
fn load_design_knowledge() -> Result<Value, String> {
    bundled_document(BUNDLED_DESIGN_KNOWLEDGE)
}

/// File > Open Model Document…: the user chooses a model document file; it is
/// read, parsed and checked (`model_document_file`), and returned unchanged or
/// refused with named diagnostics. The webview checks the desktop document shape
/// before the session adopts it. Async so the blocking chooser stays off the main
/// thread (as `save_report_package`).
#[tauri::command]
async fn open_model_document_file(app: AppHandle) -> Result<model_document_file::ModelDocumentOpenOutcome, String> {
    let Some(path) = choose_model_document_path(&app)? else {
        return Ok(model_document_file::ModelDocumentOpenOutcome::Cancelled);
    };
    tauri::async_runtime::spawn_blocking(move || model_document_file::read_model_document_file(&path))
        .await
        .map_err(|error| error.to_string())
}

/// File > Save Model Document… (DEL-15-01 W-6a): the session's model document
/// as its RFC 8785 canonical text, admitted by `model_document_save` (route
/// evidence, the open cap, the canonical-text and hash check, the open path's
/// document checks) before the chooser is shown, then written by the atomic
/// writer as `.json`. Cancel is an outcome, not an error. Async so the blocking
/// chooser stays off the main thread (as `save_report_package`); the ingress
/// lease is held until the command returns, and each referenced library's read
/// is metered against the pool with it (`StoreLibraryReads`).
#[tauri::command]
async fn save_model_document_file(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<NoCommandError>> {
    let (mut args, lease) = command_ingress::admit(&registry, &invoke, "save_model_document_file", ArgsDecoding::Moved)?;
    let request = model_document_save::save_model_document_args(&mut args)?;
    drop(args);
    // The command keeps the lease until it returns; the worker shares it.
    let lease = std::sync::Arc::new(lease);
    Ok(save_model_document_decoded(app, request, std::sync::Arc::clone(&lease)).await)
}

async fn save_model_document_decoded(
    app: AppHandle,
    request: model_document_save::ModelDocumentSaveRequest,
    lease: std::sync::Arc<memory_pool::Lease>,
) -> tauri::ipc::Response {
    use model_document_save::{ModelDocumentSaveOutcome as Outcome, WORKER_FAILED};
    // A short outcome of fixed texts, within the ingress lease's error allowance.
    let short = |outcome: Outcome| tauri::ipc::Response::new(serde_json::to_string(&outcome).unwrap_or_default());
    if let Err(diagnostic) =
        model_document_save::validate_model_document_save_evidence(&request.screening, &request.local_first)
    {
        return short(Outcome::refused(vec![diagnostic]));
    }
    let model_document_save::ModelDocumentSaveRequest { canonical_text, claimed_model_hash, screening, .. } = request;
    // The admission, the chooser and the write run on one blocking worker,
    // which holds the library reads' reservations throughout; the chooser
    // blocks this worker, not the main thread.
    tauri::async_runtime::spawn_blocking(move || {
        let registry = app.state::<SolveJobRegistry>();
        let directory = model_document_save::default_save_directory(app.path().document_dir().ok(), app.path().home_dir().ok());
        // The local library store, opened only if the document references a
        // library. A read error refuses.
        let open_store = || open_project_store(&app_store_path(&app)?).map(|(connection, _)| connection);
        model_document_save::save_model_document_admitted(
            canonical_text,
            &claimed_model_hash,
            &screening.payload_sha256,
            open_store,
            &registry,
            &lease,
            |suggested| choose_model_document_save_path(&app, suggested, directory),
            |_, text| tauri::ipc::Response::new(text),
        )
    })
    .await
    .unwrap_or_else(|_| short(Outcome::refused_one(WORKER_FAILED, "The save's worker did not complete; the destination may be unchanged.")))
}

/// Review for File > Export MBF… (DEL-17-04 Design `desktop-mbf-export-import.md`
/// §3.9.5, slice 4b.2a): `{canonicalText, claimedModelHash, settingsJson}` as
/// an `args-json-v1` raw body, its copy reserved and its arguments admitted
/// within one command ledger (`mbf_worker`, C1's form), then the settings,
/// §3.6 steps 2 and 3 and task 3 in `review` mode in the capped worker
/// process. The reply is the outcome's JSON body: at most 1 MiB of review,
/// or a refusal. A newer review cancels the one in progress. It opens no
/// store, file, destination or chooser and writes nothing.
#[tauri::command]
async fn review_mbf_export(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
    runs: tauri::State<'_, mbf_worker::MbfRuns>,
) -> Result<tauri::ipc::Response, mbf_worker::MbfCommandError> {
    // The run belongs to the retirement epoch its request carries (its
    // `expectedEpoch` ticket, read from the admitted arguments), not to when
    // this task runs (`mbf_worker`, "The dispatch ticket").
    let (raw, copy) = mbf_worker::reserve(&registry, invoke.body(), invoke.headers(), mbf_export::REVIEW_COMMAND)?;
    let (registry, runs) = (registry.inner().clone(), runs.inner().clone());
    tauri::async_runtime::spawn_blocking(move || {
        mbf_worker::review_command(&registry, &runs, raw, copy, |_, text| tauri::ipc::Response::new(text)).map_err(CommandError::Ingress)
    })
    .await
    .unwrap_or_else(|_| Ok(mbf_worker::worker_failed(false)))
}

/// File > Export MBF… (DEL-17-04 Design `desktop-mbf-export-import.md` §3.6,
/// slice 4b.2a): `{canonicalText, claimedModelHash, settingsJson,
/// suggestedName, reviewed, screening, localFirstEvidence}` as an
/// `args-json-v1` raw body, admitted as the review is. The save checks the
/// route evidence of `DOTH-MBF-012` (local-private, explicit intent),
/// re-admits and screens the model, re-runs task 3 in `save` mode in the
/// capped worker (a review is no authorization: a truncated review refuses
/// `MBF-REVIEW-TRUNCATED` there), checks the reviewed digests, then shows the
/// chooser and writes the identity file and the MBF atomically with their
/// read-back. The chooser blocks this worker, not the main thread. The reply
/// is the outcome's JSON body.
#[tauri::command]
async fn save_mbf_export(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
    runs: tauri::State<'_, mbf_worker::MbfRuns>,
) -> Result<tauri::ipc::Response, mbf_worker::MbfCommandError> {
    // The dispatch ticket, as the review's.
    let (raw, copy) = mbf_worker::reserve(&registry, invoke.body(), invoke.headers(), mbf_export::COMMAND)?;
    let (registry, runs) = (registry.inner().clone(), runs.inner().clone());
    tauri::async_runtime::spawn_blocking(move || {
        let directory = model_document_save::default_save_directory(app.path().document_dir().ok(), app.path().home_dir().ok());
        // The local library store, opened only if the document references a
        // library, with the desktop's normal open (as Save Model Document's):
        // it may create the store, and it applies store schema v14 (the FTS
        // sidecar's retirement) atomically, or rolls that step back and opens
        // at v13 with it pending, retried on a later open. The export writes
        // no project, library or run rows; a read or open error refuses.
        let open_store = || open_project_store(&app_store_path(&app)?).map(|(connection, _)| connection);
        mbf_worker::save_command(
            &registry,
            &runs,
            raw,
            copy,
            open_store,
            |suggested| choose_mbf_save_path(&app, suggested, directory),
            |_, text| tauri::ipc::Response::new(text),
        )
        .map_err(CommandError::Ingress)
    })
    .await
    .unwrap_or_else(|_| Ok(mbf_worker::worker_failed(true)))
}

/// Retires File > Export MBF…'s review and save in progress (DEL-17-04
/// Design `desktop-mbf-export-import.md` §3.9.5): the frontend calls it when
/// the project session is retired, and slice 4b.2b's dialog when it closes. A
/// waiting run stops waiting, a running worker is killed and its grant
/// released after the reap, and a save before its commit writes nothing; a
/// save past its commit completes and is reported too late. The reply
/// `{cancelled, too_late, epoch, retirement_id}` names the retirement epoch
/// after it: every later review or save request carries it as its dispatch
/// ticket (`expectedEpoch`), and a request carrying an earlier one (sent
/// before this retirement, whenever its task runs) is cancelled. With nothing
/// in progress it cancels nothing but still moves the epoch on (the frontend's
/// workspace mount and first start use it as their handshake).
/// `{retirementId: {page, sequence}}` as Tauri's JSON arguments (what the
/// frontend sends: the one form that survives Tauri's `postMessage`
/// fallback) or as an `args-json-v1` raw body, decoded by
/// `mbf_worker::cancel_command` into one keyed path: each
/// logical retirement is applied once (`mbf_worker::MbfRuns::retire_keyed`),
/// so a duplicate delivery of the same invoke (Tauri's IPC may resend one
/// through `postMessage` without cancelling the first) or an older one is a
/// no-op whose reply says `duplicate`; a missing or malformed id is refused
/// `MBF-EXPORT-RETIREMENT-ID-INVALID`.
#[tauri::command]
fn cancel_mbf_export(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
    runs: tauri::State<'_, mbf_worker::MbfRuns>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    respond(mbf_worker::cancel_command(&registry, &runs, invoke.body(), invoke.headers()))
}

/// Hanger sizing (DEL-04-11 Design `hanger-sizing.md` §13, increment 3c part
/// 2): `{expectedEpoch, inputText}` as an `args-json-v1` raw body, its copy
/// reserved and its arguments admitted within one command ledger, then worker
/// task 4 (`size_and_read` on the headless input text) in the capped worker
/// process under the captured invocation budget (`hanger_sizing_job`). The
/// ticket `expectedEpoch` is the retirement epoch the start's own
/// `cancel_hanger_sizing` acknowledged; one a retirement has passed, or one a
/// run is currently using, is refused before any worker and replaces nothing.
/// After that run ends, a re-send under the same ticket may run while the epoch
/// is still current (`invokeWithIngress`'s headroom re-send). The reply is
/// the entry's JSON text `{document, evidence}`, at most 64 MiB, sent while
/// its result lease is held; nothing is recorded, persisted or held after it,
/// and the model is not written.
#[tauri::command]
async fn size_hangers(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    let (raw, copy) = hanger_sizing_job::reserve(&registry, invoke.body(), invoke.headers())?;
    let registry = registry.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        hanger_sizing_job::size_command(&registry, raw, copy, hanger_sizing_job::START_WAIT, |text| tauri::ipc::Response::new(text))
    })
    .await
    .unwrap_or_else(|_| Err(hanger_sizing_job::supervisor_failed()))
}

/// Retires the hanger sizing (`hanger_sizing_job`): the retirement epoch moves
/// on, the run in progress stops waiting or has its worker killed and its
/// grant released after the reap, and every start not yet registered is
/// refused when it arrives. `{retirementId: {page, sequence}}` as Tauri's JSON
/// arguments; each logical retirement is applied once, so a repeated or older
/// delivery is a no-op whose reply says `duplicate`. The reply
/// `{cancelled, epoch, retirement_id}` names the epoch the next start carries.
#[tauri::command]
fn cancel_hanger_sizing(
    registry: tauri::State<'_, SolveJobRegistry>,
    retirement_id: Option<Value>,
) -> Result<hanger_sizing_job::HangerSizingRetirement, String> {
    hanger_sizing_job::cancel_command(&registry, retirement_id)
}

/// File > Import MBF…'s first step (DEL-17-04 Design
/// `desktop-mbf-export-import.md` §4.1 step 2, §4.7, slice 5):
/// `{expectedEpoch}` as an `args-json-v1` raw body of at most 4 KiB, admitted
/// within one command ledger (`mbf_import`, C1's form). It opens the native
/// read-only chooser (`.mbf`), checks and pins the chosen MBF and its identity
/// file `<stem>.swbpipe-ids.json` when present, and runs the first review in
/// worker task 5. The reply is `cancelled`, `reviewed` (source id, file name,
/// review digest and the bounded review) or `refused`. It takes no path and
/// writes nothing.
#[tauri::command]
async fn open_mbf_import(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
    imports: tauri::State<'_, mbf_import::MbfImports>,
) -> Result<tauri::ipc::Response, mbf_worker::MbfCommandError> {
    let (raw, copy) = mbf_import::reserve(&registry, invoke.body(), invoke.headers(), mbf_import::OPEN_COMMAND)?;
    let (registry, imports) = (registry.inner().clone(), imports.inner().clone());
    tauri::async_runtime::spawn_blocking(move || {
        mbf_import::open_command(&registry, &imports, raw, copy, mbf_import::START_WAIT, || choose_mbf_import_path(&app), |text| tauri::ipc::Response::new(text))
            .map_err(CommandError::Ingress)
    })
    .await
    .unwrap_or_else(|_| Ok(mbf_import::worker_failed(false)))
}

/// File > Import MBF…'s declaration re-run (§4.1 step 4):
/// `{expectedEpoch, sourceId, declaration}` as a raw body of at most 1 MiB.
/// The chosen files are re-read through their pinned handles, any change is
/// refused, and task 5 runs again. Writes nothing.
#[tauri::command]
async fn review_mbf_import(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
    imports: tauri::State<'_, mbf_import::MbfImports>,
) -> Result<tauri::ipc::Response, mbf_worker::MbfCommandError> {
    let (raw, copy) = mbf_import::reserve(&registry, invoke.body(), invoke.headers(), mbf_import::REVIEW_COMMAND)?;
    let (registry, imports) = (registry.inner().clone(), imports.inner().clone());
    tauri::async_runtime::spawn_blocking(move || {
        mbf_import::review_command(&registry, &imports, raw, copy, mbf_import::START_WAIT, |text| tauri::ipc::Response::new(text)).map_err(CommandError::Ingress)
    })
    .await
    .unwrap_or_else(|_| Ok(mbf_import::worker_failed(false)))
}

/// File > Import MBF…'s Adopt (§4.8.7): `{expectedEpoch, sourceId,
/// declaration, reviewSha256}` as a raw body of at most 1 MiB. The files are
/// re-read and task 5 runs in `adopt` mode; a recomputed review digest that
/// differs refuses `MBF-IMPORT-REVIEW-STALE` with no model. The reply is the
/// `NativeModelDocumentOutcome` the webview's `checkNativeOutcome` takes. No
/// disk commit: the session adopts it only through `handleOpenModelDocument`.
#[tauri::command]
async fn adopt_mbf_import(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
    imports: tauri::State<'_, mbf_import::MbfImports>,
) -> Result<tauri::ipc::Response, mbf_worker::MbfCommandError> {
    let (raw, copy) = mbf_import::reserve(&registry, invoke.body(), invoke.headers(), mbf_import::ADOPT_COMMAND)?;
    let (registry, imports) = (registry.inner().clone(), imports.inner().clone());
    tauri::async_runtime::spawn_blocking(move || {
        mbf_import::adopt_command(&registry, &imports, raw, copy, mbf_import::START_WAIT, |text| tauri::ipc::Response::new(text)).map_err(CommandError::Ingress)
    })
    .await
    .unwrap_or_else(|_| Ok(mbf_import::worker_failed(true)))
}

/// File > Import MBF…'s Designate original source… (§5.4): `{expectedEpoch,
/// requestSequence, sourceId, declaration, reviewSha256}` as a raw body of at
/// most 1 MiB, over the review shown. It opens the native model-document
/// chooser, reads the designated file once into the worker's request (the host
/// keeps no byte of it), re-reads the pinned pair and runs task 5 in
/// `designate` mode. The reply is `designated` (the review stating the
/// designation, and the base review's digest), `cancelled` or `refused`. It
/// takes no path and writes nothing.
#[tauri::command]
async fn designate_mbf_import_source(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
    imports: tauri::State<'_, mbf_import::MbfImports>,
) -> Result<tauri::ipc::Response, mbf_worker::MbfCommandError> {
    let (raw, copy) = mbf_import::reserve(&registry, invoke.body(), invoke.headers(), mbf_import::DESIGNATE_COMMAND)?;
    let (registry, imports) = (registry.inner().clone(), imports.inner().clone());
    tauri::async_runtime::spawn_blocking(move || {
        mbf_import::designate_command(&registry, &imports, raw, copy, mbf_import::START_WAIT, || choose_model_document_path(&app), |text| tauri::ipc::Response::new(text))
            .map_err(CommandError::Ingress)
    })
    .await
    .unwrap_or_else(|_| Ok(mbf_import::worker_failed(false)))
}

/// Retires File > Import MBF… (§4.8.6): `{retirementId: {page, sequence}}` as
/// Tauri's JSON arguments or a raw body, applied once per id; it cancels the
/// import run in progress and drops the chosen source. The reply is
/// `{cancelled, epoch, retirement_id}`, with `duplicate` or `exhausted` only
/// when true. It never touches the MBF export or the performance reset.
#[tauri::command]
fn cancel_mbf_import(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
    imports: tauri::State<'_, mbf_import::MbfImports>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    respond(mbf_import::cancel_command(&registry, &imports, invoke.body(), invoke.headers()))
}

/// The native read-only open chooser for an `.mbf` (§4.8.8: the only source of
/// the import's paths).
fn choose_mbf_import_path(app: &AppHandle) -> Result<Option<PathBuf>, String> {
    #[cfg(feature = "native-smoke")]
    if let Some(path) = native_smoke::take_chosen_path(app, "choose_mbf_import_path") {
        return Ok(Some(path));
    }
    let Some(selected) = app.dialog().file().add_filter("Model batch file", &["mbf"]).blocking_pick_file() else {
        return Ok(None);
    };
    selected.into_path().map(Some).map_err(|error| error.to_string())
}

fn choose_mbf_save_path(app: &AppHandle, suggested_file_name: &str, directory: Option<PathBuf>) -> Result<Option<PathBuf>, String> {
    #[cfg(feature = "native-smoke")]
    if let Some(path) = native_smoke::take_chosen_path(app, "choose_mbf_save_path") {
        return Ok(Some(path));
    }
    let mut chooser = app.dialog().file().set_file_name(suggested_file_name).add_filter("Model batch file", &["mbf"]);
    if let Some(directory) = directory {
        chooser = chooser.set_directory(directory);
    }
    let Some(selected) = chooser.blocking_save_file() else {
        return Ok(None);
    };
    selected.into_path().map(Some).map_err(|error| error.to_string())
}

/// Recovery export (W-17, DEL-02-02 Design §3): a stored project's document
/// (`state_id` absent) or a saved state's, which the desktop refuses at open,
/// written to a file the user chooses exactly as the store holds it
/// (`stored_model_document_export`). It needs the explicit local-private
/// intent; the store is opened read-only and not migrated; the read is
/// admitted by the memory pool as the saved-state reader's is, and capped at
/// the model-document file size; the text must hold each object member once,
/// and its dispositions are screened. Then the Save Model Document chooser is
/// shown and its atomic writer writes, the text's reservation held throughout.
/// Nothing is adopted. The outcome's `model_hash` is the SHA-256 of the bytes
/// written (for a saved state, its model hash). The arguments
/// `{projectId, stateId, explicitLocalPrivateIntent}` are an `args-json-v1`
/// raw body within the history commands' budget (`admit_within`,
/// `INGRESS-ARGS-TOO-LARGE`); the ingress lease is held, and counted in the
/// read's accounting, until the worker has built the response from the
/// outcome serialized within that accounting.
#[tauri::command]
async fn save_stored_model_document_file(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<NoCommandError>> {
    use stored_model_document_export as export;
    let (mut args, lease) = command_ingress::admit_within(&registry, &invoke, export::COMMAND, ArgsDecoding::Moved, export::MAX_ARGS_BYTES)?;
    let request = export::stored_export_args(&mut args)?;
    drop(args);
    Ok(save_stored_model_document_decoded(app, request, lease).await)
}

/// The export's worker: it holds the ingress lease, and builds the response
/// from the outcome's text serialized within the read's memory while every
/// reservation is still held (`stored_model_document_export::serialize_outcome`),
/// so nothing is serialized unreserved after the lease is released.
async fn save_stored_model_document_decoded(
    app: AppHandle,
    request: stored_model_document_export::StoredExportRequest,
    lease: memory_pool::Lease,
) -> tauri::ipc::Response {
    use model_document_save::{ModelDocumentSaveOutcome as Outcome, WORKER_FAILED};
    // The chooser blocks this worker, not the main thread.
    tauri::async_runtime::spawn_blocking(move || {
        // The store's path, without `app_store_path`'s directory creation and
        // legacy carry-forward: the export creates and writes nothing there.
        let store = || app.path().app_local_data_dir().map(|directory| directory.join(PROJECT_STORE_FILE)).map_err(|error| error.to_string());
        let registry = app.state::<SolveJobRegistry>();
        let directory = model_document_save::default_save_directory(app.path().document_dir().ok(), app.path().home_dir().ok());
        let response = stored_model_document_export::export_stored_model_document_request(
            &request,
            store,
            &registry,
            &lease,
            |suggested| choose_model_document_save_path(&app, suggested, directory),
            |_, text| tauri::ipc::Response::new(text),
        );
        drop(lease);
        response
    })
    .await
    .unwrap_or_else(|_| {
        let failed = Outcome::refused_one(WORKER_FAILED, "The export's worker did not complete; the destination may be unchanged.");
        tauri::ipc::Response::new(serde_json::to_string(&failed).unwrap_or_default())
    })
}

fn choose_model_document_save_path(
    app: &AppHandle,
    suggested_file_name: &str,
    directory: Option<PathBuf>,
) -> Result<Option<PathBuf>, String> {
    #[cfg(feature = "native-smoke")]
    if let Some(path) = native_smoke::take_chosen_path(app, "choose_model_document_save_path") {
        return Ok(Some(path));
    }
    let mut chooser = app
        .dialog()
        .file()
        .set_file_name(suggested_file_name)
        .add_filter("SWBPIPE model document", &["json"]);
    if let Some(directory) = directory {
        chooser = chooser.set_directory(directory);
    }
    let Some(selected) = chooser.blocking_save_file() else {
        return Ok(None);
    };
    selected.into_path().map(Some).map_err(|error| error.to_string())
}

/// File > Save Handoff… (DEL-15-01 W-6b): the session's model document as its
/// RFC 8785 canonical text, with the saved basis state the webview resolved or
/// created first (W-12 S1's store) and the package label. `handoff_package`
/// admits it (route evidence, W-6a's admission and screening, the basis state,
/// every manifest part) before the chooser is shown; the directory package is
/// then published atomically (`handoff_package_publish`). Cancel is an outcome,
/// not an error. The ingress lease is held through admission, the chooser and
/// the write.
#[tauri::command]
async fn save_handoff_package(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<NoCommandError>> {
    let (mut args, lease) = command_ingress::admit(&registry, &invoke, "save_handoff_package", ArgsDecoding::Moved)?;
    let request = handoff_package::save_handoff_package_args(&mut args)?;
    drop(args);
    // The lease is held until the command returns; the saved states and the
    // referenced libraries are read within the pool with it (W-12 S2's
    // `PoolReadMemory`). The worker shares it.
    let lease = std::sync::Arc::new(lease);
    Ok(save_handoff_package_decoded(app, request, std::sync::Arc::clone(&lease)).await)
}

/// The stored rule-pack document with `rule_pack_id` under the model's project
/// (at most one), as the solve's rule-pack resolution opens it (#1602:
/// `open_local_rule_pack` for the model's project), so that a handoff resolves
/// exactly the references a run of the same model resolves.
fn stored_rule_packs_with_id(connection: &Connection, project_id: &str, rule_pack_id: &str) -> Result<Vec<Value>, String> {
    Ok(load_rule_pack(connection, project_id.trim(), rule_pack_id.trim())?.map(|row| row.document).into_iter().collect())
}

async fn save_handoff_package_decoded(
    app: AppHandle,
    request: handoff_package::HandoffSaveRequest,
    lease: std::sync::Arc<memory_pool::Lease>,
) -> tauri::ipc::Response {
    use handoff_package::{HandoffSaveOutcome as Outcome, WORKER_FAILED};
    // A short outcome of fixed texts, within the ingress lease's error allowance.
    let short = |outcome: Outcome| tauri::ipc::Response::new(serde_json::to_string(&outcome).unwrap_or_default());
    if let Err(diagnostic) = handoff_package::validate_handoff_evidence(&request.screening, &request.local_first) {
        return short(Outcome::Refused { diagnostics: vec![diagnostic] });
    }
    // The admission, the chooser, the basis state's re-read and the
    // publication run on one blocking worker, which holds the store reads'
    // reservations throughout; the chooser blocks this worker, not the main
    // thread.
    tauri::async_runtime::spawn_blocking(move || {
        let registry = app.state::<SolveJobRegistry>();
        let directory = model_document_save::default_save_directory(app.path().document_dir().ok(), app.path().home_dir().ok());
        let store = || app_store_path(&app);
        handoff_package::save_handoff_admitted(
            request,
            &store,
            &registry,
            &lease,
            |suggested| choose_handoff_package_path(&app, suggested, directory),
            handoff_package::local_iso_now,
            &handoff_package_publish::PRODUCTION_HOOKS,
            |_, text| tauri::ipc::Response::new(text),
        )
    })
    .await
    .unwrap_or_else(|_| short(Outcome::refused_one(WORKER_FAILED, "The handoff's worker did not complete; the destination may be unchanged.")))
}

fn choose_handoff_package_path(app: &AppHandle, suggested_name: &str, directory: Option<PathBuf>) -> Result<Option<PathBuf>, String> {
    #[cfg(feature = "native-smoke")]
    if let Some(path) = native_smoke::take_chosen_path(app, "choose_handoff_package_path") {
        return Ok(Some(path));
    }
    let mut chooser = app
        .dialog()
        .file()
        .set_file_name(suggested_name)
        .add_filter("SWBPIPE handoff package", &[handoff_package_publish::PACKAGE_EXTENSION]);
    if let Some(directory) = directory {
        chooser = chooser.set_directory(directory);
    }
    let Some(selected) = chooser.blocking_save_file() else {
        return Ok(None);
    };
    selected.into_path().map(Some).map_err(|error| error.to_string())
}

fn choose_model_document_path(app: &AppHandle) -> Result<Option<PathBuf>, String> {
    #[cfg(feature = "native-smoke")]
    if let Some(path) = native_smoke::take_chosen_path(app, "choose_model_document_path") {
        return Ok(Some(path));
    }
    let Some(selected) = app
        .dialog()
        .file()
        .add_filter("SWBPIPE model document", &["json"])
        .blocking_pick_file()
    else {
        return Ok(None);
    };
    selected.into_path().map(Some).map_err(|error| error.to_string())
}

fn solve_preview_mechanics(model_payload: Value) -> Result<Value, String> {
    solve_preview_mechanics_value_with_mode(model_payload, PreviewSolverMode::default())
}

/// The producer's exact serialized bytes for the desktop's solve request
/// (`{"model": <model>, "materials": []}`): what the solve commands and jobs hand
/// the desktop, which reads its result and registers it from these bytes (b7-plan
/// R1, "Exact bytes to the desktop"), never a re-encoded value.
fn solve_preview_mechanics_with_mode(
    model_payload: Value,
    solver_mode: PreviewSolverMode,
) -> Result<String, String> {
    // The model moves into the request (no deep copy); `ingress` prices this wrapper.
    let request = ingress::native_request(model_payload);
    serde_json::to_string(&open_pipe_stress_product_physics::run_linear_static_preview_value_with_mode(request, solver_mode)?)
        .map_err(|error| error.to_string())
}

/// The same solve read as a value, for the native self-tests that inspect it.
fn solve_preview_mechanics_value_with_mode(
    model_payload: Value,
    solver_mode: PreviewSolverMode,
) -> Result<Value, String> {
    serde_json::from_str(&solve_preview_mechanics_with_mode(model_payload, solver_mode)?)
        .map_err(|error| error.to_string())
}

/// A solve always carries the session's model document; there is no implicit model.
#[cfg(test)]
fn resolve_solve_model_payload(model: Option<Value>) -> Result<Value, String> {
    model.ok_or_else(|| "PREVIEW-SOLVE-MODEL-REQUIRED: a solve carries the session's model document.".to_string())
}

use solve_jobs::{
    SolveJobCancellationReceipt, SolveJobError, SolveJobRegistry, SolveJobStartReceipt, SolveJobStatusReport,
    SolveResultDisposal, SolveResultsDisposal,
};

/// Starts a preview solve job (the desktop's one solve path). The body is the
/// raw UTF-8 JSON of the model document (`Uint8Array`/`ArrayBuffer`, sent as
/// `application/octet-stream`); header `x-swbpipe-solver-mode` selects
/// `sparse_interactive` or `dense_scrutiny` (absent: the default). The body is
/// prescanned and its ingress lease admitted before it is copied; the model is
/// materialized and solved only in the job's capped worker process. A JSON
/// body is refused: Tauri would already have materialized it unpriced.
#[tauri::command]
async fn start_preview_mechanics_job(
    request: tauri::ipc::Request<'_>,
    state: tauri::State<'_, SolveJobRegistry>,
) -> Result<SolveJobStartReceipt, SolveJobError> {
    let tauri::ipc::InvokeBody::Raw(body) = request.body() else {
        return Err(SolveJobError::InvalidRequest {
            message: "PREVIEW-SOLVE-RAW-BODY-REQUIRED: send the model document as raw UTF-8 JSON bytes.".into(),
        });
    };
    let mode = match request.headers().get(solve_jobs::SOLVER_MODE_HEADER) {
        None => None,
        Some(value) => Some(value.to_str().map_err(|_| SolveJobError::InvalidRequest {
            message: "unsupported preview solver mode header".into(),
        })?),
    };
    // C1: `native` keeps the result in native custody (never taken whole).
    let custody = request
        .headers()
        .get(solve_jobs::RESULT_CUSTODY_HEADER)
        .map(|value| value.to_str().ok())
        .map_or(Some(solve_jobs::ResultCustody::Webview), |value| value.and_then(|v| solve_jobs::ResultCustody::from_wire(Some(v))))
        .ok_or_else(|| SolveJobError::InvalidRequest { message: "unsupported result custody header".into() })?;
    state.start_with_custody(body, mode, custody)
}

#[tauri::command]
fn poll_preview_mechanics_job(
    state: tauri::State<'_, SolveJobRegistry>,
    job_id: String,
) -> Result<SolveJobStatusReport, SolveJobError> {
    state.status(&job_id)
}

/// The producer's exact result bytes as a raw response (an `ArrayBuffer` in
/// the webview). The job's result lease grows to 2R first; the webview must
/// call `dispose_preview_mechanics_result` once it has dropped its copy. Async
/// so that the growth's re-sampling (up to 2 s) never runs on the main thread.
#[tauri::command]
async fn take_preview_mechanics_job_result(
    state: tauri::State<'_, SolveJobRegistry>,
    job_id: String,
) -> Result<tauri::ipc::Response, SolveJobError> {
    state.take_result(&job_id).map(tauri::ipc::Response::new)
}

/// C1 native custody (slice 1): the base readers' dispatch verdict on a
/// retained result, read natively from the held bytes (`native_verdict`).
/// Raw args body `{jobId, modelJson?, invocationJson?}`; the response is the
/// reader's outcome JSON, as the wasm engine's `reader_dispatch_json` returns
/// it. Only the header check, copy reservation and body copy run here;
/// argument admission, diagnostics, parse admission and the reader run in
/// a blocking task.
#[tauri::command]
async fn read_preview_mechanics_job_verdict(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    native_verdict::verdict(&registry, invoke.body(), invoke.headers()).await.map(tauri::ipc::Response::new)
}

/// C1 native custody (slice 2): S, the summary of a retained result, built
/// natively from the held bytes (`result_summary`). Raw args body
/// `{jobId, modelJson, standing}`; the response is binary: S's JSON header
/// and its little-endian f64 planes (`result_planes`). Only the header
/// check, copy reservation and body copy run here; admission, parses and
/// projection run in a blocking task.
#[tauri::command]
async fn read_preview_mechanics_job_summary(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    result_summary::summary(&registry, invoke.body(), invoke.headers()).await.map(tauri::ipc::Response::new)
}

/// C1 native custody (slice 3): a page of a retained result's rows, the
/// exact published bytes, read natively (`result_detail`). Raw args body
/// `{jobId, filter, offset, limit}`; the response is binary: a JSON header
/// (total, ordinals, lengths) and the rows' texts. Only the header check,
/// copy reservation and body copy run here; admission, indexing, filtering
/// and the response run in a blocking task.
#[tauri::command]
async fn query_preview_mechanics_job_rows(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    result_detail::query_rows(&registry, invoke.body(), invoke.headers()).await.map(tauri::ipc::Response::new)
}

/// C1 native custody (slice 4's results navigator): the entity axis of a
/// retained result's rows under the panel's filters (`result_detail`). Raw
/// args body `{jobId, filter, probe}`; binary response as
/// `query_preview_mechanics_job_rows`'. Admission and the scan run in a
/// blocking task.
#[tauri::command]
async fn query_preview_mechanics_job_navigator(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    result_detail::query_navigator(&registry, invoke.body(), invoke.headers()).await.map(tauri::ipc::Response::new)
}

/// C1 native custody (slice 3): rows of a retained result by exact ordinal,
/// or the first or last row with an id or kind (`result_detail`). Raw args
/// body `{jobId, ordinals?, ids?, kinds?, match}`; binary response as
/// `query_preview_mechanics_job_rows`'. Admission and the lookup run in a
/// blocking task.
#[tauri::command]
async fn lookup_preview_mechanics_job_rows(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    result_detail::lookup_rows(&registry, invoke.body(), invoke.headers()).await.map(tauri::ipc::Response::new)
}

/// C1 native custody (slice 3): the reader's row semantics of a batch of a
/// retained result's rows, `reader_verdict::row_semantics_each` with the held
/// source (`result_detail`). Raw args body `{jobId, ordinals}`; the response
/// is the outcome array's JSON as raw bytes, so Tauri delivers an ArrayBuffer.
/// Admission and the read run in a blocking task.
#[tauri::command]
async fn read_preview_mechanics_job_row_semantics(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    result_detail::row_semantics(&registry, invoke.body(), invoke.headers()).await.map(result_detail::semantics_response)
}

/// C1 native custody (slice 3): the recorded source-block recovery facts of
/// a retained result and a page of its recorded cases (`result_detail`). Raw
/// args body `{jobId, offset, limit, raw?}`; binary response as
/// `query_preview_mechanics_job_rows`'. Admission and the read run in a
/// blocking task.
#[tauri::command]
async fn query_preview_mechanics_job_source_recovery(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    result_detail::query_source_recovery(&registry, invoke.body(), invoke.headers()).await.map(tauri::ipc::Response::new)
}

/// C1 native custody (slice 5's builder): the current (0.3.0) analysis-run
/// record of a retained result, built natively from the held bytes
/// (`analysis_run_v03_build`), returned as its preview header only. Raw args
/// body `{jobId, inputManifest: {manifest_ref, manifest_sha256,
/// canonical_bytes}, ruleCheckAggregate, rulePackExclusions}`; the response
/// is the header's JSON as raw bytes, so Tauri delivers an ArrayBuffer. Only
/// the header check, copy reservation and body copy run here; admission, the
/// parse and the passes run in a blocking task.
#[tauri::command]
async fn read_preview_mechanics_job_analysis_run_preview(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    analysis_run_v03_build::analysis_run_preview(&registry, invoke.body(), invoke.headers()).await.map(analysis_run_v03_build::response)
}

/// C1 native custody (slice 5's persistence): Record Run of a native-custody
/// solve from its job handle (`native_persistence`). Raw args body `{jobId,
/// inputManifest, ruleCheckAggregate, rulePackExclusions, expectedRecord:
/// {run_id, record_sha256, received_sha256}, request: {expected_base,
/// state_id, new_state, run_labels}}`; no result, record or manifest object
/// is sent. The record is rebuilt from the held bytes and must be the one the
/// session previewed; the run is stored in today's forms after the store's
/// checks and the connection's exact length limit. The reply is the store's
/// outcome (as `record_analysis_run`'s) as a JSON body. Only the header
/// check, copy reservation and body copy run here.
#[tauri::command]
async fn record_preview_mechanics_job_analysis_run(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    native_persistence::record_run(&registry, move || app_store_path(&app), invoke.body(), invoke.headers()).await
}

/// C1 native custody (slice 5's persistence): Save or Create Project with a
/// native-custody solve from its job handle (`native_persistence`). Raw args
/// body `{jobId, inputManifest, ruleCheckAggregate, rulePackExclusions,
/// expectedRecord, mode: "create"|"save", projectId?, projectName?, model,
/// editorIntents, proposal, selectedReviewTarget, modelHash,
/// confirmedRevision, expectedBase}`; no result, record or envelope hash is
/// sent. The reply is the stored project's small fields, hashes and what
/// happened to the result, as a JSON body; never the model, result or record.
#[tauri::command]
async fn save_preview_mechanics_job_local_project(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    native_persistence::save_project(&registry, move || app_store_path(&app), invoke.body(), invoke.headers()).await
}

/// C1 slice 6: open a stored project with its saved run reopened into
/// native custody (`stored_custody`). Raw args body `{projectId?}`; the reply
/// (a JSON body) is `open_local_project`'s envelope without the result and
/// the record, plus the run: a restored handle with its historical findings
/// and record header, or a named refusal with the model open for editing.
#[tauri::command]
async fn open_local_project_in_native_custody(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    stored_custody::open_project(&registry, move || app_store_path(&app), invoke.body(), invoke.headers()).await
}

/// C1 slice 6's save continuity: Save or Create Project of a project whose
/// saved run was reopened into native custody, from the restored handle
/// (`stored_save`). Raw args body `{jobId, expectedSource, envelopeBasis,
/// mode: "create"|"save", projectId?, projectName?, model, editorIntents,
/// proposal, selectedReviewTarget, confirmedRevision, expectedBase}`; no
/// result, record, model hash or envelope hash is sent. The stored run is
/// written as the legacy session wrote it back; the reply is the native
/// save's small reply with the restored run's findings, as a JSON body.
#[tauri::command]
async fn save_restored_result_local_project(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    stored_save::save_project(&registry, move || app_store_path(&app), invoke.body(), invoke.headers()).await
}

/// C1 slice 6: a recorded run reopened into native custody after the store's
/// verified read (`stored_custody`). Raw args body `{projectId, recordingId}`;
/// the reply (a JSON body) is the run and state summaries, the stored
/// manifest's canonical text and the restored handle with its findings.
#[tauri::command]
async fn read_analysis_run_in_native_custody(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    stored_custody::read_run(&registry, move || app_store_path(&app), invoke.body(), invoke.headers()).await
}

/// C1 interim for a restored result's C2 consumers (slice 6): its stored
/// record's exact bytes, copied whole only at or under 64 MiB
/// (`solve_jobs::MAX_DISPLAYABLE_RESULT_BYTES`), above it refused by name
/// (`RESULT-DETAIL-WEBVIEW-LIMIT`). The copy runs in a blocking task under a
/// lease of its size; the response is raw bytes (an ArrayBuffer).
#[tauri::command]
async fn read_restored_result_record_all(
    state: tauri::State<'_, SolveJobRegistry>,
    job_id: String,
) -> Result<tauri::ipc::Response, SolveJobError> {
    let registry = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || {
        registry.copy_restored_record_within(&job_id, solve_jobs::MAX_DISPLAYABLE_RESULT_BYTES).map(|(copy, lease)| {
            let response = tauri::ipc::Response::new(copy);
            drop(lease);
            response
        })
    })
    .await
    .unwrap_or_else(|_| Err(SolveJobError::InvalidRequest { message: "RESULT-DETAIL-FULL-COPY-FAILED: the copy ended without an outcome".into() }))
}

/// C1 interim (slice 4): a native-custody result's exact bytes, copied
/// whole for a C2 consumer (reports, comparisons, derivative exports,
/// handoffs; a rule check reads the held result by handle) only at or under 64 MiB
/// (`solve_jobs::MAX_DISPLAYABLE_RESULT_BYTES`); above it refused by name
/// (`RESULT-DETAIL-WEBVIEW-LIMIT`). The copy's lease is held as custody
/// until `release_preview_mechanics_job_full_copy` or disposal. The copy runs
/// in a blocking task; the response is raw bytes (an ArrayBuffer).
#[tauri::command]
async fn read_preview_mechanics_job_rows_all(
    state: tauri::State<'_, SolveJobRegistry>,
    job_id: String,
) -> Result<tauri::ipc::Response, SolveJobError> {
    let registry = (*state).clone();
    tauri::async_runtime::spawn_blocking(move || registry.copy_result_within(&job_id, solve_jobs::MAX_DISPLAYABLE_RESULT_BYTES))
        .await
        .unwrap_or_else(|_| Err(SolveJobError::InvalidRequest { message: "RESULT-DETAIL-FULL-COPY-FAILED: the copy ended without an outcome".into() }))
        .map(tauri::ipc::Response::new)
}

/// The webview dropped its C2 full copy of a native-custody result: its
/// custody lease is released; the held result stays.
#[tauri::command]
fn release_preview_mechanics_job_full_copy(
    state: tauri::State<'_, SolveJobRegistry>,
    job_id: String,
) -> Result<bool, SolveJobError> {
    state.release_full_copy(&job_id)
}

#[tauri::command]
fn dispose_preview_mechanics_result(
    state: tauri::State<'_, SolveJobRegistry>,
    streams: tauri::State<'_, Arc<native_csv_stream::CsvStreams>>,
    job_id: String,
) -> Result<SolveResultDisposal, SolveJobError> {
    // A CSV stream begun on this result ends with it (its partial file removed).
    streams.abort_job(Some(&job_id));
    state.dispose_result(&job_id)
}

/// Session reset: releases every retained-but-untaken result and every webview
/// custody lease, and abandons every queued or running job (a running job's
/// worker process is killed; it never publishes a result, and its supervisor
/// releases its owners after reaping the worker). The frontend calls it once on page load
/// (`beginSessionResultCustodyReset`), when the calling page holds no result copy and no handle
/// on an earlier page's jobs. The command carries no page identity, so it disposes whatever the
/// registry holds when it executes: a reset delivered late, after a later page has loaded,
/// would also retire that page's work (DEL-04-05 plan §7 item 7). Returns
/// `{released_results, released_bytes, abandoned_jobs}`.
#[tauri::command]
fn dispose_all_preview_mechanics_results(
    state: tauri::State<'_, SolveJobRegistry>,
    streams: tauri::State<'_, Arc<native_csv_stream::CsvStreams>>,
) -> SolveResultsDisposal {
    // The session reset ends every CSV stream (a fresh webview holds none).
    streams.abort_job(None);
    state.dispose_all_results()
}

#[tauri::command]
fn cancel_preview_mechanics_job(
    state: tauri::State<'_, SolveJobRegistry>,
    job_id: String,
    cancellation_token: String,
) -> Result<SolveJobCancellationReceipt, String> {
    state.cancel(&job_id, &cancellation_token)
}

#[tauri::command]
fn get_memory_pool_status(state: tauri::State<'_, SolveJobRegistry>) -> memory_pool::PoolStatus {
    state.pool_status()
}

#[tauri::command]
fn configure_memory_pool(
    state: tauri::State<'_, SolveJobRegistry>,
    pool_bytes: u64,
    invocation_budget_bytes: u64,
    acknowledge_above_recommended: bool,
) -> Result<memory_pool::PoolStatus, SolveJobError> {
    state.configure_pool(pool_bytes, invocation_budget_bytes, acknowledge_above_recommended)
}

fn build_sample_agent_proposal(
    result: Value,
    selected_target: Option<SelectedReviewTarget>,
) -> Value {
    let diagnostics = result
        .get("diagnostics")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let results = result
        .get("results")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let primary_ref = results
        .iter()
        .find(|item| {
            item.get("id").and_then(Value::as_str) == Some("result:force:pipe-P-120:axial")
        })
        .and_then(|item| item.get("id").and_then(Value::as_str))
        .or_else(|| {
            results
                .iter()
                .find(|item| {
                    item.get("kind").and_then(Value::as_str) == Some("element_local_axial_force")
                })
                .and_then(|item| item.get("id").and_then(Value::as_str))
        })
        .or_else(|| {
            diagnostics
                .iter()
                .find(|item| item.get("severity").and_then(Value::as_str) == Some("warning"))
                .and_then(|item| item.get("id").and_then(Value::as_str))
        })
        .unwrap_or("diagnostic:physics:rule-inputs-missing")
        .to_string();
    let (target_ref, target_kind) = selected_target
        .map(|target| (target.id, target.target_type.replace('_', " ")))
        .unwrap_or_else(|| (primary_ref, "computed mechanics".to_string()));
    let proposal = json!({
        "schema_version": "0.1.0",
        "document_kind": "openpipestress.product_preview.agent_proposal",
        "proposal_id": "proposal:physics-diagnostic-review",
        "model_ref": result.get("model_ref").cloned().unwrap_or_else(|| json!("project:invented-demo-loop-01")),
        "prompt": "Review current computed mechanics diagnostics and suggest a non-mutating follow-up.",
        "operation": {
            "operation_id": "op:review-computed-diagnostic",
            "operation_kind": "attach_design_knowledge",
            "operation_status": "draft_user_review_required",
            "affected_entity_ids": [target_ref],
            "changes": [
                {
                    "change_id": "change:add-review-note",
                    "change_kind": "attach_design_knowledge",
                    "target_ref": target_ref,
                    "before": format!("No review note attached for the selected {target_kind} context."),
                    "after": format!("Attach review note referencing the current computed preview {target_kind} context.")
                }
            ]
        },
        "rationale": format!("Generated from current preview mechanics context; selected review reference is {target_ref}. This narrative is review-only and does not mutate accepted model state."),
        "assumptions": [
            "The model is invented and not a project basis.",
            "No protected criteria, allowables, or owner-standard values are available."
        ],
        "validation": {
            "schema_validation": "passed",
            "constraint_validation": "warning_computed_context_requires_human_review",
            "diff_preview_status": "generated_from_computed_context",
            "application_status": "not_applied"
        },
        "audit_boundary": {
            "requires_user_acceptance": true,
            "mutates_accepted_model_state": false,
            "acceptance_recorded_as_review_only": true
        },
        "professional_boundary": {
            "human_review_required": true,
            "software_makes_compliance_claim": false,
            "software_makes_certification_claim": false,
            "software_makes_sealing_claim": false,
            "software_makes_approval_claim": false
        }
    });
    json!({
        "proposal": proposal,
        "application_status": "not_applied",
        "accepted_model_mutated": false
    })
}

#[tauri::command]
fn sample_agent_proposal(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError> {
    let (mut args, _lease) = command_ingress::admit(&registry, &invoke, "sample_agent_proposal", ArgsDecoding::Moved)?;
    respond(sample_agent_proposal_args(&mut args))
}

fn sample_agent_proposal_args(args: &mut Args) -> Result<Value, CommandError> {
    let mechanics_result = args.opt_value("mechanicsResult");
    let selected_target = args.decode::<Option<SelectedReviewTarget>>("selectedTarget")?;
    sample_agent_proposal_value(mechanics_result, selected_target).map_err(CommandError::Command)
}

fn sample_agent_proposal_value(
    mechanics_result: Option<Value>,
    selected_target: Option<SelectedReviewTarget>,
) -> Result<Value, String> {
    // The sample proposal reviews a result the session already has; it never
    // solves an implicit model.
    let result = mechanics_result.ok_or_else(|| {
        "PREVIEW-SOLVE-MODEL-REQUIRED: the sample proposal needs the session's mechanics result.".to_string()
    })?;
    Ok(build_sample_agent_proposal(result, selected_target))
}

#[tauri::command]
fn validate_model_operation(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError> {
    let (mut args, _lease) = command_ingress::admit(&registry, &invoke, "validate_model_operation", ArgsDecoding::Moved)?;
    respond(validate_model_operation_args(&mut args))
}

/// `{model, intent, claimedModelHash?}`.
fn model_operation_args(args: &mut Args) -> Result<(Value, Value, Option<Value>), CommandError> {
    Ok((args.value("model")?, args.value("intent")?, args.opt_value("claimedModelHash")))
}

fn validate_model_operation_args(args: &mut Args) -> Result<Value, CommandError> {
    let (model, intent, claimed_model_hash) = model_operation_args(args)?;
    validate_model_operation_value(model, intent, claimed_model_hash).map_err(CommandError::Command)
}

fn validate_model_operation_value(
    model: Value,
    intent: Value,
    claimed_model_hash: Option<Value>,
) -> Result<Value, String> {
    let outcome = validate_operation(&model, &intent, claimed_model_hash.as_ref());
    serde_json::to_value(outcome).map_err(|error| error.to_string())
}

#[tauri::command]
fn apply_model_operation(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError> {
    let (mut args, _lease) = command_ingress::admit(&registry, &invoke, "apply_model_operation", ArgsDecoding::Moved)?;
    respond(apply_model_operation_args(&mut args))
}

fn apply_model_operation_args(args: &mut Args) -> Result<Value, CommandError> {
    let (model, intent, claimed_model_hash) = model_operation_args(args)?;
    apply_model_operation_value(model, intent, claimed_model_hash).map_err(CommandError::Command)
}

fn apply_model_operation_value(
    model: Value,
    intent: Value,
    claimed_model_hash: Option<Value>,
) -> Result<Value, String> {
    let outcome = apply_operation(&model, &intent, claimed_model_hash.as_ref());
    serde_json::to_value(outcome).map_err(|error| error.to_string())
}

#[tauri::command]
fn generate_self_weight_operation_plan(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<NoCommandError>> {
    let (mut args, _lease) =
        command_ingress::admit(&registry, &invoke, "generate_self_weight_operation_plan", ArgsDecoding::Moved)?;
    respond(generate_self_weight_operation_plan_args(&mut args))
}

fn generate_self_weight_operation_plan_args(args: &mut Args) -> Result<Value, CommandError<NoCommandError>> {
    let (model, request) = (args.value("model")?, args.value("request")?);
    Ok(open_pipe_stress_self_weight_wasm::generate_plan(&model, &request))
}

#[tauri::command]
fn validate_model_operation_batch(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<NoCommandError>> {
    let (mut args, _lease) =
        command_ingress::admit(&registry, &invoke, "validate_model_operation_batch", ArgsDecoding::Moved)?;
    respond(model_operation_batch_args(&mut args, false))
}

#[tauri::command]
fn apply_model_operation_batch(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<NoCommandError>> {
    let (mut args, _lease) = command_ingress::admit(&registry, &invoke, "apply_model_operation_batch", ArgsDecoding::Moved)?;
    respond(model_operation_batch_args(&mut args, true))
}

/// `{model, batch, claimedModelHash?}`, validated or applied.
fn model_operation_batch_args(args: &mut Args, apply: bool) -> Result<Value, CommandError<NoCommandError>> {
    let (model, batch, claimed_model_hash) = (args.value("model")?, args.value("batch")?, args.opt_value("claimedModelHash"));
    Ok(if apply {
        open_pipe_stress_operation_applier::apply_operation_batch(&model, &batch, claimed_model_hash.as_ref())
    } else {
        open_pipe_stress_operation_applier::validate_operation_batch(&model, &batch, claimed_model_hash.as_ref())
    })
}

#[tauri::command]
fn convert_display_quantities(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<NoCommandError>> {
    let (mut args, _lease) = command_ingress::admit(&registry, &invoke, "convert_display_quantities", ArgsDecoding::Moved)?;
    respond(convert_display_quantities_args(&mut args))
}

fn convert_display_quantities_args(args: &mut Args) -> Result<Value, CommandError<NoCommandError>> {
    let input = args.value("input")?;
    Ok(open_pipe_stress_operation_applier::convert_display_quantities(&input))
}

/// B11 on-demand model checks (DEL-04-06 Design `on-demand-model-checks.md`;
/// DEL-04-07 `memory-budget-decision.md`, "On-demand model checks"): `{model}`
/// as a raw `args-json-v1` body, admitted as a solve is (the intake lease, the
/// worker's starting grant within the per-invocation budget) and checked in a
/// capped worker process whose grant grows on demand up to that budget, so its
/// working memory, whatever the model's shape, is held to the pool and the
/// budget. The worker returns the bounded report (`operation_applier::
/// model_checks_owned`), which is sent while its result lease is held. Nothing
/// is solved and the model is not written.
#[tauri::command]
async fn check_preview_model(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError> {
    let input = admit_model_checks_body(&registry, invoke.body(), invoke.headers())?;
    let registry = registry.inner().clone();
    tauri::async_runtime::spawn_blocking(move || model_checks_response(&registry, input))
        .await
        .unwrap_or_else(|_| Err(CommandError::Command("MODEL-CHECKS-WORKER-FAILED: the model checks' supervisor did not complete.".to_string())))
}

/// The intake of [`check_preview_model`] on a body and headers (testable without Tauri).
fn admit_model_checks_body(
    registry: &SolveJobRegistry,
    body: &tauri::ipc::InvokeBody,
    headers: &tauri::http::HeaderMap,
) -> Result<solve_jobs::ModelChecksInput, CommandError> {
    let raw = command_ingress::raw_args_body(body, headers, "check_preview_model")?;
    Ok(registry.admit_model_checks(raw)?)
}

/// The worker's report as the command's JSON response, sent while its result lease is held.
fn model_checks_response(registry: &SolveJobRegistry, input: solve_jobs::ModelChecksInput) -> Result<tauri::ipc::Response, CommandError> {
    match registry.run_model_checks(input) {
        Ok(solve_jobs::ModelChecksOutput { report, lease, .. }) => {
            let text = String::from_utf8(report)
                .map_err(|_| CommandError::Command("MODEL-CHECKS-REPORT-INVALID: the worker's report is not UTF-8.".to_string()))?;
            let response = tauri::ipc::Response::new(text);
            drop(lease);
            Ok(response)
        }
        Err(solve_jobs::ModelChecksError::Unavailable(error)) => Err(CommandError::Ingress(error)),
        Err(solve_jobs::ModelChecksError::Failed(message)) => Err(CommandError::Command(message)),
        Err(solve_jobs::ModelChecksError::Cancelled) => Err(CommandError::Command(
            "MODEL-CHECKS-CANCELLED: the check was cancelled before it reported; its worker was stopped.".to_string(),
        )),
    }
}

/// Cancels the on-demand model check in progress, if any: the desktop calls it
/// when the project session changes, which retires the check's request. A
/// check waiting for its starting grant stops waiting; a running check's
/// worker is killed and its grant released after the reap, as a cancelled
/// solve's is. A newer check and a session reset cancel it the same way.
/// Returns whether a check was in progress.
#[tauri::command]
fn cancel_model_checks(registry: tauri::State<'_, SolveJobRegistry>) -> bool {
    registry.cancel_model_checks()
}

#[tauri::command]
fn get_local_storage_capability(app: AppHandle) -> Result<StorageCapability, String> {
    let path = app_store_path(&app)?;
    let (connection, migration) = open_project_store(&path)?;
    Ok(StorageCapability {
        engine: "SQLite",
        bundled: true,
        fts5_available: fts5_available(&connection),
        network_required: false,
        daemon_required: false,
        telemetry_enabled: false,
        path_policy: "app-local user data path; no repository-default writes",
        large_file_policy:
            "reference external files by path/hash metadata; do not silently copy large files",
        database_path: path.display().to_string(),
        compile_options: sqlite_compile_options(&connection)?,
        migration_framework: migration.migration_framework,
        migration_status: migration.migration_status.clone(),
        store_schema_version: migration.store_schema_version,
        store_schema_target_version: migration.store_schema_target_version,
        migrations_applied_on_open: migration.migrations_applied_on_open.clone(),
    })
}

fn refuse_model_document(status: &ModelDocumentVersionStatus) -> String {
    let refusal = format!(
        "Model document refused for editing: status={}; source_schema_version={}; target_schema_version={}; {}",
        status.status, status.source_schema_version, status.target_schema_version, status.detail
    );
    // A retired project: what it means for its recorded runs (MD8 §3.3, ruling a2).
    match status.refusal_suffix() {
        "" => refusal,
        note => format!("{refusal} {note}"),
    }
}

/// W-13 §5.3: the one document validator's blocking findings, named with
/// their JSON paths, refuse the document. Warnings never refuse.
fn refuse_malformed_model_slots(model: &Value) -> Result<(), String> {
    let blocking: Vec<String> = open_pipe_stress_operation_applier::validate_model_document(model)
        .into_iter()
        .filter(open_pipe_stress_operation_applier::DocumentDiagnostic::is_blocking)
        .map(|finding| format!("{} at {}: {}", finding.code, finding.path, finding.message))
        .collect();
    if blocking.is_empty() {
        return Ok(());
    }
    Err(format!("Model document refused: malformed model-data slots: {}", blocking.join(" | ")))
}

/// The one-current-version check alone (DEL-02-05 CLM-003): a document that is
/// not current is refused by name. Project persistence adds the blocking-slot
/// refusal (`check_model_document_for_persist`); a saved model state uses this
/// alone, since a state may hold an incomplete model (W-12 §2, `MODEL_INCOMPLETE`).
fn check_model_document_version(model: &Value) -> Result<ModelDocumentVersionStatus, String> {
    let status = evaluate_model_document(model);
    if status.is_refused() {
        return Err(refuse_model_document(&status));
    }
    Ok(status)
}

/// The version check for create/save (DEL-02-05 CLM-003): a document that is
/// not current is refused by name. A current document is persisted exactly as
/// received, with the received hash evidence; nothing is migrated, normalized
/// or re-stamped.
fn check_model_document_for_persist(model: &Value) -> Result<ModelDocumentVersionStatus, String> {
    let status = check_model_document_version(model)?;
    // W-13 §5.3 (S2): create and save refuse a document whose model-data
    // slots carry a blocking validator finding, named with its JSON path;
    // nothing is repaired. Warnings never refuse.
    refuse_malformed_model_slots(model)?;
    Ok(status)
}

#[cfg(test)]
fn hash_value_string(hash: &Value) -> String {
    hash.get("value")
        .and_then(Value::as_str)
        .unwrap_or("not_reported")
        .to_string()
}

#[cfg(test)]
fn model_payload_hash(model: &Value) -> String {
    format!(
        "sha256:{}",
        open_pipe_stress_operation_applier::sha256_hex(
            &open_pipe_stress_operation_applier::canonical_json(model)
        )
    )
}

#[cfg(test)]
fn computed_model_hash(model: &Value, project_id: &str) -> Value {
    json!({
        "algorithm": "sha256",
        "canonicalization": "rfc8785_jcs",
        "payload_scope": "model_payload",
        "payload_ref": project_id,
        "value": model_payload_hash(model),
        "hash_status": "computed_local_preview"
    })
}

#[cfg(any(test, feature = "native-smoke"))]
fn computed_project_envelope_hash(
    project_id: &str,
    model: &Value,
    editor_intents: &Value,
    proposal: &Value,
    selected_review_target: &Value,
    mechanics_result: &Value,
    analysis_run: &Value,
    model_hash: &Value,
) -> Value {
    let payload = json!({
        "model": model,
        "editor_intents": editor_intents,
        "proposal": proposal,
        "selected_review_target": selected_review_target,
        "mechanics_result": mechanics_result,
        "analysis_run": analysis_run,
        "model_hash": model_hash
    });
    let value = format!(
        "sha256:{}",
        open_pipe_stress_operation_applier::sha256_hex(
            &open_pipe_stress_operation_applier::canonical_json(&payload)
        )
    );
    json!({
        "algorithm": "sha256",
        "canonicalization": "rfc8785_jcs",
        "payload_scope": "project_envelope_payload",
        "payload_excludes": "storage_summary_and_envelope_hash_carrier_fields",
        "payload_ref": project_id,
        "value": value,
        "hash_status": "computed_local_preview"
    })
}

#[tauri::command]
fn create_local_project(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError> {
    create_local_project_ingress(&registry, invoke.body(), invoke.headers(), || app_store_path(&app))
}

/// `create_local_project` on a body and headers (testable without Tauri). The
/// admission comes first: a refusal there (the only typed refusal the window
/// re-sends) returns before the arguments exist and before `store` is called.
fn create_local_project_ingress(
    registry: &SolveJobRegistry,
    body: &tauri::ipc::InvokeBody,
    headers: &tauri::http::HeaderMap,
    store: impl FnOnce() -> Result<PathBuf, String>,
) -> Result<tauri::ipc::Response, CommandError> {
    let (mut args, lease) = command_ingress::admit_body(registry, body, headers, "create_local_project", ArgsDecoding::Moved)?;
    // The stored-run rule's comparison of the stored model runs under the command's own admission.
    let memory = stored_read::PoolReadMemory::new(registry, &lease);
    respond(create_local_project_args(&mut args, store, &memory))
}

/// `{model, editorIntents?, proposal?, selectedReviewTarget?, mechanicsResult?,
/// analysisRun?, modelHash?, projectEnvelopeHash?, confirmedRevision?, heldRun?}`.
fn create_local_project_args(
    args: &mut Args,
    store: impl FnOnce() -> Result<PathBuf, String>,
    memory: &dyn stored_read::ReadMemory,
) -> Result<LocalProjectEnvelope, CommandError> {
    let model = args.value("model")?;
    let editor_intents = args.opt_value("editorIntents");
    let proposal = args.opt_value("proposal");
    let selected_review_target = args.opt_value("selectedReviewTarget");
    let mechanics_result = args.opt_value("mechanicsResult");
    let analysis_run = args.opt_value("analysisRun");
    let model_hash = args.opt_value("modelHash");
    let project_envelope_hash = args.opt_value("projectEnvelopeHash");
    let confirmed_revision = args.decode::<Option<String>>("confirmedRevision")?;
    let held_run = args.decode::<Option<stored_run_guard::StoredRunName>>("heldRun")?;
    store()
        .and_then(|path| {
            create_project_in_store_within(path, model, editor_intents, proposal, selected_review_target, mechanics_result, analysis_run, model_hash, project_envelope_hash, confirmed_revision, held_run.as_ref(), memory)
        })
        .map_err(CommandError::Command)
}

/// `create_local_project` on a given store: one `BEGIN IMMEDIATE` transaction
/// from the preparation's reads through the replacement check, the write and
/// the commit (HELP_HUMAN rulings 2026-10-10). The race tests call this path.
#[cfg(test)]
fn create_project_in_store(
    path: PathBuf,
    model: Value,
    editor_intents: Option<Value>,
    proposal: Option<Value>,
    selected_review_target: Option<Value>,
    mechanics_result: Option<Value>,
    analysis_run: Option<Value>,
    model_hash: Option<Value>,
    project_envelope_hash: Option<Value>,
    confirmed_revision: Option<String>,
) -> Result<LocalProjectEnvelope, String> {
    create_project_in_store_within(path, model, editor_intents, proposal, selected_review_target, mechanics_result, analysis_run, model_hash, project_envelope_hash,
        confirmed_revision, None, &stored_read::UnmeteredReadMemory)
}

/// `create_project_in_store` with the run the request names and the command's memory.
#[allow(clippy::too_many_arguments)]
fn create_project_in_store_within(
    path: PathBuf,
    model: Value,
    editor_intents: Option<Value>,
    proposal: Option<Value>,
    selected_review_target: Option<Value>,
    mechanics_result: Option<Value>,
    analysis_run: Option<Value>,
    model_hash: Option<Value>,
    project_envelope_hash: Option<Value>,
    confirmed_revision: Option<String>,
    held_run: Option<&stored_run_guard::StoredRunName>,
    memory: &dyn stored_read::ReadMemory,
) -> Result<LocalProjectEnvelope, String> {
    let (mut connection, migration) = open_project_store(&path)?;
    // One write transaction from the preparation's reads to the commit.
    let transaction = immediate_transaction(&mut connection)?;
    let project_id = project_id_from_model(&model);
    let project_name = project_name_from_model(&model);
    let editor_intents = normalized_editor_intents(editor_intents);
    let proposal = normalized_proposal(proposal);
    let selected_review_target = normalized_selected_review_target(selected_review_target);
    let mechanics_result = mechanics_result.unwrap_or(Value::Null);
    let analysis_run = analysis_run.unwrap_or(Value::Null);
    let model_hash = model_hash.unwrap_or(Value::Null);
    let project_envelope_hash = project_envelope_hash.unwrap_or(Value::Null);
    let document_version = check_model_document_for_persist(&model)?;
    let stored_run_name = guarded_write_project_rows_naming(
        &transaction,
        confirmed_revision.as_deref(),
        None,
        held_run,
        memory,
        &project_id,
        &project_name,
        &model,
        &editor_intents,
        &proposal,
        &selected_review_target,
        &mechanics_result,
        &analysis_run,
        &model_hash,
        &project_envelope_hash,
    )?;
    transaction.commit().map_err(|error| error.to_string())?;
    Ok(LocalProjectEnvelope {
        summary: project_summary(
            project_id,
            project_name,
            &model,
            path,
            &migration,
            &editor_intents,
            &proposal,
            &selected_review_target,
            &mechanics_result,
            &analysis_run,
            &model_hash,
            &project_envelope_hash,
            "Created local SQLite project snapshot without external file copies.".to_string(),
        ),
        model,
        editor_intents,
        proposal,
        selected_review_target,
        mechanics_result,
        analysis_run,
        model_hash,
        project_envelope_hash,
        model_document_version: serde_json::to_value(document_version)
            .map_err(|error| error.to_string())?,
        stored_result_withheld: None,
        stored_run_name,
    })
}

#[tauri::command]
fn open_local_project(
    app: AppHandle,
    project_id: Option<String>,
) -> Result<Option<LocalProjectEnvelope>, String> {
    open_project_in_store(app_store_path(&app)?, project_id.as_deref())
}

/// `open_local_project` on a given store.
fn open_project_in_store(
    path: PathBuf,
    project_id: Option<&str>,
) -> Result<Option<LocalProjectEnvelope>, String> {
    let (connection, migration) = open_project_store(&path)?;
    load_project(&connection, project_id)?
        .map(|record| {
            // DEL-02-05 CLM-003: the restored document is opened exactly as
            // stored when its version is current; any other version is refused
            // by name (re-author), never migrated.
            let status = evaluate_model_document(&record.model);
            if status.is_refused() {
                return Err(refuse_model_document(&status));
            }
            // W-13 §5.3: a stored document with a malformed model-data slot is
            // refused by name, never repaired.
            refuse_malformed_model_slots(&record.model)?;
            let model = record.model;
            Ok(LocalProjectEnvelope {
                summary: project_summary(
                    record.project_id,
                    record.project_name,
                    &model,
                    path.clone(),
                    &migration,
                    &record.editor_intents,
                    &record.proposal,
                    &record.selected_review_target,
                    &record.mechanics_result,
                    &record.analysis_run,
                    &record.model_hash,
                    &record.project_envelope_hash,
                    "Opened local SQLite project snapshot.".to_string(),
                ),
                model,
                editor_intents: record.editor_intents,
                proposal: record.proposal,
                selected_review_target: record.selected_review_target,
                mechanics_result: record.mechanics_result,
                analysis_run: record.analysis_run,
                model_hash: record.model_hash,
                project_envelope_hash: record.project_envelope_hash,
                model_document_version: serde_json::to_value(status)
                    .map_err(|error| error.to_string())?,
                stored_result_withheld: record.withheld,
                stored_run_name: None,
            })
        })
        .transpose()
}

#[tauri::command]
fn list_local_projects(app: AppHandle) -> Result<Vec<LocalProjectIndexEntry>, String> {
    let path = app_store_path(&app)?;
    let (connection, _migration) = open_project_store(&path)?;
    list_projects(&connection)
}

#[tauri::command]
fn save_local_project(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError> {
    save_local_project_ingress(&registry, invoke.body(), invoke.headers(), || app_store_path(&app))
}

/// `save_local_project` on a body and headers (testable without Tauri), as
/// [`create_local_project_ingress`]: the admission first, then the store.
fn save_local_project_ingress(
    registry: &SolveJobRegistry,
    body: &tauri::ipc::InvokeBody,
    headers: &tauri::http::HeaderMap,
    store: impl FnOnce() -> Result<PathBuf, String>,
) -> Result<tauri::ipc::Response, CommandError> {
    let (mut args, lease) = command_ingress::admit_body(registry, body, headers, "save_local_project", ArgsDecoding::Moved)?;
    // Issue 519: a stored proposal the save keeps is read under the command's own admission.
    let memory = stored_read::PoolReadMemory::new(registry, &lease);
    respond(save_local_project_args_within(&mut args, store, &memory))
}

/// `{request}` (snake_case fields, see `SaveLocalProjectRequest`).
#[cfg(test)]
fn save_local_project_args(
    args: &mut Args,
    store: impl FnOnce() -> Result<PathBuf, String>,
) -> Result<LocalProjectEnvelope, CommandError> {
    save_local_project_args_within(args, store, &stored_read::UnmeteredReadMemory)
}

/// `save_local_project_args` with the command's memory, under which a kept
/// stored proposal is read (issue 519).
fn save_local_project_args_within(
    args: &mut Args,
    store: impl FnOnce() -> Result<PathBuf, String>,
    memory: &dyn stored_read::ReadMemory,
) -> Result<LocalProjectEnvelope, CommandError> {
    // Issue 519: `keep_stored_proposal` as sent (absent: `None`), beside the request's other fields.
    let (request, keep) = args.decode_with("request", |mut value| {
        let keep = value.as_object_mut().and_then(|map| map.remove("keep_stored_proposal"));
        SaveLocalProjectRequest::from_value(value).map(|request| (request, keep))
    })?;
    store().and_then(|path| save_project_in_store_keeping(path, request, keep, memory)).map_err(CommandError::Command)
}

/// `save_local_project` on a given store, with the same single transaction as
/// `create_project_in_store`.
fn save_project_in_store(path: PathBuf, request: SaveLocalProjectRequest) -> Result<LocalProjectEnvelope, String> {
    save_project_in_store_keeping(path, request, None, &stored_read::UnmeteredReadMemory)
}

/// `save_project_in_store` with the request's `keep_stored_proposal` as sent
/// (issue 519): with it, the stored proposal is kept as stored, read and
/// hashed under `memory`; the reply's `proposal` is then null (the stored
/// proposal stays in the store) and its envelope hash the store's.
fn save_project_in_store_keeping(path: PathBuf, request: SaveLocalProjectRequest, keep: Option<Value>, memory: &dyn stored_read::ReadMemory) -> Result<LocalProjectEnvelope, String> {
    // Refused before the store is opened; nothing is written.
    let keep = keep_stored_proposal("keep_stored_proposal", keep, false, Some(&request.proposal), request.confirmed_revision.as_deref())?;
    if keep && !request.project_envelope_hash.is_null() {
        return Err(format!("{STORED_PROPOSAL_KEEP_REFUSED}: a save with `keep_stored_proposal` carries no envelope hash; the store computes it over what it stores. Nothing was saved."));
    }
    let (mut connection, migration) = open_project_store(&path)?;
    // One write transaction from the preparation's reads to the commit.
    let transaction = immediate_transaction(&mut connection)?;
    let editor_intents = normalized_editor_intents(Some(request.editor_intents));
    let mut proposal = normalized_proposal(Some(request.proposal));
    let selected_review_target =
        normalized_selected_review_target(Some(request.selected_review_target));
    let mechanics_result = request.mechanics_result;
    let analysis_run = request.analysis_run;
    let model = request.model;
    let model_hash = request.model_hash;
    let mut project_envelope_hash = request.project_envelope_hash;
    let mut kept_count = None;
    let stored_run_name;
    let document_version = check_model_document_for_persist(&model)?;
    if keep {
        // The checks of `guarded_write_project_rows`, then the stored proposal read in this
        // transaction: the envelope hash is computed over it and its text is left as stored.
        refuse_unconfirmed_replacement(&transaction, &request.project_id, request.confirmed_revision.as_deref(), request.expected_base.as_deref())?;
        let model_json = serde_json::to_string(&model).map_err(|error| error.to_string())?;
        stored_run_guard::refuse_dropping_stored_run(&transaction, &request.project_id, &mechanics_result, &analysis_run, stored_run_guard::RequestModel::Text { value: &model, text: &model_json },
            request.held_run.as_ref(), solve_jobs::MAX_DISPLAYABLE_RESULT_BYTES, memory)?;
        let kept = read_kept_proposal(&transaction, &request.project_id, memory)?;
        // The canonical writer's key-order scratch over the request's values (the kept value's is reserved with it).
        let scratch = [&model, &editor_intents, &selected_review_target, &mechanics_result, &analysis_run, &model_hash]
            .into_iter()
            .map(crate::analysis_run_v03_build::sort_scratch_bytes)
            .max()
            .unwrap_or(0);
        let hashing = memory.reserve("hashing the project envelope", scratch).map_err(|why| {
            format!("{STORED_PROPOSAL_KEEP_REFUSED}: project `{}`'s project envelope could not be hashed ({why}). Nothing was saved.", stored_read::shown(&request.project_id))
        })?;
        project_envelope_hash = kept_proposal_envelope_hash(&model, &editor_intents, &kept.value, &selected_review_target, &mechanics_result, &analysis_run, &model_hash);
        drop(hashing);
        let text = |value: &Value| serde_json::to_string(value).map_err(|error| error.to_string());
        let (editor_intents_json, selected_review_target_json) = (text(&editor_intents)?, text(&selected_review_target)?);
        let (mechanics_result_json, analysis_run_json, model_hash_json, project_envelope_hash_json) = (text(&mechanics_result)?, text(&analysis_run)?, text(&model_hash)?, text(&project_envelope_hash)?);
        let texts = ProjectTexts {
            model_json: &model_json,
            editor_intents_json: &editor_intents_json,
            proposal_json: &kept.text,
            selected_review_target_json: &selected_review_target_json,
            mechanics_result_json: &mechanics_result_json,
            analysis_run_json: &analysis_run_json,
            model_hash_json: &model_hash_json,
            project_envelope_hash_json: &project_envelope_hash_json,
        };
        update_project_texts_keeping_proposal(&transaction, &request.project_id, &request.project_name, &texts, now_unix_seconds()?).map_err(|error| error.to_string())?;
        stored_run_name = stored_run_guard::stored_run_name(&transaction, &request.project_id)?;
        // Only the summary's count reads the kept value; the reply carries no stored proposal.
        kept_count = Some(proposal_count(&kept.value));
        proposal = Value::Null;
    } else {
        stored_run_name = guarded_write_project_rows_naming(
            &transaction,
            request.confirmed_revision.as_deref(),
            request.expected_base.as_deref(),
            request.held_run.as_ref(),
            memory,
            &request.project_id,
            &request.project_name,
            &model,
            &editor_intents,
            &proposal,
            &selected_review_target,
            &mechanics_result,
            &analysis_run,
            &model_hash,
            &project_envelope_hash,
        )?;
    }
    transaction.commit().map_err(|error| error.to_string())?;
    let mut summary = project_summary(
        request.project_id,
        request.project_name,
        &model,
        path,
        &migration,
        &editor_intents,
        &proposal,
        &selected_review_target,
        &mechanics_result,
        &analysis_run,
        &model_hash,
        &project_envelope_hash,
        "Saved current project model snapshot without external file copies.".to_string(),
    );
    if let Some(count) = kept_count {
        summary.proposal_count = count;
    }
    Ok(LocalProjectEnvelope {
        summary,
        model,
        editor_intents,
        proposal,
        selected_review_target,
        mechanics_result,
        analysis_run,
        model_hash,
        project_envelope_hash,
        model_document_version: serde_json::to_value(document_version)
            .map_err(|error| error.to_string())?,
        stored_result_withheld: None,
        stored_run_name,
    })
}

// ---------------------------------------------------------------------------
// Local rule-pack storage and validation commands (Phase C2 backend seam).
//
// Rule packs are separate user-controlled documents
// (schemas/rule_pack.schema.yaml), not members of the preview model
// document. They persist only in the local SQLite store
// (local_rule_packs, store v10) and are never committed to the repository,
// transmitted, or exported by default (OPS-K-PRIV-1, PRD §17.3). Validation
// and checksum computation route through core/rules via
// open_pipe_stress_rule_pack_document; statuses are software findings only
// and never professional, certification, sealing, authentication, or
// code-compliance claims (OPS-K-AUTH-1).
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
struct LocalRulePackIndexEntry {
    project_id: String,
    rule_pack_id: String,
    rule_pack_name: String,
    rule_pack_version: String,
    lifecycle_status: String,
    privacy_class: String,
    storage_mode: &'static str,
    created_at_unix: i64,
    updated_at_unix: i64,
}

#[derive(Debug, Serialize)]
struct LocalRulePackEnvelope {
    project_id: String,
    rule_pack_id: String,
    storage_mode: &'static str,
    created_at_unix: i64,
    updated_at_unix: i64,
    document: Value,
    validation: Value,
    message: String,
}

#[derive(Debug, Serialize)]
struct LocalRulePackDeleteReceipt {
    project_id: String,
    rule_pack_id: String,
    deleted: bool,
    message: String,
}

fn rule_pack_document_string(document: &Value, pointer: &str) -> String {
    document
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or("TBD")
        .to_string()
}

fn rule_pack_id_from_document(document: &Value) -> Result<String, String> {
    document
        .pointer("/metadata/rule_pack_id")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .ok_or_else(|| {
            "rule-pack document must carry a non-empty metadata.rule_pack_id".to_string()
        })
}

fn rule_pack_validation_value(document: &Value, public_export_requested: bool) -> Value {
    serde_json::to_value(rule_pack_document::validate_rule_pack_document(
        document,
        public_export_requested,
    ))
    .unwrap_or_else(|error| {
        json!({
            "document_kind": "openpipestress.rule_pack.document_validation",
            "serialization_error": error.to_string(),
        })
    })
}

/// The validation embedded in a blocked-run response (W-17, DEL-06-02
/// `Design/rule-pack-unit-check.md` §2.6): the whole validation without its
/// `unit_check`. Unit-check diagnostics carry pack ids and unit tokens, which
/// may be private; they appear only in validation responses to the local Rule
/// Pack Manager (`validate_rule_pack`, save and open), never in run responses.
fn run_response_rule_pack_validation_value(document: &Value) -> Value {
    let mut validation = rule_pack_validation_value(document, false);
    if let Some(members) = validation.as_object_mut() {
        members.remove("unit_check");
    }
    validation
}

struct StoredRulePackRow {
    document: Value,
    created_at_unix: i64,
    updated_at_unix: i64,
}

fn upsert_rule_pack(
    connection: &Connection,
    project_id: &str,
    rule_pack_id: &str,
    document: &Value,
) -> Result<(i64, i64), String> {
    let document_json = serde_json::to_string(document).map_err(|error| error.to_string())?;
    let now = now_unix_seconds()?;
    connection
        .execute(
            "
            INSERT INTO local_rule_packs (
                project_id, rule_pack_id, document_json, created_at_unix, updated_at_unix
            )
            VALUES (?1, ?2, ?3, ?4, ?4)
            ON CONFLICT(project_id, rule_pack_id) DO UPDATE SET
                document_json = excluded.document_json,
                updated_at_unix = excluded.updated_at_unix
            ",
            params![project_id, rule_pack_id, document_json, now],
        )
        .map_err(|error| error.to_string())?;
    let created_at: i64 = connection
        .query_row(
            "SELECT created_at_unix FROM local_rule_packs WHERE project_id = ?1 AND rule_pack_id = ?2",
            params![project_id, rule_pack_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    Ok((created_at, now))
}

fn load_rule_pack(
    connection: &Connection,
    project_id: &str,
    rule_pack_id: &str,
) -> Result<Option<StoredRulePackRow>, String> {
    connection
        .query_row(
            "
            SELECT document_json, created_at_unix, updated_at_unix
            FROM local_rule_packs
            WHERE project_id = ?1 AND rule_pack_id = ?2
            ",
            params![project_id, rule_pack_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()
        .map_err(|error| error.to_string())?
        .map(|(document_json, created_at_unix, updated_at_unix)| {
            serde_json::from_str(&document_json)
                .map(|document| StoredRulePackRow {
                    document,
                    created_at_unix,
                    updated_at_unix,
                })
                .map_err(|error| error.to_string())
        })
        .transpose()
}

fn list_rule_packs(
    connection: &Connection,
    project_id: Option<&str>,
) -> Result<Vec<LocalRulePackIndexEntry>, String> {
    let mut statement = connection
        .prepare(
            "
            SELECT project_id, rule_pack_id, document_json, created_at_unix, updated_at_unix
            FROM local_rule_packs
            WHERE (?1 IS NULL OR project_id = ?1)
            ORDER BY project_id, rule_pack_id
            ",
        )
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map(params![project_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
            ))
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    rows.into_iter()
        .map(
            |(project_id, rule_pack_id, document_json, created_at_unix, updated_at_unix)| {
                let document: Value =
                    serde_json::from_str(&document_json).map_err(|error| error.to_string())?;
                Ok(LocalRulePackIndexEntry {
                    project_id,
                    rule_pack_id,
                    rule_pack_name: rule_pack_document_string(&document, "/metadata/name"),
                    rule_pack_version: rule_pack_document_string(
                        &document,
                        "/metadata/rule_pack_version",
                    ),
                    lifecycle_status: rule_pack_document_string(
                        &document,
                        "/metadata/lifecycle_status",
                    ),
                    privacy_class: rule_pack_document_string(
                        &document,
                        "/classification/privacy_class",
                    ),
                    storage_mode: "local_sqlite",
                    created_at_unix,
                    updated_at_unix,
                })
            },
        )
        .collect()
}

fn delete_rule_pack(
    connection: &Connection,
    project_id: &str,
    rule_pack_id: &str,
) -> Result<bool, String> {
    let affected = connection
        .execute(
            "DELETE FROM local_rule_packs WHERE project_id = ?1 AND rule_pack_id = ?2",
            params![project_id, rule_pack_id],
        )
        .map_err(|error| error.to_string())?;
    Ok(affected > 0)
}

#[tauri::command]
fn validate_rule_pack(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError> {
    let (mut args, _lease) = command_ingress::admit(&registry, &invoke, "validate_rule_pack", ArgsDecoding::Moved)?;
    respond(validate_rule_pack_args(&mut args))
}

fn validate_rule_pack_args(args: &mut Args) -> Result<Value, CommandError> {
    let document = args.value("document")?;
    let public_export_requested = args.decode::<Option<bool>>("publicExportRequested")?;
    validate_rule_pack_value(document, public_export_requested).map_err(CommandError::Command)
}

fn validate_rule_pack_value(
    document: Value,
    public_export_requested: Option<bool>,
) -> Result<Value, String> {
    Ok(rule_pack_validation_value(
        &document,
        public_export_requested.unwrap_or(false),
    ))
}

/// Run a rule pack's checks against a solved model and return one outcome per
/// check and load case or combination (completion plan C4; rule-pack format
/// 0.5.0, DEL-06-01 Design `rule-pack-0.5.0.md` §2.7). The pack is validated
/// first; a pack with blocking validation findings (any format other than
/// 0.5.0 among them) is reported as `RULE_INPUTS_INCOMPLETE` without running
/// checks. Solver values are resolved from the solved result this session's
/// native custody holds under `jobId` (a fresh solve's handle; this command
/// does not solve and the web view sends no copy of the result) by each
/// input's in-pack selector on each basis (§2.5); user values and value-slot limits come from
/// `supplied_value_bindings`. This emits only the automatic rule-check statuses
/// and makes no professional, certification, sealing, authentication, approval,
/// or code-compliance claim. The held result is parsed and checked in a
/// blocking task, off the main thread.
#[tauri::command]
async fn run_rule_checks(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError> {
    let (mut args, lease) = admit_rule_check_args(&registry, invoke.body(), invoke.headers())?;
    let registry = registry.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        // The reply's text is made, and custody rechecked, before it is handed over.
        let response = run_rule_checks_args(&mut args, &|| app_store_path(&app), &registry).map(|(text, reply_lease)| {
            let response = tauri::ipc::Response::new(text);
            drop(reply_lease);
            response
        });
        drop(lease);
        response
    })
    .await
    .unwrap_or_else(|_| Err(CommandError::Command("RULE-CHECK-WORKER-FAILED: the rule check's worker did not complete.".to_string())))
}

/// `run_rule_checks`'s admission of its raw arguments, the command's own
/// ([`command_ingress::admit_body`]).
fn admit_rule_check_args(
    registry: &SolveJobRegistry,
    body: &tauri::ipc::InvokeBody,
    headers: &tauri::http::HeaderMap,
) -> Result<(Args, memory_pool::Lease), solve_jobs::SolveJobError> {
    command_ingress::admit_body(registry, body, headers, "run_rule_checks", ArgsDecoding::Moved)
}

/// `preview_rule_solver_rows`'s admission of its raw arguments, bounded before
/// their prescan and parse: see [`rule_solver_selection::MAX_PREVIEW_ARGS_BYTES`].
fn admit_preview_args(
    registry: &SolveJobRegistry,
    body: &tauri::ipc::InvokeBody,
    headers: &tauri::http::HeaderMap,
) -> Result<(Args, memory_pool::Lease), solve_jobs::SolveJobError> {
    command_ingress::admit_body_within(registry, body, headers, "preview_rule_solver_rows", ArgsDecoding::Moved, rule_solver_selection::MAX_PREVIEW_ARGS_BYTES)
}

/// The refusal of a rule check sent a copy of the result instead of its handle.
const RULE_CHECK_SOLVED_ENVELOPE_RETIRED: &str = "RULE_CHECK_SOLVED_ENVELOPE_RETIRED";
/// The refusal of a handle that selects no result this session holds natively.
const RULE_CHECK_RESULT_NOT_HELD: &str = "RULE_CHECK_RESULT_NOT_HELD";

/// The custody a rule check reads under: this session's native custody of the
/// result `job_id` names, taken as a share of its exact held bytes. Refused by
/// name, before any byte is read, for a handle the registry does not know (never
/// issued by this registry, or pruned after disposal), one whose result was
/// disposed or taken into the web view, one held in web view custody rather than
/// natively, and a restored (saved or recorded) run, which has historical
/// standing only: the web view refused that last one as
/// `RULE_NATIVE_INVOCATION_REQUIRED`, and so does this. `allow_restored` admits
/// a restored run for display-only readers. Every outcome reached after this
/// share is taken, a refusal included, is answered through [`answer_while_held`].
fn acquire_rule_check_source(registry: &SolveJobRegistry, job_id: &str, allow_restored: bool) -> Result<Arc<solve_jobs::HeldResult>, CommandError> {
    let not_held = |reason: String| CommandError::Command(format!("{RULE_CHECK_RESULT_NOT_HELD}: {reason}"));
    match registry.result_origin(job_id) {
        None => return Err(not_held(format!("{} is not a result held in this session", stored_read::shown(job_id)))),
        Some(solve_jobs::ResultOrigin::Restored(_)) if !allow_restored => {
            return Err(CommandError::Command(
                "RULE_NATIVE_INVOCATION_REQUIRED: reference or saved data is not a fresh supported solve.".to_string(),
            ))
        }
        Some(_) => {}
    }
    if registry.result_custody(job_id) != Some(solve_jobs::ResultCustody::Native) {
        return Err(not_held(format!("{} is not held natively", stored_read::shown(job_id))));
    }
    registry.held_result(job_id).map_err(|_| not_held(format!("{} is not a result held in this session", stored_read::shown(job_id))))
}

/// The held result `held` parsed from its exact bytes under a result-parse lease
/// priced by the prescan, as the native readers parse it. The lease is returned
/// with the value and must outlive it. A result holding a number outside the
/// checked JSON profile is refused as the web view's registration refused it
/// ([`outside_checked_json_profile`]). Called under the share it reads; its
/// refusals are answered through [`answer_while_held`].
fn read_rule_check_source(registry: &SolveJobRegistry, held: &solve_jobs::HeldResult) -> Result<(Value, memory_pool::Lease), CommandError> {
    #[cfg(test)]
    crate::native_verdict::tests::gate::pass(crate::native_verdict::tests::gate::key(registry, "rule-check-read"));
    let bounds = native_verdict::prescan_in_order(registry, &[("source", Some(held.text()))])?;
    let (bound, _) = bounds[0].expect("the held source is prescanned");
    let lease = registry.acquire_result_parse(bound.materialization_bytes)?;
    let value = serde_json::from_str::<Value>(held.text()).map_err(|error| {
        CommandError::Command(format!("{RULE_CHECK_RESULT_NOT_HELD}: the held result is not readable JSON: {}", stored_read::shown(&error.to_string())))
    })?;
    if outside_checked_json_profile(&value) {
        return Err(CommandError::Command(format!(
            "RULE_NATIVE_INVOCATION_REQUIRED: {CHECKED_JSON_NUMBER_OUTSIDE_PROFILE}: the held result holds an integral number beyond ±(2^53 − 1), or a number binary64 cannot represent, which the checked JSON profile refuses; it is not checked"
        )));
    }
    Ok((value, lease))
}

/// `checkedJsonText`'s number refusal (`hashService.ts`), which the web view's
/// registration of a received result applied to the whole result.
const CHECKED_JSON_NUMBER_OUTSIDE_PROFILE: &str = "CHECKED-JSON-NUMBER-OUTSIDE-PROFILE";

/// Whether `value` holds a number the checked JSON profile refuses: an integral
/// value outside the safe integer range ±(2^53 − 1), whether written as an
/// integer or with a fraction or exponent. It fails closed: a number with no
/// finite binary64 reading is refused too (the parser admits none today).
fn outside_checked_json_profile(value: &Value) -> bool {
    const SAFE: u64 = 9_007_199_254_740_991;
    match value {
        Value::Number(number) => {
            if let Some(unsigned) = number.as_u64() {
                unsigned > SAFE
            } else if let Some(signed) = number.as_i64() {
                signed.unsigned_abs() > SAFE
            } else {
                match number.as_f64() {
                    Some(float) if float.is_finite() => float.fract() == 0.0 && float.abs() > SAFE as f64,
                    _ => true,
                }
            }
        }
        Value::Array(items) => items.iter().any(outside_checked_json_profile),
        Value::Object(members) => members.values().any(outside_checked_json_profile),
        _ => false,
    }
}

/// DEL-07-07 REQ-015: a rule-check reader answers only while custody still holds
/// the bytes it read. `outcome` is the reader's complete answer, its reply text
/// made or its refusal formed, under the share `held` it was read from; it is
/// returned only if the handle still names that same share. Otherwise the answer
/// is the refusal, and nothing that was read is returned, not even a refusal
/// that quotes it. The share is dropped after the check.
fn answer_while_held<T>(registry: &SolveJobRegistry, job_id: &str, held: Arc<solve_jobs::HeldResult>, outcome: Result<T, CommandError>) -> Result<T, CommandError> {
    #[cfg(test)]
    crate::native_verdict::tests::gate::pass(crate::native_verdict::tests::gate::key(registry, "rule-check-answer"));
    let still = matches!(registry.held_result(job_id), Ok(now) if Arc::ptr_eq(&now, &held));
    drop(held);
    if still {
        outcome
    } else {
        drop(outcome);
        Err(CommandError::Command(format!(
            "{RULE_CHECK_RESULT_NOT_HELD}: {} was released while it was read; nothing it read is returned",
            stored_read::shown(job_id)
        )))
    }
}

/// Display only: which rows of the held result each `solver_result` input's
/// selector names on its bases, with the run's own row index and row gate
/// ([`rule_solver_selection::parse_preview_queries`], [`preview_rule_solver_rows_reply`]), for the rule-check
/// panel's selector preview and binding pre-check. Raw args body
/// `{jobId, queries: [{input_id, selector, bases}]}`. It reads a restored run
/// too (it binds and evaluates nothing); the handle is otherwise refused as
/// the run refuses it. Parsed in a blocking task, off the main thread.
#[tauri::command]
async fn preview_rule_solver_rows(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError> {
    let (mut args, lease) = admit_preview_args(&registry, invoke.body(), invoke.headers())?;
    let registry = registry.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        // The reply's text is built under its own lease, held until it is handed over.
        let response = preview_rule_solver_rows_reply(&mut args, &registry).map(|(text, reply_lease)| {
            let response = tauri::ipc::Response::new(text);
            drop(reply_lease);
            response
        });
        drop(lease);
        response
    })
    .await
    .unwrap_or_else(|_| Err(CommandError::Command("RULE-CHECK-WORKER-FAILED: the selector preview's worker did not complete.".to_string())))
}

/// The selector preview's reply text and its lease. The arguments were admitted
/// within [`rule_solver_selection::MAX_PREVIEW_ARGS_BYTES`]; the queries are read
/// and bounded before the result is ([`rule_solver_selection::parse_preview_queries`]).
/// The reply is counted as it would be written and refused by name as soon as its
/// running length passes [`rule_solver_selection::MAX_PREVIEW_REPLY_BYTES`]; its
/// exact length is then leased and its text written, as the detail readers lease
/// theirs. The whole answer is made under the held share and returned through
/// [`answer_while_held`].
fn preview_rule_solver_rows_reply(args: &mut Args, registry: &SolveJobRegistry) -> Result<(String, memory_pool::Lease), CommandError> {
    preview_rule_solver_rows_reply_within(args, registry, rule_solver_selection::MAX_PREVIEW_REPLY_BYTES)
}

/// [`preview_rule_solver_rows_reply`] under a reply limit of `limit` bytes.
fn preview_rule_solver_rows_reply_within(args: &mut Args, registry: &SolveJobRegistry, limit: u64) -> Result<(String, memory_pool::Lease), CommandError> {
    let job_id: String = args.decode("jobId")?;
    let queries = rule_solver_selection::parse_preview_queries(args.value("queries")?).map_err(CommandError::Command)?;
    let held = acquire_rule_check_source(registry, &job_id, true)?;
    let outcome = (|| {
        let (envelope, parse) = read_rule_check_source(registry, &held)?;
        let length = rule_solver_selection::preview_reply_length(&envelope, &queries, &job_id, limit).map_err(CommandError::Command)?;
        #[cfg(test)]
        crate::native_verdict::tests::gate::pass(crate::native_verdict::tests::gate::key(registry, "rule-check-reply-lease"));
        let reply_lease = registry.acquire_result_parse(length)?;
        #[cfg(test)]
        crate::native_verdict::tests::gate::pass(crate::native_verdict::tests::gate::key(registry, "rule-check-serialize"));
        let text = rule_solver_selection::write_preview_reply(&envelope, &queries, &job_id, length);
        debug_assert!(text.len() as u64 == length, "the preview reply is {} bytes, not its leased {length}", text.len());
        drop(envelope);
        drop(parse);
        Ok((text, reply_lease))
    })();
    answer_while_held(registry, &job_id, held, outcome)
}

/// `{rulePackDocument, jobId, model?, solverResultBindings?,
/// suppliedValueBindings?, projectId?, sourceBlockInvocation?}`.
/// `jobId` names the solved result in this session's native custody
/// ([`acquire_rule_check_source`]); a `solvedEnvelope` copy is refused by name
/// (`RULE_CHECK_SOLVED_ENVELOPE_RETIRED`). The model is checked first, as
/// before, so a run without a model is refused without reading the result.
/// `solverResultBindings` is retired for a 0.5.0 pack and refused by name
/// (`RULE_CALLER_SOLVER_BINDING_RETIRED`; DEL-06-01 Design
/// `rule-pack-0.5.0.md` §2.5); it is still read so that it is refused rather
/// than silently ignored.
/// The answer is the reply's text and its lease, made under the held share and
/// returned through [`answer_while_held`]. Bounded before the runner: the pack's
/// projected outcomes ([`rule_check_projection`]) are refused by name when even
/// their least reply passes [`MAX_RULE_CHECK_REPLY_BYTES`], and their priced
/// working memory is leased once the result is parsed. The reply is counted as it
/// would be written and refused by name as soon as the count passes the limit;
/// its exact length is then leased and its text written.
fn run_rule_checks_args(args: &mut Args, store: &dyn Fn() -> Result<PathBuf, String>, registry: &SolveJobRegistry) -> Result<(String, memory_pool::Lease), CommandError> {
    if args.keys().any(|key| key == "solvedEnvelope") {
        return Err(CommandError::Command(format!(
            "{RULE_CHECK_SOLVED_ENVELOPE_RETIRED}: a rule check reads the solved result held natively; send its jobId, not a copy of the result"
        )));
    }
    let rule_pack_document = args.value("rulePackDocument")?;
    let job_id: Option<String> = args.decode("jobId")?;
    let model = args.opt_value("model");
    let solver_result_bindings = args.opt_value("solverResultBindings");
    let supplied_value_bindings = args.opt_value("suppliedValueBindings");
    let project_id = args.decode::<Option<String>>("projectId")?;
    let source_block_invocation = args.opt_value("sourceBlockInvocation");
    if model.is_none() {
        return Err(CommandError::Command(
            "RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE: supply the current model with explicit load cases and recompute mechanics".to_string(),
        ));
    }
    let job_id = job_id.ok_or_else(|| CommandError::Command(
        "RULE_CHECK_SOLVED_ENVELOPE_REQUIRED: run the solve job and supply its jobId".to_string(),
    ))?;
    let projection = rule_check_projection(&rule_pack_document);
    if projection.least_bytes > MAX_RULE_CHECK_REPLY_BYTES {
        return Err(CommandError::Command(format!(
            "{RULE_CHECK_RESPONSE_LIMIT}: the rule check would return {} outcomes, at least {} bytes, past its {MAX_RULE_CHECK_REPLY_BYTES}-byte reply limit; check fewer load cases or checks",
            projection.outcomes, projection.least_bytes
        )));
    }
    let held = acquire_rule_check_source(registry, &job_id, false)?;
    let outcome = (|| {
        let (envelope, parse) = read_rule_check_source(registry, &held)?;
        #[cfg(test)]
        crate::native_verdict::tests::gate::pass(crate::native_verdict::tests::gate::key(registry, "rule-check-work-lease"));
        let work = registry.acquire_result_parse(projection.work_bytes)?;
        #[cfg(test)]
        RULE_CHECK_RUNS_STARTED.with(|count| count.set(count.get() + 1));
        let answer = run_rule_checks_value(
            store,
            rule_pack_document,
            model,
            Some(envelope),
            solver_result_bindings,
            supplied_value_bindings,
            project_id,
            source_block_invocation,
        )
        .map_err(CommandError::Command)?;
        drop(parse);
        #[cfg(test)]
        crate::native_verdict::tests::gate::pass(crate::native_verdict::tests::gate::key(registry, "rule-check-serialize"));
        let length = capped_reply_length(&answer, MAX_RULE_CHECK_REPLY_BYTES).map_err(|()| {
            CommandError::Command(format!(
                "{RULE_CHECK_RESPONSE_LIMIT}: the rule check's reply passes its {MAX_RULE_CHECK_REPLY_BYTES}-byte limit; check fewer load cases or checks"
            ))
        })?;
        let reply_lease = registry.acquire_result_parse(length)?;
        // Written into a buffer of exactly the leased length.
        let mut bytes = Vec::with_capacity(length as usize);
        serde_json::to_writer(&mut bytes, &answer).map_err(|error| CommandError::Response(error.to_string()))?;
        debug_assert!(bytes.len() as u64 == length, "the rule check reply is {} bytes, not its leased {length}", bytes.len());
        let text = String::from_utf8(bytes).map_err(|error| CommandError::Response(error.to_string()))?;
        drop(answer);
        drop(work);
        Ok((text, reply_lease))
    })();
    // A result disposed while it was checked answers with the refusal, never with findings.
    answer_while_held(registry, &job_id, held, outcome)
}

/// The refusal of a rule check whose reply would pass [`MAX_RULE_CHECK_REPLY_BYTES`].
const RULE_CHECK_RESPONSE_LIMIT: &str = "RULE_CHECK_RESPONSE_LIMIT";
/// The most bytes a rule check's reply may hold: the selector preview's limit
/// ([`rule_solver_selection::MAX_PREVIEW_REPLY_BYTES`]), the bound on a rule-check
/// reply the display reads whole.
pub(crate) const MAX_RULE_CHECK_REPLY_BYTES: u64 = rule_solver_selection::MAX_PREVIEW_REPLY_BYTES;
/// The fewest bytes one outcome takes in the reply: the runner's `CheckOutcome`
/// serializes every member but its two values, so its member names, punctuation
/// and separator with every value empty are always written.
pub(crate) const RULE_CHECK_OUTCOME_LEAST_BYTES: u64 = r#"{"check_id":"","category_ref":"","basis_ref":null,"status":"","acceptability_relation":"","bound_inputs":[],"completeness_findings":[],"evaluator_findings":[],"diagnostic_codes":[]},"#.len() as u64;
/// One outcome's text is priced at this many bytes, and this many more for each
/// input and value slot its check names (a bound input, and a finding about it,
/// for each), plus [`RULE_CHECK_ID_REPEATS`] times the written length of every
/// pack record the outcome can quote: its check definition, its stress category,
/// its mapping's required load cases, and the definition of each input and value
/// slot it names, selector strings included. No string of those records escapes
/// the price, whichever finding or diagnostic echoes it. The committed rule-check
/// runs stay within it (`rule_check_handle_tests.rs`).
pub(crate) const RULE_CHECK_OUTCOME_TEXT_BYTES: u64 = 4096;
pub(crate) const RULE_CHECK_INPUT_TEXT_BYTES: u64 = 1024;
/// How many times an outcome may write one pack string: as its own member and in
/// the subject and message of findings about it.
pub(crate) const RULE_CHECK_ID_REPEATS: u64 = 4;
/// The working memory of one outcome, as a multiple of its priced text: the
/// runner's typed outcome, the JSON value of the answer (whose maps and strings
/// take several times their text) and the reply's text.
pub(crate) const RULE_CHECK_OUTCOME_WORK_FACTOR: u64 = 8;

/// A rule check's size, projected from the pack alone before anything is
/// planned or run: one outcome per check and mapped basis, and one for a check
/// the runner's basis plan (`plan_check_bases`) gives no basis list, counted
/// from the pack's own declarations without building the plan; the least bytes
/// those outcomes take in the reply; and the working memory they are priced at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuleCheckProjection {
    pub(crate) outcomes: u64,
    pub(crate) least_bytes: u64,
    pub(crate) work_bytes: u64,
}

/// One check's share of a [`RuleCheckProjection`]: how many outcomes it makes,
/// and the least and priced text of each.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuleCheckPrice {
    pub(crate) outcomes: u64,
    pub(crate) least_text: u64,
    pub(crate) priced_text: u64,
}

/// The length of `value` as compact JSON writes it, counted without keeping it.
fn json_written_len(value: &Value) -> u64 {
    struct Count(u64);
    impl std::io::Write for Count {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0 += buf.len() as u64;
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    let _ = serde_json::to_writer(&mut count, value);
    count.0
}

/// The length of `text` as compact JSON writes it, without its quotes.
fn json_text_len(text: &str) -> u64 {
    text.chars()
        .map(|c| match c {
            '"' | '\\' | '\n' | '\r' | '\t' | '\u{8}' | '\u{c}' => 2,
            c if (c as u32) < 0x20 => 6,
            c => c.len_utf8() as u64,
        })
        .sum()
}

/// Each check's price, in `check_definitions` order. Each category's basis list
/// is counted once, as `plan_check_bases` would form it (one load-case mapping,
/// a non-empty list of required load case references each declared once with a
/// well-formed `basis_ref`, none repeated), so a pack whose checks share a
/// category costs its declarations, not checks × bases.
pub(crate) fn rule_check_prices(pack: &Value) -> Vec<RuleCheckPrice> {
    use std::collections::{HashMap, HashSet};
    fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
        value.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
    }
    fn ref_of<'a>(value: Option<&'a Value>, ref_type: &str) -> Option<&'a str> {
        value
            .filter(|reference| reference.get("ref_type").and_then(Value::as_str) == Some(ref_type))
            .and_then(|reference| reference.get("ref_id").and_then(Value::as_str))
            .filter(|id| !id.is_empty())
    }
    // The written length of each record an outcome can quote, by its id (summed over
    // records sharing an id), each counted once for the whole pack.
    fn records<'a>(pack: &'a Value, key: &str, id_key: &str) -> HashMap<&'a str, u64> {
        let mut lengths: HashMap<&str, u64> = HashMap::new();
        for item in list(pack, key) {
            if let Some(id) = item.get(id_key).and_then(Value::as_str) {
                let length = lengths.entry(id).or_default();
                *length = length.saturating_add(json_written_len(item));
            }
        }
        lengths
    }
    let input_records = records(pack, "required_inputs", "input_id");
    let slot_records = records(pack, "value_slots", "slot_id");
    let category_records = records(pack, "stress_categories", "category_id");
    let mut load_cases: HashMap<&str, Vec<&Value>> = HashMap::new();
    for item in list(pack, "required_load_cases") {
        if let Some(id) = item.get("required_load_case_id").and_then(Value::as_str).filter(|id| !id.is_empty()) {
            load_cases.entry(id).or_default().push(item);
        }
    }
    let mut mappings: HashMap<&str, Vec<&Value>> = HashMap::new();
    for mapping in list(pack, "load_case_mappings") {
        if let Some(category) = ref_of(mapping.get("category_ref"), rule_pack_document::format::CATEGORY_REF_TYPE) {
            mappings.entry(category).or_default().push(mapping);
        }
    }
    // Per category: its basis count (None where the plan gives no basis list) and
    // the written length of the identifiers its bases (or its refusal) can carry.
    let mut categories: HashMap<&str, (Option<u64>, u64)> = HashMap::new();
    let plan = |category: &str| -> (Option<u64>, u64) {
        #[cfg(test)]
        RULE_CHECK_CATEGORIES_PRICED.with(|count| count.set(count.get() + 1));
        let Some([mapping]) = mappings.get(category).map(Vec::as_slice) else {
            return (None, 0);
        };
        let refs = list(mapping, "required_load_case_refs");
        let mut ids = 0u64;
        let mut seen = HashSet::new();
        let mut planned = !refs.is_empty();
        for reference in refs {
            let Some(id) = ref_of(Some(reference), rule_pack_document::format::REQUIRED_LOAD_CASE_REF_TYPE) else {
                planned = false;
                continue;
            };
            ids = ids.saturating_add(json_text_len(id));
            let declared = match load_cases.get(id).map(Vec::as_slice) {
                Some([declared]) => *declared,
                Some(several) => {
                    ids = several.iter().fold(ids, |ids, record| ids.saturating_add(json_written_len(record)));
                    planned = false;
                    continue;
                }
                None => {
                    planned = false;
                    continue;
                }
            };
            // The whole declared record: its id, name and basis.
            ids = ids.saturating_add(json_written_len(declared));
            if declared.get("basis_ref").and_then(rule_pack_document::BasisRef::from_value).is_none() {
                planned = false;
            }
            if !seen.insert(id) {
                planned = false;
            }
        }
        (planned.then_some(refs.len() as u64), ids)
    };
    list(pack, "check_definitions")
        .iter()
        .map(|check| {
            let check_id = check.get("check_id").and_then(Value::as_str).map_or(0, json_text_len);
            let category = ref_of(check.get("category_ref"), rule_pack_document::format::CATEGORY_REF_TYPE);
            let category_record = category.map_or(0, |id| json_text_len(id).saturating_add(category_records.get(id).copied().unwrap_or(0)));
            let (bases, basis_ids) = match category {
                None => (None, 0),
                Some(category) => *categories.entry(category).or_insert_with(|| plan(category)),
            };
            // Each input and value slot the check names: its reference and its whole
            // definition (a solver input's selector strings among them).
            let named = |key: &str, definitions: &HashMap<&str, u64>| {
                list(check, key).iter().fold((0u64, 0u64), |(count, length), reference| {
                    let id = reference.get("ref_id").and_then(Value::as_str);
                    let record = id.and_then(|id| definitions.get(id)).copied().unwrap_or(0);
                    (count + 1, length.saturating_add(json_written_len(reference)).saturating_add(record))
                })
            };
            let (inputs, input_records_len) = named("required_input_refs", &input_records);
            let (slots, slot_records_len) = named("value_slot_refs", &slot_records);
            let count = inputs + slots;
            let ids = json_written_len(check)
                .saturating_add(category_record)
                .saturating_add(basis_ids)
                .saturating_add(input_records_len)
                .saturating_add(slot_records_len);
            RuleCheckPrice {
                outcomes: bases.unwrap_or(1),
                least_text: RULE_CHECK_OUTCOME_LEAST_BYTES.saturating_add(check_id),
                priced_text: RULE_CHECK_OUTCOME_TEXT_BYTES
                    .saturating_add(RULE_CHECK_INPUT_TEXT_BYTES.saturating_mul(count))
                    .saturating_add(RULE_CHECK_ID_REPEATS.saturating_mul(ids)),
            }
        })
        .collect()
}

pub(crate) fn rule_check_projection(pack: &Value) -> RuleCheckProjection {
    rule_check_prices(pack).into_iter().fold(RuleCheckProjection { outcomes: 0, least_bytes: 0, work_bytes: 0 }, |total, price| RuleCheckProjection {
        outcomes: total.outcomes.saturating_add(price.outcomes),
        least_bytes: total.least_bytes.saturating_add(price.outcomes.saturating_mul(price.least_text)),
        work_bytes: total.work_bytes.saturating_add(price.outcomes.saturating_mul(price.priced_text).saturating_mul(RULE_CHECK_OUTCOME_WORK_FACTOR)),
    })
}

/// The exact length of `value`'s compact JSON, counted as it is written and
/// stopped as soon as the count passes `limit`; nothing is kept.
fn capped_reply_length(value: &Value, limit: u64) -> Result<u64, ()> {
    struct Count {
        length: u64,
        limit: u64,
    }
    impl std::io::Write for Count {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.length += buf.len() as u64;
            #[cfg(test)]
            RULE_CHECK_REPLY_COUNTED.with(|counted| counted.set(self.length));
            if self.length > self.limit {
                return Err(std::io::Error::other("the reply passes its limit"));
            }
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count { length: 0, limit };
    serde_json::to_writer(&mut count, value).map_err(|_| ())?;
    Ok(count.length)
}

#[cfg(test)]
thread_local! {
    /// Test support: how many rule checks have reached the runner on this thread.
    pub(crate) static RULE_CHECK_RUNS_STARTED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Test support: how many stress categories' basis lists the pricing has counted on this thread.
    pub(crate) static RULE_CHECK_CATEGORIES_PRICED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// Test support: how many reply bytes the last count had seen when it stopped or ended.
    pub(crate) static RULE_CHECK_REPLY_COUNTED: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[allow(clippy::too_many_arguments)]
fn run_rule_checks_value(
    store: &dyn Fn() -> Result<PathBuf, String>,
    rule_pack_document: Value,
    model: Option<Value>,
    solved_envelope: Option<Value>,
    solver_result_bindings: Option<Value>,
    supplied_value_bindings: Option<Value>,
    project_id: Option<String>,
    source_block_invocation: Option<Value>,
) -> Result<Value, String> {
    let supplied_model = model.as_ref().ok_or(
        "RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE: supply the current model with explicit load cases and recompute mechanics",
    )?;
    // Every solve is admitted through the solve-job path and its memory pool;
    // this command never runs an unadmitted solve of its own.
    let envelope = solved_envelope.ok_or(
        "RULE_CHECK_SOLVED_ENVELOPE_REQUIRED: run the solve job and supply its result",
    )?;
    let invocation = source_block_invocation;
    qualify_rule_mechanics_with_context(supplied_model, &envelope, invocation.as_ref())?;
    // Resolve `private_library_value` inputs from the local private-library
    // store (C3 rule-pack <-> library reference wiring). Library values are read
    // at run time and never embedded in the rule pack (IP boundary). A reference
    // that cannot be resolved is omitted, so the input stays unsupplied and the
    // check blocks at RULE_INPUTS_INCOMPLETE — never a silent pass.
    let resolved_project = resolve_rule_check_project_id(
        project_id.as_deref(),
        model.as_ref(),
        Some(&envelope),
    );
    let library_value_bindings = match resolved_project {
        Some(project) => Some(resolve_library_value_bindings(
            store,
            &project,
            &rule_pack_document,
        )?),
        None => None,
    };
    run_rule_checks_core(
        rule_pack_document,
        supplied_model,
        envelope,
        solver_result_bindings,
        supplied_value_bindings,
        library_value_bindings,
    )
}

/// Numerical interpretation only: input/build/authentic-source authorization remains
/// with the current-source caller. Never derive coverage from result rows.
fn qualify_rule_mechanics(model: &Value, envelope: &Value) -> Result<(), String> {
    qualify_rule_mechanics_with_context(model, envelope, None)
}
fn qualify_rule_mechanics_with_context(model: &Value, envelope: &Value, invocation: Option<&Value>) -> Result<(), String> {
    if let Some(context) = invocation {
        if context.pointer("/request/model") != Some(model) { return Err("RULE_NUMERICAL_INVOCATION_MODEL_MISMATCH".into()); }
    }
    if envelope.pointer("/status/mechanics").and_then(Value::as_str) != Some("MECHANICS_SOLVED") {
        return Err("RULE_MECHANICS_NOT_SOLVED: solve the current model before binding solver results".into());
    }
    let project = model.pointer("/project/id").and_then(Value::as_str)
        .filter(|id| !id.trim().is_empty())
        .ok_or("RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE: current model project.id is required")?;
    if envelope["model_ref"].as_str() != Some(project) {
        return Err("RULE_NUMERICAL_PROJECT_MISMATCH: recompute for the supplied model".into());
    }
    let cases = model["load_cases"].as_array().filter(|cases| !cases.is_empty())
        .ok_or("RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE: supply nonempty current model.load_cases")?;
    let mut ids = std::collections::HashSet::new();
    let mut refs = Vec::with_capacity(cases.len());
    for case in cases {
        let id = case["id"].as_str().filter(|id| !id.trim().is_empty())
            .ok_or("RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE: every load case needs an explicit id")?;
        if !ids.insert(id) {
            return Err("RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE: duplicate load case id".into());
        }
        refs.push(json!({"ref_type":"load_case", "ref_id":id}));
    }
    // T0R: only a fresh identity is rule-eligible (precision-1 and
    // source-blocks-1 are refused by name, B1 and B4/D1 (b)).
    // A2 item 10: validate first, so a tampered source is unsupported.
    let standing = open_pipe_stress_result_export::semantic_contract::numerical_use_standing_with_context(envelope, &refs, invocation);
    let contract = envelope.pointer("/producer/semantic_contract_id").and_then(Value::as_str).unwrap_or_default();
    if standing != "unsupported" {
        if let Some(reason) = open_pipe_stress_result_export::semantic_contract::standing_reason(envelope) {
            return Err(format!("RULE_NUMERICAL_NEEDS_RECOMPUTE: {reason}"));
        }
    }
    // A retired 0.1.0 source carries no producer id; its reader refuses it, so it is unsupported below.
    if !contract.is_empty() && !open_pipe_stress_result_export::semantic_contract::is_fresh_identity(contract) {
        return Err("RULE_NUMERICAL_SOURCE_UNSUPPORTED: recompute with a supported producer and semantic contract".into());
    }
    match standing {
        "numerically_eligible" => Ok(()),
        "unsupported" => Err("RULE_NUMERICAL_SOURCE_UNSUPPORTED: recompute with a supported producer and semantic contract".into()),
        _ => Err("RULE_NUMERICAL_NEEDS_RECOMPUTE: complete passing or source-qualified numerical evidence is required for every current load case".into()),
    }
}

/// Store-free rule-check orchestration. The Tauri command resolves library
/// references from the local store into `library_value_bindings`, then calls
/// this; tests target it directly with already-resolved bindings. It requires
/// the solved envelope: it never solves (every solve runs in the pool's slot).
///
/// Rule-pack format 0.5.0 (DEL-06-01 Design `rule-pack-0.5.0.md`): a pack
/// that does not validate (a version other than 0.5.0 among the findings) is
/// refused with no outcome. Otherwise the pack's required load cases are
/// checked against `model` and the envelope (§2.6) and each solver input is
/// resolved on each basis by the pack's own selector (§2.5;
/// [`rule_solver_selection`]); caller-supplied solver selectors are retired
/// and refused by name. The runner then yields one outcome per check and
/// basis (§2.7).
fn run_rule_checks_core(
    rule_pack_document: Value,
    model: &Value,
    envelope: Value,
    solver_result_bindings: Option<Value>,
    supplied_value_bindings: Option<Value>,
    library_value_bindings: Option<Value>,
) -> Result<Value, String> {
    let validation = rule_pack_document::validate_rule_pack_document(&rule_pack_document, false);
    if validation.has_blocking_findings {
        return Ok(json!({
            "document_kind": rule_check_runner::DOCUMENT_KIND,
            "rule_pack_id": rule_pack_document
                .pointer("/metadata/rule_pack_id")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            "grammar_version": rule_pack_document
                .pointer("/grammar_version")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            "aggregate_status": "RULE_INPUTS_INCOMPLETE",
            "checks": [],
            "rule_pack_validation": run_response_rule_pack_validation_value(&rule_pack_document),
            "professional_boundary_notice": rule_check_runner::PROFESSIONAL_BOUNDARY_NOTICE,
        }));
    }

    // §2.5: one binding route remains, the pack's own selector. Caller
    // selectors are refused by name, never merged or silently dropped.
    if solver_result_bindings.as_ref().is_some_and(|value| !value.is_null()) {
        return Err(format!(
            "{}: caller-supplied solverResultBindings are retired for rule-pack format {}; each \
             solver_result input is bound by its pack's solver_result_ref selector",
            rule_pack_document::RULE_CALLER_SOLVER_BINDING_RETIRED,
            rule_pack_document::RULE_PACK_SCHEMA_VERSION
        ));
    }

    let resolution =
        rule_solver_selection::resolve_rule_pack_solver_inputs(&rule_pack_document, model, &envelope);
    let supplied_values = parse_supplied_value_bindings(supplied_value_bindings.as_ref())?;
    let library_values = parse_library_value_bindings(library_value_bindings.as_ref())?;

    let current_statuses = match envelope
        .pointer("/status/mechanics")
        .and_then(Value::as_str)
    {
        Some("MECHANICS_SOLVED") => vec![rule_check_runner::AnalysisStatus::MechanicsSolved],
        _ => vec![rule_check_runner::AnalysisStatus::ModelIncomplete],
    };

    let result = rule_check_runner::run_rule_checks(&rule_check_runner::RuleCheckRunInput {
        rule_pack_document: &rule_pack_document,
        solver_results: resolution.solver_results,
        refused_solver_results: resolution.refused_solver_results,
        unavailable_bases: resolution.unavailable_bases,
        supplied_values,
        library_values,
        current_statuses,
    });

    serde_json::to_value(result).map_err(|error| error.to_string())
}

/// Resolve the project id used to scope the private-library lookup: an explicit
/// `project_id`, else the model's `/project/id`, else the solved envelope's
/// `/model_ref` (all of which carry the project id).
fn resolve_rule_check_project_id(
    explicit: Option<&str>,
    model: Option<&Value>,
    solved_envelope: Option<&Value>,
) -> Option<String> {
    let from = |value: Option<&str>| {
        value
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_string)
    };
    from(explicit)
        .or_else(|| {
            from(
                model
                    .and_then(|m| m.pointer("/project/id"))
                    .and_then(Value::as_str),
            )
        })
        .or_else(|| {
            from(
                solved_envelope
                    .and_then(|e| e.pointer("/model_ref"))
                    .and_then(Value::as_str),
            )
        })
}

/// Resolve every `private_library_value` required input that carries a
/// `library_value_ref` to a `{input_id, value, unit, ...}` binding by reading
/// the referenced record's value slot from the local private-library store.
/// Unresolvable references are omitted (the input then blocks, never a silent
/// pass). Returns a JSON array consumed by `parse_library_value_bindings`.
fn resolve_library_value_bindings(
    store: &dyn Fn() -> Result<PathBuf, String>,
    project_id: &str,
    document: &Value,
) -> Result<Value, String> {
    let Some(required_inputs) = document.get("required_inputs").and_then(Value::as_array) else {
        return Ok(Value::Array(Vec::new()));
    };
    let needs_store = required_inputs.iter().any(|input| {
        input.pointer("/source_kind").and_then(Value::as_str) == Some("private_library_value")
            && input.get("library_value_ref").is_some()
    });
    if !needs_store {
        return Ok(Value::Array(Vec::new()));
    }

    let path = store()?;
    let (connection, _migration) = open_project_store(&path)?;
    resolve_library_value_bindings_with_connection(&connection, project_id, document)
}

/// Store-bound core of `resolve_library_value_bindings`, separated so tests can
/// drive it with an in-memory connection.
fn resolve_library_value_bindings_with_connection(
    connection: &Connection,
    project_id: &str,
    document: &Value,
) -> Result<Value, String> {
    let Some(required_inputs) = document.get("required_inputs").and_then(Value::as_array) else {
        return Ok(Value::Array(Vec::new()));
    };
    let mut bindings: Vec<Value> = Vec::new();
    for input in required_inputs {
        if input.pointer("/source_kind").and_then(Value::as_str) != Some("private_library_value") {
            continue;
        }
        let Some(reference) = input.get("library_value_ref") else {
            continue;
        };
        let input_id = input
            .pointer("/input_id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let library_kind = reference
            .pointer("/library_kind")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let library_id = reference
            .pointer("/library_id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let record_id = reference
            .pointer("/record_id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let slot_id = reference
            .pointer("/slot_id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if input_id.is_empty()
            || library_kind.is_empty()
            || library_id.is_empty()
            || record_id.is_empty()
            || slot_id.is_empty()
        {
            continue;
        }
        let Some(stored) = load_library(connection, project_id, library_kind, library_id)? else {
            continue;
        };
        let Some((value, unit)) =
            extract_library_slot_value(&stored.document, library_kind, record_id, slot_id)
        else {
            continue;
        };
        bindings.push(json!({
            "input_id": input_id,
            "value": value,
            "unit": unit,
            "library_kind": library_kind,
            "library_id": library_id,
            "record_id": record_id,
            "slot_id": slot_id,
        }));
    }
    Ok(Value::Array(bindings))
}

/// Read `{value, unit}` from a library record's value slot, for every private
/// library kind a rule-pack `library_value_ref` can target. Per the library
/// schemas the record id, slot array(s), slot id, and unit metadata differ by
/// kind:
///
/// - `material`: `material_records[material_id].allowables[allowable_id]`
///   (the `user_rule_allowable` / `private_reference` rule-check source);
/// - `section`: `section_records[section_id].dimensions[dimension_id]` or
///   `…properties[property_id]`;
/// - `component`: `component_records[component_id].fields[field_id]`.
///
/// Material values carry `value.unit_ref.ref_id` (a unit reference); section and
/// component values carry a plain `value.unit` string. Returns `None` — so the
/// caller omits the binding and the check blocks, never a silent pass — when the
/// kind is unknown or the record/slot/value is absent or non-numeric. The
/// private value is read here at run time and is never embedded in the rule pack
/// (IP boundary).
fn extract_library_slot_value(
    document: &Value,
    library_kind: &str,
    record_id: &str,
    slot_id: &str,
) -> Option<(f64, String)> {
    let value = match library_kind {
        "material" => find_library_slot_value(
            document,
            "material_records",
            "material_id",
            record_id,
            &[("allowables", "allowable_id")],
            slot_id,
        ),
        "section" => find_library_slot_value(
            document,
            "section_records",
            "section_id",
            record_id,
            &[
                ("dimensions", "dimension_id"),
                ("properties", "property_id"),
            ],
            slot_id,
        ),
        "component" => find_library_slot_value(
            document,
            "component_records",
            "component_id",
            record_id,
            &[("fields", "field_id")],
            slot_id,
        ),
        _ => None,
    }?;
    let magnitude = parse_quantity_magnitude(value.get("magnitude"))?;
    // Material values reference a unit (`unit_ref.ref_id`); section/component
    // values carry a plain `unit` string. The two are mutually exclusive per the
    // schemas (`additionalProperties: false`), so read whichever this slot has.
    let unit = value
        .pointer("/unit_ref/ref_id")
        .or_else(|| value.get("unit"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    Some((magnitude, unit))
}

/// Find a value slot inside a library record and return its `value` object.
/// Looks up the record by `record_id_key == record_id` in `records_member`, then
/// scans each `(slot_array, slot_id_key)` in order for `slot_id_key == slot_id`,
/// returning the first match's `value`. `None` if the record, every slot array,
/// the matching slot, or its `value` is absent.
fn find_library_slot_value<'a>(
    document: &'a Value,
    records_member: &str,
    record_id_key: &str,
    record_id: &str,
    slot_arrays: &[(&str, &str)],
    slot_id: &str,
) -> Option<&'a Value> {
    let record = document
        .get(records_member)
        .and_then(Value::as_array)?
        .iter()
        .find(|record| record.get(record_id_key).and_then(Value::as_str) == Some(record_id))?;
    for (slot_array, slot_id_key) in slot_arrays {
        let matched = record
            .get(*slot_array)
            .and_then(Value::as_array)
            .and_then(|slots| {
                slots
                    .iter()
                    .find(|slot| slot.get(*slot_id_key).and_then(Value::as_str) == Some(slot_id))
            });
        if let Some(value) = matched.and_then(|slot| slot.get("value")) {
            return Some(value);
        }
    }
    None
}

/// Parse a library quantity magnitude that the schemas allow to be either a JSON
/// number or a numeric string. `None` when absent or non-numeric.
fn parse_quantity_magnitude(magnitude: Option<&Value>) -> Option<f64> {
    match magnitude {
        Some(Value::Number(number)) => number.as_f64(),
        Some(Value::String(text)) => text.trim().parse::<f64>().ok(),
        _ => None,
    }
}

/// Parse caller-resolved `{input_id, value, unit, library_kind, library_id,
/// record_id, slot_id}` library values for `private_library_value` inputs.
fn parse_library_value_bindings(
    bindings: Option<&Value>,
) -> Result<Vec<rule_check_runner::LibraryValueBinding>, String> {
    let Some(bindings) = bindings.filter(|value| !value.is_null()) else {
        return Ok(Vec::new());
    };
    let array = bindings
        .as_array()
        .ok_or_else(|| "library_value_bindings must be an array".to_string())?;
    let mut parsed = Vec::new();
    for binding in array {
        let input_id = binding
            .pointer("/input_id")
            .and_then(Value::as_str)
            .ok_or_else(|| "each library value binding requires input_id".to_string())?;
        let value = binding
            .pointer("/value")
            .and_then(Value::as_f64)
            .ok_or_else(|| {
                format!("library value binding '{input_id}' requires a numeric value")
            })?;
        let str_field = |key: &str| {
            binding
                .pointer(&format!("/{key}"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        parsed.push(rule_check_runner::LibraryValueBinding {
            input_id: input_id.to_string(),
            value,
            unit: str_field("unit"),
            library_kind: str_field("library_kind"),
            library_id: str_field("library_id"),
            record_id: str_field("record_id"),
            slot_id: str_field("slot_id"),
        });
    }
    Ok(parsed)
}

/// Parse caller-supplied `{ref_id, value, unit, dimension}` user values (for
/// `user_supplied_rule_value` inputs and value-slot limits).
fn parse_supplied_value_bindings(
    bindings: Option<&Value>,
) -> Result<Vec<rule_check_runner::SuppliedValueBinding>, String> {
    let Some(bindings) = bindings.filter(|value| !value.is_null()) else {
        return Ok(Vec::new());
    };
    let array = bindings
        .as_array()
        .ok_or_else(|| "supplied_value_bindings must be an array".to_string())?;
    let mut parsed = Vec::new();
    for binding in array {
        let ref_id = binding
            .pointer("/ref_id")
            .and_then(Value::as_str)
            .ok_or_else(|| "each supplied value binding requires ref_id".to_string())?;
        let value = binding
            .pointer("/value")
            .and_then(Value::as_f64)
            .ok_or_else(|| format!("supplied value binding '{ref_id}' requires a numeric value"))?;
        let unit = binding
            .pointer("/unit")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let dimension = binding
            .pointer("/dimension")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        parsed.push(rule_check_runner::SuppliedValueBinding {
            ref_id: ref_id.to_string(),
            value,
            unit,
            dimension,
        });
    }
    Ok(parsed)
}

#[tauri::command]
fn compute_rule_pack_document_checksum(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError> {
    let (mut args, _lease) =
        command_ingress::admit(&registry, &invoke, "compute_rule_pack_document_checksum", ArgsDecoding::Moved)?;
    respond(compute_rule_pack_document_checksum_args(&mut args))
}

fn compute_rule_pack_document_checksum_args(args: &mut Args) -> Result<Value, CommandError> {
    let document = args.value("document")?;
    compute_rule_pack_document_checksum_value(document).map_err(CommandError::Command)
}

fn compute_rule_pack_document_checksum_value(document: Value) -> Result<Value, String> {
    rule_pack_document::compute_rule_pack_checksum(&document)
        .map_err(|error| error.to_string())
        .and_then(|computed| serde_json::to_value(computed).map_err(|error| error.to_string()))
}

#[tauri::command]
fn save_local_rule_pack(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError> {
    let (mut args, _lease) = command_ingress::admit(&registry, &invoke, "save_local_rule_pack", ArgsDecoding::Moved)?;
    respond(save_local_rule_pack_args(&mut args, || app_store_path(&app)))
}

/// `{projectId, document}`.
fn save_local_rule_pack_args(
    args: &mut Args,
    store: impl FnOnce() -> Result<PathBuf, String>,
) -> Result<LocalRulePackEnvelope, CommandError> {
    let project_id = args.decode::<String>("projectId")?;
    let document = args.value("document")?;
    save_local_rule_pack_value(store, project_id, document).map_err(CommandError::Command)
}

fn save_local_rule_pack_value(
    store: impl FnOnce() -> Result<PathBuf, String>,
    project_id: String,
    document: Value,
) -> Result<LocalRulePackEnvelope, String> {
    let project_id = project_id.trim().to_string();
    if project_id.is_empty() {
        return Err("project_id must be non-empty".to_string());
    }
    let rule_pack_id = rule_pack_id_from_document(&document)?;
    let path = store()?;
    let (connection, _migration) = open_project_store(&path)?;
    let (created_at_unix, updated_at_unix) =
        upsert_rule_pack(&connection, &project_id, &rule_pack_id, &document)?;
    let validation = rule_pack_validation_value(&document, false);
    Ok(LocalRulePackEnvelope {
        project_id,
        rule_pack_id,
        storage_mode: "local_sqlite",
        created_at_unix,
        updated_at_unix,
        document,
        validation,
        message: "Saved rule-pack document to the local SQLite store only; drafts with \
                  findings remain saveable and are never transmitted or committed."
            .to_string(),
    })
}

#[tauri::command]
fn open_local_rule_pack(
    app: AppHandle,
    project_id: String,
    rule_pack_id: String,
) -> Result<Option<LocalRulePackEnvelope>, String> {
    let path = app_store_path(&app)?;
    let (connection, _migration) = open_project_store(&path)?;
    Ok(
        load_rule_pack(&connection, project_id.trim(), rule_pack_id.trim())?.map(|row| {
            let validation = rule_pack_validation_value(&row.document, false);
            LocalRulePackEnvelope {
                project_id: project_id.trim().to_string(),
                rule_pack_id: rule_pack_id.trim().to_string(),
                storage_mode: "local_sqlite",
                created_at_unix: row.created_at_unix,
                updated_at_unix: row.updated_at_unix,
                document: row.document,
                validation,
                message: "Opened rule-pack document from the local SQLite store.".to_string(),
            }
        }),
    )
}

#[tauri::command]
fn list_local_rule_packs(
    app: AppHandle,
    project_id: Option<String>,
) -> Result<Vec<LocalRulePackIndexEntry>, String> {
    let path = app_store_path(&app)?;
    let (connection, _migration) = open_project_store(&path)?;
    list_rule_packs(&connection, project_id.as_deref().map(str::trim))
}

#[tauri::command]
fn delete_local_rule_pack(
    app: AppHandle,
    project_id: String,
    rule_pack_id: String,
) -> Result<LocalRulePackDeleteReceipt, String> {
    let path = app_store_path(&app)?;
    let (connection, _migration) = open_project_store(&path)?;
    let deleted = delete_rule_pack(&connection, project_id.trim(), rule_pack_id.trim())?;
    Ok(LocalRulePackDeleteReceipt {
        project_id: project_id.trim().to_string(),
        rule_pack_id: rule_pack_id.trim().to_string(),
        deleted,
        message: if deleted {
            "Deleted rule-pack document from the local SQLite store.".to_string()
        } else {
            "No stored rule-pack document matched; nothing was deleted.".to_string()
        },
    })
}

// ---------------------------------------------------------------------------
// Library-import provenance validation seam (Phase C3, TP-C3-IMPORTCMD-001).
//
// Exposes the runtime library-import provenance crate
// (open_pipe_stress_library_import_document, the DEL-03-07 port) through the
// desktop boundary so the GUI import wizard (a later C3 slice) can validate an
// already-parsed material/section/component import payload before it is stored
// in a local-only private library. Validation is a pure function over the
// payload — no persistence and no file parsing in this seam. Every status is a
// software finding only; the command makes no legal license, redistribution,
// certification, sealing, authentication, or code-compliance determination
// (OPS-K-AUTH-1, IP boundary). Unsupported library_kind / intended_visibility
// tokens are rejected, never guessed.
// ---------------------------------------------------------------------------

const LIBRARY_IMPORT_BOUNDARY_NOTICE: &str =
    "Library-import validation reports software findings only over an already-parsed import \
     payload. It makes no legal license, redistribution, certification, sealing, \
     authentication, or code-compliance determination; unresolved redistribution rights and \
     suspected protected content remain findings for human review.";

fn library_import_validation_value(
    payload: &Value,
    library_kind: &str,
    intended_visibility: &str,
) -> Result<Value, String> {
    let result = library_import_document::validate_library_import_tokens(
        payload,
        library_kind,
        intended_visibility,
    )?;
    let has_blocking_findings = result
        .findings
        .iter()
        .any(|finding| finding.severity == "blocking" || finding.severity == "quarantine");
    let findings = serde_json::to_value(&result.findings).map_err(|error| error.to_string())?;
    let library_kind_token =
        serde_json::to_value(result.library_kind).map_err(|error| error.to_string())?;
    let intended_visibility_token =
        serde_json::to_value(result.intended_visibility).map_err(|error| error.to_string())?;
    Ok(json!({
        "document_kind": "openpipestress.library_import.validation",
        "outcome": result.outcome,
        "library_kind": library_kind_token,
        "intended_visibility": intended_visibility_token,
        "accepted": result.accepted,
        "has_blocking_findings": has_blocking_findings,
        "findings": findings,
        "diagnostics": result.diagnostics(),
        "professional_boundary_notice": LIBRARY_IMPORT_BOUNDARY_NOTICE,
    }))
}

#[tauri::command]
fn validate_library_import(
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError> {
    let (mut args, _lease) = command_ingress::admit(&registry, &invoke, "validate_library_import", ArgsDecoding::Moved)?;
    respond(validate_library_import_args(&mut args))
}

/// `{payload, libraryKind, intendedVisibility}`.
fn validate_library_import_args(args: &mut Args) -> Result<Value, CommandError> {
    let payload = args.value("payload")?;
    let library_kind = args.decode::<String>("libraryKind")?;
    let intended_visibility = args.decode::<String>("intendedVisibility")?;
    validate_library_import_value(payload, library_kind, intended_visibility).map_err(CommandError::Command)
}

fn validate_library_import_value(
    payload: Value,
    library_kind: String,
    intended_visibility: String,
) -> Result<Value, String> {
    library_import_validation_value(&payload, &library_kind, &intended_visibility)
}

// ---------------------------------------------------------------------------
// Local-only private-library persistence (Phase C3, TP-C3-LIBSTORE-001).
//
// Imported material/section/component libraries persist in the local SQLite
// store only (local_libraries, store v11) and are never committed to the
// repository, transmitted, or exported by default (OPS-K-PRIV-1, PRD §13.5,
// §17.3). The store is private-by-default: save re-validates every document at
// the import boundary with intended_visibility = "private" and **only stores
// an accepted (PRIVATE_LOCAL_ONLY) import**. Suspected-protected (QUARANTINE)
// and otherwise-blocked (REJECTED) imports are refused — the findings are
// returned so the caller can surface them, but nothing is written. This is the
// conservative IP-boundary posture (it differs from the rule-pack store, which
// keeps a user's own in-progress draft saveable, because a library import
// carries external provenance/redistribution/protected-content risk that the
// DEL-03-07 checker exists to gate). Validation statuses are software findings
// only (OPS-K-AUTH-1).
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
struct LocalLibraryIndexEntry {
    project_id: String,
    library_kind: String,
    library_id: String,
    library_name: String,
    privacy_class: String,
    storage_mode: &'static str,
    created_at_unix: i64,
    updated_at_unix: i64,
}

#[derive(Debug, Serialize)]
struct LocalLibraryEnvelope {
    project_id: String,
    library_kind: String,
    library_id: String,
    storage_mode: &'static str,
    created_at_unix: i64,
    updated_at_unix: i64,
    document: Value,
    validation: Value,
    message: String,
}

#[derive(Debug, Serialize)]
struct LocalLibrarySaveResult {
    project_id: String,
    library_kind: String,
    library_id: String,
    stored: bool,
    storage_mode: &'static str,
    created_at_unix: Option<i64>,
    updated_at_unix: Option<i64>,
    document: Value,
    validation: Value,
    message: String,
}

#[derive(Debug, Serialize)]
struct LocalLibraryDeleteReceipt {
    project_id: String,
    library_kind: String,
    library_id: String,
    deleted: bool,
    message: String,
}

struct StoredLibraryRow {
    document: Value,
    created_at_unix: i64,
    updated_at_unix: i64,
}

fn library_metadata_key(library_kind: &str) -> Result<&'static str, String> {
    match library_kind {
        "material" => Ok("material_library"),
        "section" => Ok("section_library"),
        "component" => Ok("component_library"),
        "hanger" => Ok("hanger_library"),
        _ => Err(format!("unsupported library_kind: {library_kind}")),
    }
}

fn library_id_from_document(document: &Value, library_kind: &str) -> Result<String, String> {
    let key = library_metadata_key(library_kind)?;
    document
        .pointer(&format!("/{key}/library_id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string)
        .ok_or_else(|| format!("library document must carry a non-empty {key}.library_id"))
}

fn library_document_string(document: &Value, library_kind: &str, field: &str) -> String {
    library_metadata_key(library_kind)
        .ok()
        .and_then(|key| document.pointer(&format!("/{key}/{field}")).cloned())
        .as_ref()
        .and_then(Value::as_str)
        .unwrap_or("TBD")
        .to_string()
}

/// The private-library persistence policy: only an accepted import
/// (PRIVATE_LOCAL_ONLY) may be written. A blocked (REJECTED) or suspected-
/// protected (QUARANTINE) import is refused — its findings are surfaced, but
/// nothing is stored. Reads the `accepted` flag from a
/// `library_import_validation_value` envelope.
fn library_import_is_storable(validation: &Value) -> bool {
    validation
        .get("accepted")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn upsert_library(
    connection: &Connection,
    project_id: &str,
    library_kind: &str,
    library_id: &str,
    document: &Value,
) -> Result<(i64, i64), String> {
    let document_json = serde_json::to_string(document).map_err(|error| error.to_string())?;
    let now = now_unix_seconds()?;
    connection
        .execute(
            "
            INSERT INTO local_libraries (
                project_id, library_kind, library_id, document_json, created_at_unix, updated_at_unix
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?5)
            ON CONFLICT(project_id, library_kind, library_id) DO UPDATE SET
                document_json = excluded.document_json,
                updated_at_unix = excluded.updated_at_unix
            ",
            params![project_id, library_kind, library_id, document_json, now],
        )
        .map_err(|error| error.to_string())?;
    let created_at: i64 = connection
        .query_row(
            "SELECT created_at_unix FROM local_libraries WHERE project_id = ?1 AND library_kind = ?2 AND library_id = ?3",
            params![project_id, library_kind, library_id],
            |row| row.get(0),
        )
        .map_err(|error| error.to_string())?;
    Ok((created_at, now))
}

fn load_library(
    connection: &Connection,
    project_id: &str,
    library_kind: &str,
    library_id: &str,
) -> Result<Option<StoredLibraryRow>, String> {
    connection
        .query_row(
            "
            SELECT document_json, created_at_unix, updated_at_unix
            FROM local_libraries
            WHERE project_id = ?1 AND library_kind = ?2 AND library_id = ?3
            ",
            params![project_id, library_kind, library_id],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            },
        )
        .optional()
        .map_err(|error| error.to_string())?
        .map(|(document_json, created_at_unix, updated_at_unix)| {
            serde_json::from_str(&document_json)
                .map(|document| StoredLibraryRow {
                    document,
                    created_at_unix,
                    updated_at_unix,
                })
                .map_err(|error| error.to_string())
        })
        .transpose()
}

fn list_libraries(
    connection: &Connection,
    project_id: Option<&str>,
) -> Result<Vec<LocalLibraryIndexEntry>, String> {
    let mut statement = connection
        .prepare(
            "
            SELECT project_id, library_kind, library_id, document_json, created_at_unix, updated_at_unix
            FROM local_libraries
            WHERE (?1 IS NULL OR project_id = ?1)
            ORDER BY project_id, library_kind, library_id
            ",
        )
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map(params![project_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, i64>(5)?,
            ))
        })
        .map_err(|error| error.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    rows.into_iter()
        .map(
            |(
                project_id,
                library_kind,
                library_id,
                document_json,
                created_at_unix,
                updated_at_unix,
            )| {
                let document: Value =
                    serde_json::from_str(&document_json).map_err(|error| error.to_string())?;
                Ok(LocalLibraryIndexEntry {
                    library_name: library_document_string(&document, &library_kind, "name"),
                    privacy_class: library_document_string(
                        &document,
                        &library_kind,
                        "privacy_class",
                    ),
                    project_id,
                    library_kind,
                    library_id,
                    storage_mode: "local_sqlite",
                    created_at_unix,
                    updated_at_unix,
                })
            },
        )
        .collect()
}

fn delete_library(
    connection: &Connection,
    project_id: &str,
    library_kind: &str,
    library_id: &str,
) -> Result<bool, String> {
    let affected = connection
        .execute(
            "DELETE FROM local_libraries WHERE project_id = ?1 AND library_kind = ?2 AND library_id = ?3",
            params![project_id, library_kind, library_id],
        )
        .map_err(|error| error.to_string())?;
    Ok(affected > 0)
}

#[tauri::command]
fn save_local_library(
    app: AppHandle,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError> {
    let (mut args, _lease) = command_ingress::admit(&registry, &invoke, "save_local_library", ArgsDecoding::Moved)?;
    respond(save_local_library_args(&mut args, || app_store_path(&app)))
}

/// `{projectId, libraryKind, document}`.
fn save_local_library_args(
    args: &mut Args,
    store: impl FnOnce() -> Result<PathBuf, String>,
) -> Result<LocalLibrarySaveResult, CommandError> {
    let project_id = args.decode::<String>("projectId")?;
    let library_kind = args.decode::<String>("libraryKind")?;
    let document = args.value("document")?;
    save_local_library_value(store, project_id, library_kind, document).map_err(CommandError::Command)
}

fn save_local_library_value(
    store: impl FnOnce() -> Result<PathBuf, String>,
    project_id: String,
    library_kind: String,
    document: Value,
) -> Result<LocalLibrarySaveResult, String> {
    let project_id = project_id.trim().to_string();
    if project_id.is_empty() {
        return Err("project_id must be non-empty".to_string());
    }
    let library_id = library_id_from_document(&document, &library_kind)?;
    // The private library store validates at the import boundary with private
    // visibility and only persists an accepted import.
    let validation = library_import_validation_value(&document, &library_kind, "private")?;
    if !library_import_is_storable(&validation) {
        return Ok(LocalLibrarySaveResult {
            project_id,
            library_kind,
            library_id,
            stored: false,
            storage_mode: "local_sqlite",
            created_at_unix: None,
            updated_at_unix: None,
            document,
            validation,
            message: "Import not stored: validation findings block this library from the local \
                      private store. Resolve the blocking/quarantine findings and re-import; \
                      suspected protected content is never stored."
                .to_string(),
        });
    }
    let path = store()?;
    let (connection, _migration) = open_project_store(&path)?;
    let (created_at_unix, updated_at_unix) = upsert_library(
        &connection,
        &project_id,
        &library_kind,
        &library_id,
        &document,
    )?;
    Ok(LocalLibrarySaveResult {
        project_id,
        library_kind,
        library_id,
        stored: true,
        storage_mode: "local_sqlite",
        created_at_unix: Some(created_at_unix),
        updated_at_unix: Some(updated_at_unix),
        document,
        validation,
        message: "Stored library document to the local SQLite store only; private libraries are \
                  never transmitted or committed."
            .to_string(),
    })
}

#[tauri::command]
fn open_local_library(
    app: AppHandle,
    project_id: String,
    library_kind: String,
    library_id: String,
) -> Result<Option<LocalLibraryEnvelope>, String> {
    let path = app_store_path(&app)?;
    let (connection, _migration) = open_project_store(&path)?;
    let stored = load_library(
        &connection,
        project_id.trim(),
        library_kind.trim(),
        library_id.trim(),
    )?;
    let Some(row) = stored else {
        return Ok(None);
    };
    let validation =
        library_import_validation_value(&row.document, library_kind.trim(), "private")?;
    Ok(Some(LocalLibraryEnvelope {
        project_id: project_id.trim().to_string(),
        library_kind: library_kind.trim().to_string(),
        library_id: library_id.trim().to_string(),
        storage_mode: "local_sqlite",
        created_at_unix: row.created_at_unix,
        updated_at_unix: row.updated_at_unix,
        document: row.document,
        validation,
        message: "Opened library document from the local SQLite store.".to_string(),
    }))
}

#[tauri::command]
fn list_local_libraries(
    app: AppHandle,
    project_id: Option<String>,
) -> Result<Vec<LocalLibraryIndexEntry>, String> {
    let path = app_store_path(&app)?;
    let (connection, _migration) = open_project_store(&path)?;
    list_libraries(&connection, project_id.as_deref().map(str::trim))
}

#[tauri::command]
fn delete_local_library(
    app: AppHandle,
    project_id: String,
    library_kind: String,
    library_id: String,
) -> Result<LocalLibraryDeleteReceipt, String> {
    let path = app_store_path(&app)?;
    let (connection, _migration) = open_project_store(&path)?;
    let deleted = delete_library(
        &connection,
        project_id.trim(),
        library_kind.trim(),
        library_id.trim(),
    )?;
    Ok(LocalLibraryDeleteReceipt {
        project_id: project_id.trim().to_string(),
        library_kind: library_kind.trim().to_string(),
        library_id: library_id.trim().to_string(),
        deleted,
        message: if deleted {
            "Deleted library document from the local SQLite store.".to_string()
        } else {
            "No stored library document matched; nothing was deleted.".to_string()
        },
    })
}

/// One `provenance_record.library_ref` of the model, as the webview sends it
/// for the store check (W-13 §3.5; W-17 §2.7).
#[derive(Debug, Deserialize)]
struct ModelLibraryRef {
    entity_ref: String,
    library_kind: String,
    library_id: String,
    #[serde(default)]
    library_version: Option<String>,
    #[serde(default)]
    record_id: Option<String>,
}

/// A store finding on a model library reference. Both codes are warnings: the
/// model's values stand, and the recorded version is never updated here.
#[derive(Debug, Serialize, PartialEq)]
struct LibraryRefFinding {
    code: &'static str,
    severity: &'static str,
    entity_ref: String,
    library_kind: String,
    library_id: String,
    record_id: Option<String>,
    recorded_version: Option<String>,
    stored_version: Option<String>,
    message: String,
}

const MODEL_LIBRARY_REF_UNRESOLVED: &str = "MODEL-LIBRARY-REF-UNRESOLVED";
const MODEL_LIBRARY_REF_VERSION_CHANGED: &str = "MODEL-LIBRARY-REF-VERSION-CHANGED";

fn library_records_key(library_kind: &str) -> Option<(&'static str, &'static str)> {
    match library_kind {
        "material" => Some(("material_records", "material_id")),
        "section" => Some(("section_records", "section_id")),
        "component" => Some(("component_records", "component_id")),
        "hanger" => Some(("hanger_records", "hanger_id")),
        _ => None,
    }
}

/// `library_version` of a stored record: "sha256:" + the SHA-256 of its RFC
/// 8785 (JCS) form, the digest the desktop records at insert and apply.
fn library_record_version(record: &Value) -> String {
    format!(
        "sha256:{}",
        open_pipe_stress_operation_applier::sha256_hex(&open_pipe_stress_operation_applier::canonical_json(record))
    )
}

/// Compare each reference with the project's local store under the save
/// screen's rules (`model_document_save`, W-6a): the identities are normalized
/// by `library_identity` (Rust `trim`, as `open_local_library` and the save's
/// lookup normalize them) and the stored records are every record
/// `matching_library_records` finds, never the first. A missing library or
/// record is `MODEL-LIBRARY-REF-UNRESOLVED`; a recorded `library_version` that
/// differs from the digest of any matching stored record is
/// `MODEL-LIBRARY-REF-VERSION-CHANGED`, naming the first differing digest. The
/// finding echoes the reference as the model records it.
fn library_ref_findings(
    connection: &Connection,
    project_id: &str,
    references: &[ModelLibraryRef],
) -> Result<Vec<LibraryRefFinding>, String> {
    use export_disposition_screen::{library_identity, matching_library_records};
    let mut findings = Vec::new();
    for reference in references {
        let finding = |code, stored_version: Option<String>, message: String| LibraryRefFinding {
            code,
            severity: "warning",
            entity_ref: reference.entity_ref.clone(),
            library_kind: reference.library_kind.clone(),
            library_id: reference.library_id.clone(),
            record_id: reference.record_id.clone(),
            recorded_version: reference.library_version.clone(),
            stored_version,
            message,
        };
        let kind = reference.library_kind.trim();
        let stored = match library_records_key(kind) {
            Some(_) => load_library(connection, project_id, kind, reference.library_id.trim())?,
            None => None,
        };
        let Some(row) = stored else {
            findings.push(finding(
                MODEL_LIBRARY_REF_UNRESOLVED,
                None,
                format!(
                    "{} names {} library `{}`, which the local store does not hold for project `{project_id}`. \
                     The model's values stand. A project saved under a new id reads its references as unresolved \
                     until the library is imported into that project.",
                    reference.entity_ref, reference.library_kind, reference.library_id
                ),
            ));
            continue;
        };
        let records = reference
            .record_id
            .as_deref()
            .and_then(library_identity)
            .map(|record_id| matching_library_records(kind, &row.document, record_id))
            .unwrap_or_default();
        if records.is_empty() {
            findings.push(finding(
                MODEL_LIBRARY_REF_UNRESOLVED,
                None,
                format!(
                    "{} names record `{}` of {} library `{}`, which the stored library does not hold. The model's values stand.",
                    reference.entity_ref,
                    reference.record_id.as_deref().unwrap_or("(none recorded)"),
                    reference.library_kind,
                    reference.library_id
                ),
            ));
            continue;
        }
        if let Some(recorded) = &reference.library_version {
            let changed = records
                .iter()
                .map(|record| library_record_version(&Value::Object((*record).clone())))
                .find(|stored_version| stored_version != recorded);
            if let Some(stored_version) = changed {
                findings.push(finding(
                    MODEL_LIBRARY_REF_VERSION_CHANGED,
                    Some(stored_version),
                    format!(
                        "The stored record `{}` of {} library `{}` has changed since {} recorded it. The model's values and \
                         recorded version stand; re-apply from the library to adopt the stored record.",
                        reference.record_id.as_deref().unwrap_or(""),
                        reference.library_kind,
                        reference.library_id,
                        reference.entity_ref
                    ),
                ));
            }
        }
    }
    Ok(findings)
}

/// Checks the model's library references against the local store at project
/// open and load and on library-list refresh (W-13 §3.5). Read-only.
#[tauri::command]
fn check_model_library_refs(
    app: AppHandle,
    project_id: String,
    references: Vec<ModelLibraryRef>,
) -> Result<Vec<LibraryRefFinding>, String> {
    let path = app_store_path(&app)?;
    let (connection, _migration) = open_project_store(&path)?;
    library_ref_findings(&connection, project_id.trim(), &references)
}

const NATIVE_MENU_DOM_EVENT: &str = "openpipestress-native-menu-command";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct NativeShellState {
    project_name: Option<String>,
    #[serde(default)]
    model_edited: bool,
    #[serde(default)]
    project_busy: bool,
    stage: String,
    view: String,
    theme: String,
    density: String,
    results_stage_enabled: bool,
    review_stage_enabled: bool,
    inspector_open: bool,
    can_undo: bool,
    can_redo: bool,
    can_run: bool,
    can_cancel: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct NativeShellStateReceipt {
    window_title: String,
    stage: String,
    view: String,
    theme: String,
    density: String,
}

#[derive(Debug, PartialEq, Eq)]
enum NativeMenuMutation {
    Checked(&'static str, bool),
    Enabled(&'static str, bool),
}

fn normalized_project_name(project_name: Option<&str>) -> Option<String> {
    project_name
        .map(|name| name.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|name| !name.is_empty())
}

fn native_window_title(project_name: Option<&str>, model_edited: bool) -> String {
    normalized_project_name(project_name)
        .map(|name| {
            if model_edited {
                format!("{name} · Edited — SWBPIPE")
            } else {
                format!("{name} — SWBPIPE")
            }
        })
        .unwrap_or_else(|| "SWBPIPE".to_string())
}

fn validate_native_shell_state(state: &NativeShellState) -> Result<(), String> {
    fn one_of(value: &str, field: &str, allowed: &[&str]) -> Result<(), String> {
        if allowed.contains(&value) {
            Ok(())
        } else {
            Err(format!(
                "NATIVE-SHELL-STATE-INVALID: unsupported {field} value {value:?}"
            ))
        }
    }

    one_of(
        &state.stage,
        "stage",
        &["model", "loads", "results", "review"],
    )?;
    one_of(&state.view, "view", &["table", "model", "both"])?;
    one_of(&state.theme, "theme", &["light", "dark", "system"])?;
    one_of(&state.density, "density", &["comfortable", "compact"])?;
    if state.stage == "review" && state.view != "table" {
        return Err("NATIVE-SHELL-STATE-INVALID: Review stage must use Table view".to_string());
    }
    Ok(())
}

fn native_menu_mutations(state: &NativeShellState) -> Vec<NativeMenuMutation> {
    let mut mutations = Vec::new();
    for (id, value) in [
        ("view.stage.model", state.stage == "model"),
        ("view.stage.loads", state.stage == "loads"),
        ("view.stage.results", state.stage == "results"),
        ("view.stage.review", state.stage == "review"),
        ("view.view.table", state.view == "table"),
        ("view.view.model", state.view == "model"),
        ("view.view.both", state.view == "both"),
        ("view.inspector", state.inspector_open),
        ("view.theme.light", state.theme == "light"),
        ("view.theme.dark", state.theme == "dark"),
        ("view.theme.system", state.theme == "system"),
        ("view.density.comfortable", state.density == "comfortable"),
        ("view.density.compact", state.density == "compact"),
    ] {
        mutations.push(NativeMenuMutation::Checked(id, value));
    }
    for (id, value) in [
        ("file.new-local", !state.project_busy),
        ("file.new-blank", !state.project_busy),
        ("file.open-model", !state.project_busy),
        ("file.import-mbf", !state.project_busy),
        ("file.open-local", !state.project_busy),
        ("file.save-local", !state.project_busy),
        ("file.save-model-document", !state.project_busy),
        ("file.save-handoff", !state.project_busy),
        ("file.export-mbf", !state.project_busy),
        ("file.list-local", !state.project_busy),
        ("view.view.table", true),
        ("view.view.model", state.stage != "review"),
        ("view.view.both", state.stage != "review"),
        ("view.inspector", state.view == "both"),
        ("view.stage.results", state.results_stage_enabled),
        ("view.stage.review", state.review_stage_enabled),
        ("edit.undo", state.can_undo),
        ("edit.redo", state.can_redo),
        ("analyze.run", state.can_run),
        ("analyze.cancel", state.can_cancel),
    ] {
        mutations.push(NativeMenuMutation::Enabled(id, value));
    }
    mutations
}

fn find_native_menu_item<R: tauri::Runtime>(
    items: Vec<MenuItemKind<R>>,
    id: &str,
) -> Option<MenuItemKind<R>> {
    for item in items {
        if item.id().0 == id {
            return Some(item);
        }
        if let Some(submenu) = item.as_submenu() {
            if let Some(found) = find_native_menu_item(submenu.items().unwrap_or_default(), id) {
                return Some(found);
            }
        }
    }
    None
}

fn set_native_menu_item_enabled<R: tauri::Runtime>(
    menu: &tauri::menu::Menu<R>,
    id: &str,
    enabled: bool,
) -> Result<(), String> {
    let item = find_native_menu_item(menu.items().map_err(|error| error.to_string())?, id)
        .ok_or_else(|| format!("NATIVE-MENU-ITEM-MISSING: {id}"))?;
    match item {
        MenuItemKind::MenuItem(item) => item.set_enabled(enabled),
        MenuItemKind::Check(item) => item.set_enabled(enabled),
        _ => return Err(format!("NATIVE-MENU-ITEM-KIND-INVALID: {id}")),
    }
    .map_err(|error| error.to_string())
}

fn set_native_menu_item_checked<R: tauri::Runtime>(
    menu: &tauri::menu::Menu<R>,
    id: &str,
    checked: bool,
) -> Result<(), String> {
    let item = find_native_menu_item(menu.items().map_err(|error| error.to_string())?, id)
        .ok_or_else(|| format!("NATIVE-MENU-ITEM-MISSING: {id}"))?;
    item.as_check_menuitem()
        .ok_or_else(|| format!("NATIVE-MENU-ITEM-KIND-INVALID: {id}"))?
        .set_checked(checked)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn sync_native_shell_state(
    app: AppHandle,
    state: NativeShellState,
) -> Result<NativeShellStateReceipt, String> {
    validate_native_shell_state(&state)?;
    let menu = app
        .menu()
        .ok_or_else(|| "NATIVE-MENU-UNAVAILABLE: application menu is not installed".to_string())?;
    for mutation in native_menu_mutations(&state) {
        match mutation {
            NativeMenuMutation::Checked(id, checked) => {
                set_native_menu_item_checked(&menu, id, checked)?
            }
            NativeMenuMutation::Enabled(id, enabled) => {
                set_native_menu_item_enabled(&menu, id, enabled)?
            }
        }
    }
    let title = native_window_title(state.project_name.as_deref(), state.model_edited);
    app.get_webview_window("main")
        .ok_or_else(|| "NATIVE-WINDOW-UNAVAILABLE: main webview is not installed".to_string())?
        .set_title(&title)
        .map_err(|error| error.to_string())?;
    Ok(NativeShellStateReceipt {
        window_title: title,
        stage: state.stage,
        view: state.view,
        theme: state.theme,
        density: state.density,
    })
}

fn native_menu_dispatch_script(command_id: &str) -> String {
    let command_json = serde_json::to_string(command_id)
        .expect("serializing a native menu command id to JSON cannot fail");
    format!(
        "window.dispatchEvent(new CustomEvent('{NATIVE_MENU_DOM_EVENT}', {{ detail: {command_json} }}));"
    )
}

fn dispatch_native_menu_command<R: tauri::Runtime>(app: &tauri::AppHandle<R>, command_id: &str) {
    let Some(webview) = app.get_webview_window("main") else {
        eprintln!("native menu command dropped: main webview is unavailable");
        return;
    };
    if let Err(error) = webview.eval(&native_menu_dispatch_script(command_id)) {
        eprintln!("native menu command dispatch failed: {error}");
    }
}

fn restore_native_check_item_after_activation<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    command_id: &str,
) {
    let Some(menu) = app.menu() else {
        return;
    };
    let Some(item) = find_native_menu_item(menu.items().unwrap_or_default(), command_id) else {
        return;
    };
    let Some(item) = item.as_check_menuitem() else {
        return;
    };
    // muda toggles check items before delivering the menu event. React owns
    // the actual shell state, so restore the last synchronized value first;
    // the resulting React state change will then synchronize the next value.
    if let Ok(checked) = item.is_checked() {
        if let Err(error) = item.set_checked(!checked) {
            eprintln!("native menu check-state restore failed: {error}");
        }
    }
}

/// SWBPIPE › Quit SWBPIPE (⌘Q); handled natively, never sent to the webview
/// as a menu command.
const QUIT_MENU_ID: &str = "app.quit";

/// A window close or quit from the user, through the unsaved-changes guard.
fn request_close<R: tauri::Runtime>(app: &tauri::AppHandle<R>, kind: close_guard::CloseKind) -> bool {
    let guard = app.state::<close_guard::CloseGuard>();
    match guard.request(kind) {
        close_guard::CloseDecision::Proceed => true,
        close_guard::CloseDecision::Ask { request_id, attempt, kind } => {
            let asked = app
                .get_webview_window("main")
                .map(|webview| webview.eval(&close_guard::close_request_dispatch_script(request_id, attempt, kind)))
                .is_some_and(|result| result.is_ok());
            if !asked {
                // No webview to ask: nothing can show the prompt, so go ahead.
                eprintln!("close request {request_id}: main webview unavailable; proceeding");
                if let Some(kind) = guard.abandon_to_proceed(request_id) {
                    finish_close(app, kind);
                }
                return false;
            }
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(close_guard::ACK_TIMEOUT);
                if let Some(kind) = app.state::<close_guard::CloseGuard>().acknowledgement_deadline(request_id, attempt) {
                    eprintln!("close request {request_id}: the webview did not acknowledge it; proceeding");
                    finish_close(&app, kind);
                }
            });
            false
        }
    }
}

/// Closes or quits once the guard approved the request. First the rendered
/// report is retired and then every report view window is asked to close (the
/// two in turn, neither lock held across the other), so that nothing of the
/// render stays current or shown while the application ends.
fn finish_close<R: tauri::Runtime>(app: &tauri::AppHandle<R>, kind: close_guard::CloseKind) {
    rendered_report_routes::retire_for_shutdown();
    report_view::shutdown();
    match (kind, app.get_webview_window("main")) {
        (close_guard::CloseKind::Window, Some(window)) => {
            if let Err(error) = window.destroy() {
                eprintln!("window close failed: {error}");
                app.exit(0);
            }
        }
        _ => app.exit(0),
    }
}

/// SWBPIPE › Quit SWBPIPE (⌘Q) as the menu click delivers it, and the
/// scripted-run build's `native_smoke_request_close` the same way: through the
/// unsaved-changes guard, exiting here only when the guard has already
/// approved.
fn request_quit<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    if request_close(app, close_guard::CloseKind::Quit) {
        app.exit(0);
    }
}

/// The webview received an attempt of a close request (`close_guard.rs`).
/// True when the host accepted it; only then may the webview ask the user.
#[tauri::command]
fn acknowledge_close_request(app: AppHandle, request_id: u64, attempt: u64) -> bool {
    app.state::<close_guard::CloseGuard>().acknowledge(request_id, attempt)
}

/// The user's decision on a close request: `proceed` closes or quits.
#[tauri::command]
fn resolve_close_request(app: AppHandle, request_id: u64, proceed: bool) {
    if let Some(kind) = app.state::<close_guard::CloseGuard>().resolve(request_id, proceed) {
        finish_close(&app, kind);
    }
}

/// The native File menu, top to bottom, as the in-DOM File menu (`App.tsx`):
/// `(command id, label, accelerator)`, `None` a separator. New Blank Project
/// is the one "new" (an empty model). `file.new-local` stores the working
/// model itself as a local project, so it is labelled and placed as a save.
const NATIVE_FILE_MENU: &[Option<(&str, &str, Option<&str>)>] = &[
    Some(("file.new-blank", "New Blank Project", None)),
    None,
    Some(("file.open-model", "Open Model Document…", None)),
    Some(("file.import-mbf", "Import MBF…", None)),
    Some(("file.list-local", "Open Local Project…", None)),
    Some(("file.open-local", "Open Most Recent Local Project", None)),
    None,
    Some(("file.save-local", "Save Local Project", Some("CmdOrCtrl+S"))),
    Some(("file.new-local", "Save as New Local Project", None)),
    Some(("file.save-model-document", "Save Model Document…", None)),
    Some(("file.save-handoff", "Save Handoff…", None)),
    Some(("file.export-mbf", "Export MBF…", None)),
    Some(("file.save-report-package", "Save Report Package…", None)),
    Some(("file.save-shareable-report-package", "Save Shareable Report Package…", None)),
];

/// The workspace sections the native View menu lists, in order, with the in-DOM
/// menu's labels: the same set as `VIEW_MENU_SECTIONS` (`menuCommands.ts`). Review
/// changes and Load Cases are not listed, because the rail and the stage tabs reach
/// them in every state; the webview still accepts their `view.section.*` ids.
const NATIVE_VIEW_SECTIONS: &[(&str, &str)] = &[
    ("view.section.libraries", "Libraries"),
    ("view.section.rule-packs", "Rules"),
    ("view.section.solve", "Analyze"),
    ("view.section.results", "Results"),
    ("view.section.report", "Report"),
    ("view.section.project", "Project"),
    ("view.section.exports", "Exports"),
    ("view.section.evidence", "Evidence"),
];

// Native macOS menu bar (TP-R3UX-CADSHELL). Each custom item carries the same
// command id the in-DOM menu uses; on click the backend injects one typed DOM
// event into the main webview, where the React command sink dispatches it.
fn build_app_menu<R: tauri::Runtime>(
    handle: &tauri::AppHandle<R>,
) -> tauri::Result<tauri::menu::Menu<R>> {
    // Quit is the app's own item, not AppKit's `terminate:`, which cannot be
    // held: it goes through the unsaved-changes guard (`close_guard.rs`).
    let quit = MenuItemBuilder::with_id(QUIT_MENU_ID, "Quit SWBPIPE")
        .accelerator("CmdOrCtrl+Q")
        .build(handle)?;
    // About names the product, never the process: the system's own wording for an
    // unnamed About item is the running process's name, which is the binary's
    // wherever the application is started outside its bundle.
    let info = handle.package_info();
    let about = AboutMetadataBuilder::new()
        .name(Some(info.name.clone()))
        .version(Some(info.version.to_string()))
        .build();
    let app_menu = SubmenuBuilder::new(handle, "SWBPIPE")
        .about_with_text("About SWBPIPE", Some(about))
        .separator()
        .hide_with_text("Hide SWBPIPE")
        .hide_others()
        .show_all()
        .separator()
        .item(&quit)
        .build()?;

    let mut file = SubmenuBuilder::new(handle, "File");
    for entry in NATIVE_FILE_MENU {
        file = match entry {
            None => file.separator(),
            Some((id, label, None)) => file.text(*id, *label),
            Some((id, label, Some(accelerator))) => file.item(
                &MenuItemBuilder::with_id(*id, *label)
                    .accelerator(*accelerator)
                    .build(handle)?,
            ),
        };
    }
    let file = file.build()?;

    let edit = SubmenuBuilder::new(handle, "Edit")
        .text("edit.undo", "Undo Model Edit")
        .text("edit.redo", "Redo Model Edit")
        .separator()
        // The system's own pair, which acts on the text field being edited and
        // holds ⌘Z and ⇧⌘Z: named for what it undoes, so that it cannot be taken
        // for the model's pair above.
        .undo_with_text("Undo Text Edit")
        .redo_with_text("Redo Text Edit")
        .separator()
        .cut()
        .copy()
        .paste()
        .select_all()
        .build()?;

    let view_table = CheckMenuItemBuilder::with_id("view.view.table", "Table View")
        .checked(false)
        .accelerator("CmdOrCtrl+1")
        .build(handle)?;
    let view_model = CheckMenuItemBuilder::with_id("view.view.model", "Model View")
        .checked(false)
        .accelerator("CmdOrCtrl+2")
        .build(handle)?;
    let view_both = CheckMenuItemBuilder::with_id("view.view.both", "Both View")
        .checked(true)
        .accelerator("CmdOrCtrl+3")
        .build(handle)?;
    let stage_model = CheckMenuItemBuilder::with_id("view.stage.model", "Model Stage")
        .checked(true)
        .build(handle)?;
    let stage_loads = CheckMenuItemBuilder::with_id("view.stage.loads", "Loads Stage")
        .checked(false)
        .build(handle)?;
    let stage_results = CheckMenuItemBuilder::with_id("view.stage.results", "Results Stage")
        .enabled(false)
        .checked(false)
        .build(handle)?;
    let stage_review = CheckMenuItemBuilder::with_id("view.stage.review", "Review Stage")
        .enabled(false)
        .checked(false)
        .build(handle)?;
    let inspector = CheckMenuItemBuilder::with_id("view.inspector", "Inspector")
        .checked(false)
        .accelerator("CmdOrCtrl+I")
        .build(handle)?;
    let theme_light = CheckMenuItemBuilder::with_id("view.theme.light", "Light")
        .checked(false)
        .build(handle)?;
    let theme_dark = CheckMenuItemBuilder::with_id("view.theme.dark", "Dark")
        .checked(false)
        .build(handle)?;
    let theme_system = CheckMenuItemBuilder::with_id("view.theme.system", "System")
        .checked(true)
        .build(handle)?;
    let density_comfortable =
        CheckMenuItemBuilder::with_id("view.density.comfortable", "Comfortable Density")
            .checked(true)
            .build(handle)?;
    let density_compact = CheckMenuItemBuilder::with_id("view.density.compact", "Compact Density")
        .checked(false)
        .build(handle)?;

    let mut view = SubmenuBuilder::new(handle, "View")
        .item(&view_table)
        .item(&view_model)
        .item(&view_both)
        .separator()
        .item(&stage_model)
        .item(&stage_loads)
        .item(&stage_results)
        .item(&stage_review)
        .separator()
        .item(&inspector)
        .separator();
    for (id, label) in NATIVE_VIEW_SECTIONS {
        view = view.text(*id, *label);
    }
    let view = view
        .separator()
        .text("view.issues", "Issues")
        .separator()
        .item(&theme_light)
        .item(&theme_dark)
        .item(&theme_system)
        .separator()
        .item(&density_comfortable)
        .item(&density_compact)
        .separator()
        .text("view.close-panels", "Close Page")
        .build()?;

    let insert = SubmenuBuilder::new(handle, "Insert")
        .text("insert.node", "Node")
        .text("insert.pipe", "Pipe Run")
        .text("insert.support", "Support")
        .text("insert.component", "Component")
        .separator()
        .text("insert.load", "Load Case")
        .build()?;

    // B11: Check Model runs the model's existing checks on demand (DEL-04-06
    // Design `on-demand-model-checks.md`); ⇧⌘M, as the in-app menu shows it.
    let check_model = MenuItemBuilder::with_id("analyze.check-model", "Check Model")
        .accelerator("CmdOrCtrl+Shift+M")
        .build(handle)?;
    let analyze = SubmenuBuilder::new(handle, "Analyze")
        .text("analyze.run", "Run Mechanics Preview")
        .text("analyze.cancel", "Cancel Run")
        .separator()
        .text("analyze.rule-checks", "Rule Checks")
        .item(&check_model)
        .build()?;

    MenuBuilder::new(handle)
        .item(&app_menu)
        .item(&file)
        .item(&edit)
        .item(&view)
        .item(&insert)
        .item(&analyze)
        .build()
}

fn packaged_saved_edited_load_intent() -> Value {
    serde_json::from_str(r#"{
  "operation_id": "op:workflow-human-load",
  "operation_kind": "modify",
  "operation_status": "proposed",
  "author_type": "user",
  "target": {
    "object_type": "Load",
    "ref": "load:WF"
  },
  "change": {
    "change_id": "change:workflow-human-load",
    "change_kind": "update_load",
    "field_label": "Tip force",
    "field_path": "primitive_loads.0.magnitude.value",
    "before": "350",
    "after": "500",
    "unit": "N",
    "dimension": "force",
    "source_note": "invented_synthetic_workflow_input"
  },
  "validation": {
    "schema_validation": "not_run",
    "constraint_validation": "not_run",
    "unit_validation": "not_run",
    "diff_preview_status": "not_generated",
    "application_status": "not_applied"
  },
  "audit_boundary": {
    "mutation_route": "structured_operations_only",
    "direct_model_mutation_allowed": false,
    "requires_user_acceptance": true,
    "mutates_accepted_model_state": false
  },
  "professional_boundary": {
    "human_review_required": true,
    "software_makes_compliance_claim": false,
    "software_makes_certification_claim": false,
    "software_makes_sealing_claim": false,
    "software_makes_approval_claim": false,
    "software_makes_authentication_claim": false
  },
  "rationale": "Synthetic native workflow lifecycle witness"
}"#).expect("frozen invented human intent parses")
}

fn packaged_saved_edited_load_self_test_at(store_path: &Path) -> Result<Value, String> {
    // Embedded frozen synthetic model: the executable never reads repository
    // fixtures. The document is the current version, saved as authored; its
    // version is the shared constant, never a literal.
    let mut model: Value = serde_json::from_str(r#"{
  "document_kind": "openpipestress.product_preview.model",
  "data_boundary": {
    "public_examples_policy": "invented_or_cleared_data_only",
    "protected_source_policy": "no_bundled_protected_owner_or_standards_data",
    "private_data_policy": "no_private_project_data",
    "professional_boundary": "technical_preview_requires_human_engineering_review"
  },
  "project": {
    "id": "project:workflow-cantilever",
    "name": "Invented workflow cantilever",
    "description": "Synthetic Euler-Bernoulli lifecycle witness; not an engineering acceptance.",
    "units": {
      "length": "m",
      "force": "N",
      "angle": "rad",
      "pressure": "Pa",
      "temperature": "degC",
      "stress": "MPa"
    }
  },
  "materials": [
    {
      "id": "material:invented-carbon-steel",
      "label": "Invented carbon-steel-like material",
      "elastic_modulus": {
        "value": 200000000000,
        "unit": "Pa"
      },
      "shear_modulus": {
        "value": 77000000000,
        "unit": "Pa"
      },
      "thermal_expansion_coefficient": {
        "value": 1.2e-05,
        "unit": "1/degC"
      },
      "provenance": "invented_example_no_material_standard"
    }
  ],
  "analysis_status": {
    "mechanics": "ready_for_preview_diagnostics",
    "rule_check": "not_performed_user_rule_inputs_missing",
    "professional_acceptance": "not_provided"
  },
  "nodes": [
    {
      "id": "node:WF-ROOT",
      "label": "Root",
      "position": {
        "x": 0,
        "y": 2.4,
        "z": 0
      },
      "provenance": "invented_synthetic_workflow_input"
    },
    {
      "id": "node:WF-TIP",
      "label": "Tip",
      "position": {
        "x": 3.2,
        "y": 2.4,
        "z": 0
      },
      "provenance": "invented_synthetic_workflow_input"
    }
  ],
  "pipe_segments": [
    {
      "id": "pipe:WF",
      "label": "Cantilever",
      "from": "node:WF-ROOT",
      "to": "node:WF-TIP",
      "section": {
        "outside_diameter": {
          "value": 0.168,
          "unit": "m"
        },
        "wall_thickness": {
          "value": 0.007,
          "unit": "m"
        }
      },
      "material": "material:invented-carbon-steel",
      "y_reference": {
        "x": 0,
        "y": 0,
        "z": 1
      },
      "provenance": "invented_synthetic_workflow_input"
    }
  ],
  "supports": [
    {
      "id": "support:WF-ROOT",
      "label": "Root anchor",
      "node": "node:WF-ROOT",
      "family": "anchor",
      "restraints": [
        "UX",
        "UY",
        "UZ",
        "RX",
        "RY",
        "RZ"
      ],
      "provenance": "invented_synthetic_workflow_input"
    }
  ],
  "components": [],
  "load_cases": [
    {
      "id": "load:WF",
      "label": "Synthetic tip force",
      "kind": "primitive_user_load",
      "status": "preview_only",
      "primitive_loads": [
        {
          "id": "load:WF-FY",
          "category": "occasional",
          "target": {
            "type": "node",
            "node": "node:WF-TIP"
          },
          "direction": "global_y",
          "magnitude": {
            "value": 350,
            "unit": "N"
          },
          "dimension": "force",
          "provenance": "invented_synthetic_workflow_input"
        }
      ],
      "provenance": "invented_synthetic_workflow_input"
    }
  ],
  "combinations": [],
  "diagnostics": []
}"#)
        .map_err(|error| format!("PACKAGED-SMOKE-FIXTURE-INVALID: {error}"))?;
    model["schema_version"] = json!(open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION);
    let hash = |payload: &Value| format!("sha256:{}", open_pipe_stress_operation_applier::sha256_hex(
        &open_pipe_stress_operation_applier::canonical_json(payload)));
    let baseline_hash = hash(&model);
    if baseline_hash != "sha256:220687ff6cf7576a7ec43ed8ddcd354b4364cb22bae61509503369b4ff0f1857" {
        return Err(format!("PACKAGED-SMOKE-FROZEN-BASELINE-HASH-MISMATCH: {baseline_hash}"));
    }
    let baseline = solve_preview_mechanics(model.clone())?;
    let human_intent = packaged_saved_edited_load_intent();
    let human_intent_hash = hash(&human_intent);
    if human_intent_hash != "sha256:a4d7c3d16898d85ba83596dc8e85347aa966146fde78b79b9097cdb14a0c8401" {
        return Err("PACKAGED-SMOKE-FROZEN-HUMAN-INTENT-HASH-MISMATCH".into());
    }
    let human_review = validate_model_operation_value(model.clone(), human_intent.clone(), None)?;
    if human_review["validation"]["schema_validation"] != json!("passed") {
        return Err("PACKAGED-SMOKE-HUMAN-REVIEW-FAILED".into());
    }
    let applied = apply_model_operation_value(model.clone(), human_intent, None)?;
    if applied["validation"]["application_status"] != json!("applied_to_session_model")
        || applied["acceptance"]["acceptance_is_professional_approval"] != json!(false) {
        return Err("PACKAGED-SMOKE-OPERATION-NOT-APPLIED".into());
    }
    let edited_model = applied["applied_model"].clone();
    let edited_hash = hash(&edited_model);
    if edited_hash != "sha256:0cc8e1640b2f955b219f42936845db39a6f6215623e6bce58c8bc68744742845" {
        return Err(format!("PACKAGED-SMOKE-FROZEN-EDIT-HASH-MISMATCH: {edited_hash}"));
    }
    let agent_intent: Value = serde_json::from_str(r#"{
  "operation_id": "op:workflow-agent-load",
  "operation_kind": "modify",
  "operation_status": "proposed",
  "author_type": "agent",
  "target": {
    "object_type": "Load",
    "ref": "load:WF"
  },
  "change": {
    "change_id": "change:workflow-agent-load",
    "change_kind": "update_load",
    "field_label": "Tip force",
    "field_path": "primitive_loads.0.magnitude.value",
    "before": "350",
    "after": "500",
    "unit": "N",
    "dimension": "force",
    "source_note": "invented_synthetic_workflow_input"
  },
  "validation": {
    "schema_validation": "not_run",
    "constraint_validation": "not_run",
    "unit_validation": "not_run",
    "diff_preview_status": "not_generated",
    "application_status": "not_applied"
  },
  "audit_boundary": {
    "mutation_route": "structured_operations_only",
    "direct_model_mutation_allowed": false,
    "requires_user_acceptance": true,
    "mutates_accepted_model_state": false
  },
  "professional_boundary": {
    "human_review_required": true,
    "software_makes_compliance_claim": false,
    "software_makes_certification_claim": false,
    "software_makes_sealing_claim": false,
    "software_makes_approval_claim": false,
    "software_makes_authentication_claim": false
  },
  "rationale": "Synthetic native workflow lifecycle witness"
}"#).expect("frozen invented agent intent parses");
    let agent_intent_hash = hash(&agent_intent);
    if agent_intent_hash != "sha256:89e98532e3854148803b53dec91c43db0e628305b86d379bec743612557c0336" {
        return Err("PACKAGED-SMOKE-FROZEN-AGENT-INTENT-HASH-MISMATCH".into());
    }
    let agent_review = validate_model_operation_value(model.clone(), agent_intent.clone(), None)?;
    let agent_applied = apply_model_operation_value(model.clone(), agent_intent, None)?;
    if agent_review["validation"]["schema_validation"] != json!("passed")
        || hash(&agent_applied["applied_model"]) != edited_hash {
        return Err("PACKAGED-SMOKE-AGENT-HUMAN-EQUIVALENCE-FAILED".into());
    }
    // Native evidence checks exact checkpoint payloads; the UI's history
    // handlers and synchronous busy gate are covered separately in desktop tests.
    let undo_model = model.clone();
    let redo_model = edited_model.clone();
    if hash(&undo_model) != baseline_hash || hash(&redo_model) != edited_hash {
        return Err("PACKAGED-SMOKE-CHECKPOINT-HASH-MISMATCH".into());
    }
    let attachments = json!({
        "pipe_from": edited_model["pipe_segments"][0]["from"],
        "pipe_to": edited_model["pipe_segments"][0]["to"],
        "material": edited_model["pipe_segments"][0]["material"],
        "support_node": edited_model["supports"][0]["node"],
        "load_node": edited_model["load_cases"][0]["primitive_loads"][0]["target"]["node"]
    });
    if attachments != json!({"pipe_from":"node:WF-ROOT","pipe_to":"node:WF-TIP","material":"material:invented-carbon-steel","support_node":"node:WF-ROOT","load_node":"node:WF-TIP"}) {
        return Err("PACKAGED-SMOKE-ATTACHMENTS-CHANGED".into());
    }
    let edited_result = solve_preview_mechanics(edited_model.clone())?;
    let received_model_hash = json!({"algorithm":"sha256","canonicalization":"rfc8785_jcs","payload_scope":"model_payload","payload_ref":"project:workflow-cantilever","value":edited_hash,"hash_status":"computed_local_preview"});
    let store_migration = {
        let (mut connection, migration) = open_project_store(store_path)?;
        let document_status = check_model_document_for_persist(&edited_model)?;
        upsert_project(&mut connection, "project:workflow-cantilever", "Invented workflow cantilever",
            &edited_model, &json!([]), &Value::Null, &Value::Null, &edited_result,
            &Value::Null, &received_model_hash, &Value::Null)?;
        json!({"store_schema_version":migration.store_schema_version,"document_status":document_status.status,"document_version":document_status.source_schema_version})
    };
    let (connection, reopen_migration) = open_project_store(store_path)?;
    let restored = load_project(&connection, Some("project:workflow-cantilever"))?
        .ok_or_else(|| "PACKAGED-SMOKE-RESTORED-PROJECT-MISSING".to_string())?;
    drop(connection);
    if restored.model_hash["value"] != json!(hash(&restored.model)) || restored.mechanics_result != edited_result
        || !restored.analysis_run.is_null() || !restored.project_envelope_hash.is_null() {
        return Err(format!(
            "PACKAGED-SMOKE-RESTORED-EVIDENCE-MISMATCH: model_claim={}; actual={}; mechanics_equal={}; analysis_null={}; envelope_null={}",
            restored.model_hash["value"],
            hash(&restored.model),
            restored.mechanics_result == edited_result,
            restored.analysis_run.is_null(),
            restored.project_envelope_hash.is_null()
        ));
    }
    // Pure unchanged save preserves the existing fields, including deliberately
    // absent analysis/input-manifest/envelope evidence. No native run builder
    // exists here, so it would be false to invent that binding.
    {
        let (mut connection, _) = open_project_store(store_path)?;
        upsert_project(&mut connection, "project:workflow-cantilever", "Invented workflow cantilever",
            &restored.model, &restored.editor_intents, &restored.proposal, &restored.selected_review_target,
            &restored.mechanics_result, &restored.analysis_run, &restored.model_hash,
            &restored.project_envelope_hash)?;
    }
    let (connection, _) = open_project_store(store_path)?;
    let resaved = load_project(&connection, Some("project:workflow-cantilever"))?
        .ok_or_else(|| "PACKAGED-SMOKE-RESAVED-PROJECT-MISSING".to_string())?;
    drop(connection);
    if resaved.mechanics_result != edited_result || resaved.model_hash != restored.model_hash
        || !resaved.analysis_run.is_null() || !resaved.project_envelope_hash.is_null() {
        return Err("PACKAGED-SMOKE-UNCHANGED-SAVE-EVIDENCE-MISMATCH".into());
    }
    let solved = solve_preview_mechanics(restored.model)?;
    let value = |result: &Value, id: &str, unit: &str| -> Result<f64, String> {
        result["results"].as_array().and_then(|rows| rows.iter().find(|row| row["id"] == json!(id) && row["unit"] == json!(unit)))
            .and_then(|row| row["value"].as_f64()).filter(|number| number.is_finite())
            .ok_or_else(|| format!("PACKAGED-SMOKE-RESULT-MISSING: {id} {unit}"))
    };
    let tolerance = 0.5e-6 + 1.0e-10;
    let mut witnesses = Vec::new();
    for (result, force, uy, rz) in [(&baseline, 350.0, 1.663071716046058, 0.0007795648668965897),
        (&edited_result, 500.0, 2.375816737208654, 0.0011136640955665567),
        (&solved, 500.0, 2.375816737208654, 0.0011136640955665567)] {
        if result["status"]["mechanics"] != json!("MECHANICS_SOLVED") || result["model_ref"] != json!("project:workflow-cantilever") {
            return Err(format!("PACKAGED-SMOKE-SOLVE-FAILED: force={force}; status={}; model_ref={}; diagnostics={}", result["status"], result["model_ref"], result["diagnostics"]));
        }
        let quantities = [
            ("result:disp:node-WF-TIP:uy", "mm", uy),
            ("result:disp:node-WF-TIP:rz", "rad", rz),
            // T0R preview-physics-1: signed support-on-pipe components replace the retired resultant.
            ("result:support-action:7:load:WF:15:support:WF-ROOT:Fy", "N", -force),
            ("result:support-action:7:load:WF:15:support:WF-ROOT:Mz", "N*m", -force * 3.2),
            ("result:force:pipe-WF:shear-z", "N", force),
            ("result:moment:pipe-WF:bending-y", "N*m", -force * 3.2)
        ];
        let mut published = Vec::new();
        for (id, unit, expected) in quantities {
            let actual = value(result, id, unit)?;
            if (actual - expected).abs() > tolerance {
                return Err(format!("PACKAGED-SMOKE-ANALYTICAL-MISMATCH: {id} {actual} expected {expected} {unit}"));
            }
            published.push(json!({"result_id":id,"unit":unit,"actual":actual,"expected":expected}));
        }
        witnesses.push(json!({"force_N":force,"published":published}));
    }
    if solved["results"] != edited_result["results"] {
        return Err("PACKAGED-SMOKE-RESOLVE-RESULTS-MISMATCH".into());
    }
    Ok(json!({
        "status":"PASS", "route":"packaged_binary_saved_edited_load_self_test", "fixture_class":"invented_public",
        "project_id":"project:workflow-cantilever",
        "operation":{"target":"load:WF/load:WF-FY","before":350,"after":500,"unit":"N","application_status":"applied_to_session_model","professional_approval":false},
        "hashes":{"baseline":baseline_hash,"edit":edited_hash,"undo_checkpoint":hash(&undo_model),"redo_checkpoint":hash(&redo_model),"equivalent_agent":hash(&agent_applied["applied_model"]),"human_intent":human_intent_hash,"agent_intent":agent_intent_hash},
        "attachments":attachments,
        "persistence":{"storage":"isolated_file_backed_sqlite","writer_connection_closed_before_restore":true,"restored_value":500,"restored_unit":"N","store_migration":store_migration,"reopen_store_schema_version":reopen_migration.store_schema_version,"historical_result_preserved":true,"unchanged_save_preserves_evidence":true,"analysis_run":"missing_no_native_builder","input_manifest":"missing_not_invented","project_envelope_hash":"missing_preserved"},
        "solve":{"mechanics":solved["status"]["mechanics"],"model_ref":solved["model_ref"],"result_rows":solved["results"].as_array().map_or(0, Vec::len),"edited_result_differs_from_baseline":true,"fresh_resolve_matches_saved_result_rows":true,"analytical_witnesses":witnesses,"publication_tolerance_declared_units":tolerance,"reaction_transform":"y_reference global Z: local Z=-global Y and local Y=global Z; end-i fz=+F and my=-FL correspond to global root Fy=-F and Mz=-FL; public support rows are signed support-on-pipe global components"},
        "boundary":{"network":false,"telemetry":false,"private_data":false,"protected_content":false,"repository_write":false}
    }))
}

/// Run the native packaged-binary persistence proof in a unique, disposable
/// file-backed SQLite store and remove that store before returning.
/// Its solves run outside the memory pool: this is a separate self-test process mode, not an app job.
pub fn run_packaged_saved_edited_load_self_test() -> Result<Value, String> {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?
        .as_nanos();
    let smoke_dir = std::env::temp_dir().join(format!(
        "openpipestress-packaged-edited-load-smoke-{}-{nonce}",
        std::process::id()
    ));
    fs::create_dir(&smoke_dir).map_err(|error| format!("PACKAGED-SMOKE-TEMP-CREATE: {error}"))?;
    let store_path = smoke_dir.join(PROJECT_STORE_FILE);
    let result = packaged_saved_edited_load_self_test_at(&store_path);
    fs::remove_dir_all(&smoke_dir)
        .map_err(|error| format!("PACKAGED-SMOKE-TEMP-CLEANUP: {error}"))?;
    result
}

#[tauri::command]
async fn save_local_result_json(
    app: AppHandle,
    admission: tauri::State<'_, native_result_download::SaveAdmission>,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<native_result_download::SaveError>> {
    let (mut args, lease) = command_ingress::admit(&registry, &invoke, "save_local_result_json", ArgsDecoding::Moved)?;
    let request = save_local_result_json_args(&mut args)?;
    drop(args);
    // The worker owns admission and the ingress lease until completion/drop,
    // independently of the awaiting command or frontend component lifetime.
    let permit = admission.admit().map_err(CommandError::Command)?;
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let (_permit, _lease) = (permit, lease);
        native_result_download::save_request(request, || app.path().download_dir())
    })
    .await
    .unwrap_or_else(|_| Err(native_result_download::SaveError::worker()));
    respond(outcome.map_err(CommandError::Command))
}

/// `{request}` (snake_case fields, see `native_result_download::SaveRequest`).
fn save_local_result_json_args(args: &mut Args) -> Result<native_result_download::SaveRequest, solve_jobs::SolveJobError> {
    args.decode("request")
}

/// C1 native custody (DEL-04-05 `c1-native-custody-plan.md` §5): the CSV table route written
/// in bounded chunks (`native_csv_stream`). Each command is bound to the calling
/// webview's label and, through the stream, to the held job it began on; the raw args body is
/// admitted under the ingress lease up to one JSON-escaped chunk, and the file work runs in a
/// blocking task. `{jobId, request: {file_name, text, screening, local_first}}`.
#[tauri::command]
async fn begin_local_csv_stream(
    app: AppHandle,
    webview: tauri::Webview,
    streams: tauri::State<'_, Arc<native_csv_stream::CsvStreams>>,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<native_result_download::SaveError>> {
    use native_csv_stream::MAX_STREAM_BODY_BYTES;
    let (mut args, lease) = command_ingress::admit_within(&registry, &invoke, "begin_local_csv_stream", ArgsDecoding::Moved, MAX_STREAM_BODY_BYTES)?;
    let job_id: String = args.decode("jobId")?;
    let request: native_csv_stream::BeginRequest = args.decode("request")?;
    drop(args);
    let job_held = registry.held_result(&job_id).is_ok();
    let (streams, label) = (Arc::clone(&streams), webview.label().to_owned());
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        streams.begin(&label, &job_id, job_held, request, || app.path().download_dir())
    })
    .await
    .unwrap_or_else(|_| Err(native_result_download::SaveError::worker()));
    respond(outcome.map_err(CommandError::Command))
}

/// `{streamId, sequence, chunk: {text, screening, local_first}}` (`begin_local_csv_stream`).
#[tauri::command]
async fn append_local_csv_stream(
    webview: tauri::Webview,
    streams: tauri::State<'_, Arc<native_csv_stream::CsvStreams>>,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<native_result_download::SaveError>> {
    use native_csv_stream::MAX_STREAM_BODY_BYTES;
    let (mut args, lease) = command_ingress::admit_within(&registry, &invoke, "append_local_csv_stream", ArgsDecoding::Moved, MAX_STREAM_BODY_BYTES)?;
    let stream_id: String = args.decode("streamId")?;
    let sequence: u64 = args.decode("sequence")?;
    let chunk: native_csv_stream::ChunkRequest = args.decode("chunk")?;
    drop(args);
    let job_held = streams.job_of(&stream_id).is_some_and(|job| registry.held_result(&job).is_ok());
    let (streams, label) = (Arc::clone(&streams), webview.label().to_owned());
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        streams.append(&label, &stream_id, job_held, sequence, chunk)
    })
    .await
    .unwrap_or_else(|_| Err(native_result_download::SaveError::worker()));
    respond(outcome.map_err(CommandError::Command))
}

/// `{streamId, sequence, byteCount}`: the receipt of `save_local_result_json`'s CSV profile.
#[tauri::command]
async fn finish_local_csv_stream(
    webview: tauri::Webview,
    streams: tauri::State<'_, Arc<native_csv_stream::CsvStreams>>,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<native_result_download::SaveError>> {
    let (mut args, lease) = command_ingress::admit_within(&registry, &invoke, "finish_local_csv_stream", ArgsDecoding::Moved, 64 << 10)?;
    let stream_id: String = args.decode("streamId")?;
    let sequence: u64 = args.decode("sequence")?;
    let byte_count: u64 = args.decode("byteCount")?;
    drop(args);
    let job_held = streams.job_of(&stream_id).is_some_and(|job| registry.held_result(&job).is_ok());
    let (streams, label) = (Arc::clone(&streams), webview.label().to_owned());
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        streams.finish(&label, &stream_id, job_held, sequence, byte_count)
    })
    .await
    .unwrap_or_else(|_| Err(native_result_download::SaveError::worker()));
    respond(outcome.map_err(CommandError::Command))
}

/// `{streamId}`: ends the webview's stream and removes its partial file.
#[tauri::command]
async fn abort_local_csv_stream(
    webview: tauri::Webview,
    streams: tauri::State<'_, Arc<native_csv_stream::CsvStreams>>,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<native_result_download::SaveError>> {
    let (mut args, lease) = command_ingress::admit_within(&registry, &invoke, "abort_local_csv_stream", ArgsDecoding::Moved, 64 << 10)?;
    let stream_id: String = args.decode("streamId")?;
    drop(args);
    let (streams, label) = (Arc::clone(&streams), webview.label().to_owned());
    let outcome = tauri::async_runtime::spawn_blocking(move || {
        let _lease = lease;
        streams.abort(&label, &stream_id)
    })
    .await
    .unwrap_or_else(|_| Err(native_result_download::SaveError::worker()));
    respond(outcome.map_err(CommandError::Command))
}

/// Raw, bounded native session surface. No caller-supplied path or webview
/// identity is accepted. The actual Wry window and loaded app origin bind it.
#[tauri::command]
async fn embedded_agent_host(
    app: AppHandle,
    webview: tauri::WebviewWindow,
    invoke: tauri::ipc::Request<'_>,
    registry: tauri::State<'_, SolveJobRegistry>,
) -> Result<tauri::ipc::Response, CommandError<String>> {
    let (mut args, mut lease) = command_ingress::admit_within(&registry, &invoke, "embedded_agent_host", ArgsDecoding::Moved, 256 * 1024)?;
    let url = webview.url().map_err(|_| CommandError::Command("AGENT-ORIGIN-UNAVAILABLE".into()))?;
    if webview.label() != "main" || !((url.scheme() == "tauri" && url.host_str() == Some("localhost")) ||
        (matches!(url.scheme(), "http" | "https") && url.host_str() == Some("tauri.localhost") && url.port().is_none())) {
        return Err(CommandError::Command("AGENT-ORIGIN-REFUSED".into()));
    }
    // Inner outcome JSON, bounded serialization/transients and typed controls,
    // before parsing/queueing derived values or touching native resources.
    lease.grow_to(lease.bytes().saturating_add(32 * 1024 * 1024)).map_err(|error| CommandError::Ingress(registry.refuse(error)))?;
    #[cfg(target_os = "macos")]
    {
        let action: embedded_agent::live_host::Action = args.decode("request")?;
        drop(args);
        if matches!(action, embedded_agent::live_host::Action::Availability) {
            let response = respond(Ok::<_, CommandError<String>>(json!({"available":embedded_agent::live_host::NATIVE_QUALIFIED,"reason":if embedded_agent::live_host::NATIVE_QUALIFIED {"qualified_mac_runtime"} else {"native_qualification_pending"}})));
            drop(lease);
            return response;
        }
        let paths = embedded_agent::live_host::Paths {
            data: app.path().app_local_data_dir().map_err(|_| CommandError::Command("AGENT-DATA-UNAVAILABLE".into()))?,
            resources: app.path().resource_dir().map_err(|_| CommandError::Command("AGENT-RESOURCE-UNAVAILABLE".into()))?,
        };
        let host = app.state::<embedded_agent::live_host::Host>();
        #[cfg(feature = "native-smoke")]
        let kind = {
            use embedded_agent::live_host::Action;
            match &action {
                Action::Register { .. } => "register",
                Action::Basis { .. } => "basis",
                Action::ProviderSave { .. } => "provider_save",
                Action::Start { .. } => "start",
                Action::Text { .. } => "text",
                Action::Close { .. } => "close",
                _ => "other",
            }
        };
        let reply = host.request(webview.label(), action, paths, lease).await.map_err(|_| CommandError::Command("AGENT-HOST-UNAVAILABLE".into()))?;
        // Native smoke only: the host's refusal code (a payload-free enum, never the request),
        // which the Agent panel's status line generalizes.
        #[cfg(feature = "native-smoke")]
        if let Err(error) = &reply.value {
            eprintln!("[native-smoke-agent-host] {kind} refused AGENT-{error:?}");
        }
        let response = respond(reply.value.map_err(|error| CommandError::Command(format!("AGENT-{error:?}"))));
        drop(reply._backing);
        response
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (&app, &mut args);
        let response = respond(Ok::<_, CommandError<String>>(serde_json::json!({"available":false,"reason":"qualified_isolation_unavailable"})));
        drop(lease);
        response
    }
}

/// The app's commands; the `native-smoke` build appends the harness's own.
macro_rules! app_invoke_handler {
    ($($extra:path),* $(,)?) => {
        tauri::generate_handler![
            embedded_agent_host,
            load_preview_model,
            load_design_knowledge,
            open_model_document_file,
            save_model_document_file,
            save_stored_model_document_file,
            save_handoff_package,
            review_mbf_export,
            save_mbf_export,
            cancel_mbf_export,
            open_mbf_import,
            review_mbf_import,
            adopt_mbf_import,
            designate_mbf_import_source,
            cancel_mbf_import,
            size_hangers,
            cancel_hanger_sizing,
            start_preview_mechanics_job,
            poll_preview_mechanics_job,
            take_preview_mechanics_job_result,
            read_preview_mechanics_job_verdict,
            read_preview_mechanics_job_summary,
            query_preview_mechanics_job_rows,
            lookup_preview_mechanics_job_rows,
            read_preview_mechanics_job_row_semantics,
            query_preview_mechanics_job_source_recovery,
            query_preview_mechanics_job_navigator,
            read_preview_mechanics_job_analysis_run_preview,
            record_preview_mechanics_job_analysis_run,
            save_preview_mechanics_job_local_project,
            read_preview_mechanics_job_rows_all,
            release_preview_mechanics_job_full_copy,
            open_local_project_in_native_custody,
            read_analysis_run_in_native_custody,
            read_restored_result_record_all,
            save_restored_result_local_project,
            dispose_preview_mechanics_result,
            dispose_all_preview_mechanics_results,
            cancel_preview_mechanics_job,
            get_memory_pool_status,
            configure_memory_pool,
            sample_agent_proposal,
            validate_model_operation,
            apply_model_operation,
            validate_model_operation_batch,
            generate_self_weight_operation_plan,
            apply_model_operation_batch,
            get_unit_catalog,
            convert_display_quantities,
            check_preview_model,
            cancel_model_checks,
            get_local_storage_capability,
            create_local_project,
            open_local_project,
            list_local_projects,
            find_local_project,
            save_local_project,
            model_states::save_model_state,
            model_states::list_model_states,
            model_states::read_model_state,
            model_states::edit_model_state_labels,
            model_states::delete_model_state,
            model_states::admit_model_state_comparison,
            model_states::read_model_state_for_comparison,
            analysis_runs::record_analysis_run,
            analysis_runs::list_analysis_runs,
            analysis_runs::read_analysis_run,
            analysis_runs::edit_analysis_run_labels,
            analysis_runs::delete_analysis_run,
            analysis_runs::admit_analysis_run_comparison,
            saved_package_entries::list_saved_package_entries,
            saved_package_entries::check_saved_package_entry,
            saved_package_entries::remove_saved_package_entry,
            saved_package_entries::keep_held_saved_package_entries,
            autosave_commands::write_project_autosave,
            autosave_commands::list_project_autosaves,
            autosave_commands::read_project_autosave,
            autosave_commands::discard_project_autosave,
            autosave_commands::get_autosave_settings,
            autosave_commands::set_autosave_settings,
            backup::configure_project_backup,
            backup::write_project_backup,
            sync_native_shell_state,
            acknowledge_close_request,
            resolve_close_request,
            validate_rule_pack,
            compute_rule_pack_document_checksum,
            save_local_rule_pack,
            open_local_rule_pack,
            list_local_rule_packs,
            delete_local_rule_pack,
            run_rule_checks,
            preview_rule_solver_rows,
            validate_library_import,
            save_local_library,
            open_local_library,
            list_local_libraries,
            check_model_library_refs,
            delete_local_library,
            render_calculation_report,
            save_report_package,
            rendered_report_routes::save_rendered_report_html,
            rendered_report_print::print_rendered_report,
            report_view::open_rendered_report_view,
            rendered_report_routes::retire_rendered_report,
            rendered_report_routes::observe_report_source,
            rendered_report_routes::activate_report_source,
            rendered_report_routes::advance_report_source,
            save_local_result_json,
            begin_local_csv_stream,
            append_local_csv_stream,
            finish_local_csv_stream,
            abort_local_csv_stream $(, $extra)*
        ]
    };
}

pub fn run() {
    // Without an issue tag no handle can be issued: the app does not start, and says why.
    let registry = SolveJobRegistry::new(memory_pool::MemoryPool::new(Arc::new(host_memory::MacHostMemory)))
        .unwrap_or_else(|error| panic!("{error}"));
    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol(rendered_report_print::SCHEME, rendered_report_print::serve)
        .register_asynchronous_uri_scheme_protocol(report_view::SCHEME, report_view::serve)
        .manage(registry.clone())
        .manage(native_result_download::SaveAdmission::default())
        .manage(Arc::new(native_csv_stream::CsvStreams::default()))
        .manage(close_guard::CloseGuard::default())
        .manage(mbf_worker::MbfRuns::default())
        .manage(mbf_import::MbfImports::default())
        .manage(saved_package_entries::SessionHeldEntries::default())
        .menu(|handle| build_app_menu(handle))
        .on_menu_event(|app, event| {
            if event.id().0 == QUIT_MENU_ID {
                request_quit(app);
                return;
            }
            restore_native_check_item_after_activation(app, &event.id().0);
            dispatch_native_menu_command(app, &event.id().0);
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.label() == "main" && !request_close(window.app_handle(), close_guard::CloseKind::Window) {
                    api.prevent_close();
                }
            }
        });
    #[cfg(target_os = "macos")]
    let builder = builder.manage(embedded_agent::live_host::Host::new(registry.clone()));
    #[cfg(not(feature = "native-smoke"))]
    let builder = builder.invoke_handler(command_webview::main_webview_only(app_invoke_handler!()));
    #[cfg(feature = "native-smoke")]
    let builder = native_smoke::install(builder).invoke_handler(command_webview::main_webview_only(app_invoke_handler!(
        native_smoke::native_smoke_choose,
        native_smoke::native_smoke_clear_choices,
        native_smoke::native_smoke_menu,
        native_smoke::native_smoke_request_close,
        native_smoke::native_smoke_menu_items,
        native_smoke::native_smoke_show_window,
        native_smoke::native_smoke_plan,
        native_smoke::native_smoke_profile_readers,
        native_smoke::native_smoke_log,
        native_smoke::native_smoke_external_save,
        native_smoke::native_smoke_verify_handoff_package,
        native_smoke::native_smoke_read_report_package,
        native_smoke::native_smoke_take_report_prints,
        native_smoke::native_smoke_close_report_print,
        native_smoke::native_smoke_take_report_views,
        native_smoke::native_smoke_close_report_views,
        native_smoke::native_smoke_checkpoint,
        native_smoke::native_smoke_finish,
    )));
    builder
        .build(tauri::generate_context!())
        .expect("error while building SWBPIPE")
        .run(|app, event| {
            // A report view window's destruction, and the main window's, from
            // the callback that exists from setup (report_view, "Closing").
            if let tauri::RunEvent::WindowEvent { label, event: tauri::WindowEvent::Destroyed, .. } = &event {
                report_view::window_destroyed(label);
            }
            // An exit request (an accepted quit, or the last window gone),
            // before the embedded host can hold the exit while it drains: the
            // render is retired, then every view window is asked to close.
            if let tauri::RunEvent::ExitRequested { .. } = &event {
                rendered_report_routes::retire_for_shutdown();
                report_view::shutdown();
            }
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::ExitRequested { api, .. } = event {
                if !app.state::<embedded_agent::live_host::Host>().shutdown(app) {
                    api.prevent_exit();
                }
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}

/// The ordinary solve's bytes for a supplied model, read as a value, for tests
/// that inspect them (the job path publishes the same bytes).
#[cfg(test)]
fn run_preview_mechanics_value(model: Option<Value>) -> Result<Value, String> {
    solve_preview_mechanics_with_mode(resolve_solve_model_payload(model)?, PreviewSolverMode::default())
        .map(|bytes| serde_json::from_str(&bytes).expect("the producer's bytes are JSON"))
}

#[cfg(test)]
mod legacy_store_carry_forward_tests {
    use super::*;

    fn unique_root(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "swbpipe-carry-forward-{label}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("clock")
                .as_nanos()
        ));
        fs::create_dir_all(&root).expect("root");
        root
    }

    fn dirs(root: &Path) -> (PathBuf, PathBuf) {
        let new_dir = root.join("com.chirality.swbpipe");
        let legacy_dir = root.join(LEGACY_BUNDLE_IDENTIFIER);
        fs::create_dir_all(&new_dir).expect("new dir");
        fs::create_dir_all(&legacy_dir).expect("legacy dir");
        (new_dir, legacy_dir)
    }

    /// A legacy store in WAL mode whose rows are committed but not
    /// checkpointed. The returned connection stays open, as the former app's
    /// would, so the rows live only in the -wal file.
    fn legacy_wal_store(legacy_dir: &Path, rows: &[&str]) -> (PathBuf, Connection) {
        let legacy_store = legacy_dir.join(PROJECT_STORE_FILE);
        let writer = Connection::open(&legacy_store).expect("legacy open");
        writer
            .execute_batch("PRAGMA journal_mode = WAL; PRAGMA wal_autocheckpoint = 0; CREATE TABLE marker (name TEXT NOT NULL);")
            .expect("legacy schema");
        for row in rows {
            writer
                .execute("INSERT INTO marker (name) VALUES (?1)", [row])
                .expect("legacy row");
        }
        let wal = store_sidecar_path(&legacy_store, "-wal");
        assert!(fs::metadata(&wal).expect("wal exists").len() > 0, "rows must be uncheckpointed");
        (legacy_store, writer)
    }

    fn marker_rows(store: &Path) -> Vec<String> {
        let reader = Connection::open_with_flags(store, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
            .expect("read new store");
        let mut statement = reader.prepare("SELECT name FROM marker ORDER BY rowid").expect("prepare");
        let rows = statement
            .query_map([], |row| row.get::<_, String>(0))
            .expect("query")
            .collect::<Result<Vec<_>, _>>()
            .expect("rows");
        rows
    }

    #[test]
    fn new_store_present_copies_nothing_and_is_never_overwritten() {
        let root = unique_root("a");
        let (new_dir, legacy_dir) = dirs(&root);
        fs::write(new_dir.join(PROJECT_STORE_FILE), b"new").expect("new store");
        let (_legacy_store, _writer) = legacy_wal_store(&legacy_dir, &["legacy"]);
        // A sidecar beside an existing new store belongs to that store and stays.
        let new_wal = store_sidecar_path(&new_dir.join(PROJECT_STORE_FILE), "-wal");
        fs::write(&new_wal, b"new-wal").expect("new wal");

        assert_eq!(legacy_project_store_source(&new_dir), None);
        assert_eq!(carry_forward_legacy_project_store(&new_dir), Ok(false));
        assert_eq!(fs::read(new_dir.join(PROJECT_STORE_FILE)).expect("read"), b"new");
        assert_eq!(fs::read(&new_wal).expect("read wal"), b"new-wal");
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn new_absent_and_legacy_present_carries_uncheckpointed_wal_rows_and_leaves_legacy_byte_identical() {
        let root = unique_root("b");
        let (new_dir, legacy_dir) = dirs(&root);
        let (legacy_store, writer) = legacy_wal_store(&legacy_dir, &["first", "second"]);
        let legacy_wal = store_sidecar_path(&legacy_store, "-wal");
        let main_before = fs::read(&legacy_store).expect("legacy main");
        let wal_before = fs::read(&legacy_wal).expect("legacy wal");

        assert_eq!(legacy_project_store_source(&new_dir), Some(legacy_store.clone()));
        assert_eq!(carry_forward_legacy_project_store(&new_dir), Ok(true));

        let new_store = new_dir.join(PROJECT_STORE_FILE);
        assert_eq!(marker_rows(&new_store), vec!["first".to_string(), "second".to_string()]);
        assert!(!store_sidecar_path(&new_store, CARRY_FORWARD_TEMPORARY_SUFFIX).exists());
        // The legacy main file and its write-ahead log are byte-identical, and
        // the legacy store is still in WAL mode with its rows readable.
        assert_eq!(fs::read(&legacy_store).expect("legacy main after"), main_before);
        assert_eq!(fs::read(&legacy_wal).expect("legacy wal after"), wal_before);
        let mode: String = writer
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .expect("journal mode");
        assert_eq!(mode, "wal");
        // A second call finds the new store and carries nothing.
        assert_eq!(carry_forward_legacy_project_store(&new_dir), Ok(false));
        drop(writer);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn both_absent_copies_nothing() {
        let root = unique_root("c");
        let new_dir = root.join("com.chirality.swbpipe");
        fs::create_dir_all(&new_dir).expect("new dir");
        assert_eq!(legacy_project_store_source(&new_dir), None);
        assert_eq!(carry_forward_legacy_project_store(&new_dir), Ok(false));
        assert!(!new_dir.join(PROJECT_STORE_FILE).exists());
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn leftovers_of_a_killed_attempt_neither_corrupt_nor_block_the_carry_forward() {
        let root = unique_root("d");
        let (new_dir, legacy_dir) = dirs(&root);
        let (_legacy_store, writer) = legacy_wal_store(&legacy_dir, &["kept"]);
        let new_store = new_dir.join(PROJECT_STORE_FILE);
        // A stale WAL and shared-memory file with no main store, and a partial
        // temporary file: none of them is user data.
        let stale_wal = store_sidecar_path(&new_store, "-wal");
        let stale_shm = store_sidecar_path(&new_store, "-shm");
        let stale_temporary = store_sidecar_path(&new_store, CARRY_FORWARD_TEMPORARY_SUFFIX);
        fs::write(&stale_wal, b"stale write-ahead log from a killed attempt").expect("stale wal");
        fs::write(&stale_shm, b"stale shm").expect("stale shm");
        fs::write(&stale_temporary, b"partial").expect("stale temporary");

        assert_eq!(carry_forward_legacy_project_store(&new_dir), Ok(true));
        assert!(!stale_temporary.exists());
        assert_ne!(
            fs::read(&stale_wal).unwrap_or_default(),
            b"stale write-ahead log from a killed attempt".to_vec()
        );
        assert_eq!(marker_rows(&new_store), vec!["kept".to_string()]);
        let check = Connection::open(&new_store).expect("open new store");
        let integrity: String = check
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .expect("integrity");
        assert_eq!(integrity, "ok");
        drop(writer);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn an_unreadable_legacy_store_fails_without_leaving_files_or_touching_the_legacy_store() {
        let root = unique_root("f");
        let (new_dir, legacy_dir) = dirs(&root);
        let legacy_store = legacy_dir.join(PROJECT_STORE_FILE);
        fs::write(&legacy_store, b"this is not a sqlite database file at all").expect("legacy bytes");

        assert!(carry_forward_legacy_project_store(&new_dir).is_err());
        assert!(!new_dir.join(PROJECT_STORE_FILE).exists());
        assert!(!store_sidecar_path(&new_dir.join(PROJECT_STORE_FILE), CARRY_FORWARD_TEMPORARY_SUFFIX).exists());
        assert_eq!(
            fs::read(&legacy_store).expect("legacy after"),
            b"this is not a sqlite database file at all"
        );
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn legacy_directory_is_the_new_directorys_sibling_and_never_itself() {
        let root = unique_root("e");
        let legacy_dir = root.join(LEGACY_BUNDLE_IDENTIFIER);
        fs::create_dir_all(&legacy_dir).expect("legacy dir");
        assert_eq!(legacy_project_store_source(&legacy_dir), None);
        let _ = fs::remove_dir_all(root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn precision_model() -> Value {
        let rehearsal = read_fixture("r2_from_blank_rehearsal.json").unwrap();
        let (mut model, _) = apply_rehearsal_steps(&rehearsal);
        model["schema_version"] = json!(open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION);
        model
    }

    // Synthetic metadata is exclusively a consumer-policy fixture, never a claim
    // that the product solve below has passed the structural integrity gate.
    // The policy fixture carries the
    // fresh preview-physics-2 identity with closed evidence and one table-signed row.
    fn preview_policy_envelope(model: &Value) -> Value {
        let cases = model["load_cases"].as_array().unwrap();
        let mut envelope = demo_solved_envelope(0.125);
        // One row, as before the demo envelope gained its second load case.
        envelope["results"] = json!([envelope["results"][0].clone()]);
        envelope["diagnostics"] = json!([]);
        envelope["schema_version"] = json!("0.2.0");
        envelope["model_ref"] = model["project"]["id"].clone();
        envelope["producer"] = json!({"component_name":"open_pipe_stress_product_physics","component_version":"0.2.0","semantic_contract_id":"openpipestress.result_semantics/0.3.0/preview-physics-2"});
        envelope["formulation_basis"] = json!({"profile_id":"product_preview_mechanics_v1","limitations":open_pipe_stress_result_export::semantic_contract::preview_physics_contract()["supported_profile_limitations"].clone()});
        envelope["results"][0]["kind"] = json!("global_nodal_rotation_x");
        envelope["results"][0]["unit"] = json!("rad");
        envelope["results"][0]["entity_ref"] = json!("node:policy-fixture");
        envelope["results"][0]["basis_ref"] = json!({"ref_type":"load_case","ref_id":cases[0]["id"]});
        envelope["results"][0]["metadata"] = json!({"component":"nodal_rotation_x","coordinate_system":"global","location":"node","basis":"invented_policy_fixture","sign_convention":"invented policy fixture; no engineering meaning"});
        envelope["summary"] = json!({"max_displacement":null,"max_open_formula_stress":null});
        envelope["contract_evidence"] = json!({"preview_cases":cases.iter().map(|case| json!({"load_case_id":case["id"],"pipe_stress_extrema":[],"stress_maximum_coverage":{"complete":true,"unavailable_pipe_ids":[],"outside_domain_pipe_ids":[]},"support_attribution":{"attributed_support_ids":[],"withheld":[]},"intensified_measures":[]})).collect::<Vec<_>>(),"combination_gates":[]});
        envelope["numerical_quality"] = json!({"value_representation":"finite_binary64","publication_quantization":"none","integrity_policy":"M03-INTEGRITY-v1","status":"checks_passed","cases":model["load_cases"].as_array().unwrap().iter().map(|case| json!({"basis_ref":{"ref_type":"load_case","ref_id":case["id"]},"structural_status":"passive_model_basis","solve_quality":"checks_passed","model_matrix_fidelity":"represented_equations_retained","accuracy_evidence":"not_claimed","evidence_refs":["result:stress:demo"]})).collect::<Vec<_>>()});
        envelope
    }

    #[test]
    fn precision_native_rule_qualification_requires_actual_complete_case_coverage() {
        let mut model = precision_model();
        model["load_cases"].as_array_mut().unwrap().push(json!({"id":"load:second"}));
        let envelope = preview_policy_envelope(&model);
        qualify_rule_mechanics(&model, &envelope).unwrap();
        // The same complete evidence under the retired precision-1 identity is unreadable (B1).
        let mut retired = envelope.clone();
        retired["producer"]["semantic_contract_id"] = json!("openpipestress.result_semantics/0.3.0/precision-1");
        retired.as_object_mut().unwrap().remove("contract_evidence");
        assert!(qualify_rule_mechanics(&model, &retired).unwrap_err().contains("RULE_NUMERICAL_SOURCE_UNSUPPORTED"));
        for status in ["not_assessed", "unresolved", "failed"] {
            let mut bad = envelope.clone(); bad["numerical_quality"]["status"] = json!(status);
            assert!(qualify_rule_mechanics(&model, &bad).unwrap_err().contains("NEEDS_RECOMPUTE"));
        }
        for mutation in 0..10 {
            let mut m = model.clone(); let mut e = envelope.clone();
            match mutation {
                0 => e["numerical_quality"]["cases"] = json!([]),
                1 => { e["numerical_quality"]["cases"].as_array_mut().unwrap().pop(); },
                2 => m["load_cases"] = json!([]),
                3 => m["load_cases"][1]["id"] = m["load_cases"][0]["id"].clone(),
                4 => e["model_ref"] = json!("project:other"),
                5 => e["producer"]["semantic_contract_id"] = json!("unknown"),
                6 => e["numerical_quality"]["cases"][0]["evidence_refs"] = json!([]),
                7 => m["load_cases"][0]["id"] = Value::Null,
                8 => e["status"]["mechanics"] = json!("MODEL_INCOMPLETE"),
                _ => e = demo_solved_envelope(0.125),
            }
            assert!(qualify_rule_mechanics(&m, &e).is_err(), "mutation {mutation}");
        }
    }

    fn precision_transport(model: &Value, source: &Value) -> Value {
        let root = std::env::temp_dir().join(format!("ops-precision-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let db = root.join("isolated.sqlite");
        let project = model["project"]["id"].as_str().unwrap();
        // This is the native command's JSON serialization boundary, in source units.
        let mut bridge: Value = serde_json::from_str(&serde_json::to_string(source).unwrap()).unwrap();
        let original_hash = model_payload_hash(source);
        let mh = computed_model_hash(model, project);
        let eh = computed_project_envelope_hash(project, model, &json!([]), &Value::Null, &Value::Null, &bridge, &Value::Null, &mh);
        for _ in 0..2 {
            let mut connection = Connection::open(&db).unwrap();
            apply_store_migrations(&connection).unwrap();
            assert_eq!(check_model_document_for_persist(model).unwrap().status, "current");
            let (persisted, saved_mh, saved_eh) = (model.clone(), mh.clone(), eh.clone());
            upsert_project(&mut connection, project, "Invented precision witness", &persisted, &json!([]), &Value::Null, &Value::Null, &bridge, &Value::Null, &saved_mh, &saved_eh).unwrap();
            connection.close().unwrap();
            let reopened = Connection::open(&db).unwrap();
            let loaded = load_project(&reopened, Some(project)).unwrap().unwrap();
            assert_eq!(loaded.model_hash, mh); assert_eq!(loaded.project_envelope_hash, eh);
            assert_eq!(model_payload_hash(&loaded.mechanics_result), original_hash);
            assert_eq!(loaded.mechanics_result, bridge);
            bridge = loaded.mechanics_result;
            reopened.close().unwrap();
        }
        let text = serde_json::to_string(&bridge).unwrap();
        let encoded: String = text.as_bytes().iter().map(|b| format!("%{b:02X}")).collect();
        let request = serde_json::from_value(json!({"href":format!("data:application/json;charset=utf-8,{encoded}"),"file_name":"openpipestress-preview-results-precision.json","screening":{"route_id":"DOTH-JSON-001","export_context":"local_private","explicit_local_private_intent":true,"blocked":false,"materialization_withheld":false,"lossless_required":true,"exact_payload_match":true,"blocking_count":0},"local_first":{"route_id":"DOTH-JSON-001","export_context":"local_private","storage_context":"local_private","action":"include_metadata_only","reason_code":"PRIVATE_LOCAL_METADATA_ALLOWED","blocked":false,"metadata_only":true,"explicit_local_private_intent":true}})).unwrap();
        let receipt = native_result_download::save_request(request, || Ok::<_, ()>(root.clone())).unwrap();
        let bytes = std::fs::read(root.join(receipt.file_name)).unwrap();
        assert_eq!(bytes, text.as_bytes());
        let downloaded: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(model_payload_hash(&downloaded), original_hash);
        std::fs::remove_dir_all(root).unwrap();
        downloaded
    }

    #[test]
    fn precision_native_same_unit_edge_bits_store_download_and_rule_binding() {
        let model = precision_model();
        let vectors: Value = serde_json::from_str(include_str!("../../../../fixtures/canonical_hash/binary64_transport_vectors.json")).unwrap();
        for vector in vectors["vectors"].as_array().unwrap() {
            let bits = u64::from_str_radix(vector["bits_hex"].as_str().unwrap(), 16).unwrap();
            let value = f64::from_bits(bits);
            assert!(value.is_finite());
            // Preserve the existing I-JSON unsafe-integer exclusion.
            assert!(value.fract() != 0.0 || value.abs() <= 9_007_199_254_740_991.0);
            let decimal: f64 = serde_json::from_str(vector["decimal"].as_str().unwrap()).unwrap();
            assert_eq!(decimal.to_bits(), bits, "{}", vector["id"]);
            let mut source = preview_policy_envelope(&model);
            source["results"][0]["value"] = json!(value);
            let output = precision_transport(&model, &source);
            qualify_rule_mechanics(&model, &output).unwrap();
            let bindings = bind_row_by_selector(&model, &output, &output["results"][0]);
            assert_eq!(bindings[0].value.to_bits(), bits, "{}", vector["id"]);
        }
        // Canonical hashing may normalize -0 to +0; all shared nonzero vectors
        // above retain their exact bits, with no unsafe-integer guard relaxation.
        assert_eq!(model_payload_hash(&json!({"value": -0.0_f64})), model_payload_hash(&json!({"value": 0.0_f64})));
        // b7-plan E2: the retired producer-less 0.1.0 carrier passes through unchanged
        // and is never qualified (its reader refuses it by name).
        let mut historical = read_fixture("invented_demo_result_preview_physics_1_sparse.json").unwrap();
        historical["schema_version"] = json!("0.1.0");
        for key in ["producer", "numerical_quality", "formulation_basis", "contract_evidence"] {
            historical.as_object_mut().unwrap().remove(key);
        }
        let mut historical_model = model.clone();
        historical_model["project"]["id"] = historical["model_ref"].clone();
        let output = precision_transport(&historical_model, &historical);
        assert_eq!(output, historical);
        assert!(qualify_rule_mechanics(&historical_model, &output).unwrap_err().starts_with("RULE_NUMERICAL_SOURCE_UNSUPPORTED"));
    }

    #[test]
    fn source_blocks_native_actual_invocation_store_and_rule_context() {
        // B4/D1 (b): source blocks remain only on the exact route's composites, so this
        // control reads pressure-source-1's committed request (B7b: an exact-contract
        // 0.9.0 model with 3.0.0/exact_pressure_v3, the v3 twin of physics-source-1's).
        let request: Value = serde_json::from_str(include_str!("../../../../fixtures/product_preview/pressure_source/physics_source/n05.request.json")).unwrap();
        let model = &request["model"];
        for mode in [PreviewSolverMode::DenseScrutiny, PreviewSolverMode::SparseInteractive] {
            let solved = solve_preview_mechanics_value_with_mode(model.clone(), mode).unwrap();
            assert_eq!(solved["producer"]["semantic_contract_id"], "openpipestress.result_semantics/0.3.0/pressure-source-1");
            assert_eq!(solved["source_block_recovery"]["body"]["status"], "qualified");
            let invocation = json!({"request":request,"solver_mode":mode.as_str()});
            qualify_rule_mechanics_with_context(model, &solved, Some(&invocation)).unwrap();
            let retained = precision_transport(model, &solved);
            assert_eq!(retained, solved);
            // Persistence retains inspectable source, not an invocation token.
            assert!(qualify_rule_mechanics(model, &retained).is_err());
            qualify_rule_mechanics_with_context(model, &retained, Some(&invocation)).unwrap();
            let mut changed = invocation.clone();
            changed["solver_mode"] = json!(if mode == PreviewSolverMode::DenseScrutiny {"sparse_interactive"} else {"dense_scrutiny"});
            assert!(qualify_rule_mechanics_with_context(model, &retained, Some(&changed)).is_err());
            changed = invocation.clone(); changed["request"]["model"]["project"]["description"] = json!("changed after actual native solve");
            assert!(qualify_rule_mechanics_with_context(model, &retained, Some(&changed)).is_err());
        }
    }

    #[test]
    fn actual_exact_native_route_uses_derived_g_and_preserves_explicit_model_custody() {
        let mut model: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/model_operations/exact_pressure_authoring_model.json"
        )).unwrap();
        model["materials"][0]["shear_modulus"] = json!({"value":77e9,"unit":"Pa"});
        for mode in [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny] {
            let source = solve_preview_mechanics_value_with_mode(model.clone(), mode).unwrap();
            assert_eq!(source["status"]["mechanics"], "MECHANICS_SOLVED");
            assert_eq!(source["producer"]["semantic_contract_id"], "openpipestress.result_semantics/0.3.0/pressure-3");
            let row = source["results"].as_array().unwrap().iter().find(|r|
                r["entity_ref"] == "node:fixture-tip" && r["kind"] == "global_nodal_rotation_x"
                && r["basis_ref"]["ref_id"] == "case:six-component-load"
            ).unwrap();
            let derived_g = 200e9 / (2.0 * (1.0 + 0.3));
            let j = std::f64::consts::PI / 2.0 * (0.06_f64.powi(4) - 0.05_f64.powi(4));
            let expected = 400.0 / (derived_g * j);
            assert_eq!(row["unit"], "rad");
            assert!(((row["value"].as_f64().unwrap() - expected) / expected).abs() <= 1e-9);
            let invocation = json!({"request":{"model":model,"materials":[]},"solver_mode":mode.as_str()});
            qualify_rule_mechanics_with_context(&model, &source, Some(&invocation)).unwrap();
            assert_eq!(precision_transport(&model, &source), source);
            assert_eq!(model["materials"][0]["shear_modulus"]["value"], 77e9);
        }
    }

    // Epoch 8 (DEL-04-07 Design desktop-exact-outputs §6.1, VER-007): the backend's
    // unchanged rule-check qualification and row binding, read on committed exact
    // fixtures. The desktop jsdom tests mock this backend, so these are its check.
    fn exact_rule_fixture(relative: &str) -> Value {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..").join(relative);
        let text = fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        serde_json::from_str(&text).unwrap()
    }

    const EXACT_RULE_MODES: [&str; 2] = ["sparse_interactive", "dense_scrutiny"];

    /// Rule-pack format 0.5.0 (DEL-06-01 Design `rule-pack-0.5.0.md` §2.5): bind
    /// `row` through the run path's selector resolution, with a one-input pack
    /// whose selector names the row and whose one required load case is the
    /// row's basis. Asserts nothing was refused or unavailable.
    fn bind_row_by_selector(model: &Value, envelope: &Value, row: &Value) -> Vec<rule_check_runner::SolverResultBinding> {
        let selector = rule_solver_selection::selector_for_row(envelope, row).expect("the row has a selector");
        let pack = json!({
            "required_load_cases": [{"required_load_case_id": "invented_case", "basis_ref": row["basis_ref"]}],
            "required_inputs": [{"input_id": "invented_actual", "source_kind": "solver_result", "solver_result_ref": selector}]
        });
        let resolution = rule_solver_selection::resolve_rule_pack_solver_inputs(&pack, model, envelope);
        assert!(resolution.refused_solver_results.is_empty(), "{:?}", resolution.refused_solver_results);
        assert!(resolution.unavailable_bases.is_empty(), "{:?}", resolution.unavailable_bases);
        resolution.solver_results
    }

    /// No row of an admitted exact source is refused by the shared binding helper,
    /// and a selector binds a published row with its exact bits and unit.
    fn assert_exact_rows_bind(model: &Value, source: &Value, label: &str) {
        let rows = source["results"].as_array().unwrap();
        assert!(!rows.is_empty(), "{label}");
        for row in rows {
            assert_eq!(open_pipe_stress_result_export::semantic_contract::rule_binding_refusal(source, row), None, "{label}: {}", row["id"]);
        }
        let row = rows.iter().find(|row| row["value"].as_f64().is_some() && row["unit"].is_string() && row["basis_ref"].is_object()).unwrap();
        let bindings = bind_row_by_selector(model, source, row);
        assert_eq!(bindings.len(), 1, "{label}");
        assert_eq!(bindings[0].result_id, row["id"].as_str().unwrap(), "{label}");
        assert_eq!(bindings[0].value.to_bits(), row["value"].as_f64().unwrap().to_bits(), "{label}");
        assert_eq!(bindings[0].unit, row["unit"].as_str().unwrap(), "{label}");
    }

    #[test]
    fn exact_rule_check_pressure_plain_admitted_without_invocation_and_rows_bind() {
        let request = exact_rule_fixture("core/product_physics/tests/fixtures/exact_pressure_connected_request.json");
        let model = &request["model"];
        for mode in ["sparse", "dense"] {
            let label = format!("pressure_connected_mechanics_{mode}");
            let source = exact_rule_fixture(&format!("fixtures/results/{label}.json"));
            assert_eq!(source["producer"]["semantic_contract_id"], "openpipestress.result_semantics/0.3.0/pressure-3", "{label}");
            assert!(source["contract_evidence"].get("load_reference_states").is_none(), "{label}");
            qualify_rule_mechanics_with_context(model, &source, None).unwrap_or_else(|error| panic!("{label}: {error}"));
            assert_exact_rows_bind(model, &source, &label);
        }
    }

    #[test]
    fn exact_rule_check_pressure_load_reference_admitted_without_invocation_and_rows_bind() {
        for name in ["connected", "pressure"] {
            let request = exact_rule_fixture(&format!("fixtures/product_preview/pressure/load_reference/{name}.request.json"));
            let model = &request["model"];
            for mode in EXACT_RULE_MODES {
                let label = format!("pressure/load_reference/{name}-{mode}");
                let source = exact_rule_fixture(&format!("fixtures/product_preview/pressure/load_reference/{name}-{mode}.raw.json"));
                assert_eq!(source["producer"]["semantic_contract_id"], "openpipestress.result_semantics/0.3.0/pressure-3", "{label}");
                assert!(source["contract_evidence"]["load_reference_states"].as_array().is_some_and(|states| !states.is_empty()), "{label}");
                qualify_rule_mechanics_with_context(model, &source, None).unwrap_or_else(|error| panic!("{label}: {error}"));
                assert_exact_rows_bind(model, &source, &label);
            }
        }
    }

    #[test]
    fn exact_rule_check_pressure_source_plain_admitted_with_registered_invocation_and_rows_bind() {
        for name in ["fields", "mixed", "mixed_units", "n05", "n05_unicode", "n05_units", "n06"] {
            let request = exact_rule_fixture(&format!("fixtures/product_preview/pressure_source/physics_source/{name}.request.json"));
            let model = &request["model"];
            for mode in EXACT_RULE_MODES {
                let label = format!("pressure_source/physics_source/{name}-{mode}");
                let source = exact_rule_fixture(&format!("fixtures/product_preview/pressure_source/physics_source/{name}-{mode}.raw.json"));
                assert_eq!(source["producer"]["semantic_contract_id"], "openpipestress.result_semantics/0.3.0/pressure-source-1", "{label}");
                // The registered invocation, as resultStanding.ts builds it.
                let invocation = json!({"request":request,"solver_mode":mode});
                qualify_rule_mechanics_with_context(model, &source, Some(&invocation)).unwrap_or_else(|error| panic!("{label}: {error}"));
                assert_exact_rows_bind(model, &source, &label);
                // Without its invocation the backend's standing cannot be eligible.
                assert!(qualify_rule_mechanics_with_context(model, &source, None).is_err(), "{label}");
            }
        }
    }

    #[test]
    fn exact_rule_check_pressure_source_load_reference_refused_needs_recompute_with_invocation() {
        for name in ["eigen_motion", "fields", "mixed", "n05", "n06"] {
            let request = exact_rule_fixture(&format!("fixtures/product_preview/pressure_source/load_reference_source/{name}.request.json"));
            let model = &request["model"];
            for mode in EXACT_RULE_MODES {
                let label = format!("pressure_source/load_reference_source/{name}-{mode}");
                let source = exact_rule_fixture(&format!("fixtures/product_preview/pressure_source/load_reference_source/{name}-{mode}.raw.json"));
                assert_eq!(source["producer"]["semantic_contract_id"], "openpipestress.result_semantics/0.3.0/pressure-source-1", "{label}");
                let invocation = json!({"request":request,"solver_mode":mode});
                let error = qualify_rule_mechanics_with_context(model, &source, Some(&invocation)).unwrap_err();
                assert!(error.starts_with("RULE_NUMERICAL_NEEDS_RECOMPUTE"), "{label}: {error}");
                // R2 (fixtures/results/base_reader_outcomes.json) reads this source as needs_recompute.
                assert_eq!(open_pipe_stress_result_export::semantic_contract::numerical_use_standing_with_context(
                    &source,
                    &model["load_cases"].as_array().unwrap().iter().map(|case| json!({"ref_type":"load_case","ref_id":case["id"]})).collect::<Vec<_>>(),
                    Some(&invocation),
                ), "needs_recompute", "{label}");
            }
        }
    }

    #[test]
    fn precision_native_actual_tiny_signed_cantilever_survives_store_and_download() {
        for force in [-1.0e-6_f64, 1.0e-6] {
            let mut model = precision_model();
            model["load_cases"][0]["primitive_loads"][0]["magnitude"]["value"] = json!(force);
            let solved = run_preview_mechanics_value(Some(model.clone())).unwrap();
            assert_eq!(solved["status"]["mechanics"], "MECHANICS_SOLVED");
            assert_eq!(solved["schema_version"], "0.2.0");
            assert_eq!(solved["producer"]["component_version"], "0.2.0");
            // T0R: a fresh non-exact solve publishes preview-physics-2.
            assert_eq!(solved["producer"]["semantic_contract_id"], "openpipestress.result_semantics/0.3.0/preview-physics-2");
            let output = precision_transport(&model, &solved);
            // Elementary Euler-Bernoulli tip-force oracle, independent of solver assembly.
            let inertia = std::f64::consts::PI * (0.114_f64.powi(4) - 0.102_f64.powi(4)) / 64.0;
            for (kind, expected, unit) in [("global_nodal_displacement_y", force * 3.0_f64.powi(3) / (3.0 * 200e9 * inertia) * 1000.0, "mm"), ("global_nodal_rotation_z", force * 3.0_f64.powi(2) / (2.0 * 200e9 * inertia), "rad")] {
                let row = output["results"].as_array().unwrap().iter().find(|row| row["entity_ref"] == "node:R2-110" && row["kind"] == kind).unwrap();
                let actual = row["value"].as_f64().unwrap();
                assert_eq!(row["unit"], unit);
                assert!(actual != 0.0 && actual.signum() == force.signum());
                assert!((actual - expected).abs() <= expected.abs() * 1e-10, "{kind}: {actual} != {expected}");
                let bindings = bind_row_by_selector(&model, &output, row);
                assert_eq!(bindings[0].value.to_bits(), actual.to_bits());
            }
            // Preserve the actual gate output; no passing metadata is manufactured.
            assert_eq!(output["numerical_quality"], solved["numerical_quality"]);
        }
    }

    #[test]
    fn packaged_binary_self_test_persists_restores_and_solves_edited_load() {
        let evidence = run_packaged_saved_edited_load_self_test().expect("frozen cantilever file-native lifecycle passes");
        assert_eq!(evidence["status"], json!("PASS"));
        assert_eq!(evidence["operation"]["after"], json!(500));
        assert_eq!(evidence["persistence"]["restored_value"], json!(500));
        assert_eq!(evidence["persistence"]["historical_result_preserved"], json!(true));
        assert_eq!(evidence["persistence"]["unchanged_save_preserves_evidence"], json!(true));
        assert_eq!(evidence["persistence"]["input_manifest"], json!("missing_not_invented"));
        assert_eq!(evidence["hashes"]["baseline"], evidence["hashes"]["undo_checkpoint"]);
        assert_eq!(evidence["hashes"]["edit"], evidence["hashes"]["redo_checkpoint"]);
        assert_eq!(evidence["hashes"]["edit"], evidence["hashes"]["equivalent_agent"]);
        assert_eq!(evidence["solve"]["mechanics"], json!("MECHANICS_SOLVED"));
        assert_eq!(evidence["solve"]["fresh_resolve_matches_saved_result_rows"], json!(true));
        assert_eq!(evidence["solve"]["analytical_witnesses"].as_array().unwrap().len(), 3);
        assert_eq!(evidence["boundary"]["repository_write"], json!(false));
    }

    #[test]
    fn native_file_menu_offers_new_blank_as_the_only_new_and_names_new_local_a_save() {
        let items: Vec<(&str, &str)> = NATIVE_FILE_MENU
            .iter()
            .flatten()
            .map(|(id, label, _)| (*id, *label))
            .collect();
        assert_eq!(items.first(), Some(&("file.new-blank", "New Blank Project")));
        assert!(items.iter().all(|(_, label)| !label.starts_with("New ") || *label == "New Blank Project"));
        let save = items.iter().position(|(id, _)| *id == "file.save-local").unwrap();
        assert_eq!(items[save + 1], ("file.new-local", "Save as New Local Project"));
    }

    #[test]
    fn native_save_local_project_carries_the_save_accelerator_and_no_other_file_item_does() {
        let accelerated: Vec<(&str, &str)> = NATIVE_FILE_MENU
            .iter()
            .flatten()
            .filter_map(|(id, _, accelerator)| accelerator.map(|accelerator| (*id, accelerator)))
            .collect();
        assert_eq!(accelerated, vec![("file.save-local", "CmdOrCtrl+S")]);
    }

    /// DEL-17-04 slice 4b.2b (Design `desktop-mbf-export-import.md` §3.1): File > Export MBF… follows Save Handoff…
    /// and dispatches its id to the webview like every other File item.
    #[test]
    fn native_file_menu_offers_export_mbf_after_save_handoff() {
        let items: Vec<(&str, &str)> = NATIVE_FILE_MENU
            .iter()
            .flatten()
            .map(|(id, label, _)| (*id, *label))
            .collect();
        let handoff = items.iter().position(|(id, _)| *id == "file.save-handoff").unwrap();
        assert_eq!(items[handoff + 1], ("file.export-mbf", "Export MBF…"));
        assert_eq!(items.iter().filter(|(id, _)| *id == "file.export-mbf").count(), 1);
        assert!(native_menu_dispatch_script("file.export-mbf").contains("detail: \"file.export-mbf\""));
    }

    /// DEL-17-04 slice 5 (Design `desktop-mbf-export-import.md` §4.1): File > Import MBF… follows Open Model
    /// Document…, is disabled while a project operation is busy, and dispatches its id to the webview.
    #[test]
    fn native_file_menu_offers_import_mbf_after_open_model_document() {
        let items: Vec<(&str, &str)> = NATIVE_FILE_MENU
            .iter()
            .flatten()
            .map(|(id, label, _)| (*id, *label))
            .collect();
        let open = items.iter().position(|(id, _)| *id == "file.open-model").unwrap();
        assert_eq!(items[open + 1], ("file.import-mbf", "Import MBF…"));
        assert_eq!(items.iter().filter(|(id, _)| *id == "file.import-mbf").count(), 1);
        assert!(native_menu_dispatch_script("file.import-mbf").contains("detail: \"file.import-mbf\""));
    }

    /// W-18b (DEL-08-01 Design `report-user-release.md` §2.2): File > Save Shareable Report
    /// Package… follows Save Report Package…, is enabled exactly as it is (neither is in
    /// the shell state's enablement list; the webview's command sink decides), and
    /// dispatches its id to the webview.
    #[test]
    fn native_file_menu_offers_save_shareable_report_package_after_save_report_package() {
        let items: Vec<(&str, &str)> = NATIVE_FILE_MENU
            .iter()
            .flatten()
            .map(|(id, label, _)| (*id, *label))
            .collect();
        let package = items.iter().position(|(id, _)| *id == "file.save-report-package").unwrap();
        assert_eq!(items[package + 1], ("file.save-shareable-report-package", "Save Shareable Report Package…"));
        assert_eq!(items.iter().filter(|(id, _)| *id == "file.save-shareable-report-package").count(), 1);
        let enabled_ids: Vec<&str> = native_menu_mutations(&sample_native_shell_state())
            .into_iter()
            .filter_map(|mutation| match mutation {
                NativeMenuMutation::Enabled(id, _) => Some(id),
                NativeMenuMutation::Checked(..) => None,
            })
            .collect();
        for id in ["file.save-report-package", "file.save-shareable-report-package"] {
            assert!(!enabled_ids.contains(&id), "{id} is not enablement-synced");
        }
        assert!(native_menu_dispatch_script("file.save-shareable-report-package").contains("detail: \"file.save-shareable-report-package\""));
    }

    #[test]
    fn native_menu_dispatch_script_targets_the_main_dom_command_event() {
        assert_eq!(
            native_menu_dispatch_script("view.section.report"),
            "window.dispatchEvent(new CustomEvent('openpipestress-native-menu-command', { detail: \"view.section.report\" }));"
        );
        let escaped = native_menu_dispatch_script("view.section.\"report\"");
        assert!(escaped.contains("view.section.\\\"report\\\""));
    }

    /// The native View menu lists the sections the in-DOM one lists (`VIEW_MENU_SECTIONS`,
    /// `menuCommands.ts`), under the same labels, and not the routes the rail and the
    /// stage tabs already give (Review changes, Load Cases, the table drawer).
    #[test]
    fn native_view_menu_lists_the_in_dom_sections_under_their_labels() {
        assert_eq!(
            NATIVE_VIEW_SECTIONS,
            &[
                ("view.section.libraries", "Libraries"),
                ("view.section.rule-packs", "Rules"),
                ("view.section.solve", "Analyze"),
                ("view.section.results", "Results"),
                ("view.section.report", "Report"),
                ("view.section.project", "Project"),
                ("view.section.exports", "Exports"),
                ("view.section.evidence", "Evidence"),
            ]
        );
        for removed in ["view.tree", "view.section.operations", "view.section.loads"] {
            assert!(NATIVE_VIEW_SECTIONS.iter().all(|(id, _)| *id != removed), "{removed} is not listed");
            assert!(native_menu_dispatch_script(removed).contains(&format!("detail: \"{removed}\"")));
        }
    }

    fn sample_native_shell_state() -> NativeShellState {
        NativeShellState {
            project_name: Some("Loop 4 header".to_string()),
            model_edited: false,
            project_busy: false,
            stage: "loads".to_string(),
            view: "table".to_string(),
            theme: "dark".to_string(),
            density: "compact".to_string(),
            results_stage_enabled: true,
            review_stage_enabled: false,
            inspector_open: false,
            can_undo: true,
            can_redo: false,
            can_run: true,
            can_cancel: false,
        }
    }

    #[test]
    fn native_shell_state_accepts_only_supported_menu_domains() {
        let state = sample_native_shell_state();
        assert!(validate_native_shell_state(&state).is_ok());

        for (field, value) in [
            ("stage", "libraries"),
            ("view", "split"),
            ("theme", "auto"),
            ("density", "dense"),
        ] {
            let mut invalid = sample_native_shell_state();
            match field {
                "stage" => invalid.stage = value.to_string(),
                "view" => invalid.view = value.to_string(),
                "theme" => invalid.theme = value.to_string(),
                "density" => invalid.density = value.to_string(),
                _ => unreachable!(),
            }
            let error = validate_native_shell_state(&invalid).unwrap_err();
            assert!(error.contains(field));
            assert!(error.contains(value));
        }

        let mut invalid_review = sample_native_shell_state();
        invalid_review.stage = "review".to_string();
        invalid_review.view = "both".to_string();
        assert_eq!(
            validate_native_shell_state(&invalid_review).unwrap_err(),
            "NATIVE-SHELL-STATE-INVALID: Review stage must use Table view"
        );
    }

    /// Each of these builders leaves the item's words to the system, which writes the
    /// running process's name into About, Hide and Quit, and a bare "Undo" and "Redo"
    /// beside the model's own pair. The menu names every such item itself.
    #[test]
    fn the_native_menu_leaves_no_item_for_the_system_to_name() {
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/lib.rs"),
        )
        .expect("read src/lib.rs");
        let start = source.find("\nfn build_app_menu<").expect("the menu's builder");
        let body = &source[start + 1..];
        let body = &body[..body.find("\n}\n").expect("the builder's end")];
        for unnamed in [".about(", ".hide()", ".quit()", ".undo()", ".redo()"] {
            assert!(!body.contains(unnamed), "the native menu builds an item with `{unnamed}`, whose words the system chooses");
        }
    }

    #[test]
    fn native_shell_state_projects_checks_and_enabled_actions() {
        let mutations = native_menu_mutations(&sample_native_shell_state());
        for expected in [
            NativeMenuMutation::Checked("view.stage.loads", true),
            NativeMenuMutation::Checked("view.stage.model", false),
            NativeMenuMutation::Checked("view.view.table", true),
            NativeMenuMutation::Checked("view.theme.dark", true),
            NativeMenuMutation::Checked("view.density.compact", true),
            NativeMenuMutation::Enabled("view.stage.results", true),
            NativeMenuMutation::Enabled("view.stage.review", false),
            NativeMenuMutation::Enabled("view.inspector", false),
            NativeMenuMutation::Enabled("edit.undo", true),
            NativeMenuMutation::Enabled("edit.redo", false),
            NativeMenuMutation::Enabled("analyze.run", true),
            NativeMenuMutation::Enabled("analyze.cancel", false),
        ] {
            assert!(mutations.contains(&expected), "missing {expected:?}");
        }
    }

    #[test]
    fn native_shell_state_disables_all_project_commands_while_busy() {
        for busy in [false, true] {
            let mut state = sample_native_shell_state();
            state.project_busy = busy;
            let mutations = native_menu_mutations(&state);
            for id in ["file.new-local", "file.new-blank", "file.open-model", "file.import-mbf", "file.open-local", "file.save-local", "file.save-model-document", "file.save-handoff", "file.export-mbf", "file.list-local"] {
                assert!(mutations.contains(&NativeMenuMutation::Enabled(id, !busy)));
            }
            assert!(mutations.contains(&NativeMenuMutation::Enabled("analyze.run", true)));
        }
    }

    #[test]
    fn native_window_title_uses_normalized_project_identity() {
        assert_eq!(
            native_window_title(Some("Loop 4 header"), true),
            "Loop 4 header · Edited — SWBPIPE"
        );
        assert_eq!(native_window_title(None, true), "SWBPIPE");
        assert_eq!(native_window_title(None, false), "SWBPIPE");
        assert_eq!(native_window_title(Some("  \n\t"), false), "SWBPIPE");
        assert_eq!(
            native_window_title(Some("  Loop 4\nheader  "), false),
            "Loop 4 header — SWBPIPE"
        );
    }

    #[test]
    fn native_window_minimum_is_1280_by_800() {
        let config: Value = serde_json::from_str(include_str!("../tauri.conf.json"))
            .expect("Tauri configuration parses");
        let window = &config["app"]["windows"][0];
        assert_eq!(window["minWidth"], json!(1280));
        assert_eq!(window["minHeight"], json!(800));
    }

    fn unit_entry<'a>(catalog: &'a UnitCatalogResponse, unit_id: &str) -> &'a UnitCatalogEntry {
        catalog
            .entries
            .iter()
            .find(|entry| entry.unit_id == unit_id)
            .unwrap_or_else(|| panic!("unit catalog entry not found: {unit_id}"))
    }

    #[test]
    fn get_unit_catalog_exposes_b2_schema_facing_metadata() {
        let catalog = get_unit_catalog();

        assert_eq!(catalog.decision_basis, "DEC-018");
        assert_eq!(catalog.calculation_basis, "si_canonical");
        assert_eq!(catalog.storage_convention, "entered_units_preserved");
        assert_eq!(catalog.entry_count, catalog.entries.len());
        assert_eq!(catalog.entry_count, open_pipe_stress_units::catalog().len());
        assert!(!catalog.boundary.protected_content_included);
        assert!(!catalog.boundary.private_project_data_included);
        assert!(!catalog.boundary.professional_approval_claimed);
        assert!(!catalog.boundary.code_compliance_claimed);

        let ids = catalog
            .entries
            .iter()
            .map(|entry| entry.unit_id)
            .collect::<BTreeSet<_>>();
        assert_eq!(ids.len(), catalog.entries.len());
        assert!(catalog
            .entries
            .iter()
            .all(|entry| !entry.factor_representation.trim().is_empty()));
        assert!(catalog
            .entries
            .iter()
            .all(|entry| entry.review_status == "accepted"));

        let inch = unit_entry(&catalog, "unit:inch");
        assert_eq!(inch.symbol, "in");
        assert_eq!(inch.dimension_id, "length");
        assert_eq!(inch.transform_kind, "multiplicative");
        assert!(inch.factor_representation.contains("25.4 mm/in"));
        assert_eq!(inch.provenance, "exact_public_definition");

        let fahrenheit = unit_entry(&catalog, "unit:degree_fahrenheit");
        assert_eq!(fahrenheit.transform_kind, "affine");
        assert!(fahrenheit
            .offset_representation
            .expect("fahrenheit offset")
            .contains("459.67"));

        assert_eq!(
            unit_entry(&catalog, "unit:pound_force").provenance,
            "conventional_public_constant"
        );
        assert_eq!(
            unit_entry(&catalog, "unit:newton_per_meter_linear").provenance,
            "project_governed_decision"
        );
        assert_eq!(
            unit_entry(&catalog, "unit:meter").transform_kind,
            "identity"
        );

        let payload = serde_json::to_value(&catalog).expect("catalog serializes");
        assert_eq!(payload["entries"][0]["unit_id"].is_string(), true);
        assert_eq!(
            payload["boundary"]["code_compliance_claimed"],
            Value::Bool(false)
        );
    }

    /// The invented calculation report fixture's render input, unblocked.
    fn invented_render_input() -> Value {
        let fixture_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../fixtures/reports/invented/calculation_report_fixture.json");
        let fixture: Value =
            serde_json::from_str(&std::fs::read_to_string(fixture_path).expect("fixture read"))
                .expect("fixture parses");
        let provenance = json!({
            "source_name": "Invented SWBPIPE renderer test",
            "source_location": "apps/desktop/src-tauri/src/lib.rs",
            "source_license": "project_fixture",
            "contributor": "SWBPIPE",
            "contributor_certification": "Invented non-engineering data only.",
            "redistribution_status": "invented_non_engineering_example",
            "review_status": "accepted",
            "privacy_classification": "invented_public_example"
        });
        let input = json!({
            "report_title": "Invented Calculation Report",
            "calculation_report": fixture["calculation_report"],
            "report_sections": {
                "report_section_id": "invented-report-sections-001",
                "model_ref": {"ref_type": "model", "ref_id": "invented-model"},
                "run_ref": {"ref_type": "analysis_run", "ref_id": "invented-run"},
                "diagnostics": [],
                "analysis_status_disclosures": [
                    {
                        "status": "MECHANICS_SOLVED",
                        "source": {"ref_type": "solver", "ref_id": "invented-solver"},
                        "affected_object": {"ref_type": "model", "ref_id": "invented-model"},
                        "explanation": "Invented preview mechanics solved.",
                        "human_review_required": true,
                        "human_acceptance_ref": null
                    },
                    {
                        "status": "HUMAN_REVIEW_REQUIRED",
                        "source": {"ref_type": "report_renderer", "ref_id": "invented-render"},
                        "affected_object": {"ref_type": "report", "ref_id": "invented-report-001"},
                        "explanation": "Human professional review is required before any reliance.",
                        "human_review_required": true,
                        "human_acceptance_ref": null
                    }
                ],
                "provenance_notes": [provenance],
                "user_supplied_values": [],
                "assumptions": [],
                "limitations": [
                    {
                        "limitation_id": "invented-limitation-001",
                        "source": {"ref_type": "report_renderer", "ref_id": "invented-render"},
                        "affected_scope": {"ref_type": "model", "ref_id": "invented-model"},
                        "statement": "Invented preview data only; not engineering output.",
                        "effect": {
                            "mechanics_solve_qualified": true,
                            "user_rule_check_qualified": false,
                            "report_completeness": "qualified",
                            "human_review_required": true
                        },
                        "provenance": provenance
                    }
                ],
                "unresolved_tbds": [],
                "professional_boundary": {
                    "human_review_required": true,
                    "software_makes_compliance_claim": false,
                    "software_makes_certification_claim": false,
                    "software_makes_sealing_claim": false,
                    "software_makes_approval_claim": false,
                    "software_makes_authentication_claim": false
                }
            },
            "result_rows": [
                {
                    "row_id": "invented-row-001",
                    "label": "Max bending stress (invented)",
                    "case_ref": "load_case:invented-weight",
                    "quantity_display": "12.5 MPa",
                    "source_ref": "result_envelope:invented-result"
                }
            ]
        });
        input
    }

    #[test]
    fn render_calculation_report_command_renders_fixture_unblocked() {
        let input = invented_render_input();

        let outcome = render_calculation_report_value(input).expect("command renders");

        assert_eq!(outcome["export_blocked"], Value::Bool(false));
        assert_eq!(outcome["sha256_hex"].as_str().expect("hash").len(), 64);
        assert!(outcome["html"]
            .as_str()
            .expect("html")
            .starts_with("<!DOCTYPE html>"));
        let html = outcome["html"].as_str().expect("html");
        assert!(html.contains("Unit storage convention"));
        assert!(html.contains("Model units"));
        assert!(html.contains("force=N, length=m, stress=MPa"));
        let derived = outcome["derived_print_html"]
            .as_str()
            .expect("derived view");
        assert!(derived.contains("DERIVED VIEW"));
        assert!(derived.contains(outcome["sha256_hex"].as_str().expect("hash")));

        let rejected = render_calculation_report_value(json!({"report_title": "broken"}));
        assert!(rejected
            .expect_err("invalid input")
            .starts_with("RENDER-INPUT-INVALID"));
    }

    /// DEL-08-01 REQ-022: the render command keeps the document of the render it records. When
    /// the pool refuses that reservation the command refuses by name, records no render and
    /// builds no reply carrying the document.
    #[test]
    fn render_calculation_report_refuses_a_document_it_cannot_keep() {
        use crate::memory_pool::{test_host::ScriptedHost, MemoryPool, PressureLevel};
        let custody = &rendered_report_routes::CUSTODY;
        let mark = custody.activate_if(custody.observe().incarnation).expect("no other activation in this test");
        let ticket = custody.begin_render(rendered_report_routes::RenderRequest { source: mark, ordinal: 1 }).expect("the registered source admits a render");
        let pool = MemoryPool::new(ScriptedHost::with(None, Some(64 << 30), PressureLevel::Normal));
        let refused = rendered_report_routes::with_render_ticket(ticket, std::sync::Arc::clone(&pool), || render_calculation_report_value(invented_render_input()))
            .expect_err("the document cannot be kept");
        assert!(refused.starts_with(&format!("{}: ", rendered_report_routes::RENDER_CUSTODY_UNAVAILABLE)), "{refused}");
        assert!(refused.contains("\"kind\":\"capacity_unknown\""), "{refused}");
        assert!(!refused.contains("<!DOCTYPE") && !refused.contains("DERIVED VIEW") && !refused.contains("Invented Calculation Report"), "the refusal carries nothing of the document");
        assert!(!custody.has_record(), "no render is recorded, blocked or otherwise");
        assert_eq!(pool.reserved_total(), 0);
    }

    fn rehearsal_step_text<'a>(step: &'a Value, key: &str) -> &'a str {
        step.get(key)
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("rehearsal step missing string field `{key}`"))
    }

    fn rehearsal_intent(step: &Value) -> Value {
        let payload = step
            .get("payload")
            .unwrap_or_else(|| panic!("rehearsal step {} missing payload", step["operation_id"]));
        json!({
            "operation_id": rehearsal_step_text(step, "operation_id"),
            "operation_kind": rehearsal_step_text(step, "operation_kind"),
            "operation_status": "proposed",
            "author_type": "user",
            "source": {
                "source_ref": "fixtures/product_preview/r2_from_blank_rehearsal.json",
                "source_channel": "local_desktop_preview",
                "source_role": "a12_rehearsal_script"
            },
            "target": step["target"].clone(),
            "change": {
                "change_id": format!(
                    "change:{}",
                    rehearsal_step_text(step, "operation_id").trim_start_matches("op:")
                ),
                "change_kind": rehearsal_step_text(step, "change_kind"),
                "field_label": rehearsal_step_text(step, "field_label"),
                "field_path": rehearsal_step_text(step, "field_path"),
                "before": rehearsal_step_text(step, "before"),
                "after": serde_json::to_string(payload).expect("rehearsal payload serializes"),
                "unit": rehearsal_step_text(step, "unit"),
                "dimension": rehearsal_step_text(step, "dimension"),
                "source_note": rehearsal_step_text(step, "source_note")
            },
            "validation": {
                "schema_validation": "not_run",
                "constraint_validation": "not_run",
                "unit_validation": "not_run",
                "diff_preview_status": "not_generated",
                "application_status": "not_applied"
            },
            "audit_boundary": {
                "mutation_route": "structured_operations_only",
                "direct_model_mutation_allowed": false,
                "requires_user_acceptance": true,
                "mutates_accepted_model_state": false
            },
            "professional_boundary": {
                "human_review_required": true,
                "software_makes_compliance_claim": false,
                "software_makes_certification_claim": false,
                "software_makes_sealing_claim": false,
                "software_makes_approval_claim": false,
                "software_makes_authentication_claim": false
            },
            "rationale": "A12 from-blank rehearsal step; proves the structured-operation seam composes without raw model-file editing."
        })
    }

    fn apply_rehearsal_steps(rehearsal: &Value) -> (Value, Vec<Value>) {
        let mut model = rehearsal["blank_model"].clone();
        let mut receipts = Vec::new();
        let steps = rehearsal["steps"]
            .as_array()
            .expect("rehearsal steps array");
        for step in steps {
            let intent = rehearsal_intent(step);
            let outcome = apply_model_operation_value(model, intent, None)
                .unwrap_or_else(|error| panic!("rehearsal operation command failed: {error}"));
            assert_eq!(
                outcome["validation"]["application_status"],
                json!("applied_to_session_model"),
                "rehearsal step {} should apply; diagnostics={:?}",
                step["operation_id"],
                outcome["diagnostics"]
            );
            assert_eq!(
                outcome["acceptance"]["acceptance_is_professional_approval"],
                json!(false)
            );
            model = outcome["applied_model"].clone();
            receipts.push(outcome);
        }
        (model, receipts)
    }

    fn count_array(value: &Value, key: &str) -> usize {
        value
            .get(key)
            .and_then(Value::as_array)
            .unwrap_or_else(|| panic!("missing array `{key}`"))
            .len()
    }

    fn read_report_fixture() -> Value {
        let fixture_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../fixtures/reports/invented/calculation_report_fixture.json");
        serde_json::from_str(&std::fs::read_to_string(fixture_path).expect("fixture read"))
            .expect("fixture parses")
    }

    fn provenance(source_location: &str) -> Value {
        json!({
            "source_name": "SWBPIPE A12 from-blank rehearsal",
            "source_location": source_location,
            "source_license": "project_fixture",
            "contributor": "SWBPIPE",
            "contributor_certification": "Invented non-engineering data only.",
            "redistribution_status": "invented_non_engineering_example",
            "review_status": "accepted",
            "privacy_classification": "invented_public_example"
        })
    }

    fn report_row_from_result(result: &Value) -> Value {
        let row_id = result["id"].as_str().unwrap_or("result:unknown");
        let kind = result["kind"].as_str().unwrap_or("result");
        let unit = result["unit"].as_str().unwrap_or("unit");
        // The report's display rule, as the desktop's rows (DEL-08-01 Design
        // `report-package-current-results.md` §2.3 item 6).
        let quantity = match &result["value"] {
            Value::Number(number) => open_pipe_stress_report_package::quantity_display::display_quantity(number, unit),
            _ => format!("TBD {unit}"),
        };
        let case_ref = result
            .get("basis_ref")
            .and_then(Value::as_object)
            .map(|basis| {
                format!(
                    "{}:{}",
                    basis
                        .get("ref_type")
                        .and_then(Value::as_str)
                        .unwrap_or("basis"),
                    basis.get("ref_id").and_then(Value::as_str).unwrap_or("TBD")
                )
            })
            .unwrap_or_else(|| "TBD".to_string());
        json!({
            "row_id": format!("row:{row_id}"),
            "label": kind,
            "case_ref": case_ref,
            "quantity_display": quantity,
            "source_ref": format!("result:{row_id}")
        })
    }

    fn rehearsal_report_input(model: &Value, solved: &Value) -> Value {
        let mut fixture = read_report_fixture();
        let model_id = model["project"]["id"].as_str().expect("rehearsal model id");
        let project_name = model["project"]["name"]
            .as_str()
            .expect("rehearsal project name");
        let run_id = solved["run_id"].as_str().expect("rehearsal run id");
        let source_location = "fixtures/product_preview/r2_from_blank_rehearsal.json";
        let provenance = provenance(source_location);

        fixture["calculation_report"]["report_id"] = json!(format!("report:{run_id}"));
        fixture["calculation_report"]["model_input_summary"]["project_ref"] =
            json!({"ref_type": "project", "ref_id": model_id});
        fixture["calculation_report"]["model_input_summary"]["model_ref"] =
            json!({"ref_type": "model", "ref_id": model_id});
        // The model hash names the summary's model (checksum subjects,
        // DEL-08-01 Design §2.4).
        fixture["calculation_report"]["model_input_summary"]["model_hash"]["payload_ref"] =
            json!({"ref_type": "model", "ref_id": model_id});
        fixture["calculation_report"]["model_input_summary"]["persistence_ref"] = json!({"ref_type": "project_persistence", "ref_id": "session_state_only_not_yet_saved"});
        fixture["calculation_report"]["model_input_summary"]["unit_system_ref"] =
            json!({"ref_type": "unit_system", "ref_id": "a12-rehearsal-si-local"});
        let model_units = model["project"]["units"]
            .as_object()
            .map(|units| {
                let mut sorted_keys = units.keys().collect::<Vec<_>>();
                sorted_keys.sort();
                let mut sorted = serde_json::Map::new();
                for key in sorted_keys {
                    sorted.insert(key.clone(), units[key].clone());
                }
                Value::Object(sorted)
            })
            .unwrap_or_else(|| json!({}));
        let mut result_units = solved["results"]
            .as_array()
            .expect("rehearsal result rows")
            .iter()
            .filter_map(|row| row.get("unit").and_then(Value::as_str))
            .map(str::to_string)
            .collect::<Vec<_>>();
        result_units.sort();
        result_units.dedup();
        fixture["calculation_report"]["model_input_summary"]["unit_display_summary"] = json!({
            "storage_convention": "entered_units_preserved",
            "model_units": model_units,
            "result_units": result_units,
            "quantity_display_policy": open_pipe_stress_report_package::quantity_display::QUANTITY_DISPLAY_POLICY,
            "conversion_performed": open_pipe_stress_report_package::quantity_display::source_displays_scaled_value(solved)
        });
        fixture["calculation_report"]["model_input_summary"]["provenance"] = provenance.clone();
        fixture["calculation_report"]["load_case_summary"] = Value::Array(
            model["load_cases"]
                .as_array()
                .expect("rehearsal load cases")
                .iter()
                .map(|load_case| {
                    json!({
                        "load_ref": {
                            "ref_type": "load_case",
                            "ref_id": load_case["id"].as_str().unwrap_or("load:TBD")
                        },
                        "label": load_case["label"].as_str().unwrap_or("TBD"),
                        "basis": load_case["kind"].as_str().unwrap_or("TBD"),
                        "source": { "ref_type": "model", "ref_id": model_id },
                        "provenance": provenance.clone()
                    })
                })
                .collect(),
        );
        fixture["calculation_report"]["analysis_status"] = json!([
            "HUMAN_REVIEW_REQUIRED",
            solved["status"]["mechanics"]
                .as_str()
                .unwrap_or("MODEL_INCOMPLETE"),
            solved["status"]["rule_check"]
                .as_str()
                .unwrap_or("RULE_INPUTS_INCOMPLETE")
        ]);
        fixture["calculation_report"]["provenance"] = provenance.clone();

        let first_result = solved["results"]
            .as_array()
            .and_then(|rows| rows.first())
            .expect("rehearsal solve emits at least one result row");
        let report_sections = json!({
            "report_section_id": format!("sections:{run_id}"),
            "model_ref": {"ref_type": "model", "ref_id": model_id},
            "run_ref": {"ref_type": "analysis_run", "ref_id": run_id},
            "diagnostics": [],
            "analysis_status_disclosures": [
                {
                    "status": solved["status"]["mechanics"].as_str().unwrap_or("MECHANICS_SOLVED"),
                    "source": {"ref_type": "analysis_run", "ref_id": run_id},
                    "affected_object": {"ref_type": "model", "ref_id": model_id},
                    "explanation": "A12 invented from-blank rehearsal solved through the backend preview mechanics command.",
                    "human_review_required": true,
                    "human_acceptance_ref": null
                },
                {
                    "status": "HUMAN_REVIEW_REQUIRED",
                    "source": {"ref_type": "report_renderer", "ref_id": format!("report:{run_id}")},
                    "affected_object": {"ref_type": "report", "ref_id": format!("report:{run_id}")},
                    "explanation": "Human professional review is required before any reliance.",
                    "human_review_required": true,
                    "human_acceptance_ref": null
                }
            ],
            "provenance_notes": [provenance.clone()],
            "user_supplied_values": [],
            "assumptions": [],
            "limitations": [
                {
                    "limitation_id": format!("limitation:{run_id}:technical-preview"),
                    "source": {"ref_type": "report_renderer", "ref_id": format!("report:{run_id}")},
                    "affected_scope": {"ref_type": "model", "ref_id": model_id},
                    "statement": "Output over invented user-local data; not validated engineering output.",
                    "effect": {
                        "mechanics_solve_qualified": true,
                        "user_rule_check_qualified": false,
                        "report_completeness": "qualified",
                        "human_review_required": true
                    },
                    "provenance": provenance.clone()
                }
            ],
            "unresolved_tbds": [],
            "professional_boundary": {
                "human_review_required": true,
                "software_makes_compliance_claim": false,
                "software_makes_certification_claim": false,
                "software_makes_sealing_claim": false,
                "software_makes_approval_claim": false,
                "software_makes_authentication_claim": false
            }
        });

        json!({
            "report_title": format!("{project_name} - Calculation Report"),
            "calculation_report": fixture["calculation_report"].clone(),
            "report_sections": report_sections,
            "result_rows": [report_row_from_result(first_result)]
        })
    }

    #[test]
    fn r2_from_blank_rehearsal_authors_solves_and_renders_report() {
        let rehearsal =
            read_fixture("r2_from_blank_rehearsal.json").expect("A12 rehearsal fixture loads");
        assert_eq!(
            rehearsal["boundary"]["protected_content_included"],
            json!(false)
        );
        assert_eq!(
            rehearsal["boundary"]["private_payload_included"],
            json!(false)
        );

        let (model, receipts) = apply_rehearsal_steps(&rehearsal);
        assert_eq!(
            receipts.len(),
            rehearsal["steps"].as_array().expect("steps").len()
        );
        let expected = &rehearsal["expected"];
        assert_eq!(
            count_array(&model, "nodes"),
            expected["nodes"].as_u64().unwrap() as usize
        );
        assert_eq!(
            count_array(&model, "pipe_segments"),
            expected["pipe_segments"].as_u64().unwrap() as usize
        );
        assert_eq!(
            count_array(&model, "supports"),
            expected["supports"].as_u64().unwrap() as usize
        );
        assert_eq!(
            count_array(&model, "materials"),
            expected["materials"].as_u64().unwrap() as usize
        );
        assert_eq!(
            count_array(&model, "sections"),
            expected["sections"].as_u64().unwrap() as usize
        );
        assert_eq!(
            count_array(&model, "load_cases"),
            expected["load_cases"].as_u64().unwrap() as usize
        );
        assert_eq!(
            count_array(&model, "combinations"),
            expected["combinations"].as_u64().unwrap() as usize
        );

        let solved = run_preview_mechanics_value(Some(model.clone()))
            .expect("from-blank authored model solves through backend mechanics");
        assert_eq!(solved["model_ref"], model["project"]["id"]);
        assert_eq!(
            solved["status"]["mechanics"], expected["mechanics_status"],
            "unexpected rehearsal solve status; diagnostics={:?}",
            solved["diagnostics"]
        );
        assert!(
            solved["results"].as_array().expect("result rows").len()
                >= expected["minimum_result_rows"].as_u64().unwrap() as usize
        );
        assert!(solved["results"]
            .as_array()
            .expect("result rows")
            .iter()
            .any(|row| row["basis_ref"]["ref_id"] == json!("combination:R2-C-100")));

        let report_input = rehearsal_report_input(&model, &solved);
        let rendered =
            render_calculation_report_value(report_input).expect("A7 renderer accepts rehearsal report");
        assert_eq!(
            rendered["export_blocked"],
            expected["report_export_blocked"]
        );
        assert_eq!(rendered["sha256_hex"].as_str().expect("hash").len(), 64);
        let html = rendered["html"].as_str().expect("rendered html");
        assert!(html.contains("R2 From Blank Rehearsal"));
        assert!(html.contains("Unit storage convention"));
        assert!(html.contains("entered_units_preserved"));
        assert!(html.contains("Model units"));
        assert!(html.contains("Result units"));
        assert!(html.contains("human_review_required"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("code compliant"));
    }

    #[test]
    fn r2_from_blank_saved_project_opens_solves_and_renders_report() {
        let rehearsal =
            read_fixture("r2_from_blank_rehearsal.json").expect("A12 rehearsal fixture loads");
        let (model, receipts) = apply_rehearsal_steps(&rehearsal);
        assert_eq!(
            receipts.len(),
            rehearsal["steps"].as_array().expect("steps").len()
        );

        let mut connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        let migration =
            apply_store_migrations(&connection).expect("project store migrations apply");
        assert!(fts5_available(&connection));

        let project_id = model["project"]["id"]
            .as_str()
            .expect("rehearsal project id");
        let project_name = model["project"]["name"]
            .as_str()
            .expect("rehearsal project name");
        upsert_project(
            &mut connection,
            project_id,
            project_name,
            &model,
            &json!([]),
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null,
        )
        .expect("A12 authored model saves to local project store");

        let loaded = load_project(&connection, Some(project_id))
            .expect("saved A12 project loads")
            .expect("saved A12 project exists");
        assert_eq!(loaded.project_id, project_id);
        assert_eq!(loaded.project_name, project_name);
        assert_eq!(loaded.model, model);
        assert_eq!(loaded.mechanics_result, Value::Null);
        assert_eq!(loaded.analysis_run, Value::Null);

        let solved = run_preview_mechanics_value(Some(loaded.model.clone()))
            .expect("saved authored model solves through backend mechanics");
        assert_eq!(solved["model_ref"], json!(project_id));
        assert_eq!(
            solved["status"]["mechanics"],
            rehearsal["expected"]["mechanics_status"]
        );
        assert!(
            solved["results"].as_array().expect("result rows").len()
                >= rehearsal["expected"]["minimum_result_rows"]
                    .as_u64()
                    .unwrap() as usize
        );

        let rendered = render_calculation_report_value(rehearsal_report_input(&loaded.model, &solved))
            .expect("saved-project report renders");
        assert_eq!(
            rendered["export_blocked"],
            rehearsal["expected"]["report_export_blocked"]
        );
        assert_eq!(rendered["sha256_hex"].as_str().expect("hash").len(), 64);
        let html = rendered["html"].as_str().expect("rendered html");
        assert!(html.contains("Unit storage convention"));
        assert!(html.contains("entered_units_preserved"));
        assert!(html.contains("Result units"));

        let summary = project_summary(
            loaded.project_id.clone(),
            loaded.project_name.clone(),
            &loaded.model,
            PathBuf::from(":memory:"),
            &migration,
            &json!([]),
            &Value::Null,
            &Value::Null,
            &solved,
            &json!({
                "analysis_run": {
                    "run_id": solved["run_id"].clone()
                }
            }),
            &Value::Null,
            &Value::Null,
            "Saved A12 authored project opened, solved, and rendered.".to_string(),
        );
        assert_eq!(summary.persisted_mechanics_result_count, 1);
        assert_eq!(
            summary.unit_round_trip_status,
            "unit_metadata_preserved_in_local_project_envelope"
        );
        assert!(summary.unit_round_trip_checked_ref_count > 0);
        assert_eq!(
            summary.persisted_analysis_run_ref,
            solved["run_id"].as_str().expect("run id")
        );
    }

    #[test]
    fn explicit_exact_model_round_trips_native_store_and_unit_metadata_unchanged() {
        let mut connection = Connection::open_in_memory().unwrap();
        apply_store_migrations(&connection).unwrap();
        let model: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/model_operations/exact_pressure_authoring_model.json"
        )).unwrap();
        let project_id = model["project"]["id"].as_str().unwrap();
        let version = check_model_document_for_persist(&model).unwrap();
        assert_eq!(version.status, "current");
        // B7b: the exact form is a contract-present 0.9.0 document (3.0.0/exact_pressure_v3).
        assert_eq!(version.target_schema_version, "0.9.0");
        let prepared = model.clone();
        upsert_project(
            &mut connection, project_id, "Explicit exact-profile fixture", &prepared,
            &json!([]), &Value::Null, &Value::Null, &Value::Null, &Value::Null,
            &Value::Null, &Value::Null,
        ).unwrap();
        let loaded = load_project(&connection, Some(project_id)).unwrap().unwrap();
        assert_eq!(loaded.model, model);
        let reopened = evaluate_model_document(&loaded.model);
        assert_eq!(reopened.status, "current");
        assert_eq!(reopened.target_schema_version, "0.9.0");
        let (status, _, signature) = unit_round_trip_summary(&loaded.model);
        assert_eq!(status, "unit_metadata_preserved_in_local_project_envelope");
        assert!(signature.contains("poisson_ratio=1"));
        assert!(signature.contains("pressure_regions.region:fixture-pressure.pressure=kPa"));
        assert!(!signature.contains("shear_modulus"));
        for mode in [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny] {
            let request: LinearStaticPreviewRequest = serde_json::from_value(json!({
                "model": loaded.model.clone(), "materials": [],
            })).unwrap();
            let result = run_linear_static_preview_with_mode(request, mode);
            assert_eq!(result.status.mechanics, "MECHANICS_SOLVED", "{:?}", result.diagnostics);
            assert_eq!(result.producer.semantic_contract_id,
                "openpipestress.result_semantics/0.3.0/pressure-3");
            assert_eq!(result.contract_evidence.as_ref().unwrap()["exact_cases"].as_array().unwrap().len(), 2);
        }
    }

    fn stored_json_column(connection: &Connection, column: &str, project_id: &str) -> String {
        connection
            .query_row(
                &format!("SELECT {column} FROM local_projects WHERE project_id = ?1"),
                params![project_id],
                |row| row.get::<_, String>(0),
            )
            .unwrap()
    }

    /// T1 WP2, on the current format (B7b): a 0.9.0 exact-contract model with the
    /// load/reference-state group is saved and reopened exactly as any current
    /// document is, and its saved pressure-2 result keeps its raw hash and its
    /// resolved evidence bytes. The model and result are committed producer
    /// fixtures (invented data). The open step mirrors `open_local_project`.
    #[test]
    fn load_reference_model_and_saved_result_round_trip_native_store_byte_exactly() {
        let request: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/product_preview/pressure/load_reference/connected.request.json"
        )).unwrap();
        let model = request["model"].clone();
        assert_eq!(model["schema_version"], "0.9.0");
        let result: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/product_preview/pressure/load_reference/connected-sparse_interactive.raw.json"
        )).unwrap();
        assert_eq!(result["producer"]["semantic_contract_id"],
            "openpipestress.result_semantics/0.3.0/pressure-3");
        let project = model["project"]["id"].as_str().unwrap().to_string();
        let model_bytes = serde_json::to_string(&model).unwrap();
        let result_bytes = serde_json::to_string(&result).unwrap();
        let raw_result_hash = model_payload_hash(&result);
        let evidence_bytes =
            serde_json::to_string(&result["contract_evidence"]["load_reference_states"]).unwrap();
        let mh = computed_model_hash(&model, &project);
        let eh = computed_project_envelope_hash(
            &project, &model, &json!([]), &Value::Null, &Value::Null, &result, &Value::Null, &mh,
        );
        let root = std::env::temp_dir().join(format!(
            "ops-load-reference-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let db = root.join("isolated.sqlite");
        let mut bridge = result.clone();
        let mut current = model.clone();
        for _ in 0..2 {
            let mut connection = Connection::open(&db).unwrap();
            apply_store_migrations(&connection).unwrap();
            let status = check_model_document_for_persist(&current).unwrap();
            assert_eq!(status.status, "current");
            assert_eq!(status.source_schema_version, "0.9.0");
            assert_eq!(status.target_schema_version, "0.9.0");
            let (persisted, saved_mh, saved_eh) = (current.clone(), mh.clone(), eh.clone());
            assert_eq!(persisted, model);
            upsert_project(
                &mut connection, &project, "Invented load-reference witness", &persisted, &json!([]),
                &Value::Null, &Value::Null, &bridge, &Value::Null, &saved_mh, &saved_eh,
            ).unwrap();
            connection.close().unwrap();

            let reopened = Connection::open(&db).unwrap();
            assert_eq!(stored_json_column(&reopened, "model_json", &project), model_bytes);
            assert_eq!(stored_json_column(&reopened, "mechanics_result_json", &project), result_bytes);
            let loaded = load_project(&reopened, Some(&project)).unwrap().unwrap();
            let status = evaluate_model_document(&loaded.model);
            assert_eq!(status.status, "current");
            assert_eq!(status.target_schema_version, "0.9.0");
            let opened = loaded.model;
            assert_eq!(opened, model);
            assert_eq!(serde_json::to_string(&opened).unwrap(), model_bytes);
            assert_eq!(model_payload_hash(&opened), hash_value_string(&mh));
            assert_eq!(loaded.model_hash, mh);
            assert_eq!(loaded.project_envelope_hash, eh);
            assert_eq!(model_payload_hash(&loaded.mechanics_result), raw_result_hash);
            assert_eq!(
                serde_json::to_string(&loaded.mechanics_result["contract_evidence"]["load_reference_states"]).unwrap(),
                evidence_bytes
            );
            bridge = loaded.mechanics_result;
            current = opened;
            reopened.close().unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();

        // The reopened document is the product's own current input: it solves on
        // the exact route (pressure-2 with the group) and reproduces the saved evidence.
        let solved = run_linear_static_preview_with_mode(
            serde_json::from_value(json!({"model": current, "materials": []})).unwrap(),
            PreviewSolverMode::SparseInteractive,
        );
        assert_eq!(solved.producer.semantic_contract_id,
            "openpipestress.result_semantics/0.3.0/pressure-3");
        assert_eq!(
            solved.contract_evidence.as_ref().unwrap()["load_reference_states"],
            result["contract_evidence"]["load_reference_states"]
        );
    }

    /// T1 WP2 (D3), on the current format (B7b): exact-contract and pressure-free
    /// 0.9.0 documents persist unchanged with no load/reference-state key added; a
    /// pressure-free 0.9.0 document that carries the load/reference-state group
    /// (which requires the exact contract) is kept as authored (not stripped, not
    /// re-stamped) and the product blocks on solve.
    #[test]
    fn earlier_documents_persist_unchanged_and_carried_load_reference_keys_block_on_solve() {
        fn round_trip(model: &Value) -> (Value, ModelDocumentVersionStatus) {
            let mut connection = Connection::open_in_memory().unwrap();
            apply_store_migrations(&connection).unwrap();
            let project = model["project"]["id"].as_str().unwrap().to_string();
            let status = check_model_document_for_persist(model).unwrap();
            let persisted = model.clone();
            upsert_project(
                &mut connection, &project, "Invented earlier-version witness", &persisted, &json!([]),
                &Value::Null, &Value::Null, &Value::Null, &Value::Null, &Value::Null, &Value::Null,
            ).unwrap();
            assert_eq!(
                stored_json_column(&connection, "model_json", &project),
                serde_json::to_string(model).unwrap()
            );
            let loaded = load_project(&connection, Some(&project)).unwrap().unwrap();
            let reopened = evaluate_model_document(&loaded.model);
            assert_eq!(reopened.status, "current");
            (loaded.model, status)
        }
        fn carries_load_reference_keys(model: &Value) -> bool {
            model.get("reference_configurations").is_some()
                || model["materials"].as_array().is_some_and(|materials| {
                    materials.iter().any(|material| material.get("expansion_laws").is_some())
                })
                || model["load_cases"].as_array().is_some_and(|cases| {
                    cases.iter().any(|case| case.get("analysis_state").is_some())
                })
        }

        /// The document without its exact contract and the contract's own members
        /// (case pressure regions, section corrosion allowances and the pressure
        /// elongation setting, with an emptied `model_settings`): pressure-free.
        fn pressure_free(model: &Value) -> Value {
            let mut free = model.clone();
            free.as_object_mut().unwrap().remove("pressure_contract");
            let object = free.as_object_mut().unwrap();
            let emptied = object.get_mut("model_settings").and_then(Value::as_object_mut).is_some_and(|settings| {
                settings.remove("pressure_elongation");
                settings.is_empty()
            });
            if emptied {
                object.remove("model_settings");
            }
            for case in free["load_cases"].as_array_mut().unwrap() {
                case.as_object_mut().unwrap().remove("pressure_regions");
            }
            for pipe in free["pipe_segments"].as_array_mut().unwrap() {
                if let Some(section) = pipe.get_mut("section").and_then(Value::as_object_mut) {
                    section.remove("corrosion_allowance");
                }
            }
            free
        }

        let exact: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/model_operations/exact_pressure_authoring_model.json"
        )).unwrap();
        assert_eq!(exact["schema_version"], open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION);
        let free = pressure_free(&exact);
        for model in [&exact, &free] {
            assert!(!carries_load_reference_keys(model));
            let (loaded, status) = round_trip(model);
            assert_eq!(&loaded, model);
            assert_eq!(status.target_schema_version, model["schema_version"].as_str().unwrap());
            assert!(!carries_load_reference_keys(&loaded));
        }

        let request: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/product_preview/pressure/load_reference/connected.request.json"
        )).unwrap();
        let carried = pressure_free(&request["model"]);
        assert_eq!(carried["schema_version"], "0.9.0");
        assert!(carries_load_reference_keys(&carried));
        let (loaded, status) = round_trip(&carried);
        assert_eq!(loaded, carried);
        assert_eq!(status.target_schema_version, "0.9.0");
        for mode in [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny] {
            let solved = run_linear_static_preview_with_mode(
                serde_json::from_value(json!({"model": loaded.clone(), "materials": []})).unwrap(),
                mode,
            );
            assert!(
                solved.diagnostics.iter().any(|diagnostic| diagnostic.severity == "blocking"
                    && diagnostic.code == "LOAD_STATE_CONTRACT_VERSION_MISMATCH"),
                "{:?}", solved.diagnostics
            );
            assert_ne!(solved.status.mechanics, "MECHANICS_SOLVED");
        }
    }

    #[test]
    fn local_project_store_round_trips_model_snapshot_without_a_search_index() {
        let mut connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        let migration =
            apply_store_migrations(&connection).expect("project store migrations apply");
        assert!(fts5_available(&connection));

        let model = json!({
        "schema_version": "0.9.0",
        "document_kind": "openpipestress.product_preview.model",
            "project": {
                "id": "project:test-local",
                "name": "Test Local Project",
                "units": {
                    "length": "m",
                    "force": "N"
                }
            },
            "materials": [
                {
                    "id": "material:test",
                    "elastic_modulus": {
                        "value": 200000000000.0,
                        "unit": "Pa"
                    },
                    "shear_modulus": {
                        "value": 77000000000.0,
                        "unit": "Pa"
                    }
                }
            ],
            "pipe_segments": [
                {
                    "id": "pipe:test",
                    "section": {
                        "outside_diameter": {
                            "value": 0.1,
                            "unit": "m"
                        }
                    }
                }
            ],
            "load_cases": [
                {
                    "id": "load:test",
                    "primitive_loads": [
                        {
                            "id": "load:test:F",
                            "magnitude": {
                                "value": 1.0,
                                "unit": "N"
                            }
                        }
                    ]
                }
            ]
        });
        let editor_intents = json!([
            {
                "queue_id": "editor-intent-1",
                "operation_id": "op:editor-intent-material:invented-carbon-steel-elastic_modulus.value",
                "validation": {
                    "application_status": "not_applied"
                },
                "audit_boundary": {
                    "mutates_accepted_model_state": false
                },
                "professional_boundary": {
                    "software_makes_compliance_claim": false
                }
            }
        ]);
        let proposal = json!({
            "proposal_id": "proposal:physics-diagnostic-review",
            "operation": {
                "operation_id": "op:review-computed-diagnostic",
                "operation_status": "draft_user_review_required"
            },
            "validation": {
                "application_status": "not_applied"
            },
            "audit_boundary": {
                "mutates_accepted_model_state": false
            },
            "professional_boundary": {
                "software_makes_compliance_claim": false
            }
        });
        let selected_review_target = json!({
            "target_type": "result",
            "id": "result:stress:pipe-P-120:end-j:torsional-shear"
        });
        let mechanics_result = json!({
            "run_id": "run:preview-linear-static-001",
            "model_ref": "project:test-local",
            "results": [
                {
                    "id": "result:force:pipe-P-120:axial",
                    "kind": "element_local_axial_force"
                }
            ],
            "diagnostics": []
        });
        let analysis_run = json!({
            "deliverable_id": "DEL-14-02",
            "analysis_run": {
                "run_id": "run:preview-linear-static-001",
                "run_kind": "mechanics_solve",
                "analysis_status": ["HUMAN_REVIEW_REQUIRED", "MECHANICS_SOLVED"]
            }
        });
        let model_hash = json!({
            "algorithm": "sha256",
            "canonicalization": "rfc8785_jcs",
            "payload_scope": "model_payload",
            "payload_ref": "project:test-local",
            "value": "sha256:0123abcd0123abcd0123abcd0123abcd0123abcd0123abcd0123abcd0123abcd",
            "hash_status": "computed_local_preview"
        });
        let project_envelope_hash = json!({
            "algorithm": "sha256",
            "canonicalization": "rfc8785_jcs",
            "payload_scope": "project_envelope_payload",
            "payload_excludes": "storage_summary_and_envelope_hash_carrier_fields",
            "payload_ref": "project:test-local",
            "value": "sha256:4567ef014567ef014567ef014567ef014567ef014567ef014567ef014567ef01",
            "hash_status": "computed_local_preview"
        });
        upsert_project(
            &mut connection,
            "project:test-local",
            "Test Local Project",
            &model,
            &editor_intents,
            &proposal,
            &selected_review_target,
            &mechanics_result,
            &analysis_run,
            &model_hash,
            &project_envelope_hash,
        )
        .expect("project snapshot saves");

        let loaded = load_project(&connection, Some("project:test-local"))
            .expect("project snapshot loads")
            .expect("saved project exists");
        assert_eq!(loaded.project_id, "project:test-local");
        assert_eq!(loaded.project_name, "Test Local Project");
        assert_eq!(loaded.model, model);
        assert_eq!(loaded.editor_intents, editor_intents);
        assert_eq!(loaded.proposal, proposal);
        assert_eq!(loaded.selected_review_target, selected_review_target);
        assert_eq!(loaded.mechanics_result, mechanics_result);
        assert_eq!(loaded.analysis_run, analysis_run);
        assert_eq!(loaded.model_hash, model_hash);
        assert_eq!(loaded.project_envelope_hash, project_envelope_hash);
        assert_eq!(
            loaded.editor_intents[0]["validation"]["application_status"],
            json!("not_applied")
        );
        assert_eq!(
            loaded.editor_intents[0]["audit_boundary"]["mutates_accepted_model_state"],
            json!(false)
        );
        assert_eq!(
            loaded.editor_intents[0]["professional_boundary"]["software_makes_compliance_claim"],
            json!(false)
        );
        assert_eq!(
            loaded.proposal["operation"]["operation_id"],
            json!("op:review-computed-diagnostic")
        );
        assert_eq!(
            loaded.proposal["validation"]["application_status"],
            json!("not_applied")
        );
        assert_eq!(
            loaded.proposal["audit_boundary"]["mutates_accepted_model_state"],
            json!(false)
        );
        assert_eq!(
            loaded.selected_review_target["id"],
            json!("result:stress:pipe-P-120:end-j:torsional-shear")
        );
        assert_eq!(
            loaded.analysis_run["analysis_run"]["run_id"],
            json!("run:preview-linear-static-001")
        );
        let summary = project_summary(
            "project:test-local".to_string(),
            "Test Local Project".to_string(),
            &model,
            PathBuf::from(":memory:"),
            &migration,
            &editor_intents,
            &proposal,
            &selected_review_target,
            &mechanics_result,
            &analysis_run,
            &model_hash,
            &project_envelope_hash,
            "Saved test project snapshot.".to_string(),
        );
        assert_eq!(summary.editor_intent_count, 1);
        assert_eq!(summary.proposal_count, 1);
        assert_eq!(summary.selected_review_target_count, 1);
        assert_eq!(
            summary.selected_review_target_ref,
            "result: result:stress:pipe-P-120:end-j:torsional-shear"
        );
        assert_eq!(summary.persisted_mechanics_result_count, 1);
        assert_eq!(summary.persisted_analysis_run_count, 1);
        assert_eq!(
            summary.persisted_analysis_run_ref,
            "run:preview-linear-static-001"
        );
        assert_eq!(summary.persisted_model_hash_count, 1);
        assert_eq!(
            summary.persisted_model_hash_ref,
            "sha256:0123abcd0123abcd0123abcd0123abcd0123abcd0123abcd0123abcd0123abcd"
        );
        assert_eq!(summary.persisted_project_envelope_hash_count, 1);
        assert_eq!(
            summary.persisted_project_envelope_hash_ref,
            "sha256:4567ef014567ef014567ef014567ef014567ef014567ef014567ef014567ef01"
        );
        assert_eq!(
            summary.unit_round_trip_status,
            "unit_metadata_preserved_in_local_project_envelope"
        );
        assert_eq!(summary.unit_round_trip_checked_ref_count, 6);
        assert!(summary
            .unit_round_trip_signature
            .contains("project.units.length=m"));
        assert!(summary
            .unit_round_trip_signature
            .contains("load_cases.load:test.primitive_loads.load:test:F.magnitude=N"));
        let empty_summary = project_summary(
            "project:test-local".to_string(),
            "Test Local Project".to_string(),
            &model,
            PathBuf::from(":memory:"),
            &migration,
            &json!([]),
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null,
            "Saved empty test project snapshot.".to_string(),
        );
        assert_eq!(empty_summary.persisted_mechanics_result_count, 0);
        assert_eq!(empty_summary.persisted_analysis_run_count, 0);
        assert_eq!(empty_summary.persisted_analysis_run_ref, "not_persisted");
        assert_eq!(empty_summary.persisted_model_hash_count, 0);
        assert_eq!(empty_summary.persisted_model_hash_ref, "not_persisted");
        assert_eq!(empty_summary.persisted_project_envelope_hash_count, 0);
        assert_eq!(
            empty_summary.persisted_project_envelope_hash_ref,
            "not_persisted"
        );
        assert_eq!(
            empty_summary.unit_round_trip_signature,
            summary.unit_round_trip_signature
        );

        // Store schema v14 retired the FTS sidecar: the save wrote no search
        // row and created no table, and the summary claims no index.
        assert!(!summary.fts_indexed);
        assert!(fts_sidecar_objects(&connection).is_empty());
    }

    /// The store's `local_project_fts` table and its FTS5 shadow tables, by name.
    pub(crate) fn fts_sidecar_objects(connection: &Connection) -> Vec<String> {
        let mut statement = connection
            .prepare("SELECT name FROM sqlite_master WHERE name = 'local_project_fts' OR name LIKE 'local\\_project\\_fts\\_%' ESCAPE '\\' ORDER BY name")
            .unwrap();
        let names = statement.query_map([], |row| row.get(0)).unwrap().collect::<Result<Vec<String>, _>>().unwrap();
        names
    }

    /// The six objects FTS5 made for v1's `local_project_fts`.
    pub(crate) const FTS_SIDECAR_OBJECTS: [&str; 6] = [
        "local_project_fts",
        "local_project_fts_config",
        "local_project_fts_content",
        "local_project_fts_data",
        "local_project_fts_docsize",
        "local_project_fts_idx",
    ];

    /// A store this build opened, made as a v13 build left it: v1's FTS
    /// sidecar recreated and each project's search row written as that
    /// build's save wrote it (the model, editor intents, proposal, selected
    /// review target and analysis-run record texts, one per line), at
    /// `user_version` 13.
    pub(crate) fn as_v13_store_with_fts_rows(path: &Path) {
        let connection = Connection::open(path).unwrap();
        migrate_v1_base_tables(&connection).unwrap();
        connection
            .execute_batch(
                "INSERT INTO local_project_fts (project_id, project_name, model_text)
                   SELECT project_id, project_name, model_json || char(10) || editor_intents_json || char(10) || proposal_json
                     || char(10) || selected_review_target_json || char(10) || analysis_run_json FROM local_projects;
                 PRAGMA user_version = 13;",
            )
            .unwrap();
    }

    /// Every table but SQLite's own and the FTS sidecar's: its schema text and
    /// every row's every column, in rowid order (or key order, for a table
    /// without rowid).
    pub(crate) fn canonical_store_dump(path: &Path) -> Vec<(String, String, Vec<Vec<rusqlite::types::Value>>)> {
        let connection = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let mut tables = connection
            .prepare("SELECT name, sql FROM sqlite_master WHERE type IN ('table', 'index', 'trigger') AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' AND name NOT LIKE 'local\\_project\\_fts%' ESCAPE '\\' ORDER BY type, name")
            .unwrap();
        let objects = tables
            .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?.unwrap_or_default())))
            .unwrap()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        objects
            .into_iter()
            .map(|(name, sql)| {
                let rows = if sql.starts_with("CREATE TABLE") {
                    let columns = connection.prepare(&format!("SELECT * FROM \"{name}\"")).unwrap().column_count();
                    let order = (1..=columns).map(|index| index.to_string()).collect::<Vec<_>>().join(", ");
                    let mut statement = connection.prepare(&format!("SELECT * FROM \"{name}\" ORDER BY {order}")).unwrap();
                    let rows = statement
                        .query_map([], |row| (0..columns).map(|index| row.get::<_, rusqlite::types::Value>(index)).collect())
                        .unwrap()
                        .collect::<Result<Vec<Vec<_>>, _>>()
                        .unwrap();
                    rows
                } else {
                    Vec::new()
                };
                (name, sql, rows)
            })
            .collect()
    }

    /// A fresh store migrates to the current version (v14 retired the FTS
    /// sidecar) with no FTS sidecar, and a save on it writes no search row and
    /// creates no table.
    #[test]
    fn a_fresh_store_is_at_v14_with_no_fts_sidecar_and_a_save_creates_none() {
        let mut connection = Connection::open_in_memory().unwrap();
        let migration = apply_store_migrations(&connection).unwrap();
        assert_eq!(migration.store_schema_version, STORE_SCHEMA_TARGET_VERSION);
        assert!(migration.migrations_applied_on_open.iter().any(|step| step == "store-v14-retire-project-fts-sidecar"));
        assert!(fts_sidecar_objects(&connection).is_empty());
        let model = json!({ "project": { "id": "project:fresh-v14", "name": "Fresh" } });
        upsert_project(&mut connection, "project:fresh-v14", "Fresh", &model, &json!(["editor"]), &json!({ "review": 1 }), &Value::Null, &Value::Null, &json!({ "run": 1 }), &Value::Null, &Value::Null).unwrap();
        assert!(fts_sidecar_objects(&connection).is_empty(), "the save created no table");
        assert!(load_project(&connection, Some("project:fresh-v14")).unwrap().is_some());
    }

    /// A failing step that this build cannot run without (v13 here) still
    /// refuses the open, and its own writes roll back with it: the store stays
    /// at v12 with none of v13's objects.
    #[test]
    fn a_failing_required_step_refuses_the_open_and_rolls_back_its_writes() {
        fn failing_v13(connection: &Connection) -> Result<(), String> {
            analysis_runs::migrate_v13_analysis_runs(connection)?;
            Err("injected v13 failure".to_string())
        }
        let connection = Connection::open_in_memory().unwrap();
        let v12: Vec<StoreMigration> = store_migrations().into_iter().filter(|migration| migration.version <= 12).collect();
        apply_store_migrations_to(&connection, 12, &v12).unwrap();
        let schema = |connection: &Connection| -> Vec<String> {
            let mut statement = connection.prepare("SELECT name FROM sqlite_master ORDER BY name").unwrap();
            let names = statement.query_map([], |row| row.get(0)).unwrap().collect::<Result<Vec<String>, _>>().unwrap();
            names
        };
        let before = schema(&connection);
        let migrations: Vec<StoreMigration> = store_migrations()
            .into_iter()
            .map(|migration| if migration.version == 13 { StoreMigration { apply: failing_v13, ..migration } } else { migration })
            .collect();
        let error = apply_store_migrations_to(&connection, STORE_SCHEMA_TARGET_VERSION, &migrations).unwrap_err();
        assert_eq!(error, "injected v13 failure");
        assert!(connection.is_autocommit(), "no transaction is left open");
        assert_eq!(store_user_version(&connection).unwrap(), 12);
        assert_eq!(schema(&connection), before, "none of v13's objects remain");
    }

    #[test]
    fn store_migration_ledger_reports_fresh_open_and_idempotent_reopen_evidence() {
        let connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        let first_open = apply_store_migrations(&connection).expect("fresh store migrations apply");
        assert_eq!(first_open.migration_framework, STORE_MIGRATION_FRAMEWORK);
        assert_eq!(first_open.store_schema_version_before_open, 0);
        assert_eq!(first_open.store_schema_version, STORE_SCHEMA_TARGET_VERSION);
        assert_eq!(
            first_open.store_schema_target_version,
            STORE_SCHEMA_TARGET_VERSION
        );
        assert_eq!(first_open.pending_migration_count, 0);
        assert_eq!(
            first_open.migrations_applied_on_open,
            vec![
                "store-v1-base-project-and-fts-tables",
                "store-v2-editor-intents-column",
                "store-v3-proposal-column",
                "store-v4-selected-review-target-column",
                "store-v5-mechanics-result-column",
                "store-v6-analysis-run-column",
                "store-v7-model-hash-column",
                "store-v8-project-envelope-hash-column",
                "store-v9-model-document-migration-ledger-column",
                "store-v10-local-rule-packs-table",
                "store-v11-local-libraries-table",
                "store-v12-model-states-tables",
                "store-v13-analysis-runs-tables",
                "store-v14-retire-project-fts-sidecar",
                "store-v15-saved-package-entries-table",
            ]
        );
        assert_eq!(
            first_open.migration_status,
            "migrated_on_open_store_schema_v0_to_v15"
        );
        assert!(fts_sidecar_objects(&connection).is_empty(), "v1 creates the sidecar and v14 drops it");

        let second_open =
            apply_store_migrations(&connection).expect("current store reopen succeeds");
        assert_eq!(
            second_open.store_schema_version_before_open,
            STORE_SCHEMA_TARGET_VERSION
        );
        assert_eq!(
            second_open.store_schema_version,
            STORE_SCHEMA_TARGET_VERSION
        );
        assert!(second_open.migrations_applied_on_open.is_empty());
        assert_eq!(second_open.pending_migration_count, 0);
        assert_eq!(
            second_open.migration_status,
            "current_store_schema_v15_no_pending_migrations"
        );
    }

    #[test]
    fn store_migration_ledger_reconciles_legacy_store_and_preserves_rows() {
        let connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        connection
            .execute_batch(
                "
                CREATE TABLE local_projects (
                    project_id TEXT PRIMARY KEY,
                    project_name TEXT NOT NULL,
                    model_json TEXT NOT NULL,
                    created_at_unix INTEGER NOT NULL,
                    updated_at_unix INTEGER NOT NULL
                );
                INSERT INTO local_projects (
                    project_id, project_name, model_json, created_at_unix, updated_at_unix
                ) VALUES (
                    'project:legacy-local',
                    'Legacy Local Project',
                    '{\"project\":{\"id\":\"project:legacy-local\",\"name\":\"Legacy Local Project\"}}',
                    100,
                    100
                );
                ",
            )
            .expect("legacy pre-ledger store shape creates");
        assert_eq!(
            store_user_version(&connection).expect("user_version reads"),
            0
        );

        let migration = apply_store_migrations(&connection).expect("legacy store migrations apply");
        assert_eq!(migration.store_schema_version_before_open, 0);
        assert_eq!(migration.store_schema_version, STORE_SCHEMA_TARGET_VERSION);
        assert_eq!(migration.migrations_applied_on_open.len(), 15);
        assert_eq!(
            migration.migration_status,
            "migrated_on_open_store_schema_v0_to_v15"
        );

        let loaded = load_project(&connection, Some("project:legacy-local"))
            .expect("legacy project loads after migration")
            .expect("legacy project row preserved");
        assert_eq!(loaded.project_id, "project:legacy-local");
        assert_eq!(loaded.project_name, "Legacy Local Project");
        assert_eq!(loaded.editor_intents, json!([]));
        assert_eq!(loaded.proposal, Value::Null);
        assert_eq!(loaded.selected_review_target, Value::Null);
        assert_eq!(loaded.mechanics_result, Value::Null);
        assert_eq!(loaded.analysis_run, Value::Null);
        assert_eq!(loaded.model_hash, Value::Null);
        assert_eq!(loaded.project_envelope_hash, Value::Null);
    }

    #[test]
    fn store_migration_ledger_stages_v7_store_to_v8_applying_only_pending_migration() {
        let connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        connection
            .execute_batch(
                "
                CREATE TABLE local_projects (
                    project_id TEXT PRIMARY KEY,
                    project_name TEXT NOT NULL,
                    model_json TEXT NOT NULL,
                    editor_intents_json TEXT NOT NULL DEFAULT '[]',
                    proposal_json TEXT NOT NULL DEFAULT 'null',
                    selected_review_target_json TEXT NOT NULL DEFAULT 'null',
                    mechanics_result_json TEXT NOT NULL DEFAULT 'null',
                    analysis_run_json TEXT NOT NULL DEFAULT 'null',
                    model_hash_json TEXT NOT NULL DEFAULT 'null',
                    created_at_unix INTEGER NOT NULL,
                    updated_at_unix INTEGER NOT NULL
                );
                CREATE VIRTUAL TABLE local_project_fts USING fts5(
                    project_id UNINDEXED,
                    project_name,
                    model_text
                );
                INSERT INTO local_projects (
                    project_id, project_name, model_json, created_at_unix, updated_at_unix
                ) VALUES (
                    'project:v7-local',
                    'V7 Local Project',
                    '{\"project\":{\"id\":\"project:v7-local\",\"name\":\"V7 Local Project\"}}',
                    100,
                    100
                );
                PRAGMA user_version = 7;
                ",
            )
            .expect("v7-shape store creates");
        assert_eq!(
            store_user_version(&connection).expect("user_version reads"),
            7
        );

        let migration = apply_store_migrations(&connection).expect("v7 store migrations apply");
        assert_eq!(migration.store_schema_version_before_open, 7);
        assert_eq!(migration.store_schema_version, STORE_SCHEMA_TARGET_VERSION);
        assert_eq!(
            migration.migrations_applied_on_open,
            vec![
                "store-v8-project-envelope-hash-column",
                "store-v9-model-document-migration-ledger-column",
                "store-v10-local-rule-packs-table",
                "store-v11-local-libraries-table",
                "store-v12-model-states-tables",
                "store-v13-analysis-runs-tables",
                "store-v14-retire-project-fts-sidecar",
                "store-v15-saved-package-entries-table"
            ]
        );
        assert_eq!(
            migration.migration_status,
            "migrated_on_open_store_schema_v7_to_v15"
        );
        assert!(fts_sidecar_objects(&connection).is_empty(), "the v7 store's sidecar is dropped");

        let loaded = load_project(&connection, Some("project:v7-local"))
            .expect("v7 project loads after staged migration")
            .expect("v7 project row preserved");
        assert_eq!(loaded.project_id, "project:v7-local");
        assert_eq!(loaded.model_hash, Value::Null);
        assert_eq!(loaded.project_envelope_hash, Value::Null);
    }

    #[test]
    fn local_project_store_lists_project_index_ordered_by_most_recent_update() {
        let mut connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        apply_store_migrations(&connection).expect("project store migrations apply");
        assert_eq!(
            list_projects(&connection).expect("empty store lists").len(),
            0
        );

        let first_model = json!({
            "project": { "id": "project:test-alpha", "name": "Alpha Project" }
        });
        let second_model = json!({
            "project": { "id": "project:test-beta", "name": "Beta Project" }
        });
        upsert_project(
            &mut connection,
            "project:test-alpha",
            "Alpha Project",
            &first_model,
            &json!([]),
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null,
        )
        .expect("first project saves");
        upsert_project(
            &mut connection,
            "project:test-beta",
            "Beta Project",
            &second_model,
            &json!([]),
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null,
        )
        .expect("second project saves");
        connection
            .execute(
                "UPDATE local_projects SET updated_at_unix = updated_at_unix + 60 WHERE project_id = ?1",
                params!["project:test-beta"],
            )
            .expect("recency update applies");

        let entries = list_projects(&connection).expect("populated store lists");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].project_id, "project:test-beta");
        assert_eq!(entries[0].project_name, "Beta Project");
        assert_eq!(entries[0].storage_mode, "local_sqlite");
        assert!(entries[0].created_at_unix > 0);
        assert!(entries[0].updated_at_unix >= entries[0].created_at_unix);
        assert_eq!(entries[1].project_id, "project:test-alpha");
        assert!(entries[0].updated_at_unix > entries[1].updated_at_unix);

        let opened_by_id = load_project(&connection, Some("project:test-alpha"))
            .expect("open by id loads")
            .expect("alpha project exists");
        assert_eq!(opened_by_id.project_id, "project:test-alpha");
        assert_eq!(opened_by_id.model, first_model);
        let opened_most_recent = load_project(&connection, None)
            .expect("open most recent loads")
            .expect("most recent project exists");
        assert_eq!(opened_most_recent.project_id, "project:test-beta");
    }

    #[test]
    fn agent_proposal_preserves_selected_review_target_without_mutation_or_claims() {
        let diagnostic_id = "diagnostic:combination:combination-C-OPER-ALT:result-stress-pipe-P-130:COMBINATION_STRESS_SUMMARY_SKIPPED";
        let result = json!({
            "model_ref": "project:invented-loop-01",
            "results": [
                {
                    "id": "result:force:pipe-P-120:axial",
                    "kind": "element_local_axial_force"
                }
            ],
            "diagnostics": [
                {
                    "id": diagnostic_id,
                    "severity": "warning"
                }
            ]
        });
        let output = build_sample_agent_proposal(
            result,
            Some(SelectedReviewTarget {
                target_type: "diagnostic".to_string(),
                id: diagnostic_id.to_string(),
            }),
        );
        let proposal = output.get("proposal").expect("proposal envelope exists");
        assert_eq!(
            proposal["operation"]["affected_entity_ids"][0],
            json!(diagnostic_id)
        );
        assert_eq!(
            proposal["operation"]["changes"][0]["target_ref"],
            json!(diagnostic_id)
        );
        assert_eq!(
            proposal["operation"]["operation_status"],
            json!("draft_user_review_required")
        );
        assert_eq!(
            proposal["validation"]["application_status"],
            json!("not_applied")
        );
        assert!(proposal["rationale"]
            .as_str()
            .expect("rationale is text")
            .contains(&format!("selected review reference is {diagnostic_id}")));
        assert_eq!(output["accepted_model_mutated"], json!(false));
        assert_eq!(
            proposal["audit_boundary"]["mutates_accepted_model_state"],
            json!(false)
        );
        assert_eq!(
            proposal["professional_boundary"]["software_makes_compliance_claim"],
            json!(false)
        );
        assert_eq!(
            proposal["professional_boundary"]["software_makes_approval_claim"],
            json!(false)
        );
    }

    /// b7-plan R1, "Exact bytes to the desktop": for the G10 milestone model, the solve
    /// command and the job hand the desktop the producer's exact bytes (PP's pins in
    /// `core/product_physics/tests/g10_desktop_milestone_model.rs`), the committed copies
    /// the desktop's tests replay are those bytes, and the native save writes received
    /// bytes unchanged. With `G10_DESKTOP_RESULT_OUT` set, writes the copies there.
    #[test]
    fn solves_hand_the_desktop_the_producers_exact_bytes() {
        // W-7 global end rows added (12 element_global_end rows on the one member); no other byte moved.
        const PINS: [(&str, usize, &str); 2] = [
            ("sparse_interactive", 87170, "d9d2a845381a2785e885b2f9befbb6c4f1d1e7780310732f58edfc7d7809f82e"),
            ("dense_scrutiny", 87196, "a34cfcf2c4783aec57592228d418db07490516e0ce776e19cb88adb3a0f806ed"),
        ];
        let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/product_preview");
        let model: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/product_preview/rf_skew_t_cant_off_122_r1e-04.desktop_model.json"
        ))
        .unwrap();
        for (mode, len, digest) in PINS {
            let bytes = solve_preview_mechanics_with_mode(model.clone(), PreviewSolverMode::from_wire(mode).unwrap()).unwrap();
            let sha = open_pipe_stress_operation_applier::sha256_hex(&bytes);
            assert_eq!((bytes.len(), sha.as_str()), (len, digest), "{mode}: the ordinary solve's bytes are the producer's");
            // The job path (raw ingress, capped worker process, take) hands over the same bytes.
            let (status, taken) = solve_jobs::test_support::run_job(&model, Some(mode));
            assert_eq!(status.state, "completed", "{mode}");
            assert_eq!(taken.as_deref(), Some(bytes.as_str()), "{mode}: the job's bytes");
            let copy = fixtures.join(format!("rf_skew_t_cant_off_122_r1e-04.desktop_result_{mode}.json"));
            if let Ok(dir) = std::env::var("G10_DESKTOP_RESULT_OUT") {
                fs::write(std::path::Path::new(&dir).join(copy.file_name().unwrap()), &bytes).unwrap();
                continue;
            }
            assert_eq!(fs::read_to_string(&copy).unwrap(), bytes, "{mode}: the desktop tests' copy");
            // The native save writes the received bytes, byte for byte.
            let root = std::env::temp_dir().join(format!("ops-g10-exact-bytes-{}-{mode}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir(&root).unwrap();
            let href: String = bytes.bytes().map(|b| format!("%{b:02X}")).collect();
            let request: native_result_download::SaveRequest = serde_json::from_value(json!({
                "href": format!("data:application/json;charset=utf-8,{href}"), "file_name": "openpipestress-preview-results-g10.json",
                "screening": {"route_id":"DOTH-JSON-001","export_context":"local_private","explicit_local_private_intent":true,"blocked":false,
                    "materialization_withheld":false,"lossless_required":true,"exact_payload_match":true,"blocking_count":0},
                "local_first": {"route_id":"DOTH-JSON-001","export_context":"local_private","storage_context":"local_private","action":"include_metadata_only",
                    "reason_code":"PRIVATE_LOCAL_METADATA_ALLOWED","blocked":false,"metadata_only":true,"explicit_local_private_intent":true}
            })).unwrap();
            let saved = native_result_download::save_request(request, || Ok::<_, ()>(root.clone())).unwrap_or_else(|e| panic!("{mode}: {}", e.code));
            let written = fs::read(root.join(&saved.file_name)).unwrap();
            fs::remove_dir_all(&root).unwrap();
            assert_eq!(written, bytes.as_bytes(), "{mode}: the saved bytes are the received bytes");
        }
    }

    #[test]
    fn solve_job_seam_completes_and_reports_result_without_cancellation() {
        let (status, taken) = solve_jobs::test_support::run_job(&derived_invented_model(), None);
        assert_eq!(status.state, "completed");
        assert!(!status.cancellation_requested);
        assert_eq!(status.cancellation_status, "not_requested");
        assert_eq!(status.cancellation_scope, "worker_process_terminated");
        assert_eq!(status.resource.route_pricing, "ordinary_worker_capped");
        let result: Value = serde_json::from_str(&taken.expect("completed job publishes a result")).unwrap();
        assert!(!result["results"].as_array().expect("result rows present").is_empty());
        assert_eq!(status.error_message, None);
        // The default payload is the bundled demo, which solves.
        assert_bundled_demo_solved(
            &solve_preview_mechanics(load_preview_model().expect("bundled demo loads"))
                .expect("bundled demo solves"),
        );
    }

    #[test]
    fn run_preview_mechanics_uses_supplied_model_payload() {
        // A solve always carries a model; there is no implicit model.
        let refused = run_preview_mechanics_value(None).expect_err("a solve without a model is refused");
        assert!(refused.starts_with("PREVIEW-SOLVE-MODEL-REQUIRED"), "{refused}");
        assert_bundled_demo_solved(
            &run_preview_mechanics_value(Some(load_preview_model().expect("bundled demo loads"))).expect("bundled demo solves"),
        );
        let mut model = derived_invented_model();
        model["project"]["id"] = json!("project:edited-solve-command");
        model["materials"][0]["elastic_modulus"]["value"] = json!(195000000000.0);

        let solved = run_preview_mechanics_value(Some(model)).expect("supplied model solves");

        assert_eq!(solved["model_ref"], json!("project:edited-solve-command"));
        assert_eq!(solved["status"]["mechanics"], json!("MECHANICS_SOLVED"));
        assert!(
            solved["results"]
                .as_array()
                .expect("result rows present")
                .len()
                > 0
        );
    }

    /// U3 (D-2 A1), on the current format (B7b): a 0.9.0 document declaring the
    /// retired 1.0.0/legacy_pressure_v1 or 2.0.0/exact_straight_pressure_v2 contract
    /// opens unchanged (no migration rewrites it), and its solve is refused with
    /// PRESSURE_MODEL_REAUTHOR_REQUIRED; nothing is published.
    #[test]
    fn retired_legacy_pressure_label_opens_unchanged_and_its_solve_is_refused() {
        for contract in [
            json!({"version": "1.0.0", "mode": "legacy_pressure_v1"}),
            json!({"version": "2.0.0", "mode": "exact_straight_pressure_v2"}),
        ] {
            let mut labelled: Value = serde_json::from_str(include_str!(
                "../../../../fixtures/model_operations/exact_pressure_authoring_model.json"
            ))
            .unwrap();
            labelled["pressure_contract"] = contract.clone();
            for case in labelled["load_cases"].as_array_mut().unwrap() {
                case.as_object_mut().unwrap().remove("pressure_regions");
            }
            let before = labelled.clone();
            let opened = evaluate_model_document(&labelled);
            assert_eq!(opened.status, "current", "{contract}");
            assert_eq!(opened.target_schema_version, "0.9.0", "{contract}");
            assert_eq!(labelled, before);

            let solved = run_preview_mechanics_value(Some(labelled)).expect("refusal is a published envelope");
            assert_eq!(solved["status"]["mechanics"], json!("MODEL_INCOMPLETE"), "{contract}");
            assert!(solved["results"].as_array().expect("result rows").is_empty(), "{contract}");
            assert!(solved["diagnostics"].as_array().expect("diagnostics").iter().any(|d| {
                d["code"] == json!("PRESSURE_MODEL_REAUTHOR_REQUIRED")
                    && d["severity"] == json!("blocking")
                    && d["affected_refs"] == json!(["pressure_contract"])
            }), "{contract}: {}", solved["diagnostics"]);
        }
    }

    #[test]
    fn run_preview_mechanics_reports_blank_model_incomplete_without_defaults() {
        let blank = json!({
            "schema_version": "0.9.0",
            "document_kind": "openpipestress.product_preview.model",
            "data_boundary": {
                "public_examples_policy": "blank_user_created_local_document_no_bundled_engineering_values",
                "protected_source_policy": "no_protected_standards_content_inserted",
                "private_data_policy": "local_user_document_not_committed_to_repository",
                "professional_boundary": "human_review_required_no_software_approval_claim"
            },
            "project": {
                "id": "project:blank-local-rust-test",
                "name": "Blank Local Model",
                "description": "User-created local blank model document.",
                "units": {"length": "m", "force": "N"}
            },
            "analysis_status": {
                "mechanics": "MODEL_INCOMPLETE",
                "rule_check": "RULE_INPUTS_INCOMPLETE",
                "professional_acceptance": "NOT_PROVIDED"
            },
            "materials": [],
            "nodes": [],
            "pipe_segments": [],
            "supports": [],
            "components": [],
            "load_cases": [],
            "combinations": [],
            "diagnostics": []
        });

        let solved = run_preview_mechanics_value(Some(blank))
            .expect("blank model produces an honest result envelope");
        let diagnostics = solved["diagnostics"]
            .as_array()
            .expect("diagnostics should be present");

        assert_eq!(solved["model_ref"], json!("project:blank-local-rust-test"));
        assert_eq!(solved["status"]["mechanics"], json!("MODEL_INCOMPLETE"));
        assert!(solved["results"]
            .as_array()
            .expect("result rows array present")
            .is_empty());
        assert!(diagnostics
            .iter()
            .any(|item| item["code"] == json!("NODE_INPUT_MISSING")));
        assert!(diagnostics
            .iter()
            .any(|item| item["code"] == json!("PIPE_INPUT_MISSING")));
        assert!(diagnostics
            .iter()
            .any(|item| item["code"] == json!("LOAD_INPUT_MISSING")));
    }

    #[test]
    fn solve_job_seam_uses_supplied_model_payload() {
        let mut model = derived_invented_model();
        model["project"]["id"] = json!("project:edited-solve-job");
        model["materials"][0]["elastic_modulus"]["value"] = json!(195000000000.0);

        let (status, taken) = solve_jobs::test_support::run_job(&model, None);
        assert_eq!(status.state, "completed");
        let result: Value = serde_json::from_str(&taken.expect("completed job publishes a result")).unwrap();
        assert_eq!(result["model_ref"], json!("project:edited-solve-job"));
        assert_eq!(result["status"]["mechanics"], json!("MECHANICS_SOLVED"));
        assert!(!result["results"].as_array().expect("result rows present").is_empty());
        assert_eq!(status.error_message, None);
    }

    #[test]
    fn solve_job_cancelled_before_execution_never_starts_the_solver() {
        let registry = solve_jobs::test_support::real_registry(memory_pool::test_host::ScriptedHost::normal());
        // Other reservations fill the pool, so the job stays queued.
        let held = hold_the_pool(&registry);
        let body = serde_json::to_vec(&load_preview_model().expect("bundled demo loads")).unwrap();
        let receipt = registry.start(&body, None).expect("job starts");
        assert_eq!(receipt.state, "queued");
        assert!(receipt.backend_cancellation_token.starts_with("solve-cancel-token-"));

        let cancel = registry.cancel(&receipt.job_id, &receipt.backend_cancellation_token).expect("cancel receipt");
        assert!(cancel.accepted);
        assert_eq!(cancel.cancellation_status, "cancellation_requested_awaiting_cooperative_checkpoint");
        assert!(!cancel.cancellation_success_claimed);

        let status = solve_jobs::test_support::wait_terminal(&registry, &receipt.job_id);
        drop(held);
        assert_eq!(status.state, "cancelled");
        assert!(status.cancellation_requested);
        assert_eq!(status.cancellation_status, "cancelled_before_solver_start");
        assert!(!status.result_available);
        assert_eq!(registry.pool().reserved_total(), 0, "the input lease dropped with the worker");
    }

    #[test]
    fn solve_job_cancellation_after_completion_is_rejected_without_success_claim() {
        let registry = solve_jobs::test_support::real_registry(memory_pool::test_host::ScriptedHost::normal());
        let receipt = registry.start(&serde_json::to_vec(&derived_invented_model()).unwrap(), None).expect("job starts");
        assert_eq!(solve_jobs::test_support::wait_terminal(&registry, &receipt.job_id).state, "completed");

        let cancel = registry.cancel(&receipt.job_id, &receipt.backend_cancellation_token).expect("cancel receipt");
        assert!(!cancel.accepted);
        assert_eq!(cancel.cancellation_status, "request_after_terminal_state_completed_no_cancellation_performed");
        assert_eq!(cancel.job_state, "completed");
        assert!(!cancel.cancellation_success_claimed);

        let status = registry.status(&receipt.job_id).expect("status available");
        assert_eq!(status.state, "completed");
        assert!(status.result_available);
    }

    #[test]
    fn solve_job_cancellation_with_invalid_token_is_rejected_and_does_not_flag_the_job() {
        let registry = solve_jobs::test_support::real_registry(memory_pool::test_host::ScriptedHost::normal());
        let held = hold_the_pool(&registry);
        let receipt = registry.start(&serde_json::to_vec(&derived_invented_model()).unwrap(), None).expect("job starts");

        let cancel = registry.cancel(&receipt.job_id, "wrong-token").expect("cancel receipt");
        assert!(!cancel.accepted);
        assert_eq!(cancel.cancellation_status, "rejected_invalid_cancellation_token");

        let status = registry.status(&receipt.job_id).expect("status available");
        assert!(!status.cancellation_requested);
        assert_eq!(status.cancellation_status, "not_requested");

        assert!(registry.status("backend-solve-job-missing").is_err());
        assert!(registry.cancel("backend-solve-job-missing", "token").is_err());
        drop(held);
        assert_eq!(solve_jobs::test_support::wait_terminal(&registry, &receipt.job_id).state, "completed");
    }

    #[test]
    fn solve_job_with_invalid_model_payload_fails_with_recorded_error() {
        let (status, taken) = solve_jobs::test_support::run_job(&json!({"not_a_preview_model": true}), None);
        assert_eq!(status.state, "failed");
        assert_eq!(taken, None);
        assert!(!status.result_available);
        assert!(status.error_message.is_some());
    }

    /// Reserves the pool but for room for a start's ingress lease (and not
    /// for a worker grant), so a job stays queued until the lease drops.
    fn hold_the_pool(registry: &solve_jobs::SolveJobRegistry) -> memory_pool::Lease {
        let pool_bytes = registry.pool_status().pool_bytes;
        registry.pool().acquire(pool_bytes - (1 << 20), memory_pool::LeasePurpose::Ingress).expect("the pool is free")
    }

    // PP's derived pressure-free, joint-free invented model. The bundled default
    // (`invented_demo_model.json`) is the same model under its own project identity,
    // without the malformed tee component:C-120.
    fn derived_invented_model() -> Value {
        serde_json::from_str(include_str!(
            "../../../../core/product_physics/tests/fixtures/preview_physics_invented_model.json"
        ))
        .expect("derived invented model parses")
    }

    fn assert_bundled_demo_solved(solved: &Value) {
        assert_eq!(solved["model_ref"], json!("project:invented-demo-loop-01"));
        assert_eq!(solved["status"]["mechanics"], json!("MECHANICS_SOLVED"));
        // DEL-04-01 kd5-nonlinear-active-set.md §5: the invented demo's converged
        // nonlinear-support cases are confirmed and published CHECKS_PASSED (two
        // info diagnostics, each with the confirmation's evidence line).
        assert_eq!(solved["numerical_quality"]["status"], json!("checks_passed"));
        let diagnostics = solved["diagnostics"].as_array().expect("diagnostics");
        assert_eq!(
            diagnostics
                .iter()
                .filter(|d| d["code"] == json!("NUMERICAL_INTEGRITY_CHECKS_PASSED")
                    && d["message"].as_str().is_some_and(|m| m.contains("Converged support state: established at 128-bit precision")))
                .count(),
            2
        );
        assert!(!diagnostics.iter().any(|d| d["code"] == json!("NUMERICAL_INTEGRITY_SENSITIVE")));
        assert!(!diagnostics.iter().any(|d| d["severity"] == json!("blocking")));
        assert!(!solved["results"].as_array().expect("result rows").is_empty());
    }

    /// U3 (ROOT, I114 round 2): the app's default session model solves out of the
    /// box, in both solver modes, through the native load and default-solve seams.
    #[test]
    fn default_session_model_solves_in_both_modes() {
        let model = load_preview_model().expect("default session model loads");
        assert_eq!(model["project"]["id"], json!("project:invented-demo-loop-01"));
        assert_eq!(resolve_solve_model_payload(Some(model.clone())).expect("supplied payload"), model);
        assert!(resolve_solve_model_payload(None).is_err(), "no implicit model");
        for mode in [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny] {
            let solved = solve_preview_mechanics_value_with_mode(model.clone(), mode).expect("default model solves");
            assert_bundled_demo_solved(&solved);
            assert_eq!(
                solved["producer"]["semantic_contract_id"],
                json!("openpipestress.result_semantics/0.3.0/preview-physics-2")
            );
        }
        assert_bundled_demo_solved(&run_preview_mechanics_value(Some(model)).expect("default solve command"));
    }

    fn fixture_inspector_intent(before: &str, after: &str) -> Value {
        json!({
            "operation_id": "op:editor-intent-material-elastic-modulus",
            "operation_kind": "modify",
            "operation_status": "proposed",
            "author_type": "user",
            "target": { "object_type": "Material", "ref": "material:invented-carbon-steel" },
            "change": {
                "change_id": "change:material-elastic-modulus",
                "change_kind": "set_field",
                "field_label": "Elastic modulus",
                "field_path": "elastic_modulus.value",
                "before": before,
                "after": after,
                "unit": "Pa",
                "dimension": "stress",
                "source_note": "unit metadata required"
            },
            "validation": {
                "schema_validation": "not_run",
                "constraint_validation": "not_run",
                "unit_validation": "not_run",
                "diff_preview_status": "not_generated",
                "application_status": "not_applied"
            },
            "audit_boundary": {
                "mutation_route": "structured_operations_only",
                "direct_model_mutation_allowed": false,
                "requires_user_acceptance": true,
                "mutates_accepted_model_state": false
            },
            "professional_boundary": {
                "human_review_required": true,
                "software_makes_compliance_claim": false,
                "software_makes_certification_claim": false,
                "software_makes_sealing_claim": false,
                "software_makes_approval_claim": false,
                "software_makes_authentication_claim": false
            },
            "rationale": "command-path test edit"
        })
    }

    fn fixture_load_magnitude_intent(before: &str, after: &str) -> Value {
        json!({
            "operation_id": "op:test-load-L-100-Y-magnitude",
            "operation_kind": "modify",
            "operation_status": "proposed",
            "author_type": "user",
            "target": { "object_type": "Load", "ref": "load:L-100" },
            "change": {
                "change_id": "change:test-load-L-100-Y-magnitude",
                "change_kind": "update_load",
                "field_label": "load:L-100-Y magnitude",
                "field_path": "primitive_loads.1.magnitude.value",
                "before": before,
                "after": after,
                "unit": "N",
                "dimension": "force",
                "source_note": "explicit load data persistence/solve regression"
            },
            "validation": {
                "schema_validation": "not_run",
                "constraint_validation": "not_run",
                "unit_validation": "not_run",
                "diff_preview_status": "not_generated",
                "application_status": "not_applied"
            },
            "audit_boundary": {
                "mutation_route": "structured_operations_only",
                "direct_model_mutation_allowed": false,
                "requires_user_acceptance": true,
                "mutates_accepted_model_state": false
            },
            "professional_boundary": {
                "human_review_required": true,
                "software_makes_compliance_claim": false,
                "software_makes_certification_claim": false,
                "software_makes_sealing_claim": false,
                "software_makes_approval_claim": false,
                "software_makes_authentication_claim": false
            },
            "rationale": "saved edited load data solve regression"
        })
    }

    fn result_value(result: &Value, result_id: &str) -> f64 {
        result["results"]
            .as_array()
            .expect("result rows present")
            .iter()
            .find(|item| item["id"].as_str() == Some(result_id))
            .and_then(|item| item["value"].as_f64())
            .unwrap_or_else(|| panic!("missing numeric result row {result_id}"))
    }

    #[test]
    fn apply_model_operation_command_applies_inspector_intent_to_bundled_fixture_model() {
        let model =
            read_fixture("invented_demo_model.json").expect("bundled preview model loads");
        let intent = fixture_inspector_intent("200000000000", "195000000000");
        let outcome =
            apply_model_operation_value(model.clone(), intent, None).expect("command returns outcome");

        assert_eq!(
            outcome["validation"]["application_status"],
            "applied_to_session_model"
        );
        assert_eq!(
            outcome["acceptance"]["acceptance_basis"],
            "user_initiated_apply_in_local_session"
        );
        assert_eq!(
            outcome["acceptance"]["acceptance_is_professional_approval"],
            json!(false)
        );
        assert_eq!(
            outcome["applied_model"]["materials"][0]["elastic_modulus"]["value"],
            json!(195000000000.0)
        );
        // The input model the command received is untouched; the applied model
        // is a new document, and downstream solve still accepts it.
        assert_eq!(
            model["materials"][0]["elastic_modulus"]["value"],
            json!(200000000000_i64)
        );
        // The edited bundled demo still solves through the preview mechanics path.
        let solved = run_preview_mechanics_value(Some(outcome["applied_model"].clone()))
            .expect("edited model still solves through the preview mechanics path");
        assert_eq!(solved["status"]["mechanics"], json!("MECHANICS_SOLVED"));
        assert!(solved["results"]
            .as_array()
            .map(|rows| !rows.is_empty())
            .unwrap_or(false));
    }

    #[test]
    fn saved_edited_load_model_round_trips_and_solves_from_restored_payload() {
        let mut connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        apply_store_migrations(&connection).expect("store migrations apply");

        let mut model = derived_invented_model();
        let baseline = solve_preview_mechanics(model.clone()).expect("baseline fixture model solves");
        assert_eq!(baseline["status"]["mechanics"], json!("MECHANICS_SOLVED"));
        model["project"]["id"] = json!("project:edited-load-roundtrip");
        model["project"]["name"] = json!("Edited Load Roundtrip");

        let outcome =
            apply_model_operation_value(model, fixture_load_magnitude_intent("350", "425"), None)
                .expect("load magnitude operation applies");
        assert_eq!(
            outcome["validation"]["application_status"],
            json!("applied_to_session_model")
        );
        assert_eq!(
            outcome["acceptance"]["persistence_status"],
            json!("session_state_only_not_yet_saved")
        );
        let edited_model = outcome["applied_model"].clone();
        assert_eq!(
            edited_model["load_cases"][0]["primitive_loads"][1]["magnitude"]["value"].as_f64(),
            Some(425.0)
        );

        let received_model_claim = json!({
            "algorithm": "sha512",
            "canonicalization": "historical_mislabel",
            "value": "raw-received-model-claim"
        });
        let received_envelope_claim = json!(["raw", "received", "envelope", "claim"]);
        // The derived fixture is a current (0.9.0) document: it persists exactly
        // as edited, with the received hash claims kept raw; nothing is migrated
        // and no evidence is minted.
        let document_status = check_model_document_for_persist(&edited_model)
            .expect("edited current model document is ready to persist");
        assert_eq!(document_status.status, "current");
        assert_eq!(
            edited_model["schema_version"],
            json!(open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION)
        );
        let (model_to_persist, model_hash, envelope_hash) =
            (edited_model, received_model_claim, received_envelope_claim);

        upsert_project(
            &mut connection,
            "project:edited-load-roundtrip",
            "Edited Load Roundtrip",
            &model_to_persist,
            &json!([]),
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &Value::Null,
            &model_hash,
            &envelope_hash,
        )
        .expect("edited load model persists to the local store");

        let restored = load_project(&connection, Some("project:edited-load-roundtrip"))
            .expect("store read succeeds")
            .expect("edited project row exists");
        assert_eq!(restored.project_id, "project:edited-load-roundtrip");
        assert_eq!(
            restored.model["load_cases"][0]["primitive_loads"][1]["magnitude"]["value"].as_f64(),
            Some(425.0)
        );
        assert_eq!(restored.model_hash, model_hash);

        let restored_solve =
            solve_preview_mechanics(restored.model).expect("restored edited model solves");
        assert_eq!(
            restored_solve["model_ref"],
            json!("project:edited-load-roundtrip")
        );
        assert_eq!(
            restored_solve["status"]["mechanics"],
            json!("MECHANICS_SOLVED")
        );
        assert!(
            restored_solve["results"]
                .as_array()
                .expect("result rows present")
                .len()
                > 0
        );
        assert!(result_value(&restored_solve, "result:disp:node-N-140").is_finite());
    }

    #[test]
    fn persist_preparation_refuses_retired_newer_and_unsupported_model_documents() {
        for version in ["0.1.0", "0.2.0", "0.5.0", "0.6.0", "0.7.0", "0.8.0"] {
            let retired = json!({ "schema_version": version, "project": { "id": "project:retired", "name": "Retired" } });
            let error = check_model_document_for_persist(&retired)
                .expect_err("retired documents must be refused by name");
            assert!(error.contains("retired_schema") && error.contains("MODEL_SCHEMA_VERSION_RETIRED"), "{error}");
            assert!(error.contains(version) && error.contains("re-author"), "{error}");
            // A retired project states what it means for its recorded runs (MD8 §3.3).
            assert!(error.ends_with(&format!(" {}", crate::model_document_version::RETIRED_PROJECT_RUNS_NOTE)), "{error}");
        }
        let newer = json!({ "schema_version": "0.9.1", "project": { "id": "project:newer", "name": "Newer" } });
        let error = check_model_document_for_persist(&newer)
            .expect_err("newer-than-supported documents must be refused");
        assert!(error.contains("newer_than_supported"), "{error}");

        let unsupported =
            json!({ "project": { "id": "project:unversioned", "name": "Unversioned" } });
        let error = check_model_document_for_persist(&unsupported)
            .expect_err("documents without a valid schema_version must be refused");
        assert!(error.contains("unsupported_schema"), "{error}");
    }

    #[test]
    fn persist_preparation_keeps_current_documents_unchanged() {
        let model = json!({ "schema_version": open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION, "project": { "id": "project:current", "name": "Current" } });
        let status = check_model_document_for_persist(&model).expect("current documents persist");
        assert_eq!(status.status, "current");
        assert_eq!(status.source_schema_version, "0.9.0");
        assert_eq!(status.target_schema_version, "0.9.0");
    }

    /// B7a: a project stored as a retired version (here a 0.1.0 row a previous
    /// build wrote) is refused by name on open and on save; its stored bytes are
    /// never rewritten, and no migration evidence is written.
    #[test]
    fn stored_retired_documents_are_refused_on_open_and_save_without_rewrite() {
        let root = std::env::temp_dir().join(format!(
            "ops-retired-model-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let db = root.join("isolated.sqlite");
        let stored_model = json!({ "schema_version": "0.1.0", "document_kind": "openpipestress.product_preview.model", "project": { "id": "project:retired", "name": "Retired" } });
        {
            let (mut connection, _) = open_project_store(&db).unwrap();
            upsert_project(&mut connection, "project:retired", "Retired", &stored_model, &json!([]),
                &Value::Null, &Value::Null, &Value::Null, &Value::Null, &Value::Null, &Value::Null).unwrap();
        }
        let (connection, _) = open_project_store(&db).unwrap();
        let record = load_project(&connection, Some("project:retired")).unwrap().unwrap();
        let status = evaluate_model_document(&record.model);
        assert!(status.is_refused());
        let refusal = refuse_model_document(&status);
        assert!(refusal.contains("retired_schema") && refusal.contains("re-author"), "{refusal}");
        drop(connection);
        let error = save_project_in_store(db.clone(), SaveLocalProjectRequest::from_value(json!({
            "project_id": "project:retired", "project_name": "Retired", "model": stored_model.clone(),
            "expected_base": null
        })).unwrap()).expect_err("a retired document is not saved");
        assert!(error.contains("retired_schema"), "{error}");
        let (connection, _) = open_project_store(&db).unwrap();
        let after = load_project(&connection, Some("project:retired")).unwrap().unwrap();
        assert_eq!(after.model, stored_model, "the stored bytes are never rewritten");
        drop(connection);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// W-13 §5.3 at project load: a stored document carrying every model-data
    /// slot opens exactly as stored with its model hash; a stored document with
    /// a malformed slot is refused by name and its stored bytes are untouched.
    #[test]
    fn project_load_validates_model_data_slots() {
        let root = std::env::temp_dir().join(format!(
            "ops-slot-model-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let db = root.join("isolated.sqlite");
        let every_slot: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/model_document/invented_every_slot_model.json"
        )).unwrap();
        let mut malformed = every_slot.clone();
        malformed["project"]["id"] = json!("project:slots-malformed");
        malformed["constraints"][0]["constraint_kind"] = json!("equipment_interface");
        {
            let (mut connection, _) = open_project_store(&db).unwrap();
            for (id, model) in [("project:slots", &every_slot), ("project:slots-malformed", &malformed)] {
                upsert_project(&mut connection, id, "Invented slots", model, &json!([]),
                    &Value::Null, &Value::Null, &Value::Null, &Value::Null,
                    &computed_model_hash(model, id), &Value::Null).unwrap();
            }
        }
        let opened = open_project_in_store(db.clone(), Some("project:slots")).unwrap().unwrap();
        assert_eq!(opened.model, every_slot);
        assert_eq!(hash_value_string(&opened.model_hash), model_payload_hash(&every_slot));
        let error = open_project_in_store(db.clone(), Some("project:slots-malformed"))
            .expect_err("a malformed slot is refused at project load");
        assert!(error.contains("MODEL-CONSTRAINT-KIND-INVALID at constraints[0].constraint_kind"), "{error}");
        let (connection, _) = open_project_store(&db).unwrap();
        let after = load_project(&connection, Some("project:slots-malformed")).unwrap().unwrap();
        assert_eq!(after.model, malformed, "the stored bytes are never rewritten");
        drop(connection);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Issue 519, the plain save: with `keep_stored_proposal` the stored
    /// proposal's text (key order, whitespace, `1.0`, `-0`, an integer above
    /// 2^53) is byte identical after a save in place, the other columns are
    /// those of an ordinary save of the same values, and the envelope hash is
    /// the one computed over the stored proposal as read. Without the member a
    /// save replaces it as before; a request carrying a proposal or an
    /// envelope hash with it, a value other than true, or no stored project is
    /// refused by name with every column unchanged; a save that fails after
    /// the row's update leaves the text as stored.
    #[test]
    fn save_local_project_keeps_the_stored_proposal_text_as_stored() {
        let root = std::env::temp_dir().join(format!(
            "keep-proposal-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let golden: Value = serde_json::from_str(include_str!("../../../../fixtures/model_document/desktop_emitted.json")).unwrap();
        let model = golden["entries"].as_array().unwrap().last().unwrap()["document"].clone();
        let project_id = model["project"]["id"].as_str().unwrap().to_string();
        let odd = "{ \"zeta\" : 1.0,\n  \"alpha\": [ -0, 9007199254740993, {\"b\":2,\"a\":1} ],\n \"proposal_id\":\"proposal:odd\" }";
        let parsed: Value = serde_json::from_str(odd).unwrap();
        assert_ne!(serde_json::to_string(&parsed).unwrap(), odd, "a re-serialisation changes this text");
        // What the webview reads of it, and so what a session would send and hash.
        let mut read = parsed.clone();
        crate::analysis_run_v03_build::js_numbers(&mut read);
        assert_ne!(read, parsed);
        let request = |extra: Value| {
            let mut value = json!({
                "project_id": project_id, "project_name": "Invented keep", "model": model,
                "model_hash": computed_model_hash(&model, &project_id), "expected_base": "base"
            });
            value.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            SaveLocalProjectRequest::from_value(value).unwrap()
        };
        let seeded = |name: &str| {
            let db = root.join(name);
            let (mut connection, _) = open_project_store(&db).unwrap();
            upsert_project(&mut connection, &project_id, "Invented keep", &model, &json!([]), &Value::Null, &Value::Null, &Value::Null, &Value::Null, &Value::Null, &json!({"value": "base"})).unwrap();
            connection.execute("UPDATE local_projects SET proposal_json = ?1", params![odd]).unwrap();
            db
        };
        let text = |db: &Path, column: &str| -> String {
            Connection::open(db).unwrap().query_row(&format!("SELECT {column} FROM local_projects"), [], |row| row.get(0)).unwrap()
        };
        let row = |db: &Path| -> Vec<String> {
            ["project_name", "model_json", "editor_intents_json", "proposal_json", "selected_review_target_json", "mechanics_result_json", "analysis_run_json", "model_hash_json", "project_envelope_hash_json"]
                .iter().map(|column| text(db, column)).collect()
        };

        // Kept: the text as stored; the reply carries no stored proposal (it stays in the store).
        let kept_db = seeded("kept.sqlite");
        let saved = save_project_in_store_keeping(kept_db.clone(), request(json!({})), Some(json!(true)), &stored_read::UnmeteredReadMemory).unwrap();
        assert_eq!(text(&kept_db, "proposal_json"), odd, "byte identical");
        assert_eq!(saved.proposal, Value::Null, "no reply carries the stored proposal");
        assert_eq!(saved.summary.proposal_count, 1);
        // An ordinary save of the same values (as the session computed its hash): every other column alike.
        let reference_db = seeded("reference.sqlite");
        let envelope = computed_project_envelope_hash(&project_id, &model, &json!([]), &read, &Value::Null, &Value::Null, &Value::Null, &computed_model_hash(&model, &project_id));
        save_project_in_store(reference_db.clone(), request(json!({"proposal": read, "project_envelope_hash": envelope}))).unwrap();
        let (kept_row, reference_row) = (row(&kept_db), row(&reference_db));
        assert_eq!(reference_row[3], serde_json::to_string(&read).unwrap(), "the ordinary save re-serialises");
        for (index, (kept, reference)) in kept_row.iter().zip(&reference_row).enumerate() {
            if index != 3 {
                assert_eq!(kept, reference, "column {index}");
            }
        }
        assert_eq!(saved.project_envelope_hash, envelope, "the hash over the stored proposal as read");
        // A reopen reads the kept text again, unchanged, and the webview's check of the stored
        // envelope hash passes: recomputed over what the open sends, each number as JavaScript reads
        // it (`-0` as 0, 9007199254740993 as 9007199254740992), it is the stored claim.
        let reopened = open_project_in_store(kept_db.clone(), Some(&project_id)).unwrap().unwrap();
        assert_eq!(reopened.proposal, parsed);
        let mut webview = reopened.proposal.clone();
        crate::analysis_run_v03_build::js_numbers(&mut webview);
        assert_eq!(
            computed_project_envelope_hash(&project_id, &reopened.model, &reopened.editor_intents, &webview, &reopened.selected_review_target, &reopened.mechanics_result, &reopened.analysis_run, &reopened.model_hash),
            reopened.project_envelope_hash,
            "the reopen's check of the stored claim passes for these number forms"
        );
        assert_eq!(text(&kept_db, "proposal_json"), odd);

        // Without the member a save replaces it, as before.
        let plain_db = seeded("plain.sqlite");
        save_project_in_store_keeping(plain_db.clone(), request(json!({})), None, &stored_read::UnmeteredReadMemory).unwrap();
        assert_eq!(text(&plain_db, "proposal_json"), "null");

        // Refusals: nothing written.
        for (name, extra, keep, expected) in [
            ("both", json!({"proposal": {"proposal_id": "proposal:own"}}), Some(json!(true)), "carries both"),
            ("hash", json!({"project_envelope_hash": {"value": "sha256:0"}}), Some(json!(true)), "carries no envelope hash"),
            ("false", json!({}), Some(json!(false)), "it was false"),
            ("null", json!({}), Some(Value::Null), "it was null"),
            ("string", json!({}), Some(json!("true")), "it was a string"),
            ("number", json!({}), Some(json!(1)), "it was a number"),
            // A Replace never keeps the stored proposal: refused before the stored revision is read.
            ("confirmed", json!({"confirmed_revision": "stale"}), Some(json!(true)), "cannot confirm replacing"),
        ] {
            let db = seeded(&format!("refused-{name}.sqlite"));
            let before = row(&db);
            let error = save_project_in_store_keeping(db.clone(), request(extra), keep, &stored_read::UnmeteredReadMemory).unwrap_err();
            assert!(error.starts_with(STORED_PROPOSAL_KEEP_REFUSED) && error.contains(expected), "{name}: {error}");
            assert_eq!(row(&db), before, "{name}: every column unchanged");
        }
        let empty = root.join("empty.sqlite");
        let error = save_project_in_store_keeping(empty.clone(), SaveLocalProjectRequest::from_value(json!({
            "project_id": project_id, "project_name": "Invented keep", "model": model, "model_hash": computed_model_hash(&model, &project_id)
        })).unwrap(), Some(json!(true)), &stored_read::UnmeteredReadMemory).unwrap_err();
        assert!(error.starts_with(STORED_PROPOSAL_KEEP_REFUSED) && error.contains("is not stored"), "{error}");
        let (connection, _) = open_project_store(&empty).unwrap();
        assert_eq!(connection.query_row("SELECT count(*) FROM local_projects", [], |row| row.get::<_, i64>(0)).unwrap(), 0);
        drop(connection);

        // A failure after the row's update rolls the save back: the text as stored.
        let failing = seeded("failing.sqlite");
        Connection::open(&failing).unwrap().execute_batch(
            "CREATE TRIGGER invented_failure AFTER UPDATE ON local_projects BEGIN SELECT RAISE(FAIL, 'INVENTED-FAILURE: after the project row'); END;"
        ).unwrap();
        let before = row(&failing);
        let error = save_project_in_store_keeping(failing.clone(), request(json!({})), Some(json!(true)), &stored_read::UnmeteredReadMemory).unwrap_err();
        assert!(error.contains("INVENTED-FAILURE"), "{error}");
        assert_eq!(row(&failing), before);
        assert_eq!(text(&failing, "proposal_json"), odd);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Issue 519 review: the plain save reads the stored proposal it keeps under
    /// the command's memory: a stored proposal whose text or parse is above
    /// what the memory admits refuses the save by name, and the row is byte for
    /// byte unchanged. The same save with the allowance raised keeps it.
    #[test]
    fn save_local_project_refuses_a_kept_proposal_above_its_allowance() {
        struct Allowance(u64);
        impl stored_read::ReadMemory for Allowance {
            fn reserve(&self, what: &str, bytes: u64) -> Result<stored_read::ReadReservation, String> {
                if bytes > self.0 {
                    return Err(format!("{}: reading {what} needs {bytes} bytes, above the invented allowance of {} bytes; nothing more was read.", stored_read::STORE_READ_MEMORY_UNAVAILABLE, self.0));
                }
                stored_read::ReadMemory::reserve(&stored_read::UnmeteredReadMemory, what, bytes)
            }
        }
        let root = std::env::temp_dir().join(format!(
            "keep-proposal-allowance-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let golden: Value = serde_json::from_str(include_str!("../../../../fixtures/model_document/desktop_emitted.json")).unwrap();
        let model = golden["entries"].as_array().unwrap().last().unwrap()["document"].clone();
        let project_id = model["project"]["id"].as_str().unwrap().to_string();
        // A dense scalar array: its parse is many times its text.
        let large = format!("{{\"proposal_id\":\"proposal:large\",\"pad\":[{}]}}", vec!["0"; 1 << 16].join(","));
        let parse = stored_read::parse_bytes(&large).unwrap();
        let loaded = stored_read::loaded_text_bytes(large.len() as u64);
        let sqlite = (large.len() as u64) * stored_read::SQLITE_WORKING_SET_FACTOR;
        assert!(parse > loaded && parse > sqlite, "the parse is the largest step: {parse} {loaded} {sqlite}");
        let db = root.join("large.sqlite");
        let (mut connection, _) = open_project_store(&db).unwrap();
        upsert_project(&mut connection, &project_id, "Invented keep", &model, &json!([]), &Value::Null, &Value::Null, &Value::Null, &Value::Null, &Value::Null, &json!({"value": "base"})).unwrap();
        connection.execute("UPDATE local_projects SET proposal_json = ?1", params![large]).unwrap();
        drop(connection);
        let request = || SaveLocalProjectRequest::from_value(json!({
            "project_id": project_id, "project_name": "Invented keep", "model": model,
            "model_hash": computed_model_hash(&model, &project_id), "expected_base": "base"
        })).unwrap();
        let row = || -> Vec<Option<String>> {
            let connection = Connection::open(&db).unwrap();
            let mut statement = connection.prepare("SELECT * FROM local_projects").unwrap();
            let count = statement.column_count();
            statement.query_row([], |row| (0..count).map(|index| row.get::<_, rusqlite::types::Value>(index).map(|value| Some(format!("{value:?}")))).collect()).unwrap()
        };
        let before = row();
        for (allowance, step) in [(loaded - 1, "the stored proposal's text"), (parse - 1, "parsing the stored proposal")] {
            let refused = save_project_in_store_keeping(db.clone(), request(), Some(json!(true)), &Allowance(allowance)).unwrap_err();
            assert!(refused.starts_with(STORED_PROPOSAL_KEEP_REFUSED) && refused.contains(stored_read::STORE_READ_MEMORY_UNAVAILABLE) && refused.contains(step) && refused.contains("Nothing was saved"), "{refused}");
            assert_eq!(row(), before, "byte for byte unchanged");
        }
        // The envelope's own hashing scratch refused after the stored proposal was read: the same
        // refusal by name, nothing written.
        struct RefusingStep(&'static str);
        impl stored_read::ReadMemory for RefusingStep {
            fn reserve(&self, what: &str, bytes: u64) -> Result<stored_read::ReadReservation, String> {
                if what == self.0 {
                    return Err(format!("{}: reading {what} needs {bytes} bytes, above the invented allowance; nothing more was read.", stored_read::STORE_READ_MEMORY_UNAVAILABLE));
                }
                stored_read::ReadMemory::reserve(&stored_read::UnmeteredReadMemory, what, bytes)
            }
        }
        let refused = save_project_in_store_keeping(db.clone(), request(), Some(json!(true)), &RefusingStep("hashing the project envelope")).unwrap_err();
        assert!(refused.starts_with(STORED_PROPOSAL_KEEP_REFUSED) && refused.contains(stored_read::STORE_READ_MEMORY_UNAVAILABLE) && refused.contains("project envelope") && refused.contains("Nothing was saved"), "{refused}");
        assert_eq!(row(), before, "byte for byte unchanged");
        save_project_in_store_keeping(db.clone(), request(), Some(json!(true)), &Allowance(u64::MAX)).unwrap();
        let kept: String = Connection::open(&db).unwrap().query_row("SELECT proposal_json FROM local_projects", [], |row| row.get(0)).unwrap();
        assert_eq!(kept, large);
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Issue 519 review, repair 1, as the store sees Open State: a project with
    /// a stored proposal, a saved model state of it, the state read back
    /// (Open State reads it), then the save in place of the state's model with
    /// the keep member against the base the session opened: the stored
    /// proposal's text is byte identical.
    #[test]
    fn a_save_after_open_state_keeps_the_stored_proposal_text() {
        use crate::model_states::{labels_from_value, read_state_in_store, save_state_in_store, SaveModelStateRequest, StateWriteHooks};
        let root = std::env::temp_dir().join(format!(
            "keep-proposal-open-state-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let golden: Value = serde_json::from_str(include_str!("../../../../fixtures/model_document/desktop_emitted.json")).unwrap();
        let model = golden["entries"].as_array().unwrap().last().unwrap()["document"].clone();
        let project_id = model["project"]["id"].as_str().unwrap().to_string();
        let odd = "{ \"zeta\" : 1.0,\n  \"alpha\": [ -0, 9007199254740993, {\"b\":2,\"a\":1} ],\n \"proposal_id\":\"proposal:odd\" }";
        let db = root.join("open-state.sqlite");
        let (mut connection, _) = open_project_store(&db).unwrap();
        upsert_project(&mut connection, &project_id, "Invented keep", &model, &json!([]), &Value::Null, &Value::Null, &Value::Null, &Value::Null, &Value::Null, &json!({"value": "base"})).unwrap();
        connection.execute("UPDATE local_projects SET proposal_json = ?1", params![odd]).unwrap();
        drop(connection);
        let model_canonical = open_pipe_stress_operation_applier::canonical_json(&model);
        let state = save_state_in_store(&db, SaveModelStateRequest {
            project_id: project_id.clone(),
            expected_base: "base".to_string(),
            model_hash: format!("sha256:{}", open_pipe_stress_operation_applier::sha256_hex(&model_canonical)),
            model_canonical,
            state_kind: "design_snapshot".to_string(),
            parent_state_id: None,
            labels: labels_from_value(json!({ "state_name": "Invented state" })).unwrap(),
        }, &StateWriteHooks {
            allocate: &|| -> Result<(String, i64), String> { Ok(("0123456789abcdef0123456789abcdef".to_string(), 1_793_000_000_000)) },
            between_rows: &|_: &rusqlite::Transaction<'_>| -> Result<(), String> { Ok(()) },
        }).unwrap().state;
        let opened = read_state_in_store(&db, &project_id, &state.state_id).unwrap();
        let request = SaveLocalProjectRequest::from_value(json!({
            "project_id": project_id, "project_name": "Invented keep", "model": opened.model,
            "model_hash": computed_model_hash(&opened.model, &project_id), "expected_base": "base"
        })).unwrap();
        save_project_in_store_keeping(db.clone(), request, Some(json!(true)), &stored_read::UnmeteredReadMemory).unwrap();
        let kept: String = Connection::open(&db).unwrap().query_row("SELECT proposal_json FROM local_projects", [], |row| row.get(0)).unwrap();
        assert_eq!(kept, odd, "byte identical");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// W-13 §5.4 (S2): a desktop-emitted document carrying every model-data
    /// member goes through Save Local Project and back with equal content and
    /// model hash; an edit (create a line) saved in place and its undo (the
    /// inverse operation) saved again return the original document and hash.
    /// Save refuses a document with a blocking validator finding, by name, and
    /// leaves the stored bytes as they were.
    #[test]
    fn save_local_project_round_trips_every_slot_and_refuses_malformed_slots() {
        let root = std::env::temp_dir().join(format!(
            "ops-slot-save-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let db = root.join("isolated.sqlite");
        let golden: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/model_document/desktop_emitted.json"
        )).unwrap();
        let model = golden["entries"].as_array().unwrap().last().unwrap()["document"].clone();
        for slot in ["lines", "unresolved_assumptions", "constraints", "equipment_interfaces", "rule_pack_refs"] {
            assert!(model[slot].as_array().is_some_and(|items| !items.is_empty()), "{slot}");
        }
        // W-17: the round trip carries one library-applied entity.
        assert!(model["materials"].as_array().unwrap().iter().any(|m| m.pointer("/provenance_record/library_ref/library_version").is_some()));
        let project_id = model["project"]["id"].as_str().unwrap().to_string();
        let save = |model: &Value, confirmed: Option<String>| save_project_in_store(db.clone(), SaveLocalProjectRequest::from_value(json!({
            "project_id": project_id, "project_name": "Invented slots", "model": model,
            "model_hash": computed_model_hash(model, &project_id), "confirmed_revision": confirmed
        })).unwrap());
        let confirmed = || {
            let (connection, _) = open_project_store(&db).unwrap();
            let entry = stored_project_entry(&connection, &project_id).unwrap().unwrap();
            Some(stored_revision(&connection, &entry).unwrap())
        };

        save(&model, None).expect("an every-slot document saves");
        let opened = open_project_in_store(db.clone(), Some(&project_id)).unwrap().unwrap();
        assert_eq!(opened.model, model);
        assert_eq!(hash_value_string(&opened.model_hash), model_payload_hash(&model));

        let line = json!({"id": "line:L-900", "label": "Invented line", "pipe_refs": []});
        let intent = |kind: &str, change_kind: &str, before: String, after: String| json!({
            "operation_id": format!("operation:{change_kind}"), "operation_kind": kind, "operation_status": "proposed",
            "author_type": "user", "target": {"object_type": "Line", "ref": "line:L-900"},
            "change": {"change_id": format!("change:{change_kind}"), "change_kind": change_kind, "field_label": "Line",
                "field_path": "lines", "before": before, "after": after, "unit": "none", "dimension": "dimensionless",
                "source_note": "invented"},
            "validation": {"schema_validation": "not_run", "constraint_validation": "not_run", "unit_validation": "not_run",
                "diff_preview_status": "not_generated", "application_status": "not_applied"},
            "audit_boundary": {"mutation_route": "structured_operations_only", "direct_model_mutation_allowed": false,
                "requires_user_acceptance": true, "mutates_accepted_model_state": false},
            "professional_boundary": {"human_review_required": true, "software_makes_compliance_claim": false,
                "software_makes_certification_claim": false, "software_makes_sealing_claim": false,
                "software_makes_approval_claim": false, "software_makes_authentication_claim": false},
            "rationale": "invented"
        });
        let canonical = open_pipe_stress_operation_applier::canonical_json;
        let edited = open_pipe_stress_operation_applier::apply_operation(&opened.model,
            &intent("create", "create_line", "not_present".into(), canonical(&line)), None)
            .applied_model.expect("create_line applies");
        save(&edited, confirmed()).expect("the edit saves in place");
        let reopened = open_project_in_store(db.clone(), Some(&project_id)).unwrap().unwrap();
        assert_eq!(reopened.model, edited);
        let undone = open_pipe_stress_operation_applier::apply_operation(&reopened.model,
            &intent("delete", "delete_line", canonical(&line), "not_present".into()), None)
            .applied_model.expect("the inverse applies");
        save(&undone, confirmed()).expect("the undo saves in place");
        let restored = open_project_in_store(db.clone(), Some(&project_id)).unwrap().unwrap();
        assert_eq!(restored.model, model);
        assert_eq!(model_payload_hash(&restored.model), model_payload_hash(&model));

        let mut malformed = model.clone();
        malformed["lines"][0]["pipe_refs"] = json!(["pipe:P-absent"]);
        let error = save(&malformed, confirmed()).expect_err("save refuses a malformed slot");
        assert!(error.contains("MODEL-LINE-PIPE-MISSING at lines[0].pipe_refs[0]"), "{error}");
        let still = open_project_in_store(db.clone(), Some(&project_id)).unwrap().unwrap();
        assert_eq!(still.model, model, "the stored bytes are untouched");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_current_document_persists_with_its_raw_received_claims() {
        let mut connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        apply_store_migrations(&connection).expect("store migrations apply");
        let model = json!({ "schema_version": open_pipe_stress_product_physics::MODEL_SCHEMA_VERSION, "project": { "id": "project:unchanged-history", "name": "Unchanged History" } });
        let raw_model_claim = json!(["received", { "algorithm": "sha512" }]);
        let raw_envelope_claim = json!("received-malformed-envelope");
        let status = check_model_document_for_persist(&model).expect("current document persists");
        assert_eq!(status.status, "current");
        upsert_project(
            &mut connection,
            "project:unchanged-history",
            "Unchanged History",
            &model,
            &json!([]),
            &Value::Null,
            &Value::Null,
            &json!("malformed-received-result"),
            &json!(["malformed-received-analysis"]),
            &raw_model_claim,
            &raw_envelope_claim,
        )
        .expect("current row persists");
        let loaded = load_project(&connection, Some("project:unchanged-history")).unwrap().unwrap();
        assert_eq!(loaded.model, model);
        assert_eq!(loaded.model_hash, raw_model_claim);
        assert_eq!(loaded.project_envelope_hash, raw_envelope_claim);
    }

    #[test]
    fn validate_model_operation_command_blocks_stale_intent_without_mutation() {
        let model =
            read_fixture("invented_demo_model.json").expect("bundled preview model loads");
        let intent = fixture_inspector_intent("123", "195000000000");
        let outcome =
            validate_model_operation_value(model, intent, None).expect("command returns outcome");

        assert_eq!(outcome["validation"]["application_status"], "not_applied");
        assert_eq!(
            outcome["validation"]["before_state_validation"],
            "blocked_stale"
        );
        assert!(outcome["applied_model"].is_null());
        let codes: Vec<&str> = outcome["diagnostics"]
            .as_array()
            .expect("diagnostics array")
            .iter()
            .filter_map(|item| item["code"].as_str())
            .collect();
        assert!(codes.contains(&"OP-STALE-BEFORE-VALUE"));
    }

    fn example_rule_pack_document() -> Value {
        let cwd = std::env::current_dir().expect("cwd");
        let candidates = [
            cwd.join("../../examples/rule_packs/invented_demo.yaml"),
            cwd.join("../../../examples/rule_packs/invented_demo.yaml"),
            cwd.join("examples/rule_packs/invented_demo.yaml"),
        ];
        let path = candidates
            .into_iter()
            .find(|path| path.exists())
            .expect("invented example rule pack found");
        let raw = fs::read_to_string(path).expect("example rule pack readable");
        serde_json::from_str(&raw).expect("example rule pack is strict JSON")
    }

    fn demo_solved_envelope(actual: f64) -> Value {
        demo_solved_envelope_with_unit(actual, "demo_unit")
    }

    /// An invented solved envelope with the demo row on both of the demo
    /// pack's required load cases (`load:L-100`, `load:L-200`), same value.
    fn demo_solved_envelope_with_unit(actual: f64, unit: &str) -> Value {
        demo_solved_envelope_by_case(actual, actual, unit)
    }

    fn demo_solved_envelope_by_case(first: f64, second: f64, unit: &str) -> Value {
        json!({
            "status": {
                "mechanics": "MECHANICS_SOLVED",
                "rule_check": "RULE_INPUTS_INCOMPLETE"
            },
            "results": [
                {
                    "id": "result:stress:demo",
                    "kind": "stress",
                    "value": first,
                    "unit": unit,
                    "entity_ref": "pipe:demo",
                    "basis_ref": {"ref_type": "load_case", "ref_id": "load:L-100"}
                },
                {
                    "id": "result:loadcase:load-L-200:stress:demo",
                    "kind": "stress",
                    "value": second,
                    "unit": unit,
                    "entity_ref": "pipe:demo",
                    "basis_ref": {"ref_type": "load_case", "ref_id": "load:L-200"}
                }
            ]
        })
    }

    /// The invented model the demo envelopes answer: the demo pack's two
    /// required load cases and one combination.
    fn demo_rule_model() -> Value {
        json!({
            "project": {"id": "project:invented-rule-demo"},
            "load_cases": [{"id": "load:L-100"}, {"id": "load:L-200"}],
            "combinations": [{"id": "combination:C-OPER-ALT"}]
        })
    }

    /// The demo pack with a selector naming the demo envelope's row (the
    /// committed demo names the invented kind `invented_demo_quantity`, which
    /// no producer publishes, so it always refuses), re-stamped.
    fn runnable_demo_pack() -> Value {
        let mut pack = example_rule_pack_document();
        pack["required_inputs"][0]["solver_result_ref"] =
            json!({"result_kind": "stress", "entity_ref": "pipe:demo"});
        restamp(pack)
    }

    fn restamp(mut pack: Value) -> Value {
        let computed =
            rule_pack_document::compute_rule_pack_checksum(&pack).expect("checksum recomputes");
        pack["checksums"]["rule_pack_checksum"]["value"] = json!(computed.value);
        pack
    }

    fn demo_supplied_values() -> Value {
        json!([
            { "ref_id": "demo_limit_quantity", "value": 100.0, "unit": "demo_unit", "dimension": "stress" },
            { "ref_id": "demo_limit_slot", "value": 1.0, "unit": "ratio", "dimension": "dimensionless" }
        ])
    }

    fn demo_supplied_values_with_stress_unit(value: f64, unit: &str) -> Value {
        json!([
            { "ref_id": "demo_limit_quantity", "value": value, "unit": unit, "dimension": "stress" },
            { "ref_id": "demo_limit_slot", "value": 1.0, "unit": "ratio", "dimension": "dimensionless" }
        ])
    }

    fn example_rule_pack_with_stress_unit(unit: &str) -> Value {
        let mut pack = runnable_demo_pack();
        pack["required_inputs"][0]["quantity_intent"]["unit_ref"] = json!(unit);
        pack["required_inputs"][1]["quantity_intent"]["unit_ref"] = json!(unit);
        let computed =
            rule_pack_document::compute_rule_pack_checksum(&pack).expect("checksum recomputes");
        pack["checksums"]["rule_pack_checksum"]["value"] = json!(computed.value);
        pack
    }

    #[test]
    fn run_rule_checks_command_passing_demo_reports_user_rule_checked() {
        let outcome = run_rule_checks_core(
            runnable_demo_pack(),
            &demo_rule_model(),
            demo_solved_envelope(50.0),
            None,
            Some(demo_supplied_values()),
            None,
        )
        .expect("rule checks run");
        assert_eq!(outcome["aggregate_status"], json!("USER_RULE_CHECKED"));
        assert_eq!(outcome["rule_pack_id"], json!("invented_demo_rule_pack"));
        assert_eq!(outcome["checks"][0]["status"], json!("USER_RULE_CHECKED"));
        assert_eq!(outcome["checks"][0]["computed_value"]["value"], json!(0.5));
    }

    #[test]
    fn run_rule_checks_command_normalizes_compatible_rule_check_units() {
        let outcome = run_rule_checks_core(
            example_rule_pack_with_stress_unit("Pa"),
            &demo_rule_model(),
            demo_solved_envelope_with_unit(0.05, "MPa"),
            None,
            Some(demo_supplied_values_with_stress_unit(100.0, "kPa")),
            None,
        )
        .expect("rule checks run");

        assert_eq!(outcome["aggregate_status"], json!("USER_RULE_CHECKED"));
        assert_eq!(outcome["checks"][0]["computed_value"]["value"], json!(0.5));
        let bound_inputs = outcome["checks"][0]["bound_inputs"]
            .as_array()
            .expect("bound inputs");
        let actual = bound_inputs
            .iter()
            .find(|binding| binding["input_id"] == json!("demo_actual_quantity"))
            .expect("actual input");
        assert_eq!(actual["value"], json!(50_000.0));
        assert_eq!(actual["unit"], json!("Pa"));
        let limit = bound_inputs
            .iter()
            .find(|binding| binding["input_id"] == json!("demo_limit_quantity"))
            .expect("limit input");
        assert_eq!(limit["value"], json!(100_000.0));
        assert_eq!(limit["unit"], json!("Pa"));
    }

    #[test]
    fn run_rule_checks_command_failing_case_reports_user_rule_failed() {
        let outcome = run_rule_checks_core(
            runnable_demo_pack(),
            &demo_rule_model(),
            demo_solved_envelope(150.0),
            None,
            Some(demo_supplied_values()),
            None,
        )
        .expect("rule checks run");
        assert_eq!(outcome["aggregate_status"], json!("USER_RULE_FAILED"));
        assert_eq!(outcome["checks"][0]["status"], json!("USER_RULE_FAILED"));
    }

    #[test]
    fn run_rule_checks_command_missing_input_reports_rule_inputs_incomplete() {
        // The committed demo pack's selector names the invented kind
        // `invented_demo_quantity`, which no producer publishes: on each basis
        // the solver_result input matches no row and stays unsupplied (§4).
        let outcome = run_rule_checks_core(
            example_rule_pack_document(),
            &demo_rule_model(),
            demo_solved_envelope(50.0),
            None,
            Some(demo_supplied_values()),
            None,
        )
        .expect("rule checks run");
        assert_eq!(outcome["aggregate_status"], json!("RULE_INPUTS_INCOMPLETE"));
        let checks = outcome["checks"].as_array().expect("outcomes");
        assert_eq!(checks.len(), 2);
        for (check, case) in checks.iter().zip(["load:L-100", "load:L-200"]) {
            assert_eq!(check["basis_ref"], json!({"ref_type": "load_case", "ref_id": case}));
            assert_eq!(check["status"], json!("RULE_INPUTS_INCOMPLETE"));
            assert!(check["computed_value"].is_null());
            assert!(check["completeness_findings"].as_array().unwrap().iter().any(|finding|
                finding["code"] == "RULE_SOLVER_RESULT_ROW_MISSING" && finding["subject_id"] == "demo_actual_quantity"));
        }
    }

    #[test]
    fn run_rule_checks_command_refuses_caller_solver_bindings_by_name() {
        let error = run_rule_checks_core(
            runnable_demo_pack(),
            &demo_rule_model(),
            demo_solved_envelope(50.0),
            Some(json!([{ "input_id": "demo_actual_quantity", "result_id": "result:stress:demo" }])),
            Some(demo_supplied_values()),
            None,
        )
        .unwrap_err();
        assert!(error.starts_with("RULE_CALLER_SOLVER_BINDING_RETIRED"), "{error}");
        // A 0.4.0 pack is refused by its version before any binding is read.
        let mut legacy = runnable_demo_pack();
        legacy["schema_version"] = json!("0.4.0");
        legacy["metadata"]["schema_version"] = json!("0.4.0");
        let outcome = run_rule_checks_core(
            restamp(legacy),
            &demo_rule_model(),
            demo_solved_envelope(50.0),
            Some(json!([{ "input_id": "demo_actual_quantity", "result_id": "result:stress:demo" }])),
            Some(demo_supplied_values()),
            None,
        )
        .expect("a refused pack returns a response");
        assert_eq!(outcome["checks"], json!([]));
        assert_eq!(outcome["aggregate_status"], json!("RULE_INPUTS_INCOMPLETE"));
        let codes: Vec<&str> = outcome["rule_pack_validation"]["document_findings"]
            .as_array()
            .expect("findings")
            .iter()
            .filter_map(|finding| finding["code"].as_str())
            .collect();
        assert!(codes.contains(&"RULE_PACK_SCHEMA_VERSION_UNSUPPORTED"), "{outcome}");
    }

    #[test]
    fn run_rule_checks_command_rejects_blocking_invalid_pack() {
        let outcome = run_rule_checks_core(
            json!({ "not": "a valid rule pack" }),
            &demo_rule_model(),
            demo_solved_envelope(50.0),
            None,
            Some(demo_supplied_values()),
            None,
        )
        .expect("command returns");
        assert_eq!(outcome["aggregate_status"], json!("RULE_INPUTS_INCOMPLETE"));
    }

    /// PR #1629 review r1 finding 2: the runnable demo pack reaches
    /// USER_RULE_CHECKED; the same pack with a required member of a new record
    /// removed (checksum re-stamped) is refused with no outcome, by its named
    /// blocking finding (rule_pack_document `format_findings`).
    #[test]
    fn run_rule_checks_command_refuses_a_pack_whose_new_records_lack_required_members() {
        for (pointer, code) in [
            ("/required_load_cases/0/name", "RULE_PACK_RECORD_INCOMPLETE"),
            ("/required_load_cases/0/provenance", "RULE_PACK_RECORD_INCOMPLETE"),
            ("/stress_categories/0/name", "RULE_PACK_RECORD_INCOMPLETE"),
            ("/stress_categories/0/provenance", "RULE_PACK_RECORD_INCOMPLETE"),
            ("/stress_categories/0/provenance/source_license", "RULE_PACK_PROVENANCE_INCOMPLETE"),
            ("/required_load_cases/1/provenance/review_status", "RULE_PACK_PROVENANCE_INCOMPLETE"),
        ] {
            let mut pack = runnable_demo_pack();
            let (parent, member) = pointer.rsplit_once('/').unwrap();
            pack.pointer_mut(parent)
                .and_then(Value::as_object_mut)
                .and_then(|object| object.remove(member))
                .unwrap_or_else(|| panic!("{pointer} is in the demo pack"));
            let outcome = run_rule_checks_core(
                restamp(pack),
                &demo_rule_model(),
                demo_solved_envelope(50.0),
                None,
                Some(demo_supplied_values()),
                None,
            )
            .expect("a refused pack returns a response");
            assert_eq!(outcome["checks"], json!([]), "{pointer}");
            assert_eq!(outcome["aggregate_status"], json!("RULE_INPUTS_INCOMPLETE"), "{pointer}");
            let codes: Vec<&str> = outcome["rule_pack_validation"]["document_findings"]
                .as_array()
                .expect("findings")
                .iter()
                .filter_map(|finding| finding["code"].as_str())
                .collect();
            assert!(codes.contains(&code), "{pointer}: {outcome}");
            assert!(!codes.contains(&"CHECKSUM_MISMATCH"), "{pointer}");
        }
    }

    #[test]
    fn run_rule_checks_command_emits_only_status_vocabulary() {
        let outcome = run_rule_checks_core(
            runnable_demo_pack(),
            &demo_rule_model(),
            demo_solved_envelope(50.0),
            None,
            Some(demo_supplied_values()),
            None,
        )
        .expect("rule checks run");
        let serialized = serde_json::to_string(&outcome).expect("serializes");
        for forbidden in [
            "HUMAN_APPROVED_FOR_PROJECT",
            "Certified",
            "Sealed",
            "code_compliant",
        ] {
            assert!(
                !serialized.contains(forbidden),
                "command output must not contain {forbidden}"
            );
        }
    }

    #[test]
    fn local_rule_pack_store_round_trips_documents_per_project() {
        let connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        apply_store_migrations(&connection).expect("store migrations apply");

        let document = example_rule_pack_document();
        let rule_pack_id = rule_pack_id_from_document(&document).expect("example carries an id");
        let (created_at, updated_at) =
            upsert_rule_pack(&connection, "project:test-local", &rule_pack_id, &document)
                .expect("rule pack upserts");
        assert!(created_at > 0);
        assert!(updated_at >= created_at);

        let listed =
            list_rule_packs(&connection, Some("project:test-local")).expect("rule packs list");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].rule_pack_id, rule_pack_id);
        assert_eq!(listed[0].rule_pack_name, "Invented Demonstration Rule Pack");
        assert_eq!(listed[0].storage_mode, "local_sqlite");
        assert_eq!(listed[0].lifecycle_status, "accepted_public_example");

        let other_project =
            list_rule_packs(&connection, Some("project:other")).expect("other project lists");
        assert!(other_project.is_empty());

        let loaded = load_rule_pack(&connection, "project:test-local", &rule_pack_id)
            .expect("rule pack loads")
            .expect("stored row present");
        assert_eq!(loaded.document, document);

        // Update keeps created_at, advances updated_at semantics (same-second
        // updates produce equal stamps; never earlier).
        let (created_again, _updated_again) =
            upsert_rule_pack(&connection, "project:test-local", &rule_pack_id, &document)
                .expect("rule pack re-upserts");
        assert_eq!(created_again, created_at);

        let deleted = delete_rule_pack(&connection, "project:test-local", &rule_pack_id)
            .expect("rule pack deletes");
        assert!(deleted);
        let deleted_again = delete_rule_pack(&connection, "project:test-local", &rule_pack_id)
            .expect("second delete returns");
        assert!(!deleted_again);
    }

    /// Rule-pack format 0.5.0 (DEL-06-01 Design `rule-pack-0.5.0.md` §2.1, §5
    /// "Round trip"): a 0.5.0 pack read back from the store is the same document
    /// in canonical form and its checksum verifies; a stored 0.4.0 pack stays
    /// listed, reads back with the version refusal (its checksum still a
    /// match), and can be deleted. The store schema is unchanged.
    #[test]
    fn local_rule_pack_store_keeps_0_5_0_packs_and_refuses_0_4_0_by_name() {
        let connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        apply_store_migrations(&connection).expect("store migrations apply");
        let current = example_rule_pack_document();
        upsert_rule_pack(&connection, "project:format", "invented_demo_rule_pack", &current).unwrap();
        let loaded = load_rule_pack(&connection, "project:format", "invented_demo_rule_pack").unwrap().unwrap();
        let canonical = open_pipe_stress_operation_applier::canonical_json;
        assert_eq!(canonical(&loaded.document), canonical(&current));
        let validation = rule_pack_validation_value(&loaded.document, false);
        assert_eq!(validation["has_blocking_findings"], json!(false));
        assert_eq!(validation["checksum"]["match_status"], json!("match"));

        let mut legacy = example_rule_pack_document();
        legacy["schema_version"] = json!("0.4.0");
        legacy["metadata"]["schema_version"] = json!("0.4.0");
        legacy["metadata"]["rule_pack_id"] = json!("invented_legacy_pack");
        let legacy = restamp(legacy);
        upsert_rule_pack(&connection, "project:format", "invented_legacy_pack", &legacy).unwrap();
        let listed = list_rule_packs(&connection, Some("project:format")).unwrap();
        assert_eq!(listed.len(), 2);
        let loaded = load_rule_pack(&connection, "project:format", "invented_legacy_pack").unwrap().unwrap();
        let validation = rule_pack_validation_value(&loaded.document, false);
        assert_eq!(validation["has_blocking_findings"], json!(true));
        assert_eq!(validation["checksum"]["match_status"], json!("match"));
        assert!(validation["document_findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| finding["code"] == "RULE_PACK_SCHEMA_VERSION_UNSUPPORTED"));
        assert!(delete_rule_pack(&connection, "project:format", "invented_legacy_pack").unwrap());
        assert_eq!(list_rule_packs(&connection, Some("project:format")).unwrap().len(), 1);
    }

    // --- C3 <-> C4 library-reference wiring (TP-C3C4-LIBREF-001) -------------

    fn material_library_with_allowable() -> Value {
        json!({
            "material_library": { "library_id": "lib:test-materials" },
            "material_records": [
                {
                    "material_id": "mat:demo-steel",
                    "allowables": [
                        {
                            "allowable_id": "allow:Sh",
                            "allowable_kind": "user_rule_allowable",
                            "value": { "magnitude": 100.0, "unit_ref": { "ref_id": "demo_unit" } }
                        }
                    ]
                }
            ]
        })
    }

    fn section_library_with_slots() -> Value {
        // Section value slots carry a plain `unit` string (not `unit_ref`), per
        // the section schema's QuantityValue; values live in `dimensions` and
        // `properties` arrays keyed by `dimension_id` / `property_id`.
        json!({
            "section_library": { "library_id": "lib:test-sections" },
            "section_records": [
                {
                    "section_id": "sec:demo-pipe",
                    "dimensions": [
                        {
                            "dimension_id": "dim:od",
                            "dimension_kind": "outside_diameter",
                            "value": { "magnitude": 168.3, "unit": "mm", "dimension": "outside_diameter" }
                        }
                    ],
                    "properties": [
                        {
                            "property_id": "prop:area",
                            "property_kind": "cross_section_area",
                            "value": { "magnitude": 2300.0, "unit": "mm2", "dimension": "cross_section_area" }
                        }
                    ]
                }
            ]
        })
    }

    fn component_library_with_field() -> Value {
        // Component value slots also carry a plain `unit` string; values live in
        // a `fields` array keyed by `field_id` (per the component schema).
        json!({
            "component_library": { "library_id": "lib:test-components" },
            "component_records": [
                {
                    "component_id": "cmp:demo-bend",
                    "fields": [
                        {
                            "field_id": "fld:sif",
                            "field_kind": "sif_user_value",
                            "value": { "magnitude": 2.5, "unit": "dimensionless", "dimension": "dimensionless" }
                        }
                    ]
                }
            ]
        })
    }

    fn pack_with_library_ref() -> Value {
        pack_with_library_ref_to(json!({
            "library_kind": "material",
            "library_id": "lib:test-materials",
            "record_id": "mat:demo-steel",
            "slot_id": "allow:Sh"
        }))
    }

    fn pack_with_library_ref_to(reference: Value) -> Value {
        let mut pack = runnable_demo_pack();
        // Repoint demo_limit_quantity to a private-library value reference.
        pack["required_inputs"][1]["source_kind"] = json!("private_library_value");
        pack["required_inputs"][1]["library_value_ref"] = reference;
        // Re-stamp the checksum so validation does not block on a stale hash
        // (the checksum covers the document excluding the `checksums` member).
        let computed =
            rule_pack_document::compute_rule_pack_checksum(&pack).expect("checksum recomputes");
        pack["checksums"]["rule_pack_checksum"]["value"] = json!(computed.value);
        pack
    }

    #[test]
    fn extract_library_slot_value_reads_material_allowable() {
        let document = material_library_with_allowable();
        let resolved =
            extract_library_slot_value(&document, "material", "mat:demo-steel", "allow:Sh")
                .expect("material allowable resolves");
        assert_eq!(resolved, (100.0, "demo_unit".to_string()));
        // Unknown record/slot -> None (input then blocks).
        assert!(
            extract_library_slot_value(&document, "material", "mat:absent", "allow:Sh").is_none()
        );
        assert!(extract_library_slot_value(
            &document,
            "material",
            "mat:demo-steel",
            "allow:absent"
        )
        .is_none());
        // A material document has no `section_records`, so a section lookup over
        // it finds nothing -> None (the kind/document mismatch blocks).
        assert!(
            extract_library_slot_value(&document, "section", "mat:demo-steel", "allow:Sh")
                .is_none()
        );
    }

    #[test]
    fn extract_library_slot_value_reads_section_dimension_and_property() {
        let document = section_library_with_slots();
        // A dimension slot resolves with its plain `unit` string.
        assert_eq!(
            extract_library_slot_value(&document, "section", "sec:demo-pipe", "dim:od"),
            Some((168.3, "mm".to_string()))
        );
        // A property slot in the same record resolves too (second slot array).
        assert_eq!(
            extract_library_slot_value(&document, "section", "sec:demo-pipe", "prop:area"),
            Some((2300.0, "mm2".to_string()))
        );
        // Unknown record / slot -> None (input then blocks).
        assert!(extract_library_slot_value(&document, "section", "sec:absent", "dim:od").is_none());
        assert!(
            extract_library_slot_value(&document, "section", "sec:demo-pipe", "dim:absent")
                .is_none()
        );
    }

    #[test]
    fn extract_library_slot_value_reads_component_field() {
        let document = component_library_with_field();
        assert_eq!(
            extract_library_slot_value(&document, "component", "cmp:demo-bend", "fld:sif"),
            Some((2.5, "dimensionless".to_string()))
        );
        assert!(
            extract_library_slot_value(&document, "component", "cmp:absent", "fld:sif").is_none()
        );
        assert!(
            extract_library_slot_value(&document, "component", "cmp:demo-bend", "fld:absent")
                .is_none()
        );
    }

    #[test]
    fn extract_library_slot_value_returns_none_for_unknown_kind() {
        let document = section_library_with_slots();
        assert!(extract_library_slot_value(&document, "TBD", "sec:demo-pipe", "dim:od").is_none());
        assert!(extract_library_slot_value(&document, "", "sec:demo-pipe", "dim:od").is_none());
    }

    #[test]
    fn library_value_ref_resolves_from_local_store() {
        let connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        apply_store_migrations(&connection).expect("store migrations apply");
        upsert_library(
            &connection,
            "project:lib-test",
            "material",
            "lib:test-materials",
            &material_library_with_allowable(),
        )
        .expect("library upserts");

        let bindings = resolve_library_value_bindings_with_connection(
            &connection,
            "project:lib-test",
            &pack_with_library_ref(),
        )
        .expect("resolves");
        let array = bindings.as_array().expect("array");
        assert_eq!(array.len(), 1);
        assert_eq!(array[0]["input_id"], json!("demo_limit_quantity"));
        assert_eq!(array[0]["value"], json!(100.0));
        assert_eq!(array[0]["unit"], json!("demo_unit"));
        assert_eq!(array[0]["library_id"], json!("lib:test-materials"));
    }

    #[test]
    fn library_value_ref_resolves_section_from_local_store() {
        // The resolve path is kind-generic: a section reference resolves a
        // section property slot (plain `unit` string) from the same store.
        let connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        apply_store_migrations(&connection).expect("store migrations apply");
        upsert_library(
            &connection,
            "project:lib-test",
            "section",
            "lib:test-sections",
            &section_library_with_slots(),
        )
        .expect("library upserts");

        let pack = pack_with_library_ref_to(json!({
            "library_kind": "section",
            "library_id": "lib:test-sections",
            "record_id": "sec:demo-pipe",
            "slot_id": "prop:area"
        }));
        let bindings =
            resolve_library_value_bindings_with_connection(&connection, "project:lib-test", &pack)
                .expect("resolves");
        let array = bindings.as_array().expect("array");
        assert_eq!(array.len(), 1);
        assert_eq!(array[0]["input_id"], json!("demo_limit_quantity"));
        assert_eq!(array[0]["value"], json!(2300.0));
        assert_eq!(array[0]["unit"], json!("mm2"));
        assert_eq!(array[0]["library_kind"], json!("section"));
        assert_eq!(array[0]["library_id"], json!("lib:test-sections"));
        assert_eq!(array[0]["slot_id"], json!("prop:area"));
    }

    #[test]
    fn library_value_ref_without_stored_library_resolves_to_no_binding() {
        let connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        apply_store_migrations(&connection).expect("store migrations apply");
        // No library saved -> reference cannot resolve -> no binding (blocks).
        let bindings = resolve_library_value_bindings_with_connection(
            &connection,
            "project:lib-test",
            &pack_with_library_ref(),
        )
        .expect("resolves");
        assert!(bindings.as_array().expect("array").is_empty());
    }

    #[test]
    fn run_rule_checks_core_threads_library_binding_to_user_rule_checked() {
        // actual 50 / library limit 100 = 0.5 <= ratio_limit 1.0 -> pass.
        let library_bindings = json!([{
            "input_id": "demo_limit_quantity",
            "value": 100.0,
            "unit": "demo_unit",
            "library_kind": "material",
            "library_id": "lib:test-materials",
            "record_id": "mat:demo-steel",
            "slot_id": "allow:Sh"
        }]);
        let outcome = run_rule_checks_core(
            pack_with_library_ref(),
            &demo_rule_model(),
            demo_solved_envelope(50.0),
            None,
            Some(demo_supplied_values()),
            Some(library_bindings),
        )
        .expect("rule checks run");
        assert_eq!(outcome["aggregate_status"], json!("USER_RULE_CHECKED"));
        let bound = outcome["checks"][0]["bound_inputs"]
            .as_array()
            .expect("bound inputs")
            .iter()
            .find(|binding| binding["input_id"] == json!("demo_limit_quantity"))
            .expect("library-sourced input present");
        assert_eq!(bound["supplied"], json!(true));
        assert!(bound["note"]
            .as_str()
            .expect("note")
            .contains("private library"));
    }

    #[test]
    fn run_rule_checks_core_without_library_binding_blocks_library_input() {
        // private_library_value input with no resolved binding -> blocks (never
        // a silent pass).
        let outcome = run_rule_checks_core(
            pack_with_library_ref(),
            &demo_rule_model(),
            demo_solved_envelope(50.0),
            None,
            Some(demo_supplied_values()),
            None,
        )
        .expect("rule checks run");
        assert_eq!(outcome["aggregate_status"], json!("RULE_INPUTS_INCOMPLETE"));
    }

    #[test]
    fn run_rule_checks_core_binds_each_basis_by_the_pack_selector() {
        // §2.5, §2.7: the pack's own selector binds the demo row on each of the
        // two required load cases; values differ by case, so the check passes on
        // load:L-100 (40 / 100 = 0.4) and fails on load:L-200 (150 / 100 = 1.5),
        // and the pack fails.
        let outcome = run_rule_checks_core(
            runnable_demo_pack(),
            &demo_rule_model(),
            demo_solved_envelope_by_case(40.0, 150.0, "demo_unit"),
            None,
            Some(demo_supplied_values()),
            None,
        )
        .expect("rule checks run");
        assert_eq!(outcome["aggregate_status"], json!("USER_RULE_FAILED"));
        let checks = outcome["checks"].as_array().expect("outcomes");
        assert_eq!(checks.len(), 2);
        let expected = [
            ("load:L-100", "USER_RULE_CHECKED", 0.4, "result:stress:demo"),
            ("load:L-200", "USER_RULE_FAILED", 1.5, "result:loadcase:load-L-200:stress:demo"),
        ];
        for (check, (case, status, ratio, row)) in checks.iter().zip(expected) {
            assert_eq!(check["check_id"], json!("demo_training_check"));
            assert_eq!(check["category_ref"], json!("demo_category_a"));
            assert_eq!(check["basis_ref"], json!({"ref_type": "load_case", "ref_id": case}));
            assert_eq!(check["status"], json!(status));
            assert_eq!(check["computed_value"]["value"], json!(ratio));
            let bound = check["bound_inputs"]
                .as_array()
                .expect("bound inputs")
                .iter()
                .find(|binding| binding["input_id"] == json!("demo_actual_quantity"))
                .expect("solver-sourced input present");
            assert_eq!(bound["supplied"], json!(true));
            assert_eq!(bound["result_id"], json!(row));
        }
    }

    /// §5 (numerical meaning): a single-basis 0.5.0 pack gives the same computed
    /// value and status as the same check bound by row id before the change.
    /// Pinned from the pre-change runner (38e5b73d5b `run_rule_checks`, the 0.4.0
    /// demo pack with MPa units and a `SolverResultBinding` naming this row by
    /// id; limit 7.3 MPa, ratio limit 1.0): computed 0.62266500622665 (bits
    /// 0x3fe3ecdf29c36d59), bound actual 4.545454545454545 MPa (bits
    /// 0x40122e8ba2e8ba2e), USER_RULE_CHECKED.
    #[test]
    fn run_rule_checks_core_single_basis_matches_the_pre_change_row_id_binding() {
        let envelope = exact_rule_fixture("fixtures/results/pressure_connected_mechanics_dense.json");
        let mut pack = runnable_demo_pack();
        pack["required_inputs"][0]["quantity_intent"]["unit_ref"] = json!("MPa");
        pack["required_inputs"][1]["quantity_intent"]["unit_ref"] = json!("MPa");
        pack["required_inputs"][0]["solver_result_ref"] = json!({
            "result_kind": "pipe_axial_membrane_stress_v2", "entity_ref": "pipe:fixture-span",
            "location": "end_i", "component": "axial_membrane_stress", "section_basis": "reduced_section"
        });
        pack["required_load_cases"] = json!([{
            "required_load_case_id": "invented_closed_pressure", "name": "Invented closed pressure case",
            "basis_ref": {"ref_type": "load_case", "ref_id": "case:closed-pressure"},
            "provenance": pack["provenance"].clone()
        }]);
        pack["load_case_mappings"][0]["required_load_case_refs"] =
            json!([{"ref_id": "invented_closed_pressure", "ref_type": "required_load_case"}]);
        let pack = restamp(pack);
        let model = json!({"load_cases": [{"id": "case:closed-pressure"}], "combinations": []});
        let outcome = run_rule_checks_core(
            pack,
            &model,
            envelope,
            None,
            Some(json!([
                { "ref_id": "demo_limit_quantity", "value": 7.3, "unit": "MPa", "dimension": "stress" },
                { "ref_id": "demo_limit_slot", "value": 1.0, "unit": "ratio", "dimension": "dimensionless" }
            ])),
            None,
        )
        .expect("rule checks run");
        assert!(outcome.get("rule_pack_validation").is_none(), "{outcome}");
        let checks = outcome["checks"].as_array().expect("outcomes");
        assert_eq!(checks.len(), 1);
        assert_eq!(checks[0]["status"], json!("USER_RULE_CHECKED"));
        assert_eq!(checks[0]["computed_value"]["value"].as_f64().unwrap().to_bits(), 0x3fe3ecdf29c36d59);
        let bound = checks[0]["bound_inputs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|binding| binding["input_id"] == "demo_actual_quantity")
            .unwrap();
        assert_eq!(bound["value"].as_f64().unwrap().to_bits(), 0x40122e8ba2e8ba2e);
        assert_eq!(
            bound["result_id"],
            json!("result:pressure-exact:20:case:closed-pressure:17:pipe:fixture-span:end_i:axial_membrane_stress:reduced_section")
        );
    }

    #[test]
    fn run_rule_checks_core_required_load_case_missing_or_unsolved_is_incomplete_on_that_basis_only() {
        // §2.6: load:L-200 absent from the model, then present but unsolved.
        let mut model = demo_rule_model();
        model["load_cases"] = json!([{"id": "load:L-100"}]);
        let mut unsolved = demo_solved_envelope(50.0);
        unsolved["results"].as_array_mut().unwrap().pop();
        for (model, envelope, code) in [
            (model, demo_solved_envelope(50.0), "RULE_REQUIRED_LOAD_CASE_MISSING"),
            (demo_rule_model(), unsolved, "RULE_REQUIRED_LOAD_CASE_UNSOLVED"),
        ] {
            let outcome = run_rule_checks_core(
                runnable_demo_pack(),
                &model,
                envelope,
                None,
                Some(demo_supplied_values()),
                None,
            )
            .expect("rule checks run");
            assert_eq!(outcome["aggregate_status"], json!("RULE_INPUTS_INCOMPLETE"), "{code}");
            let checks = outcome["checks"].as_array().expect("outcomes");
            assert_eq!(checks[0]["status"], json!("USER_RULE_CHECKED"), "{code}");
            assert_eq!(checks[0]["computed_value"]["value"], json!(0.5), "{code}");
            assert_eq!(checks[1]["basis_ref"]["ref_id"], json!("load:L-200"), "{code}");
            assert_eq!(checks[1]["status"], json!("RULE_INPUTS_INCOMPLETE"), "{code}");
            assert!(checks[1]["computed_value"].is_null(), "{code}");
            let finding = &checks[1]["completeness_findings"][0];
            assert_eq!(finding["code"], json!(code));
            assert_eq!(finding["subject_id"], json!("demo_required_case_2"));
        }
    }

    #[test]
    fn validate_rule_pack_command_reports_example_pack_clean_and_draft_findings() {
        let document = example_rule_pack_document();
        let outcome = validate_rule_pack_value(document, Some(true)).expect("validation runs");
        assert_eq!(outcome["has_blocking_findings"], json!(false));
        assert_eq!(outcome["checksum"]["match_status"], json!("match"));
        assert_eq!(outcome["grammar_version_supported"], json!(true));
        assert_eq!(outcome["publicly_exportable"], json!(true));
        assert_eq!(outcome["formulas"][0]["decode_status"], json!("decoded"));
        let notice = outcome["professional_boundary_notice"]
            .as_str()
            .expect("notice present");
        assert!(notice.contains(
            "Document validation results are engineering decision-support information \
             computed from user-supplied rule-pack content."
        ));
        assert!(notice.contains("Human review remains required."));

        // A draft missing its grammar_version is a blocking software finding
        // (never best-effort), but the document remains a valid draft shape.
        let mut draft = example_rule_pack_document();
        draft
            .as_object_mut()
            .expect("object")
            .remove("grammar_version");
        let draft_outcome = validate_rule_pack_value(draft, None).expect("draft validation runs");
        assert_eq!(draft_outcome["has_blocking_findings"], json!(true));
        let codes: Vec<&str> = draft_outcome["document_findings"]
            .as_array()
            .expect("document findings array")
            .iter()
            .filter_map(|finding| finding["code"].as_str())
            .collect();
        assert!(codes.contains(&"MISSING_GRAMMAR_VERSION"));
    }

    /// W-17 (DEL-06-02 `Design/rule-pack-unit-check.md` §4): the example
    /// pack with a second check whose formula subtracts quantities in two
    /// different units (and a second required input for it).
    fn example_rule_pack_with_unit_inconsistent_check(other_unit: &str, restamp: bool) -> Value {
        let mut pack = runnable_demo_pack();
        let mut other_input = pack["required_inputs"][1].clone();
        other_input["input_id"] = json!("demo_other_quantity");
        other_input["quantity_intent"]["unit_ref"] = json!(other_unit);
        pack["required_inputs"]
            .as_array_mut()
            .expect("required inputs")
            .push(other_input);
        let mut formula = pack["formula_declarations"][0].clone();
        formula["formula_id"] = json!("demo_mismatch_expression");
        formula["declaration_payload"]["expression_ast"] = json!({
            "node": "binary",
            "operator": "subtract",
            "left": {"node": "variable_ref", "variable_id": "demo_actual_quantity"},
            "right": {"node": "variable_ref", "variable_id": "demo_other_quantity"}
        });
        formula["input_refs"] = json!([
            {"ref_id": "demo_actual_quantity", "ref_type": "required_input"},
            {"ref_id": "demo_other_quantity", "ref_type": "required_input"}
        ]);
        pack["formula_declarations"]
            .as_array_mut()
            .expect("formulas")
            .push(formula);
        let mut check = pack["check_definitions"][0].clone();
        check["check_id"] = json!("demo_inconsistent_check");
        check["formula_ref"]["ref_id"] = json!("demo_mismatch_expression");
        check["required_input_refs"] = json!([
            {"ref_id": "demo_actual_quantity", "ref_type": "required_input"},
            {"ref_id": "demo_other_quantity", "ref_type": "required_input"}
        ]);
        pack["check_definitions"]
            .as_array_mut()
            .expect("checks")
            .push(check);
        if restamp {
            let computed =
                rule_pack_document::compute_rule_pack_checksum(&pack).expect("checksum recomputes");
            pack["checksums"]["rule_pack_checksum"]["value"] = json!(computed.value);
        }
        pack
    }

    #[test]
    fn run_rule_checks_core_runs_other_checks_when_one_is_unit_inconsistent() {
        let pack = example_rule_pack_with_unit_inconsistent_check("other_demo_unit", true);
        let validation =
            validate_rule_pack_value(pack.clone(), None).expect("validation runs");
        assert_eq!(validation["has_blocking_findings"], json!(false));
        assert_eq!(validation["unit_check"]["status"], json!("findings"));
        assert_eq!(
            validation["unit_check"]["checks"][0]["status"],
            json!("consistent")
        );
        let inconsistent = &validation["unit_check"]["checks"][1];
        assert_eq!(inconsistent["check_id"], json!("demo_inconsistent_check"));
        assert_eq!(inconsistent["status"], json!("findings"));
        assert_eq!(inconsistent["findings"][0]["code"], json!("UnitMismatch"));
        assert_eq!(inconsistent["findings"][0]["subject"], json!("add_subtract"));
        assert_eq!(inconsistent["findings"][0]["severity"], json!("blocking"));

        let mut supplied = demo_supplied_values();
        supplied.as_array_mut().expect("supplied").push(json!({
            "ref_id": "demo_other_quantity",
            "value": 10.0,
            "unit": "other_demo_unit",
            "dimension": "stress"
        }));
        let outcome = run_rule_checks_core(
            pack,
            &demo_rule_model(),
            demo_solved_envelope(50.0),
            None,
            Some(supplied),
            None,
        )
        .expect("rule checks run");
        assert!(outcome.get("rule_pack_validation").is_none());
        assert_eq!(outcome["checks"][0]["check_id"], json!("demo_training_check"));
        assert_eq!(outcome["checks"][0]["status"], json!("USER_RULE_CHECKED"));
        assert_eq!(outcome["checks"][2]["check_id"], json!("demo_inconsistent_check"));
        assert_eq!(outcome["checks"][2]["status"], json!("RULE_INPUTS_INCOMPLETE"));
        let runtime: Vec<(&str, &str)> = outcome["checks"][2]["evaluator_findings"]
            .as_array()
            .expect("evaluator findings")
            .iter()
            .map(|finding| {
                (
                    finding["code"].as_str().unwrap_or_default(),
                    finding["subject_id"].as_str().unwrap_or_default(),
                )
            })
            .collect();
        assert_eq!(runtime, vec![("UnitMismatch", "add_subtract")]);
    }

    #[test]
    fn unit_check_private_tokens_reach_validation_but_never_a_blocked_run_response() {
        // Adversarial private strings as a unit token and as a value-slot id.
        const PRIVATE_UNIT: &str = "PRIVATE-UNIT-7f3a<script>\"'";
        const PRIVATE_SLOT: &str = "PRIVATE-SLOT-91c2</div>";
        let mut pack = example_rule_pack_with_unit_inconsistent_check(PRIVATE_UNIT, false);
        pack["check_definitions"][0]["value_slot_refs"]
            .as_array_mut()
            .expect("slot refs")
            .push(json!({"ref_id": PRIVATE_SLOT, "ref_type": "value_slot"}));

        let validation = validate_rule_pack_value(pack.clone(), None).expect("validation runs");
        let unit_check = serde_json::to_string(&validation["unit_check"]).expect("serializes");
        assert!(
            unit_check.contains("PRIVATE-UNIT-7f3a<script>"),
            "{unit_check}"
        );
        assert!(unit_check.contains("PRIVATE-SLOT-91c2</div>"), "{unit_check}");
        // The checksum was not restamped, so validation blocks the run.
        assert_eq!(validation["has_blocking_findings"], json!(true));

        let outcome = run_rule_checks_core(
            pack,
            &demo_rule_model(),
            demo_solved_envelope(50.0),
            None,
            Some(demo_supplied_values()),
            None,
        )
        .expect("blocked run returns a response");
        assert_eq!(outcome["aggregate_status"], json!("RULE_INPUTS_INCOMPLETE"));
        assert_eq!(outcome["checks"], json!([]));
        let embedded = &outcome["rule_pack_validation"];
        assert!(embedded.is_object(), "{outcome}");
        assert_eq!(embedded["has_blocking_findings"], json!(true));
        assert!(embedded.get("unit_check").is_none(), "{embedded}");
        let response = serde_json::to_string(&outcome).expect("serializes");
        assert!(!response.contains("PRIVATE-"), "{response}");
        assert!(!response.contains("unit_check"), "{response}");
    }

    #[test]
    fn compute_rule_pack_document_checksum_command_matches_stamped_example_value() {
        let document = example_rule_pack_document();
        let stamped = document
            .pointer("/checksums/rule_pack_checksum/value")
            .and_then(Value::as_str)
            .expect("stamped value present")
            .to_string();
        let computed = compute_rule_pack_document_checksum_value(document).expect("checksum computes");
        assert_eq!(computed["value"], json!(stamped));
        assert_eq!(computed["payload_excludes"], json!(["checksums"]));
        assert_eq!(computed["grammar_version_bound"], json!(true));
        assert_eq!(
            computed["basis"],
            json!("rfc8785_jcs_sha256_excluding_checksums")
        );
    }

    #[test]
    fn rule_pack_drafts_with_findings_remain_saveable_locally() {
        let connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        apply_store_migrations(&connection).expect("store migrations apply");

        let mut draft = example_rule_pack_document();
        draft
            .as_object_mut()
            .expect("object")
            .remove("grammar_version");
        let rule_pack_id = rule_pack_id_from_document(&draft).expect("id survives draft state");
        upsert_rule_pack(&connection, "project:test-local", &rule_pack_id, &draft)
            .expect("draft with blocking findings still saves locally");
        let loaded = load_rule_pack(&connection, "project:test-local", &rule_pack_id)
            .expect("draft loads")
            .expect("draft row present");
        assert_eq!(loaded.document, draft);
    }

    fn valid_private_material_payload() -> Value {
        json!({
            "material_library": {
                "provenance": {
                    "source_name": "Invented source",
                    "source_location": "tests",
                    "source_license": "public test license",
                    "contributor": "SWBPIPE",
                    "contributor_certification": "invented non-engineering value",
                    "redistribution_status": "private_only",
                    "review_status": "accepted"
                }
            },
            "material_records": []
        })
    }

    #[test]
    fn validate_library_import_command_accepts_private_payload_and_carries_boundary_notice() {
        let outcome = validate_library_import_value(
            valid_private_material_payload(),
            "material".to_string(),
            "private".to_string(),
        )
        .expect("validation runs");
        assert_eq!(outcome["outcome"], json!("PRIVATE_LOCAL_ONLY"));
        assert_eq!(outcome["accepted"], json!(true));
        assert_eq!(outcome["has_blocking_findings"], json!(false));
        assert_eq!(outcome["library_kind"], json!("material"));
        assert_eq!(outcome["intended_visibility"], json!("private"));
        assert!(outcome["findings"]
            .as_array()
            .expect("findings array")
            .is_empty());
        let notice = outcome["professional_boundary_notice"]
            .as_str()
            .expect("notice present");
        assert!(notice.contains("software findings only"));
        // The seam never asserts a compliance/approval claim.
        assert!(!notice.to_lowercase().contains("certified"));
    }

    #[test]
    fn validate_library_import_command_blocks_missing_metadata_with_diagnostics() {
        let outcome =
            validate_library_import_value(json!({}), "material".to_string(), "private".to_string())
                .expect("validation runs");
        assert_eq!(outcome["outcome"], json!("REJECTED"));
        assert_eq!(outcome["accepted"], json!(false));
        assert_eq!(outcome["has_blocking_findings"], json!(true));
        let codes: Vec<&str> = outcome["findings"]
            .as_array()
            .expect("findings array")
            .iter()
            .filter_map(|finding| finding["code"].as_str())
            .collect();
        assert!(codes.contains(&"IMPORT_LIBRARY_METADATA_MISSING"));
        assert!(codes.contains(&"IMPORT_RECORD_SET_MISSING"));
        // The PKG-02 import-boundary diagnostic envelope rides alongside the
        // findings for downstream surfaces.
        let diagnostic = outcome["diagnostics"]
            .as_array()
            .expect("diagnostics array")
            .iter()
            .find(|entry| entry["code"] == json!("IMPORT_LIBRARY_METADATA_MISSING"))
            .expect("metadata diagnostic present");
        assert_eq!(diagnostic["class"], json!("import_boundary"));
    }

    #[test]
    fn validate_library_import_command_rejects_unsupported_tokens() {
        let kind_err =
            validate_library_import_value(json!({}), "widget".to_string(), "private".to_string())
                .expect_err("unsupported kind must reject");
        assert!(kind_err.contains("widget"));
        let visibility_err =
            validate_library_import_value(json!({}), "material".to_string(), "secret".to_string())
                .expect_err("unsupported visibility must reject");
        assert!(visibility_err.contains("secret"));
    }

    fn storable_material_payload(library_id: &str) -> Value {
        json!({
            "material_library": {
                "library_id": library_id,
                "name": "Invented private material library",
                "privacy_class": "private_user_data",
                "provenance": {
                    "source_name": "Invented source",
                    "source_location": "tests",
                    "source_license": "private test basis",
                    "contributor": "SWBPIPE",
                    "contributor_certification": "invented non-engineering value",
                    "redistribution_status": "private_only",
                    "review_status": "accepted"
                }
            },
            "material_records": []
        })
    }

    fn quarantined_material_payload(library_id: &str) -> Value {
        json!({
            "material_library": {
                "library_id": library_id,
                "name": "Suspected protected material",
                "provenance": {
                    "source_name": "Invented source",
                    "source_location": "tests",
                    "source_license": "unknown",
                    "contributor": "SWBPIPE",
                    "contributor_certification": "invented non-engineering value",
                    "redistribution_status": "protected_suspected",
                    "review_status": "accepted"
                }
            },
            "material_records": []
        })
    }

    #[test]
    fn model_library_refs_warn_when_unresolved_or_changed_and_never_update_the_version() {
        let connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        apply_store_migrations(&connection).expect("store migrations apply");
        let mut document = storable_material_payload("matlib.invented.alpha");
        document["material_records"] = json!([{"material_id":"mat.invented.alpha","name":"Invented material alpha","properties":[]}]);
        let record_id = document["material_records"][0]["material_id"].as_str().unwrap().to_string();
        upsert_library(&connection, "project:lib-refs", "material", "matlib.invented.alpha", &document).expect("upserts");
        let stored = library_record_version(&document["material_records"][0]);
        // The digest is the SHA-256 of the record's RFC 8785 form.
        assert_eq!(stored, format!("sha256:{}", open_pipe_stress_operation_applier::sha256_hex(&open_pipe_stress_operation_applier::canonical_json(&document["material_records"][0]))));
        let reference = |library_id: &str, record: &str, version: &str| ModelLibraryRef {
            entity_ref: "material:inserted".into(),
            library_kind: "material".into(),
            library_id: library_id.into(),
            library_version: Some(version.into()),
            record_id: Some(record.into()),
        };
        let current = [reference("matlib.invented.alpha", &record_id, &stored)];
        assert!(library_ref_findings(&connection, "project:lib-refs", &current).unwrap().is_empty());
        // Another project id (Save as new project) does not hold the library.
        let other = library_ref_findings(&connection, "project:renamed", &current).unwrap();
        assert_eq!(other[0].code, MODEL_LIBRARY_REF_UNRESOLVED);
        let missing = library_ref_findings(&connection, "project:lib-refs", &[reference("matlib.absent", &record_id, &stored), reference("matlib.invented.alpha", "mat.absent", &stored)]).unwrap();
        assert_eq!(missing.iter().map(|f| (f.code, f.severity)).collect::<Vec<_>>(), vec![(MODEL_LIBRARY_REF_UNRESOLVED, "warning"); 2]);
        // The stored record changes: the version warning names both digests,
        // and the recorded version is reported, not replaced.
        document["material_records"][0]["name"] = json!("Invented material alpha, revised");
        upsert_library(&connection, "project:lib-refs", "material", "matlib.invented.alpha", &document).expect("upserts");
        let changed = library_ref_findings(&connection, "project:lib-refs", &current).unwrap();
        assert_eq!(changed.len(), 1);
        assert_eq!(changed[0].code, MODEL_LIBRARY_REF_VERSION_CHANGED);
        assert_eq!(changed[0].severity, "warning");
        assert_eq!(changed[0].recorded_version.as_deref(), Some(stored.as_str()));
        assert_eq!(changed[0].stored_version, Some(library_record_version(&document["material_records"][0])));
        assert_eq!(current[0].library_version.as_deref(), Some(stored.as_str()));
    }

    /// A store holding one invented material library for the open-time
    /// check's rule tests: duplicate ids, a padded stored id and a single record.
    fn library_rules_store() -> (Connection, Value) {
        let connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        apply_store_migrations(&connection).expect("store migrations apply");
        let mut document = storable_material_payload("matlib.invented.rules");
        document["material_records"] = json!([
            {"material_id": "mat.dup", "name": "Invented duplicate, first", "properties": []},
            {"material_id": "mat.dup", "name": "Invented duplicate, revised", "properties": []},
            {"material_id": "mat.pad", "name": "Invented padded, clear", "properties": []},
            {"material_id": " mat.pad ", "name": "Invented padded, revised", "properties": []},
            {"material_id": "mat.solo", "name": "Invented single", "properties": []}
        ]);
        upsert_library(&connection, "project:lib-rules", "material", "matlib.invented.rules", &document).expect("upserts");
        (connection, document)
    }

    fn rules_reference(kind: &str, library_id: &str, record: Option<&str>, recorded: Option<String>) -> ModelLibraryRef {
        ModelLibraryRef {
            entity_ref: "material:rules".into(),
            library_kind: kind.into(),
            library_id: library_id.into(),
            library_version: recorded,
            record_id: record.map(str::to_string),
        }
    }

    fn rules_codes(findings: &[LibraryRefFinding]) -> Vec<&'static str> {
        findings.iter().map(|finding| finding.code).collect()
    }

    // The open-time check applies the save screen's rules (W-6a,
    // `model_document_save`): identities trimmed, every matching record. Each
    // of the next three cases passed silently, or drew the wrong finding, under
    // the old first-match, untrimmed lookup.

    #[test]
    fn model_library_refs_read_every_matching_record_not_the_first() {
        let (connection, document) = library_rules_store();
        let version = |index: usize| library_record_version(&document["material_records"][index]);
        let found = library_ref_findings(&connection, "project:lib-rules", &[rules_reference("material", "matlib.invented.rules", Some("mat.dup"), Some(version(0)))]).unwrap();
        assert_eq!(rules_codes(&found), vec![MODEL_LIBRARY_REF_VERSION_CHANGED], "a clear first record hid a changed duplicate");
        assert_eq!(found[0].stored_version, Some(version(1)));
        assert_eq!(found[0].recorded_version, Some(version(0)), "the recorded version is reported, never replaced");
    }

    #[test]
    fn model_library_refs_compare_stored_record_ids_trimmed() {
        let (connection, document) = library_rules_store();
        let version = |index: usize| library_record_version(&document["material_records"][index]);
        let found = library_ref_findings(&connection, "project:lib-rules", &[rules_reference("material", "matlib.invented.rules", Some("mat.pad"), Some(version(2)))]).unwrap();
        assert_eq!(rules_codes(&found), vec![MODEL_LIBRARY_REF_VERSION_CHANGED], "a padded stored duplicate escaped the check");
        assert_eq!(found[0].stored_version, Some(version(3)));
    }

    #[test]
    fn model_library_refs_trim_the_reference_like_open_local_library() {
        let (connection, document) = library_rules_store();
        let stored = library_record_version(&document["material_records"][4]);
        let padded = |recorded: String| rules_reference(" material ", " matlib.invented.rules ", Some("\tmat.solo "), Some(recorded));
        let changed = library_ref_findings(&connection, "project:lib-rules", &[padded("sha256:recorded-earlier".into())]).unwrap();
        assert_eq!(rules_codes(&changed), vec![MODEL_LIBRARY_REF_VERSION_CHANGED], "a padded reference was read as unresolved");
        assert_eq!(changed[0].stored_version, Some(stored.clone()));
        // The finding echoes the reference as the model records it.
        assert_eq!((changed[0].library_kind.as_str(), changed[0].library_id.as_str(), changed[0].record_id.as_deref()),
            (" material ", " matlib.invented.rules ", Some("\tmat.solo ")));
        assert!(library_ref_findings(&connection, "project:lib-rules", &[padded(stored)]).unwrap().is_empty(), "a padded reference to an unchanged record resolves");
    }

    /// What the old and new rules agree on behaves as before: an unchanged
    /// single record, no recorded version, a missing library or record, no
    /// record id, a blank record or library id, an unknown kind and another
    /// project.
    #[test]
    fn model_library_refs_keep_the_cases_both_rules_agree_on() {
        let (connection, document) = library_rules_store();
        let solo = Some(library_record_version(&document["material_records"][4]));
        let check = |references: &[ModelLibraryRef]| library_ref_findings(&connection, "project:lib-rules", references).unwrap();
        assert!(check(&[rules_reference("material", "matlib.invented.rules", Some("mat.solo"), solo.clone())]).is_empty());
        assert!(check(&[rules_reference("material", "matlib.invented.rules", Some("mat.dup"), None)]).is_empty());
        let unresolved = check(&[
            rules_reference("material", "matlib.invented.absent", Some("mat.solo"), solo.clone()),
            rules_reference("material", "matlib.invented.rules", Some("mat.absent"), solo.clone()),
            rules_reference("material", "matlib.invented.rules", None, solo.clone()),
            rules_reference("material", "matlib.invented.rules", Some("  "), solo.clone()),
            rules_reference("pipe", "matlib.invented.rules", Some("mat.solo"), solo.clone()),
            rules_reference("material", "  ", Some("mat.solo"), solo.clone()),
        ]);
        assert_eq!(rules_codes(&unresolved), vec![MODEL_LIBRARY_REF_UNRESOLVED; 6]);
        assert!(unresolved[2].message.contains("names record `(none recorded)`"), "{}", unresolved[2].message);
        let other = library_ref_findings(&connection, "project:renamed", &[rules_reference("material", "matlib.invented.rules", Some("mat.solo"), None)]).unwrap();
        assert_eq!(rules_codes(&other), vec![MODEL_LIBRARY_REF_UNRESOLVED]);
    }

    #[test]
    fn local_library_store_round_trips_accepted_import_per_project() {
        let connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        apply_store_migrations(&connection).expect("store migrations apply");

        let document = storable_material_payload("matlib.invented.alpha");
        let library_id = library_id_from_document(&document, "material").expect("id extracts");
        assert_eq!(library_id, "matlib.invented.alpha");

        upsert_library(
            &connection,
            "project:test-local",
            "material",
            &library_id,
            &document,
        )
        .expect("accepted import stores");
        // A second project keeps its own row under the same library_id.
        upsert_library(
            &connection,
            "project:other-local",
            "material",
            &library_id,
            &document,
        )
        .expect("second project stores independently");

        let loaded = load_library(&connection, "project:test-local", "material", &library_id)
            .expect("library loads")
            .expect("row present");
        assert_eq!(loaded.document, document);

        let entries = list_libraries(&connection, Some("project:test-local")).expect("lists");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].library_kind, "material");
        assert_eq!(entries[0].library_id, "matlib.invented.alpha");
        assert_eq!(entries[0].library_name, "Invented private material library");
        assert_eq!(entries[0].privacy_class, "private_user_data");
        assert_eq!(entries[0].storage_mode, "local_sqlite");

        let deleted = delete_library(&connection, "project:test-local", "material", &library_id)
            .expect("delete runs");
        assert!(deleted);
        // The other project's row is untouched by the scoped delete.
        assert_eq!(
            list_libraries(&connection, Some("project:other-local"))
                .expect("lists other")
                .len(),
            1
        );
        let deleted_again =
            delete_library(&connection, "project:test-local", "material", &library_id)
                .expect("second delete returns");
        assert!(!deleted_again);
    }

    #[test]
    fn local_library_store_gate_admits_accepted_and_refuses_quarantined_imports() {
        // The persistence gate keys off the import-boundary verdict: an accepted
        // private import is storable; a suspected-protected (QUARANTINE) import
        // is refused so it never lands in the local store.
        let accepted = storable_material_payload("matlib.invented.alpha");
        let accepted_validation =
            library_import_validation_value(&accepted, "material", "private").expect("validates");
        assert_eq!(accepted_validation["outcome"], json!("PRIVATE_LOCAL_ONLY"));
        assert!(library_import_is_storable(&accepted_validation));

        let quarantined = quarantined_material_payload("matlib.invented.suspect");
        let quarantined_validation =
            library_import_validation_value(&quarantined, "material", "private")
                .expect("validates");
        assert_eq!(quarantined_validation["outcome"], json!("QUARANTINE"));
        assert!(!library_import_is_storable(&quarantined_validation));
        let codes: Vec<&str> = quarantined_validation["findings"]
            .as_array()
            .expect("findings array")
            .iter()
            .filter_map(|finding| finding["code"].as_str())
            .collect();
        assert!(codes.contains(&"IMPORT_PROTECTED_CONTENT_SUSPECTED"));
    }

    #[test]
    fn hanger_library_metadata_and_local_storage_preserve_accepted_source() {
        let document: Value = serde_json::from_str(include_str!(
            "../../../../fixtures/hanger/invented_hanger_library_valid.json"
        ))
        .expect("accepted invented hanger fixture parses");
        let validation = library_import_validation_value(&document, "hanger", "private")
            .expect("hanger import validates");
        assert_eq!(validation["outcome"], json!("PRIVATE_LOCAL_ONLY"));
        assert!(library_import_is_storable(&validation));
        let library_id = library_id_from_document(&document, "hanger").expect("hanger id extracts");
        assert_eq!(library_id, "invented.hangers");
        assert!(library_id_from_document(&document, "material").is_err());
        let connection = Connection::open_in_memory().expect("in-memory sqlite opens");
        apply_store_migrations(&connection).expect("store migrations apply");
        upsert_library(&connection, "project:hanger-test", "hanger", &library_id, &document)
            .expect("accepted hanger import stores");
        let loaded = load_library(&connection, "project:hanger-test", "hanger", &library_id)
            .expect("hanger library loads")
            .expect("hanger row present");
        assert_eq!(loaded.document, document);
        let entries = list_libraries(&connection, Some("project:hanger-test")).expect("lists");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].library_kind, "hanger");
        assert_eq!(entries[0].library_name, "Invented fixture only");
        assert_eq!(entries[0].privacy_class, "private_user_supplied");
    }

    /// W-17 object form: the private-library writer refuses, by name
    /// (`MODEL-DISPOSITION-RECORD-MALFORMED`, the export screen's code), a
    /// library whose metadata or record holds a disposition no verdict can
    /// read, for every kind and at any depth; nothing is stored. Before this
    /// rule it stored such a library as `PRIVATE_LOCAL_ONLY`, and every export
    /// of a model referencing it then refused. The accept rule is the library
    /// import's (`library_import_document`, pinned to its Python twin).
    #[test]
    fn save_local_library_refuses_an_unreadable_disposition_by_name() {
        for (kind, fixture, library_key, records_key, record_id) in [
            ("material", include_str!("../../../../fixtures/material/invented_material_library_valid.json"), "material_library", "material_records", "material_id"),
            ("section", include_str!("../../../../fixtures/component/invented_section_library_valid.json"), "section_library", "section_records", "section_id"),
            ("component", include_str!("../../../../fixtures/component/invented_component_library_valid.json"), "component_library", "component_records", "component_id"),
            ("hanger", include_str!("../../../../fixtures/hanger/invented_hanger_library_valid.json"), "hanger_library", "hanger_records", "hanger_id"),
        ] {
            let base: Value = serde_json::from_str(fixture).unwrap();
            let library_id = base[library_key]["library_id"].as_str().unwrap().to_string();
            let record = base[records_key][0][record_id].as_str().unwrap().to_string();
            let control = save_local_library_value(|| Ok(scratch_library_store(kind)), "project:unreadable".into(), kind.into(), base.clone()).unwrap();
            assert!(control.stored, "{kind}: the control stores: {}", control.validation);
            for (site, value) in [
                ("own", json!(["quarantined"])),
                ("own", json!({ "status": "rejected" })),
                ("provenance", json!(["quarantined"])),
                ("positional", json!(["Invented", "quarantined"])),
                ("library", json!({ "status": "rejected" })),
            ] {
                let mut document = base.clone();
                let (member, named) = match site {
                    "own" => { document[records_key][0]["review_status"] = value.clone(); ("review_status", format!("Record `{record}` of the {kind} library `{library_id}`")) }
                    "provenance" => { document[records_key][0]["provenance"]["redistribution_status"] = value.clone(); ("provenance.redistribution_status", format!("Record `{record}` of the {kind} library `{library_id}`")) }
                    "positional" => { document[records_key][0]["provenance"] = value.clone(); ("provenance", format!("Record `{record}` of the {kind} library `{library_id}`")) }
                    _ => { document[library_key]["review_status"] = value.clone(); ("review_status", format!("The {kind} library `{library_id}`")) }
                };
                let store = scratch_library_store(kind);
                let saved = save_local_library_value(|| Ok(store.clone()), "project:unreadable".into(), kind.into(), document).unwrap();
                assert!(!saved.stored, "{kind}/{site}/{value}: refused");
                assert_eq!(saved.validation["accepted"], json!(false));
                let refusals: Vec<&Value> = saved.validation["findings"].as_array().unwrap().iter().filter(|finding| finding["code"] == json!(crate::export_disposition_screen::DISPOSITION_RECORD_MALFORMED)).collect();
                assert_eq!(refusals.len(), 1, "{kind}/{site}/{value}: {}", saved.validation["findings"]);
                let message = refusals[0]["message"].as_str().unwrap();
                assert!(message.starts_with(&format!("{named} holds `{member}` as ")), "{kind}/{site}: {message}");
                assert!(refusals[0]["severity"] == json!("blocking"));
                // Nothing was written: the store was never opened.
                assert!(!store.exists(), "{kind}/{site}: nothing stored");
            }
        }
    }

    fn scratch_library_store(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "swbpipe-unreadable-{label}-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        root.join(PROJECT_STORE_FILE)
    }

    #[test]
    fn library_id_extraction_requires_metadata_and_supported_kind() {
        let document = storable_material_payload("matlib.invented.alpha");
        // A kind/metadata mismatch (section key absent) is rejected, not guessed.
        let mismatch = library_id_from_document(&document, "section")
            .expect_err("section id absent from a material document");
        assert!(mismatch.contains("section_library.library_id"));
        // An unsupported kind is rejected at the metadata-key boundary.
        let unsupported = library_metadata_key("widget").expect_err("unsupported kind must reject");
        assert!(unsupported.contains("widget"));
    }

    /// Every converted command through the shared ingress helper with a raw
    /// args body (`command_ingress::admit_body`), decoded by the command's own
    /// `*_args` function, against the command's plain function.
    mod ingress_commands {
        use super::*;
        use crate::command_ingress::test_support::{admit_json, check_decode_bound, registry};
        use crate::memory_pool::test_host::ScriptedHost;
        use crate::solve_jobs::SolveJobError;
        use tauri::ipc::IpcResponse;

        fn admit(command: &'static str, args: Value) -> (Args, memory_pool::Lease) {
            let registry = registry(ScriptedHost::normal());
            admit_json(&registry, command, ArgsDecoding::Moved, &args).unwrap_or_else(|e| panic!("{command}: {e:?}"))
        }

        fn invalid_args(error: CommandError<impl std::fmt::Debug>) -> String {
            match error {
                CommandError::Ingress(SolveJobError::InvalidRequest { message }) => message,
                other => panic!("not an invalid argument: {other:?}"),
            }
        }

        fn command_error<E: std::fmt::Debug>(error: CommandError<E>) -> E {
            match error {
                CommandError::Command(error) => error,
                other => panic!("not a command error: {other:?}"),
            }
        }

        fn response_json(response: tauri::ipc::Response) -> Value {
            match response.body().unwrap() {
                tauri::ipc::InvokeResponseBody::Json(text) => serde_json::from_str(&text).unwrap(),
                tauri::ipc::InvokeResponseBody::Raw(_) => panic!("raw response"),
            }
        }

        fn scratch_store(label: &str) -> PathBuf {
            let root = std::env::temp_dir().join(format!(
                "swbpipe-ingress-{label}-{}-{}",
                std::process::id(),
                SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
            ));
            fs::create_dir_all(&root).unwrap();
            root.join(PROJECT_STORE_FILE)
        }

        /// Issue 382: each native operation command refuses a bare number that names a unit
        /// other than the stored one, and returns no model. The bundled model stores the
        /// material's elastic modulus as 200000000000 Pa; the edit is the issue's own (bare
        /// 210, unit GPa). The explicit pair is the control.
        #[test]
        fn model_operation_commands_refuse_a_bare_number_naming_another_unit() {
            const CODE: &str = "OP-UNIT-MISMATCH-CONVERSION-UNAVAILABLE";
            let model = load_preview_model().unwrap();
            let stored = |model: &Value| {
                model["materials"].as_array().unwrap().iter().find(|m| m["id"] == "material:invented-carbon-steel").unwrap()["elastic_modulus"].clone()
            };
            assert_eq!(stored(&model), json!({"value": 200000000000u64, "unit": "Pa"}));
            let with_unit = |after: &str| {
                let mut intent = fixture_inspector_intent("200000000000", after);
                intent["change"]["unit"] = json!("GPa");
                intent
            };
            let bare = with_unit("210");
            let pair = with_unit(r#"{"value":210,"unit":"GPa"}"#);
            // The stored number is compared as a number: the applier stores a pair's value as binary64.
            let pair_of = |quantity: &Value| (quantity["value"].as_f64(), quantity["unit"].as_str().map(str::to_owned));
            let refuses = |diagnostics: &Value| diagnostics.as_array().unwrap().iter().any(|d| d["code"] == CODE && d["severity"] == "blocking");
            let claim = json!({"algorithm": "sha256", "canonicalization": "rfc8785_jcs", "payload_scope": "model_payload",
                "value": format!("sha256:{}", open_pipe_stress_operation_applier::sha256_hex(&open_pipe_stress_operation_applier::canonical_json(&model)))});

            for command in ["validate_model_operation", "apply_model_operation"] {
                let (mut args, _lease) = admit(command, json!({"model": model, "intent": bare, "claimedModelHash": null}));
                let outcome = if command == "apply_model_operation" { apply_model_operation_args(&mut args) } else { validate_model_operation_args(&mut args) }.unwrap();
                assert!(refuses(&outcome["diagnostics"]), "{command}: {}", outcome["diagnostics"]);
                assert!(outcome["applied_model"].is_null(), "{command}");
                assert_eq!(outcome["validation"]["unit_validation"], "blocked", "{command}");
            }
            for apply in [false, true] {
                let command = if apply { "apply_model_operation_batch" } else { "validate_model_operation_batch" };
                let batch = json!({"batch_id": "batch:bare-gpa", "operations": [bare]});
                let (mut args, _lease) = admit(command, json!({"model": model, "batch": batch, "claimedModelHash": claim}));
                let outcome = model_operation_batch_args(&mut args, apply).unwrap();
                assert_eq!(outcome["simulation_disposition"], "rolled_back_no_model_published", "{command}: {}", outcome["diagnostics"]);
                assert!(refuses(&outcome["operation_outcomes"][0]["diagnostics"]), "{command}: {}", outcome["operation_outcomes"]);
                assert!(outcome["applied_model"].is_null(), "{command}");
            }

            let (mut args, _lease) = admit("apply_model_operation", json!({"model": model, "intent": pair, "claimedModelHash": null}));
            let applied = apply_model_operation_args(&mut args).unwrap();
            assert_eq!(pair_of(&stored(&applied["applied_model"])), (Some(210.0), Some("GPa".to_owned())), "{}", applied["diagnostics"]);
            let batch = json!({"batch_id": "batch:pair-gpa", "operations": [pair]});
            let (mut args, _lease) = admit("apply_model_operation_batch", json!({"model": model, "batch": batch, "claimedModelHash": claim}));
            let applied = model_operation_batch_args(&mut args, true).unwrap();
            assert_eq!(applied["simulation_disposition"], "committed_as_one_batch", "{}", applied["diagnostics"]);
            assert_eq!(pair_of(&stored(&applied["applied_model"])), (Some(210.0), Some("GPa".to_owned())));
        }

        #[test]
        fn model_operation_and_quantity_commands_decode_raw_bodies() {
            let model = load_preview_model().unwrap();
            let intent = fixture_load_magnitude_intent("350", "425");
            let body = json!({"model": model, "intent": intent, "claimedModelHash": null});
            let (mut args, _lease) = admit("validate_model_operation", body.clone());
            let validated = validate_model_operation_args(&mut args).unwrap();
            assert_eq!(validated, validate_model_operation_value(model.clone(), intent.clone(), None).unwrap());
            let (mut args, _lease) = admit("apply_model_operation", body);
            let applied = apply_model_operation_args(&mut args).unwrap();
            assert_eq!(applied, apply_model_operation_value(model.clone(), intent.clone(), None).unwrap());
            // The response is the same JSON Tauri would have sent.
            let response = respond::<_, String>(Ok(applied.clone())).unwrap();
            assert_eq!(response_json(response), applied);
            // A missing required argument is a typed invalid request.
            let (mut args, _lease) = admit("apply_model_operation", json!({"model": model}));
            let message = invalid_args(apply_model_operation_args(&mut args).unwrap_err());
            assert!(message.contains("invalid args `intent` for command `apply_model_operation`"), "{message}");

            let batch = json!({"batch_id": "batch:test", "operations": [intent]});
            for apply in [false, true] {
                let command = if apply { "apply_model_operation_batch" } else { "validate_model_operation_batch" };
                let (mut args, _lease) = admit(command, json!({"model": model, "batch": batch, "claimedModelHash": {"value": "x"}}));
                let direct = if apply {
                    open_pipe_stress_operation_applier::apply_operation_batch(&model, &batch, Some(&json!({"value": "x"})))
                } else {
                    open_pipe_stress_operation_applier::validate_operation_batch(&model, &batch, Some(&json!({"value": "x"})))
                };
                assert_eq!(model_operation_batch_args(&mut args, apply).unwrap(), direct, "{command}");
            }
            let request = json!({"gravity": "default"});
            let (mut args, _lease) = admit("generate_self_weight_operation_plan", json!({"model": model, "request": request}));
            assert_eq!(
                generate_self_weight_operation_plan_args(&mut args).unwrap(),
                open_pipe_stress_self_weight_wasm::generate_plan(&model, &request)
            );
            let input = json!({"model": model, "quantities": []});
            let (mut args, _lease) = admit("convert_display_quantities", json!({"input": input}));
            assert_eq!(
                convert_display_quantities_args(&mut args).unwrap(),
                open_pipe_stress_operation_applier::convert_display_quantities(&input)
            );
        }

        #[test]
        fn report_rendering_and_sample_proposal_commands_decode_raw_bodies() {
            let broken = json!({"report_title": "broken"});
            let registry = registry(ScriptedHost::normal());
            let (mut args, mut lease) =
                admit_json(&registry, "render_calculation_report", ArgsDecoding::Moved, &json!({"input": broken})).unwrap();
            let error = command_error(render_calculation_report_args(&mut args, &registry, &mut lease).unwrap_err());
            assert_eq!(Err(error), render_calculation_report_value(broken));

            let result = json!({"result_kind": "invented", "nodes": []});
            let target = json!({"target_type": "node", "id": "N1"});
            let (mut args, _lease) = admit("sample_agent_proposal", json!({"mechanicsResult": result, "selectedTarget": target}));
            let direct = sample_agent_proposal_value(
                Some(result.clone()),
                Some(SelectedReviewTarget { target_type: "node".into(), id: "N1".into() }),
            );
            assert_eq!(sample_agent_proposal_args(&mut args).unwrap(), direct.unwrap());
            let (mut args, _lease) = admit("sample_agent_proposal", json!({"selectedTarget": null}));
            let error = command_error(sample_agent_proposal_args(&mut args).unwrap_err());
            assert!(error.starts_with("PREVIEW-SOLVE-MODEL-REQUIRED"));
            // The command's own failure still serializes as a plain string.
            assert_eq!(serde_json::to_value(CommandError::<String>::Command(error.clone())).unwrap(), json!(error));
            let (mut args, _lease) = admit("sample_agent_proposal", json!({"mechanicsResult": result, "selectedTarget": "N1"}));
            let message = invalid_args(sample_agent_proposal_args(&mut args).unwrap_err());
            assert!(message.contains("`selectedTarget`") && message.contains("invalid type: string"), "{message}");
        }

        #[test]
        fn project_store_commands_decode_raw_bodies() {
            let store = scratch_store("projects");
            let mut model = load_preview_model().unwrap();
            model["project"]["id"] = json!("project:ingress-create");
            let (mut args, _lease) = admit("create_local_project", json!({"model": model, "confirmedRevision": null}));
            let created = create_local_project_args(&mut args, || Ok(store.clone()), &stored_read::UnmeteredReadMemory).unwrap();
            assert_eq!(created.model["project"]["id"], json!("project:ingress-create"));
            assert_eq!(serde_json::to_value(&created).unwrap()["editor_intents"], json!([]));

            let mut saved_model = model.clone();
            saved_model["project"]["id"] = json!("project:ingress-save");
            let request = json!({"project_id": "project:ingress-save", "project_name": "Saved", "model": saved_model, "unknown": 1});
            let (mut args, _lease) = admit("save_local_project", json!({"request": request}));
            let saved = save_local_project_args(&mut args, || Ok(store.clone())).unwrap();
            assert_eq!(saved.model["project"]["id"], json!("project:ingress-save"));
            assert_eq!(saved.summary.project_name, "Saved");
            // The command's own refusal (an unconfirmed replacement) stays a plain string.
            let (mut args, _lease) = admit("save_local_project", json!({"request": request}));
            let refused = command_error(save_local_project_args(&mut args, || Ok(store.clone())).unwrap_err());
            assert!(refused.starts_with("PROJECT-ID-EXISTS"), "{refused}");
            let (mut args, _lease) = admit("create_local_project", json!({"model": model, "confirmedRevision": 7}));
            let message = invalid_args(create_local_project_args(&mut args, || Ok(store.clone()), &stored_read::UnmeteredReadMemory).unwrap_err());
            assert!(message.contains("`confirmedRevision`"), "{message}");
            fs::remove_dir_all(store.parent().unwrap()).unwrap();
        }

        /// `SaveLocalProjectRequest::from_value` keeps the derived decoding's
        /// semantics while moving its documents.
        #[test]
        fn save_local_project_request_decoding_keeps_its_field_semantics() {
            let request = SaveLocalProjectRequest::from_value(json!({
                "project_id": "p", "project_name": "n", "model": {"m": 1}, "proposal": null,
                "confirmed_revision": null, "expected_base": "h", "extra": [1]
            }))
            .unwrap();
            assert_eq!((request.project_id.as_str(), request.project_name.as_str()), ("p", "n"));
            assert_eq!(request.model, json!({"m": 1}));
            assert_eq!((request.editor_intents, request.proposal), (Value::Null, Value::Null));
            assert_eq!((request.confirmed_revision, request.expected_base.as_deref()), (None, Some("h")));
            for (value, expected) in [
                (json!({"project_name": "n", "model": {}}), "missing field `project_id`"),
                (json!({"project_id": "p", "project_name": "n"}), "missing field `model`"),
                (json!({"project_id": 1, "project_name": "n", "model": {}}), "invalid type: integer `1`, expected a string"),
                (json!({"project_id": "p", "project_name": "n", "model": {}, "expected_base": []}), "invalid type: sequence"),
                (json!("text"), "invalid type: string \"text\", expected struct SaveLocalProjectRequest"),
            ] {
                let error = SaveLocalProjectRequest::from_value(value).unwrap_err().to_string();
                assert!(error.starts_with(expected), "{error}");
            }
        }

        /// Issue 519: `save_local_project`'s request carries `keep_stored_proposal`
        /// beside its fields; absent, the request decodes as before.
        #[test]
        fn save_local_project_args_read_keep_stored_proposal() {
            let root = std::env::temp_dir().join(format!("keep-proposal-args-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
            std::fs::create_dir(&root).unwrap();
            let db = root.join("store.sqlite");
            let model: Value = serde_json::from_str::<Value>(include_str!("../../../../fixtures/model_document/desktop_emitted.json")).unwrap()["entries"]
                .as_array().unwrap().last().unwrap()["document"].clone();
            let project_id = model["project"]["id"].as_str().unwrap().to_string();
            let args = |keep: Option<Value>| {
                let mut request = json!({"project_id": project_id, "project_name": "Invented keep", "model": model});
                if let Some(keep) = keep {
                    request["keep_stored_proposal"] = keep;
                }
                admit("save_local_project", json!({"request": request}))
            };
            let refused = save_local_project_args(&mut args(Some(json!("yes"))).0, || Ok(db.clone())).unwrap_err();
            assert!(format!("{refused:?}").contains("STORED-PROPOSAL-KEEP-REFUSED"), "{refused:?}");
            let refused = save_local_project_args(&mut args(Some(json!(true))).0, || Ok(db.clone())).unwrap_err();
            assert!(format!("{refused:?}").contains("is not stored"), "{refused:?}");
            assert!(save_local_project_args(&mut args(None).0, || Ok(db.clone())).is_ok());
            std::fs::remove_dir_all(root).unwrap();
        }

        #[test]
        fn rule_pack_and_rule_check_commands_decode_raw_bodies() {
            let document = example_rule_pack_document();
            let (mut args, _lease) = admit("validate_rule_pack", json!({"document": document, "publicExportRequested": true}));
            assert_eq!(validate_rule_pack_args(&mut args).unwrap(), validate_rule_pack_value(document.clone(), Some(true)).unwrap());
            let (mut args, _lease) = admit("validate_rule_pack", json!({"document": document, "publicExportRequested": "yes"}));
            assert!(invalid_args(validate_rule_pack_args(&mut args).unwrap_err()).contains("`publicExportRequested`"));
            let (mut args, _lease) = admit("compute_rule_pack_document_checksum", json!({"document": document}));
            assert_eq!(
                compute_rule_pack_document_checksum_args(&mut args).unwrap(),
                compute_rule_pack_document_checksum_value(document.clone()).unwrap()
            );
            let store = scratch_store("rule-packs");
            let (mut args, _lease) = admit("save_local_rule_pack", json!({"projectId": " project:ingress ", "document": document}));
            let saved = save_local_rule_pack_args(&mut args, || Ok(store.clone())).unwrap();
            assert_eq!((saved.project_id.as_str(), saved.document.clone()), ("project:ingress", document.clone()));
            let (mut args, _lease) = admit("save_local_rule_pack", json!({"projectId": " ", "document": document}));
            assert_eq!(command_error(save_local_rule_pack_args(&mut args, || Ok(store.clone())).unwrap_err()), "project_id must be non-empty");

            let jobs = registry(ScriptedHost::normal());
            let (mut args, _lease) =
                admit("run_rule_checks", json!({"rulePackDocument": document, "jobId": "job-unknown", "projectId": null}));
            let error = command_error(run_rule_checks_args(&mut args, &|| Ok(store.clone()), &jobs).unwrap_err());
            assert!(error.starts_with("RULE_NUMERICAL_CASE_COVERAGE_UNAVAILABLE"), "{error}");
            // A copy of the result is refused by name, whatever else is sent.
            let (mut args, _lease) =
                admit("run_rule_checks", json!({"rulePackDocument": document, "solvedEnvelope": {}, "projectId": null}));
            let error = command_error(run_rule_checks_args(&mut args, &|| Ok(store.clone()), &jobs).unwrap_err());
            assert!(error.starts_with("RULE_CHECK_SOLVED_ENVELOPE_RETIRED"), "{error}");
            let (mut args, _lease) = admit("run_rule_checks", json!({"rulePackDocument": document, "projectId": 5}));
            assert!(invalid_args(run_rule_checks_args(&mut args, &|| Ok(store.clone()), &jobs).unwrap_err()).contains("`projectId`"));
            fs::remove_dir_all(store.parent().unwrap()).unwrap();
        }

        #[test]
        fn library_commands_decode_raw_bodies() {
            let payload = valid_private_material_payload();
            let (mut args, _lease) =
                admit("validate_library_import", json!({"payload": payload, "libraryKind": "material", "intendedVisibility": "private"}));
            assert_eq!(
                validate_library_import_args(&mut args).unwrap(),
                validate_library_import_value(payload.clone(), "material".into(), "private".into()).unwrap()
            );
            let store = scratch_store("libraries");
            let document = storable_material_payload("matlib.invented.ingress");
            let (mut args, _lease) =
                admit("save_local_library", json!({"projectId": "project:ingress", "libraryKind": "material", "document": document}));
            let saved = save_local_library_args(&mut args, || Ok(store.clone())).unwrap();
            assert!(saved.stored);
            assert_eq!(saved.library_id, "matlib.invented.ingress");
            let (mut args, _lease) = admit("save_local_library", json!({"projectId": "project:ingress", "document": document}));
            assert!(invalid_args(save_local_library_args(&mut args, || Ok(store.clone())).unwrap_err()).contains("`libraryKind`"));
            fs::remove_dir_all(store.parent().unwrap()).unwrap();
        }

        /// The screened admission through the command's own path (DEL-08-01
        /// Design §2.6; it replaces slice (a)'s hold): arguments decoded from
        /// a raw body under the moved lease rule, the priced parse, admission,
        /// one save dialog and the atomic write; the saved package reads back.
        #[test]
        fn report_package_save_admits_screened_requests_through_the_command_path() {
            use report_package_save::test_support::{args_body, desktop_request, model, no_store, sandbox, save_request, software};
            let body = args_body(&save_request(&desktop_request(&model()), &model()));
            let registry = registry(ScriptedHost::normal());
            let (mut args, mut lease) = admit_json(&registry, "save_report_package", ArgsDecoding::Moved, &body).unwrap();
            let decoded = report_package_save::save_report_package_args(&mut args).unwrap();
            drop(args);
            let growth = report_package_save::parse_lease_bytes(&decoded.request_text, &decoded.model_text, &decoded.input_manifest_text).unwrap();
            lease.grow_to(lease.bytes() + growth).unwrap();
            let _save_lock = crate::atomic_report_package_save::test_support::atomic_save_test_lock();
            let root = sandbox("command-path");
            let mut picks = 0usize;
            let receipt = save_report_package_with_picker(decoded, &software(), &mut no_store, &report_package_save::no_custody, |_| {
                picks += 1;
                Some(Ok(root.join("admitted.opsproj")))
            })
            .unwrap_or_else(|error| panic!("refused: {}", error.message));
            assert_eq!((receipt.outcome.as_str(), picks), ("saved", 1));
            let bytes = fs::read(root.join("admitted.opsproj")).unwrap();
            let read = open_pipe_stress_report_package::read_report_package_container(&bytes).unwrap();
            assert!(!read.export_blocked);
            assert_eq!(read.package_identity_sha256_hex, receipt.package_identity_sha256_hex);
            fs::remove_dir_all(&root).unwrap();
        }

        /// Clean, bound caller evidence over blocked content is refused
        /// through the command path before the save dialog, and nothing is written.
        #[test]
        fn report_package_save_refuses_forged_evidence_before_the_dialog() {
            use report_package_save::test_support::{args_body, desktop_request, model, no_store, sandbox, save_request, software};
            let mut request = desktop_request(&model());
            request["source_results"][0]["results"][0]["metadata"] = json!({"component": "c", "provenance": {"review_status": "quarantined"}});
            let body = args_body(&save_request(&request, &model()));
            let registry = registry(ScriptedHost::normal());
            let (mut args, _lease) = admit_json(&registry, "save_report_package", ArgsDecoding::Moved, &body).unwrap();
            let decoded = report_package_save::save_report_package_args(&mut args).unwrap();
            let root = sandbox("forged");
            let mut picks = 0usize;
            let error = match save_report_package_with_picker(decoded, &software(), &mut no_store, &report_package_save::no_custody, |_| {
                picks += 1;
                Some(Ok(root.join("forged.opsproj")))
            }) {
                Err(error) => error,
                Ok(receipt) => panic!("admitted: {}", receipt.code),
            };
            assert_eq!((error.code.as_str(), error.stage.as_str()), (report_package_save::PROTECTED_CONTENT_BLOCKED, "admit"));
            assert_eq!(error.diagnostics[0].path, "/request/source_results/0/results/0/metadata/provenance/review_status");
            assert_eq!(picks, 0, "no save dialog is requested");
            assert_eq!(fs::read_dir(&root).unwrap().count(), 0, "nothing is written");
            fs::remove_dir_all(&root).unwrap();
        }

        /// The raw-body arguments decode within the moved lease rule: the three
        /// texts are moved strings, the evidence structs of scalars.
        #[test]
        fn report_package_command_decodes_its_arguments() {
            use report_package_save::test_support::{args_body, desktop_request, model, save_request};
            let request = save_request(&desktop_request(&model()), &model());
            let body = args_body(&request);
            let registry = registry(ScriptedHost::normal());
            let (mut args, _lease) = admit_json(&registry, "save_report_package", ArgsDecoding::Moved, &body).unwrap();
            let decoded = report_package_save::save_report_package_args(&mut args).unwrap();
            assert_eq!(decoded.request_text, request.request_text);
            assert_eq!(decoded.model_text, request.model_text);
            assert_eq!(decoded.input_manifest_text, request.input_manifest_text);
            assert_eq!(decoded.screening, request.screening);
            assert_eq!(decoded.local_first, request.local_first);
            // Absent local-first evidence decodes as None (admission then refuses it).
            let mut without = body.clone();
            without.as_object_mut().unwrap().remove("localFirstEvidence");
            let (mut args, _lease) = admit_json(&registry, "save_report_package", ArgsDecoding::Moved, &without).unwrap();
            assert!(report_package_save::save_report_package_args(&mut args).unwrap().local_first.is_none());
            // The screening evidence's form is closed.
            let mut unknown = body.clone();
            unknown["screening"]["extra"] = json!(true);
            let (mut args, _lease) = admit_json(&registry, "save_report_package", ArgsDecoding::Moved, &unknown).unwrap();
            assert!(report_package_save::save_report_package_args(&mut args).is_err());
            // The 1.0.0 argument form is refused by name.
            let (mut args, _lease) = admit_json(&registry, "save_report_package", ArgsDecoding::Moved, &json!({"request": {}})).unwrap();
            let message = match report_package_save::save_report_package_args(&mut args).unwrap_err() {
                SolveJobError::InvalidRequest { message } => message,
                other => panic!("{other:?}"),
            };
            assert!(message.contains("`requestCanonicalText`"), "{message}");
            // The input manifest is a required argument (§2.6 item 1).
            let mut no_manifest = body.clone();
            no_manifest.as_object_mut().unwrap().remove("inputManifestCanonicalText");
            let (mut args, _lease) = admit_json(&registry, "save_report_package", ArgsDecoding::Moved, &no_manifest).unwrap();
            let message = match report_package_save::save_report_package_args(&mut args).unwrap_err() {
                SolveJobError::InvalidRequest { message } => message,
                other => panic!("{other:?}"),
            };
            assert!(message.contains("`inputManifestCanonicalText`"), "{message}");
        }

        /// The whole report-package save on one raw args body, under the
        /// counting allocator (DEL-04-07 memory-budget decision,
        /// "Report-package request pricing"): the buffered body, admission
        /// with the moved lease, argument decoding, the lease growth, the
        /// native admission (parse, binding, screening, conversion and the
        /// shared producer), a cancelled save dialog and the response, with
        /// the priced peak of every live allocation against the whole lease.
        /// Also measures the ingress peak: the parse and binding check of the
        /// three texts and the typed conversion, as
        /// `report_package_text_parse_stays_within_its_priced_growth` does.
        fn report_package_whole_command_within_its_lease(label: &str, body: &[u8]) {
            use crate::command_ingress::test_support::headers;
            use crate::command_ingress::{
                report_package_request_parse_bytes, INGRESS_ARGS_JSON_V1, REPORT_PACKAGE_REQUEST_REGIONS, REPORT_PACKAGE_WORKING_MEMORY_FACTOR,
            };
            use report_package_save::test_support::{no_store, software};
            let registry = registry(ScriptedHost::normal());
            let current = headers(Some(INGRESS_ARGS_JSON_V1));
            let (receipt_code, lease, whole) = {
                let ((code, lease), measured) = ingress::counting::measure(|| {
                    // The body as the IPC layer buffers it, held until the command returns.
                    let invoke_body = tauri::ipc::InvokeBody::Raw(body.to_vec());
                    let (mut args, mut lease) =
                        command_ingress::admit_body(&registry, &invoke_body, &current, "save_report_package", ArgsDecoding::Moved).unwrap();
                    let mut request = report_package_save::save_report_package_args(&mut args).unwrap();
                    drop(args);
                    grow_report_package_save_lease(&registry, &mut request, &mut lease).unwrap_or_else(|error| panic!("{label}: growth refused: {error:?}"));
                    let mut picks = 0usize;
                    let receipt = {
                        let mut session = report_package_save::UserReleaseSession { registry: &registry, lease: &mut lease };
                        report_package_save::save_report_package_session(
                            request,
                            &software(),
                            &mut no_store,
                            &report_package_save::no_custody,
                            &mut session,
                            |_| {
                                picks += 1;
                                None
                            },
                            &mut report_package_save::keep_no_entry,
                        )
                        .unwrap_or_else(|refusal| panic!("{label}: refused: {refusal:?}"))
                    };
                    assert_eq!(picks, 1);
                    let code = receipt.code.clone();
                    let response = respond::<_, String>(Ok(receipt)).unwrap();
                    drop(response);
                    let bytes = lease.bytes();
                    drop(lease);
                    drop(invoke_body);
                    (code, bytes)
                });
                (code, lease, measured.peak_priced)
            };
            assert_eq!(receipt_code, "REPORT-PACKAGE-SAVE-CANCELLED");
            assert_eq!(registry.pool().reserved_total(), 0);
            // The ingress peak and the request text's regions.
            let args: Value = serde_json::from_slice(body).unwrap();
            let text = args["requestCanonicalText"].as_str().unwrap().to_string();
            let model = args["modelCanonicalText"].as_str().unwrap().to_string();
            let manifest = args["inputManifestCanonicalText"].as_str().unwrap().to_string();
            drop(args);
            let (bound, regions) = ingress::prescan_regions(text.as_bytes(), &REPORT_PACKAGE_REQUEST_REGIONS).unwrap();
            let (_, ingress_peak) = ingress::counting::measure(|| {
                let request = report_package_save::parse_canonical("request", &text).unwrap();
                let model = report_package_save::parse_canonical("model", &model).unwrap();
                let manifest = report_package_save::parse_canonical("input_manifest", &manifest).unwrap();
                let packs = report_package_save::solve_rule_packs(&manifest).unwrap();
                drop((model, manifest, packs));
                report_package_save::typed_request(request).map(drop).unwrap();
            });
            let m = bound.materialization_bytes;
            let mib = |bytes: u64| bytes as f64 / (1024.0 * 1024.0);
            eprintln!(
                "{label}: body {} request text {} M {m} C_V {} C_T {} request growth {} W {REPORT_PACKAGE_WORKING_MEMORY_FACTOR} \
                 lease {lease} ({:.2} MiB; at W = 0 {} ({:.2} MiB)) ingress peak {} whole-command peak {whole}",
                body.len(),
                text.len(),
                regions.opaque,
                regions.typed,
                report_package_request_parse_bytes(&text).unwrap(),
                mib(lease),
                lease - REPORT_PACKAGE_WORKING_MEMORY_FACTOR * m,
                mib(lease - REPORT_PACKAGE_WORKING_MEMORY_FACTOR * m),
                ingress_peak.peak_priced,
            );
            assert!(ingress_peak.peak_priced <= whole, "{label}");
            assert!(whole <= lease, "{label}: whole-command priced peak {whole} exceeds the lease {lease}");
        }

        /// The whole command on the committed witness request
        /// (`del1005_export_results_success_input.json`, as the desktop
        /// builder derives its request): its peak with the buffered body is
        /// within the whole lease.
        #[test]
        fn report_package_save_whole_command_peak_is_within_its_lease() {
            use report_package_save::test_support::{args_body, desktop_request, model, save_request};
            let body = serde_json::to_vec(&args_body(&save_request(&desktop_request(&model()), &model()))).unwrap();
            report_package_whole_command_within_its_lease("witness", &body);
        }

        /// The whole command on route 009 with its optional run record
        /// (DEL-08-01 REQ-023 "Basis"): the user-release vectors' basis, the
        /// committed model and sparse solve, with the record given, so the
        /// record's growth and check are within the measured lease.
        #[test]
        fn report_package_save_whole_command_with_a_run_record_is_within_its_lease() {
            use report_package_save::test_support::{args_body, desktop_request_from, model, save_request_with};
            let vectors: Value = serde_json::from_str(include_str!("../../../../fixtures/reports/invented/user_release_derivation_vectors.json")).unwrap();
            let source: Value = serde_json::from_str(include_str!("../../../../fixtures/results/preview_physics_connected_sparse.json")).unwrap();
            let vector = &vectors["vectors"][0];
            let (model, manifest) = (model(), vector["input_manifest"].clone());
            let request = desktop_request_from(&model, &manifest, &source);
            let mut body = args_body(&save_request_with(&request, &model, &manifest));
            body["analysisRunCanonicalText"] = json!(open_pipe_stress_canonical_json::canonical_json(&vector["run_record"]));
            report_package_whole_command_within_its_lease("route 009 with a run record", &serde_json::to_vec(&body).unwrap());
        }

        /// The whole command on the demo's request: the bundled demo
        /// (`invented_demo_model.json`) with its committed dense result
        /// (`invented_demo_result_preview_physics_1_dense.json`), as the
        /// native smoke saves it. The request (about 7 MB) is not committed;
        /// generate its raw args body with the desktop's request builder, then
        /// run this test with the same variable (an absolute path; the first
        /// command from `apps/desktop`, the second from `apps/desktop/src-tauri`):
        ///
        /// ```text
        /// OPENPIPESTRESS_DEMO_REPORT_PACKAGE_REQUEST=/abs/demo-request.json \
        ///   npx vitest run src/test-support/demoReportPackageRequest.test.ts
        /// OPENPIPESTRESS_DEMO_REPORT_PACKAGE_REQUEST=/abs/demo-request.json \
        ///   cargo test --locked --offline report_package_save_demo_request -- --ignored --nocapture
        /// ```
        #[test]
        #[ignore = "needs the generated demo request in OPENPIPESTRESS_DEMO_REPORT_PACKAGE_REQUEST"]
        fn report_package_save_demo_request_peak_is_within_its_lease() {
            let path = std::env::var("OPENPIPESTRESS_DEMO_REPORT_PACKAGE_REQUEST")
                .expect("OPENPIPESTRESS_DEMO_REPORT_PACKAGE_REQUEST names the generated demo request");
            let body = fs::read(&path).unwrap_or_else(|error| panic!("{path}: {error}"));
            report_package_whole_command_within_its_lease("demo", &body);
        }

        #[test]
        fn local_result_save_command_decodes_its_typed_request() {
            let dir = scratch_store("result-save").parent().unwrap().to_path_buf();
            let text = "{\"value\":350}";
            let href = format!(
                "data:application/json;charset=utf-8,{}",
                text.bytes().map(|b| format!("%{b:02X}")).collect::<String>()
            );
            let request = json!({
                "href": href, "file_name": "openpipestress-preview-results-run-1.json",
                "screening": {"route_id": "DOTH-JSON-001", "export_context": "local_private", "explicit_local_private_intent": true,
                    "blocked": false, "materialization_withheld": false, "lossless_required": true, "exact_payload_match": true,
                    "blocking_count": 0},
                "local_first": {"route_id": "DOTH-JSON-001", "export_context": "local_private", "storage_context": "local_private",
                    "action": "include_metadata_only", "reason_code": "PRIVATE_LOCAL_METADATA_ALLOWED", "blocked": false,
                    "metadata_only": true, "explicit_local_private_intent": true}
            });
            let (mut args, _lease) = admit("save_local_result_json", json!({"request": request}));
            let decoded = save_local_result_json_args(&mut args).unwrap();
            let receipt = native_result_download::save_request(decoded, || Ok::<_, ()>(dir.clone())).unwrap();
            assert_eq!(fs::read(dir.join(&receipt.file_name)).unwrap(), text.as_bytes());
            // deny_unknown_fields still refuses, with a bounded message.
            let mut unknown = request.clone();
            unknown["directory"] = json!("/tmp");
            let (mut args, _lease) = admit("save_local_result_json", json!({"request": unknown}));
            let message = match save_local_result_json_args(&mut args).unwrap_err() {
                SolveJobError::InvalidRequest { message } => message,
                other => panic!("{other:?}"),
            };
            assert!(message.contains("unknown field `directory`"), "{message}");
            fs::remove_dir_all(&dir).unwrap();
        }

        /// The typed decodings of the moved commands allocate within their
        /// lease for representative and adversarial bodies (long strings in
        /// refused positions, long valid strings).
        #[test]
        fn typed_argument_decodings_stay_within_the_moved_lease() {
            let long = "\u{85}\u{1}".repeat(30_000);
            let model = load_preview_model().unwrap();
            let project_bodies = [
                json!({"request": {"project_id": "p", "project_name": "n", "model": model, "mechanics_result": {"r": [1.5, 2.5]}}}),
                json!({"request": long.clone()}),
                json!({"request": {"project_id": long.clone(), "project_name": [long.clone()], "model": {}}}),
                json!({"request": {"project_id": "p", "project_name": "n", "model": {}, "confirmed_revision": {"k": long.clone()}}}),
            ];
            for body in &project_bodies {
                let raw = serde_json::to_vec(body).unwrap();
                check_decode_bound(&raw, ArgsDecoding::Moved, |args| {
                    let _ = save_local_project_args(args, || Err("no store in the bound test".to_string()));
                });
            }
            for target in [json!({"target_type": "node", "id": long.clone()}), json!(long.clone()), json!([long.clone()]), json!({"id": 1})] {
                let raw = serde_json::to_vec(&json!({"mechanicsResult": {"a": 1}, "selectedTarget": target})).unwrap();
                check_decode_bound(&raw, ArgsDecoding::Moved, |args| {
                    let _ = args.decode::<Option<SelectedReviewTarget>>("selectedTarget");
                });
            }
            let report = report_package_save::test_support::save_request(
                &report_package_save::test_support::desktop_request(&report_package_save::test_support::model()),
                &report_package_save::test_support::model(),
            );
            let clean = report_package_save::test_support::args_body(&report);
            let mut refused_screening = clean.clone();
            refused_screening["screening"]["blocking_count"] = json!(long.clone());
            let mut refused_local_first = clean.clone();
            refused_local_first["localFirstEvidence"]["blocked"] = json!(long.clone());
            let mut refused_text = clean.clone();
            refused_text["requestCanonicalText"] = json!([long.clone()]);
            let mut refused_manifest = clean.clone();
            refused_manifest["inputManifestCanonicalText"] = json!([long.clone()]);
            for body in [clean, refused_screening, refused_local_first, refused_text, refused_manifest] {
                let raw = serde_json::to_vec(&body).unwrap();
                let _ = check_decode_bound(&raw, ArgsDecoding::Moved, |args| report_package_save::save_report_package_args(args).map(drop));
            }
            let screening = json!({"route_id": "DOTH-JSON-001", "export_context": "local_private",
                "explicit_local_private_intent": true, "blocked": false, "materialization_withheld": false,
                "lossless_required": true, "exact_payload_match": true, "blocking_count": 0});
            for (href, blocked) in [(json!(format!("data:application/json;charset=utf-8,{}", "%7B%7D".repeat(50_000))), json!(false)), (json!("x"), json!(long.clone()))] {
                let mut screening = screening.clone();
                screening["blocked"] = blocked;
                let request = json!({"href": href, "file_name": "f.json", "screening": screening, "local_first": screening});
                let raw = serde_json::to_vec(&json!({"request": request})).unwrap();
                let _ = check_decode_bound(&raw, ArgsDecoding::Moved, |args| save_local_result_json_args(args).map(drop));
            }
        }
    }

    /// The node-proximity tolerance control's path (DEL-02-01 Design §3.8;
    /// DEL-04-06 Design `model-topology-checks.md`): the desktop applies
    /// `set_model_setting` / `clear_model_setting` through the apply command, and
    /// the native solve reads the result. An anchored node 3 mm from node:N-140
    /// warns at the 5 mm default and not at a 2 mm tolerance; one 8 mm away warns
    /// at 1 cm (10 mm) and, reset to the default, does not. Invented data only.
    #[test]
    fn a_tolerance_set_through_the_apply_command_changes_which_nodes_warn() {
        fn with_near_node(gap_m: f64) -> Value {
            let mut model = read_fixture("invented_demo_model.json").expect("bundled preview model loads");
            assert!(model.get("model_settings").is_none());
            let position = model["nodes"].as_array().unwrap().iter().find(|node| node["id"] == "node:N-140").unwrap()["position"].clone();
            let y = position["y"].as_f64().unwrap() + gap_m;
            model["nodes"].as_array_mut().unwrap().push(json!({"id":"node:near","position":{"x":position["x"],"y":y,"z":position["z"]},"provenance":"invented_test_node"}));
            model["supports"].as_array_mut().unwrap().push(json!({"id":"support:near","node":"node:near","family":"anchor","restraints":["UX","UY","UZ","RX","RY","RZ"],"provenance":"invented_test_support"}));
            model
        }
        fn intent(model: &Value, change_kind: &str, after: &str, unit: &str, dimension: &str) -> Value {
            let before = model
                .pointer("/model_settings/node_proximity_tolerance")
                .map(open_pipe_stress_operation_applier::canonical_json)
                .unwrap_or_else(|| "not_present".into());
            json!({
                "operation_id": format!("op:model-settings:{change_kind}"), "operation_kind": "modify", "operation_status": "proposed",
                "author_type": "user", "target": {"object_type": "Project", "ref": model["project"]["id"]},
                "change": {"change_id": format!("change:model-settings:{change_kind}"), "change_kind": change_kind,
                    "field_label": "Node-proximity tolerance", "field_path": "model_settings.node_proximity_tolerance",
                    "before": before, "after": after, "unit": unit, "dimension": dimension, "source_note": "invented test input"},
                "validation": {"schema_validation":"not_run","constraint_validation":"not_run","unit_validation":"not_run",
                    "diff_preview_status":"not_generated","application_status":"not_applied"},
                "audit_boundary": {"mutation_route":"structured_operations_only","direct_model_mutation_allowed":false,
                    "requires_user_acceptance":true,"mutates_accepted_model_state":false},
                "professional_boundary": {"human_review_required":true,"software_makes_compliance_claim":false,
                    "software_makes_certification_claim":false,"software_makes_sealing_claim":false,
                    "software_makes_approval_claim":false,"software_makes_authentication_claim":false},
                "rationale": "Invented node-proximity tolerance test"
            })
        }
        fn applied(model: &Value, intent: Value) -> Value {
            let outcome = apply_model_operation_value(model.clone(), intent, None).expect("command returns outcome");
            assert_eq!(outcome["validation"]["application_status"], "applied_to_session_model", "{}", outcome["diagnostics"]);
            outcome["applied_model"].clone()
        }
        fn near_pairs(model: &Value, mode: PreviewSolverMode) -> Vec<Value> {
            let solved = solve_preview_mechanics_value_with_mode(model.clone(), mode).expect("solve returns an envelope");
            let diagnostics = solved["diagnostics"].as_array().cloned().unwrap_or_default();
            assert!(diagnostics.iter().all(|item| item["severity"] != "blocking"), "{diagnostics:?}");
            diagnostics
                .into_iter()
                .filter(|item| item["code"] == "NODE_NEAR_DUPLICATE")
                .map(|item| item["affected_refs"].clone())
                .collect()
        }
        let pair = json!(["node:N-140", "node:near"]);
        for mode in [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny] {
            let three_mm = with_near_node(0.003);
            assert_eq!(near_pairs(&three_mm, mode), vec![pair.clone()], "3 mm warns at the default");
            let two_mm_tolerance = applied(&three_mm, intent(&three_mm, "set_model_setting", "2", "mm", "length"));
            assert_eq!(two_mm_tolerance["model_settings"], json!({"node_proximity_tolerance": {"value": 2.0, "unit": "mm"}}));
            assert!(near_pairs(&two_mm_tolerance, mode).is_empty(), "3 mm does not warn at 2 mm");

            let eight_mm = with_near_node(0.008);
            assert!(near_pairs(&eight_mm, mode).is_empty(), "8 mm does not warn at the default");
            let one_cm_tolerance = applied(&eight_mm, intent(&eight_mm, "set_model_setting", "10", "mm", "length"));
            assert_eq!(near_pairs(&one_cm_tolerance, mode), vec![pair.clone()], "8 mm warns at 1 cm");
            let reset = applied(&one_cm_tolerance, intent(&one_cm_tolerance, "clear_model_setting", "not_present", "none", "dimensionless"));
            assert!(reset.get("model_settings").is_none(), "reset never writes the default");
            assert!(near_pairs(&reset, mode).is_empty(), "reset to the default, 8 mm does not warn");
        }
    }

    /// DEL-02-02 Design `project-unit-selection.md` §2.8, §4 "Through the apply
    /// command": a force-key change applied through the apply command changes
    /// `project.units.force` and nothing else, and the same model solves to the
    /// same rows (the solver reads only the length key). Invented data only.
    #[test]
    fn a_project_unit_change_through_the_apply_command_changes_one_key_and_no_result() {
        let model = read_fixture("invented_demo_model.json").expect("bundled preview model loads");
        assert_eq!(model["project"]["units"]["force"], "N");
        let intent = json!({
            "operation_id": "op:project-units:force", "operation_kind": "modify", "operation_status": "proposed",
            "author_type": "user", "target": {"object_type": "Project", "ref": model["project"]["id"]},
            "change": {"change_id": "change:project-units:force", "change_kind": "set_project_unit",
                "field_label": "Project force unit", "field_path": "project.units.force",
                "before": "N", "after": "lbf", "unit": "lbf", "dimension": "force", "source_note": "invented test input"},
            "validation": {"schema_validation":"not_run","constraint_validation":"not_run","unit_validation":"not_run",
                "diff_preview_status":"not_generated","application_status":"not_applied"},
            "audit_boundary": {"mutation_route":"structured_operations_only","direct_model_mutation_allowed":false,
                "requires_user_acceptance":true,"mutates_accepted_model_state":false},
            "professional_boundary": {"human_review_required":true,"software_makes_compliance_claim":false,
                "software_makes_certification_claim":false,"software_makes_sealing_claim":false,
                "software_makes_approval_claim":false,"software_makes_authentication_claim":false},
            "rationale": "Invented project-unit test"
        });
        let outcome = apply_model_operation_value(model.clone(), intent, None).expect("command returns outcome");
        assert_eq!(outcome["validation"]["application_status"], "applied_to_session_model", "{}", outcome["diagnostics"]);
        assert_eq!(
            outcome["diff_preview"],
            json!([{"entity_ref": model["project"]["id"], "object_type": "Project", "field_path": "project.units.force",
                "before": "N", "after": "lbf", "unit": "lbf", "dimension": "force", "change_kind": "set_project_unit"}])
        );
        let applied = outcome["applied_model"].clone();
        let mut expected = model.clone();
        expected["project"]["units"]["force"] = json!("lbf");
        assert_eq!(applied, expected, "only project.units.force changed");
        assert_ne!(
            open_pipe_stress_operation_applier::canonical_json(&applied),
            open_pipe_stress_operation_applier::canonical_json(&model),
            "the edit changes the document and its hash"
        );
        for mode in [PreviewSolverMode::SparseInteractive, PreviewSolverMode::DenseScrutiny] {
            let before = solve_preview_mechanics_value_with_mode(model.clone(), mode).expect("solve returns an envelope");
            let after = solve_preview_mechanics_value_with_mode(applied.clone(), mode).expect("solve returns an envelope");
            assert!(!before["results"].as_array().unwrap().is_empty(), "the model solves");
            assert_eq!(before["results"], after["results"], "the same rows");
            assert_eq!(before["status"], after["status"]);
        }
    }
}

#[cfg(test)]
mod replace_confirmation_tests {
    use super::*;

    fn scratch_store(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "swbpipe-{label}-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let store = root.join(PROJECT_STORE_FILE);
        drop(open_project_store(&store).unwrap());
        store
    }

    fn invented_model(id: &str, name: &str) -> Value {
        let mut model = load_preview_model().unwrap();
        model["project"]["id"] = json!(id);
        model["project"]["name"] = json!(name);
        model
    }

    /// An unconfirmed write through the commands' own store path, alternating
    /// create and save as the two writers' commands.
    fn unconfirmed_write(store: &Path, id: &str, name: &str, save: bool) -> Result<(), String> {
        let model = invented_model(id, name);
        if save {
            let request = SaveLocalProjectRequest::from_value(json!({
                "project_id": id, "project_name": name, "model": model
            })).unwrap();
            save_project_in_store(store.to_path_buf(), request).map(|_| ())
        } else {
            create_project_in_store(store.to_path_buf(), model, None, None, None, None, None, None, None, None).map(|_| ())
        }
    }

    /// Writer A holds the store's write lock between its check and its write.
    /// Writer B, a second connection as another window or process would hold,
    /// cannot run its check meanwhile: it waits, then sees A's row and is refused.
    /// (With the check outside the transaction, B's check would read the empty
    /// store while A held the lock, and B would then overwrite A's project.)
    #[test]
    fn a_second_writer_cannot_pass_the_check_while_the_first_is_writing() {
        let store = scratch_store("check-and-write");
        let id = "project:invented-race";
        let (mut first, _) = open_project_store(&store).unwrap();
        let transaction = first.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).unwrap();
        refuse_unconfirmed_replacement(&transaction, id, None, None).expect("A: nothing stored yet");
        let second_store = store.clone();
        let second = std::thread::spawn(move || unconfirmed_write(&second_store, id, "Writer B", false));
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(!second.is_finished(), "B must wait for A's write lock before it can check");
        write_project_rows(&transaction, id, "Writer A", &invented_model(id, "Writer A"), &json!([]), &Value::Null,
            &Value::Null, &Value::Null, &Value::Null, &Value::Null, &Value::Null).unwrap();
        transaction.commit().unwrap();
        let refused = second.join().unwrap().expect_err("B is refused");
        assert!(refused.starts_with("PROJECT-ID-EXISTS: project `project:invented-race` (\"Writer A\""), "{refused}");
        let (connection, _) = open_project_store(&store).unwrap();
        assert_eq!(stored_project_entry(&connection, id).unwrap().unwrap().project_name, "Writer A");
        fs::remove_dir_all(store.parent().unwrap()).unwrap();
    }

    /// Two writers race for the same new id: exactly one writes; the other is refused.
    #[test]
    fn two_concurrent_writers_to_the_same_new_id_never_both_write() {
        for round in 0..20 {
            let store = scratch_store("concurrent-writers");
            let id = format!("project:invented-race-{round}");
            let barrier = Arc::new(std::sync::Barrier::new(2));
            let writers: Vec<_> = [("Writer A", false), ("Writer B", round % 2 == 1)].into_iter().map(|(name, save)| {
                let (store, id, barrier) = (store.clone(), id.clone(), Arc::clone(&barrier));
                std::thread::spawn(move || { barrier.wait(); unconfirmed_write(&store, &id, name, save).map(|()| name) })
            }).collect();
            let results: Vec<_> = writers.into_iter().map(|writer| writer.join().unwrap()).collect();
            let written: Vec<_> = results.iter().filter_map(|result| result.as_ref().ok().copied()).collect();
            assert_eq!(written.len(), 1, "round {round}: {results:?}");
            assert!(results.iter().any(|result| matches!(result, Err(error) if error.starts_with("PROJECT-ID-EXISTS"))), "round {round}: {results:?}");
            let (connection, _) = open_project_store(&store).unwrap();
            assert_eq!(stored_project_entry(&connection, &id).unwrap().unwrap().project_name, written[0]);
            fs::remove_dir_all(store.parent().unwrap()).unwrap();
        }
    }

    #[test]
    fn a_stored_project_is_never_replaced_without_confirmation() {
        let root = std::env::temp_dir().join(format!(
            "swbpipe-replace-confirmation-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let (mut connection, _) = open_project_store(&root.join(PROJECT_STORE_FILE)).unwrap();
        let model = load_preview_model().unwrap();
        let id = model["project"]["id"].as_str().unwrap().to_string();
        // Nothing stored yet: a first save needs no confirmation.
        refuse_unconfirmed_replacement(&connection, &id, None, None).expect("first save");
        upsert_project(&mut connection, &id, "Invented demo", &model, &json!([]), &Value::Null, &Value::Null,
            &Value::Null, &Value::Null, &Value::Null, &Value::Null).unwrap();
        let refused = refuse_unconfirmed_replacement(&connection, &id, None, None).expect_err("unconfirmed replacement");
        assert!(refused.starts_with("PROJECT-ID-EXISTS: project `project:invented-demo-loop-01` (\"Invented demo\", last saved at unix "), "{refused}");
        let entry = stored_project_entry(&connection, &id).unwrap().unwrap();
        let shown = stored_revision(&connection, &entry).unwrap();
        refuse_unconfirmed_replacement(&connection, &id, Some(&shown), None).expect("Replace of the revision shown");
        refuse_unconfirmed_replacement(&connection, "project:another", None, None).expect("another id");
        // A save in place is admitted only from the stored revision.
        let base = json!({"algorithm": "sha256", "value": "sha256:base"});
        upsert_project(&mut connection, &id, "Invented demo", &model, &json!([]), &Value::Null, &Value::Null,
            &Value::Null, &Value::Null, &Value::Null, &base).unwrap();
        refuse_unconfirmed_replacement(&connection, &id, None, Some("sha256:base")).expect("save in place");
        let moved = refuse_unconfirmed_replacement(&connection, &id, None, Some("sha256:older")).expect_err("stale base");
        assert!(moved.starts_with("PROJECT-BASE-MOVED: project `project:invented-demo-loop-01` (\"Invented demo\", last saved at unix "), "{moved}");
        // A Replace confirms the revision the prompt showed; one saved since is not confirmed.
        let entry = stored_project_entry(&connection, &id).unwrap().unwrap();
        let current = stored_revision(&connection, &entry).unwrap();
        assert!(current.starts_with(&format!("sha256:base@{}@", entry.updated_at_unix)), "{current}");
        // Two different writes in the same second have different revisions (the
        // row fingerprint), even without an envelope hash.
        upsert_project(&mut connection, &id, "Invented demo", &model, &json!(["edited"]), &Value::Null, &Value::Null,
            &Value::Null, &Value::Null, &Value::Null, &base).unwrap();
        let after_edit = stored_revision(&connection, &stored_project_entry(&connection, &id).unwrap().unwrap()).unwrap();
        assert_ne!(after_edit, current);
        upsert_project(&mut connection, &id, "Invented demo", &model, &json!([]), &Value::Null, &Value::Null,
            &Value::Null, &Value::Null, &Value::Null, &base).unwrap();
        let current = stored_revision(&connection, &stored_project_entry(&connection, &id).unwrap().unwrap()).unwrap();
        refuse_unconfirmed_replacement(&connection, &id, Some(&current), Some("sha256:older")).expect("Replace of the shown revision");
        let replaced_unseen = refuse_unconfirmed_replacement(&connection, &id, Some(&shown), None).expect_err("revision saved after the prompt");
        assert!(replaced_unseen.starts_with("PROJECT-BASE-MOVED") && replaced_unseen.contains("after the replace prompt showed it"), "{replaced_unseen}");
        upsert_project(&mut connection, &id, "Invented demo", &model, &json!([]), &Value::Null, &Value::Null,
            &Value::Null, &Value::Null, &Value::Null, &Value::Null).unwrap();
        assert!(refuse_unconfirmed_replacement(&connection, &id, None, Some("")).unwrap_err().starts_with("PROJECT-BASE-MOVED"), "no stored hash: asks");
        let entry = stored_project_entry(&connection, &id).unwrap().expect("entry");
        assert_eq!((entry.project_id.as_str(), entry.project_name.as_str()), (id.as_str(), "Invented demo"));
        assert!(stored_project_entry(&connection, "project:another").unwrap().is_none());
        drop(connection);
        fs::remove_dir_all(&root).unwrap();
    }
}

#[cfg(test)]
mod independent_round1_review {
    use super::*;
    use report_package_save::{test_support::*, *};
    use serde_json::json;

    fn check(request: &Value, model: &Value) -> Result<AdmittedReportPackage, ReportPackageSaveCommandError> {
        admit_report_package(save_request(request, model), &software(), &mut no_store)
    }

    #[test]
    fn independent_blocked_disposition_matrix() {
        let statuses = [
            ("redistribution_status", vec!["protected_suspected", "rejected"]),
            ("review_status", vec!["quarantined", "rejected"]),
            ("privacy_class", vec!["protected_suspected", "quarantined", "rejected"]),
            ("privacy_classification", vec!["protected_suspected", "quarantined", "rejected"]),
            ("classification", vec!["protected_suspected", "quarantined", "rejected"]),
            ("lifecycle_status", vec!["quarantined", "rejected"]),
        ];
        let sites = ["/report/report_sections/provenance_notes/0/review_probe", "/result_documents/0/result_envelope/review_probe", "/source_results/0/results/0/metadata", "/state_comparison_handoff_records/0/review_probe", "/audit_manifest/rule_pack_refs"];
        let mut cases=0;
        for (key, values) in statuses {
            for value in values {
                for site in sites {
                    let m=model(); let mut r=desktop_request(&m);
                    if site.ends_with("review_probe") { let (parent,key)=site.rsplit_once('/').unwrap(); r.pointer_mut(parent).unwrap()[key]=json!({}); }
                    let target=r.pointer_mut(site).expect(site);
                    *target=json!([{ "a/b~c": [{ "provenance": {key: value} }]}]);
                    let err=check(&r,&m).unwrap_err();
                    assert_eq!(err.code, PROTECTED_CONTENT_BLOCKED, "{site} {key} {value}");
                    assert!(err.diagnostics.iter().any(|d|d.path.contains("a~1b~0c")));
                    cases+=1;
                }
                let mut m=model(); m["nodes"][0]["review_probe"]=json!([{ "provenance": {key:value}}]);
                let r=desktop_request(&m); assert_eq!(check(&r,&m).unwrap_err().code,PROTECTED_CONTENT_BLOCKED); cases+=1;
            }
        }
        eprintln!("independent blocked cases: {cases}");
    }

    #[test]
    fn independent_structured_dispositions_must_be_refused() {
        let mut failures=Vec::new(); let mut cases=0;
        for key in ["redistribution_status","review_status","privacy_class","privacy_classification","classification","lifecycle_status"] {
            for value in [json!(["quarantined"]),json!({"value":"protected_suspected"})] {
                for is_model in [false,true] {
                    let mut m=model();
                    if is_model {m["nodes"][0][key]=value.clone();}
                    let mut r=desktop_request(&m);
                    if !is_model {r["report"]["report_sections"]["provenance_notes"][0][key]=value.clone();}
                    let result=check(&r,&m); cases+=1;
                    match result {
                        Err(err) if err.code==DISPOSITION_MALFORMED=>(),
                        other=>failures.push(format!("model={is_model} {key} {value}: {}",match other {Ok(_)=>"ADMITTED".to_string(),Err(e)=>e.code})),
                    }
                }
            }
        }
        eprintln!("structured cases: {cases}; failures: {failures:?}");
        assert!(failures.is_empty(),"{}",failures.join("; "));
    }

    #[test]
    fn independent_request_only_refs_all_carriers() {
        let sites=["/report/report_sections/provenance_notes/0", "/result_documents/0/result_envelope", "/source_results/0/results/0", "/state_comparison_handoff_records/0", "/audit_manifest"];
        for site in sites {
            let m=model(); let mut r=desktop_request(&m);
            r.pointer_mut(site).unwrap()["library_ref"]=json!({"library_kind":"material","library_id":" review-lib ","record_id":" review-record "});
            for store_error in [false,true] {
                let mut calls=0;
                let mut lookup=|pid:&str,kind:&str,id:&str| {calls+=1; assert_eq!(pid,m["project"]["id"].as_str().unwrap());assert_eq!((kind,id),("material","review-lib"));
                    if store_error {Err("review-store-error".to_string())} else {Ok(Some(json!({"material_records":[{"material_id":"review-record","review_status":"quarantined"}]})))} };
                let e=admit_report_package(save_request(&r,&m),&software(),&mut lookup).unwrap_err();
                assert_eq!(e.code,if store_error {LIBRARY_STORE_UNAVAILABLE}else{PROTECTED_CONTENT_BLOCKED});assert_eq!(calls,1);
            }
        }
    }

    #[test]
    fn independent_order_binding_and_cancel() {
        let mut m=model(); m["nodes"][0]["review_status"]=json!("quarantined");
        let mut r=desktop_request(&m); r["report"]["report_context"]["software_name"]=json!("incorrect");
        let mut args=save_request(&r,&m); args.screening.payload_sha256="sha256:unbound".to_string();
        assert_eq!(admit_report_package(args,&software(),&mut no_store).unwrap_err().code,EVIDENCE_UNBOUND);
        assert_eq!(check(&r,&m).unwrap_err().code,PROTECTED_CONTENT_BLOCKED);
        let m=model(); let r=desktop_request(&m);
        let admitted=check(&r,&m).unwrap(); let receipt=save_admitted_report_package(admitted,|_|None).unwrap();
        assert_eq!((receipt.outcome.as_str(),receipt.byte_count),("cancelled",0));
    }
}

#[cfg(test)]
mod independent_round2_review {
    use super::*;
    use report_package_save::{test_support::*, *};
    use export_disposition_screen::{screen_document,malformed_dispositions};
    use serde_json::json;
    fn check(payload: Value, is_model: bool, deep: bool) -> Result<AdmittedReportPackage,ReportPackageSaveCommandError> {
        let mut m=model();
        if is_model {m["nodes"][0]["review_probe"]=if deep {json!([{"a/b~c":[payload.clone()]}])}else{payload.clone()};}
        let mut r=desktop_request(&m);
        if !is_model {r["report"]["report_sections"]["provenance_notes"][0]["review_probe"]=if deep {json!([{"a/b~c":[payload]}])}else{payload};}
        admit_report_package(save_request(&r,&m),&software(),&mut no_store)
    }
    #[test]
    fn forged_pack_markers_cannot_hide_blocking_strings() {
        let mut cases=0;
        for key in ["redistribution_status","review_status","privacy_class","privacy_classification","classification","lifecycle_status","public_repository_policy","arbitrary"] {
            for status in ["protected_suspected","quarantined","rejected"] {
                for is_model in [false,true] {for deep in [false,true] {
                    let payload=json!({"rule_pack_kind":"open_pipe_stress_rule_pack","classification":{key:status}});
                    let result=check(payload,is_model,deep);
                    // Round 2: the marker grants nothing here, so the classification object is malformed if no member blocks first.
                    assert!(matches!(&result,Err(e) if e.code==PROTECTED_CONTENT_BLOCKED || e.code==DISPOSITION_MALFORMED),"{is_model} {deep} {key} {status}: {result:?}"); cases+=1;
                }}
            }
        }
        eprintln!("R2 forged-marker blocking-string cases: {cases}");
    }
    #[test]
    fn structured_members_and_wrong_markers_refuse() {
        let mut cases=0;
        for key in ["redistribution_status","review_status","privacy_class","privacy_classification","classification","lifecycle_status"] {
            for marker in [Value::Null,json!(true),json!("wrong")] {
                for value in [json!({"value":"protected_suspected"}),json!(["quarantined"])] {
                    for is_model in [false,true] {
                        let p=json!({"rule_pack_kind":marker,key:value});
                        assert!(matches!(check(p,is_model,true),Err(e) if e.code==DISPOSITION_MALFORMED));cases+=1;
                    }
                }
            }
        }
        for key in ["redistribution_status","review_status","privacy_class","privacy_classification","classification","lifecycle_status","public_repository_policy","arbitrary"] {
            for value in [json!({"value":"clear"}),json!(["clear"])] {
                for is_model in [false,true] {
                    let p=json!({"rule_pack_kind":"open_pipe_stress_rule_pack","classification":{key:value}});
                    assert!(matches!(check(p,is_model,true),Err(e) if e.code==DISPOSITION_MALFORMED));cases+=1;
                }
            }
        }
        eprintln!("R2 structured / wrong-marker cases: {cases}");
    }
    #[test]
    fn nested_classification_objects_must_be_refused_even_with_pack_markers() {
        let mut failures=vec![];let mut cases=0;
        for is_model in [false,true] {for deep in [false,true] {
            let p=json!({"rule_pack_kind":"open_pipe_stress_rule_pack","classification":{"rule_pack_kind":"open_pipe_stress_rule_pack","classification":{"value":"clear"}}});
            let result=check(p,is_model,deep);cases+=1;
            match result {Err(e) if e.code==DISPOSITION_MALFORMED=>(),other=>failures.push(format!("model={is_model} deep={deep}: {}",match other {Ok(_)=>"ADMITTED".to_string(),Err(e)=>e.code}))}
        }}
        eprintln!("R2 nested-classification cases: {cases}; failures={failures:?}");assert!(failures.is_empty());
    }
    #[test]
    fn classification_recursion_still_blocks_strings() {
        let mut cases=0;
        for depth in 1..=8 {for status in ["protected_suspected","quarantined","rejected"] {
            let mut classification=json!({"arbitrary":status});
            for _ in 0..depth {classification=json!({"rule_pack_kind":"open_pipe_stress_rule_pack","classification":classification});}
            for is_model in [false,true] {
                assert!(matches!(check(classification.clone(),is_model,true),Err(e) if e.code==PROTECTED_CONTENT_BLOCKED || e.code==DISPOSITION_MALFORMED));cases+=1;
            }
        }}
        eprintln!("R2 recursive marker blocking cases: {cases}");
    }
    #[test]
    fn committed_clear_library_and_rule_pack_fixtures_pass() {
        // Rule packs with their root classification admitted; libraries with none.
        let packs=[include_str!("../../../../fixtures/product_preview/invented_demo_rule_pack.json"),include_str!("../../../../examples/rule_packs/invented_demo.yaml")];
        let libraries=[include_str!("../../../../fixtures/material/invented_material_library_valid.json"),include_str!("../../../../fixtures/component/invented_component_library_valid.json"),
            include_str!("../../../../fixtures/component/invented_section_library_valid.json"),include_str!("../../../../fixtures/component/invented_section_component_library_valid.json"),
            include_str!("../../../../fixtures/hanger/invented_hanger_library_valid.json")];
        for text in packs {
            let value:Value=serde_json::from_str(text).unwrap();
            assert!(value["classification"].is_object());
            assert!(malformed_dispositions(&value).is_empty(),"{:?}",malformed_dispositions(&value));
            assert!(screen_document(&value).is_empty(),"{:?}",screen_document(&value));
        }
        for text in libraries {
            let value:Value=serde_json::from_str(text).unwrap();
            assert!(export_disposition_screen::malformed_values(&value).is_empty(),"{:?}",export_disposition_screen::malformed_values(&value));
            assert!(export_disposition_screen::screen_value(&value).is_empty(),"{:?}",export_disposition_screen::screen_value(&value));
        }
        eprintln!("R2 committed clear library / rule-pack fixtures: {}",packs.len()+libraries.len());
    }
}

#[cfg(test)]
mod independent_round2_context {
    use super::*;
    use report_package_save::{test_support::*,*};
    use serde_json::json;
    /// Round 2 (the reviewer's context probe, now a regression): a forged
    /// `rule_pack_kind` grants no exemption in a request provenance note or a
    /// model node; the classification object is malformed.
    #[test]
    fn a_forged_rule_pack_marker_grants_nothing_in_request_or_model() {
        for is_model in [false,true] {
            let mut m=model();
            if is_model {m["nodes"][0]["rule_pack_kind"]=json!("open_pipe_stress_rule_pack");m["nodes"][0]["classification"]=json!({"value":"clear"});}
            let mut r=desktop_request(&m);
            if !is_model {r["report"]["report_sections"]["provenance_notes"][0]["rule_pack_kind"]=json!("open_pipe_stress_rule_pack");r["report"]["report_sections"]["provenance_notes"][0]["classification"]=json!({"value":"clear"});}
            let result=admit_report_package(save_request(&r,&m),&software(),&mut no_store);
            let error=match result {Err(e)=>e,Ok(_)=>panic!("forged marker admitted in {}",if is_model {"model node"}else{"request provenance"})};
            assert_eq!(error.code,DISPOSITION_MALFORMED);
            assert!(error.diagnostics[0].path.ends_with("/classification"),"{}",error.diagnostics[0].path);
        }
    }
    #[test]
    fn genuine_marker_does_not_exempt_other_structured_dispositions() {
        let mut cases=0;
        for key in ["redistribution_status","review_status","privacy_class","privacy_classification","lifecycle_status"] {
            for value in [json!({"value":"protected_suspected"}),json!(["quarantined"])] {
                for is_model in [false,true] {
                    let mut m=model();
                    let v=json!({"rule_pack_kind":"open_pipe_stress_rule_pack",key:value});
                    if is_model {m["nodes"][0]["review_probe"]=v.clone();}
                    let mut r=desktop_request(&m);
                    if !is_model {r["report"]["report_sections"]["provenance_notes"][0]["review_probe"]=v;}
                    assert!(matches!(admit_report_package(save_request(&r,&m),&software(),&mut no_store),Err(e) if e.code==DISPOSITION_MALFORMED));cases+=1;
                }
            }
        }
        eprintln!("R2 genuine marker / other structured dispositions: {cases}");
    }
}

#[cfg(test)]
mod independent_round3_review {
    use super::*;
    use report_package_save::{test_support::*, *};
    use export_disposition_screen::{screen_document, malformed_dispositions, screen_value, malformed_values, SCREENED_MEMBERS};
    use serde_json::json;

    fn markers() -> Vec<Value> { vec![Value::Null,json!(false),json!(13),json!("wrong"),json!("open_pipe_stress_rule_pack"),json!(["open_pipe_stress_rule_pack"]),json!({"rule_pack_kind":"open_pipe_stress_rule_pack"})] }
    fn wrap(mut value: Value, depth: usize) -> Value {
        for n in 0..depth { value=match n%3 { 0=>json!({"":value}),1=>json!([{"a/b~c":value}]),_=>json!({"rule_pack_kind":"open_pipe_stress_rule_pack","annotation":value}) }; }
        value
    }
    #[test]
    fn markers_positions_and_depth_cannot_hide_blocking_or_malformed_values() {
        let mut scalar_cases=0; let mut structured_cases=0;
        for marker in markers() {for depth in 0..=8 {for (key,statuses) in SCREENED_MEMBERS {
            for status in statuses {
                let doc=wrap(json!({"rule_pack_kind":marker,key:status}),depth);
                assert!(!screen_document(&doc).is_empty(),"{doc}");
                assert!(!screen_value(&doc).is_empty(),"{doc}");
                scalar_cases+=2;
            }
            for inner in [json!([]),json!({}),json!(["quarantined"]),json!({"value":"protected_suspected"})] {
                let doc=wrap(json!({"rule_pack_kind":marker,key:inner}),depth);
                assert!(!malformed_values(&doc).is_empty(),"{doc}"); structured_cases+=1;
                if key!="classification" || depth>0 {
                    assert!(!malformed_dispositions(&doc).is_empty(),"{doc}");structured_cases+=1;
                }
            }
        }}}
        eprintln!("R3 direct scalar checks={scalar_cases}; structured checks={structured_cases}");
    }
    #[test]
    fn root_classification_screens_every_string_and_never_regrants_an_exemption() {
        let mut blocked=0;let mut malformed=0;let mut clear=0;
        for marker in markers() {for key in ["arbitrary","rule_pack_kind","privacy_class","review_status","classification","","a/b~c"] {
            for status in ["protected_suspected","quarantined","rejected"] {
                let doc=json!({"rule_pack_kind":marker,"classification":{key:status}});
                let findings=screen_document(&doc);
                assert_eq!(findings.len(),1,"{doc}: {findings:?}");blocked+=1;
            }
            for inner in [json!({}),json!([]),json!({"rule_pack_kind":"open_pipe_stress_rule_pack","classification":{"value":"clear"}}),json!([{"rule_pack_kind":"open_pipe_stress_rule_pack","classification":{"arbitrary":"rejected"}}])] {
                let doc=json!({"rule_pack_kind":marker,"classification":{key:inner}});
                assert!(!malformed_dispositions(&doc).is_empty(),"{doc}");malformed+=1;
            }
            for inner in [Value::Null,json!(true),json!(17),json!("private_only"),json!("unknown")] {
                let doc=json!({"rule_pack_kind":"open_pipe_stress_rule_pack","classification":{key:inner}});
                assert!(screen_document(&doc).is_empty(),"{doc}");
                assert!(malformed_dispositions(&doc).is_empty(),"{doc}");clear+=1;
            }
        }}
        eprintln!("R3 root-classification blocked={blocked}; malformed={malformed}; allowed scalars={clear}");
    }
    #[test]
    fn report_admission_refuses_markers_at_root_and_below() {
        let mut cases=0;
        for marker in markers() {for depth in 0..=5 {for is_model in [false,true] {
            for inner in [json!({}),json!([]),json!({"value":"protected_suspected"}),json!({"rule_pack_kind":"open_pipe_stress_rule_pack","classification":{"value":"clear"}})] {
                let payload=wrap(json!({"rule_pack_kind":marker,"classification":inner}),depth);
                for at_root in [false,true] {
                    let mut m=model();
                    if is_model { if at_root { for (k,v) in payload.as_object().into_iter().flatten() {m[k]=v.clone();} if payload.is_array(){m["review_probe"]=payload.clone();} } else {m["nodes"][0]["review_probe"]=payload.clone();} }
                    let mut r=desktop_request(&m);
                    if !is_model { if at_root {for (k,v) in payload.as_object().into_iter().flatten(){r[k]=v.clone();} if payload.is_array(){r["review_probe"]=payload.clone();}} else {r["report"]["report_sections"]["provenance_notes"][0]["review_probe"]=payload.clone();} }
                    let result=admit_report_package(save_request(&r,&m),&software(),&mut no_store);
                    match result {Err(e)=>{assert!(e.code==DISPOSITION_MALFORMED || e.code==PROTECTED_CONTENT_BLOCKED,"{}",e.code); assert!(e.diagnostics.iter().any(|d|d.path.ends_with("/classification")||d.path.contains("/classification/")));},Ok(_)=>panic!("admitted model={is_model} root={at_root} depth={depth} payload={payload}")}
                    cases+=1;
                }
            }
        }}}
        eprintln!("R3 report admission refusals={cases}");
    }
}

/// RT-U4: a project's stored run above the displayable-result limit is
/// withheld at open by its stored length, never loaded and never changed, and
/// an ordinary save in place that would write no result over it is refused.
#[cfg(test)]
mod stored_result_limit_tests {
    use super::*;

    const ID: &str = "project:invented-stored-result-limit";
    const BASE: &str = "sha256:invented-base";

    fn scratch_store(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!(
            "swbpipe-{label}-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let store = root.join(PROJECT_STORE_FILE);
        drop(open_project_store(&store).unwrap());
        store
    }

    fn invented_model() -> Value {
        let mut model = load_preview_model().unwrap();
        model["project"]["id"] = json!(ID);
        model["project"]["name"] = json!("Invented");
        model
    }

    /// A stored value whose JSON text is exactly `bytes` long (a string).
    fn text_of(bytes: u64) -> Value {
        json!("x".repeat(bytes as usize - 2))
    }

    fn seed(store: &Path, result: &Value, run: &Value) {
        let (mut connection, _) = open_project_store(store).unwrap();
        upsert_project(&mut connection, ID, "Invented", &invented_model(), &json!([]), &Value::Null, &Value::Null, result, run,
            &json!({"value": "sha256:invented-run-model"}), &json!({"value": BASE})).unwrap();
    }

    /// The stored run's column lengths and the row's bytes, as SQLite holds them.
    fn stored(store: &Path) -> (i64, i64, String) {
        let (connection, _) = open_project_store(store).unwrap();
        connection.query_row(
            "SELECT octet_length(mechanics_result_json), octet_length(analysis_run_json),
                    mechanics_result_json || char(31) || analysis_run_json || char(31) || model_hash_json || char(31) ||
                    project_envelope_hash_json || char(31) || model_json || char(31) || updated_at_unix
             FROM local_projects WHERE project_id = ?1",
            params![ID],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        ).unwrap()
    }

    /// An ordinary save in place of `model` with `result`, naming `held` (the
    /// run the session held), as a session sends it.
    fn save_in_place(store: &Path, model: &Value, result: Value, held: Option<&stored_run_guard::StoredRunName>) -> Result<LocalProjectEnvelope, String> {
        save_project_in_store(store.to_path_buf(), SaveLocalProjectRequest::from_value(json!({
            "project_id": ID, "project_name": "Invented", "model": model, "mechanics_result": result,
            "model_hash": computed_model_hash(model, ID), "expected_base": BASE, "held_run": held
        })).unwrap())
    }

    #[test]
    fn open_withholds_a_stored_run_above_the_limit_by_its_stored_length() {
        let store = scratch_store("stored-limit-open");
        const RESULT: u64 = 40;
        let run = json!({"r": 1});
        let run_bytes = serde_json::to_string(&run).unwrap().len() as u64;
        assert!(run_bytes < RESULT - 1);
        seed(&store, &text_of(RESULT), &run);
        let before = stored(&store);
        let (connection, _) = open_project_store(&store).unwrap();
        // One byte under, and at, the limit: returned as stored.
        for limit in [RESULT + 1, RESULT] {
            let record = load_project_within(&connection, Some(ID), limit).unwrap().unwrap();
            assert_eq!((record.mechanics_result, record.analysis_run.clone(), record.withheld), (text_of(RESULT), run.clone(), None), "limit {limit}");
        }
        // One byte over: withheld, the model and the rest returned as stored.
        let record = load_project_within(&connection, Some(ID), RESULT - 1).unwrap().unwrap();
        assert_eq!((record.mechanics_result, record.analysis_run), (Value::Null, Value::Null));
        assert_eq!(record.withheld, Some(StoredResultWithheld { code: "STORED-RESULT-TOO-LARGE", result_bytes: RESULT, analysis_run_bytes: run_bytes, limit_bytes: RESULT - 1 }));
        assert_eq!(record.model, invented_model());
        assert_eq!(record.model_hash, json!({"value": "sha256:invented-run-model"}));
        assert_eq!(record.project_envelope_hash, json!({"value": BASE}));
        // The most recent project is read the same way.
        assert!(load_project_within(&connection, None, RESULT - 1).unwrap().unwrap().withheld.is_some());
        drop(connection);
        assert_eq!(stored(&store), before, "the stored row is unchanged");
        // A run record above the limit withholds the run, its result included.
        seed(&store, &text_of(5), &text_of(RESULT));
        let (connection, _) = open_project_store(&store).unwrap();
        let record = load_project_within(&connection, Some(ID), RESULT - 1).unwrap().unwrap();
        assert_eq!((record.mechanics_result, record.analysis_run), (Value::Null, Value::Null));
        assert_eq!(record.withheld.map(|w| (w.result_bytes, w.analysis_run_bytes)), Some((5, RESULT)));
    }

    /// The model of a session that edited the stored one.
    fn edited_model() -> Value {
        let mut model = invented_model();
        model["project"]["name"] = json!("Invented, edited");
        model
    }

    /// The stored-run rule (`stored_run_guard`) as a save of `model` with `result` and no named run sees it.
    fn guard(transaction: &rusqlite::Transaction<'_>, project_id: &str, limit: u64, result: &Value, model: &Value) -> Result<(), String> {
        stored_run_guard::refuse_dropping_stored_run(transaction, project_id, result, &Value::Null, stored_run_guard::RequestModel::Value(model), None, limit, &stored_read::UnmeteredReadMemory)
    }

    /// With no result and no named run: the same model is refused at any size
    /// (STORED-RUN-NOT-REPLACED); another model is refused as too large above the
    /// display limit and as not held at or under it. A result passes.
    #[test]
    fn the_save_guard_refuses_writing_no_result_over_a_withheld_run() {
        let store = scratch_store("stored-limit-guard");
        const RESULT: u64 = 40;
        seed(&store, &text_of(RESULT), &Value::Null);
        let (mut connection, _) = open_project_store(&store).unwrap();
        let transaction = immediate_transaction(&mut connection).unwrap();
        let (same, edited) = (invented_model(), edited_model());
        // At and one byte under the limit: another model with no name is not held.
        for limit in [RESULT, RESULT + 1] {
            let error = guard(&transaction, ID, limit, &Value::Null, &edited).unwrap_err();
            assert!(error.starts_with(&format!("STORED-RUN-NOT-HELD: Not saved. Project `{ID}` holds a stored run")), "{error}");
        }
        // One byte over: a save carrying no result is refused, naming the sizes.
        let error = guard(&transaction, ID, RESULT - 1, &Value::Null, &edited).unwrap_err();
        assert!(error.starts_with(&format!(
            "STORED-RESULT-TOO-LARGE: Not saved. Project `{ID}` holds a stored result of 40 bytes (0 MiB) (its analysis-run record 4 bytes (0 MiB)), above the desktop's display limit of 39 bytes (0 MiB)"
        )), "{error}");
        // The same model is refused at any size, before the limit is looked at.
        for limit in [RESULT - 1, RESULT, RESULT + 1] {
            let error = guard(&transaction, ID, limit, &Value::Null, &same).unwrap_err();
            assert!(error.starts_with(&format!("STORED-RUN-NOT-REPLACED: Not saved. Project `{ID}` holds a stored run of this same model")), "{error}");
        }
        // A save carrying a result (a new solve) proceeds.
        assert_eq!(guard(&transaction, ID, RESULT - 1, &json!({"run_id": "run:new"}), &same), Ok(()));
        // An unstored project has no stored run.
        assert_eq!(guard(&transaction, "project:absent", 0, &Value::Null, &same), Ok(()));
    }

    /// The project's run record (`analysis_run_json`, a v0.3 record with one
    /// result reference and checksum per published row, so it grows with the
    /// result) is held to the same limit by its own stored length, at open and
    /// in the save guard, with a result well within it.
    #[test]
    fn a_stored_run_record_above_the_limit_is_withheld_and_kept() {
        let store = scratch_store("stored-limit-record");
        const RECORD: u64 = 40;
        seed(&store, &text_of(5), &text_of(RECORD));
        let before = stored(&store);
        let (mut connection, _) = open_project_store(&store).unwrap();
        for limit in [RECORD + 1, RECORD] {
            let record = load_project_within(&connection, Some(ID), limit).unwrap().unwrap();
            assert_eq!((record.mechanics_result, record.analysis_run, record.withheld), (text_of(5), text_of(RECORD), None), "limit {limit}");
        }
        let record = load_project_within(&connection, Some(ID), RECORD - 1).unwrap().unwrap();
        assert_eq!((record.mechanics_result, record.analysis_run), (Value::Null, Value::Null));
        assert_eq!(record.withheld, Some(StoredResultWithheld { code: "STORED-RESULT-TOO-LARGE", result_bytes: 5, analysis_run_bytes: RECORD, limit_bytes: RECORD - 1 }));
        let transaction = immediate_transaction(&mut connection).unwrap();
        let edited = edited_model();
        for limit in [RECORD + 1, RECORD] {
            assert!(guard(&transaction, ID, limit, &Value::Null, &edited).unwrap_err().starts_with("STORED-RUN-NOT-HELD: "), "limit {limit}");
        }
        let error = guard(&transaction, ID, RECORD - 1, &Value::Null, &edited).unwrap_err();
        assert!(error.contains("(its analysis-run record 40 bytes (0 MiB)), above the desktop's display limit of 39 bytes (0 MiB)"), "{error}");
        drop(transaction);
        drop(connection);
        assert_eq!(stored(&store), before, "the stored row is unchanged");
    }

    /// At the product limit, through the commands' store functions: a stored
    /// result of 64 MiB + 1 bytes is withheld at open and kept by a refused
    /// save; one of exactly 64 MiB opens and saves as before.
    #[test]
    fn the_product_limit_withholds_at_open_and_keeps_the_stored_run_on_save() {
        let limit = solve_jobs::MAX_DISPLAYABLE_RESULT_BYTES;
        let store = scratch_store("stored-limit-product");
        seed(&store, &text_of(limit + 1), &Value::Null);
        let before = stored(&store);
        let opened = open_project_in_store(store.clone(), Some(ID)).unwrap().unwrap();
        assert_eq!((&opened.mechanics_result, &opened.analysis_run), (&Value::Null, &Value::Null));
        assert_eq!(opened.model, invented_model(), "the model opens");
        let withheld = opened.stored_result_withheld.unwrap();
        assert_eq!((withheld.result_bytes, withheld.analysis_run_bytes, withheld.limit_bytes), (67_108_865, 4, 67_108_864));
        let sent = serde_json::to_value(&opened).unwrap();
        assert_eq!(sent["stored_result_withheld"], json!({"code": "STORED-RESULT-TOO-LARGE", "result_bytes": 67_108_865u64, "analysis_run_bytes": 4, "limit_bytes": 67_108_864u64}));
        assert!(serde_json::to_string(&opened).unwrap().len() < 1 << 20, "the stored result never crosses IPC");
        // A save in place of an edited model that would write no result and names no run is
        // refused as too large; of the same model, as the same model's run. The stored row is untouched.
        let error = save_in_place(&store, &edited_model(), Value::Null, None).map(|_| ()).unwrap_err();
        assert!(error.starts_with("STORED-RESULT-TOO-LARGE: Not saved."), "{error}");
        assert!(error.contains("67108865 bytes (64 MiB)") && error.contains("67108864 bytes (64 MiB)"), "{error}");
        assert_eq!(stored(&store), before);
        let error = save_in_place(&store, &invented_model(), Value::Null, None).map(|_| ()).unwrap_err();
        assert!(error.starts_with("STORED-RUN-NOT-REPLACED: Not saved."), "{error}");
        assert_eq!(stored(&store), before);
        // A new solve's result replaces it, as any save does.
        let saved = save_in_place(&store, &invented_model(), json!({"run_id": "run:new"}), None).unwrap();
        assert_eq!(saved.mechanics_result, json!({"run_id": "run:new"}));
        assert!(saved.stored_result_withheld.is_none());

        // Exactly the limit: opened and saved as before.
        let store = scratch_store("stored-limit-product-exact");
        seed(&store, &text_of(limit), &Value::Null);
        let opened = open_project_in_store(store.clone(), Some(ID)).unwrap().unwrap();
        assert!(opened.stored_result_withheld.is_none());
        assert_eq!(serde_json::to_string(&opened.mechanics_result).unwrap().len() as u64, limit);
        assert!(serde_json::to_value(&opened).unwrap().get("stored_result_withheld").is_none());
        drop(opened);
        // A run the session held is its to replace by an edited model that names it; not by
        // the same model with no result, nor by one that names no run.
        let before = stored(&store);
        let (connection, _) = open_project_store(&store).unwrap();
        let name = stored_run_guard::stored_run_name(&connection, ID).unwrap().unwrap();
        drop(connection);
        assert!(save_in_place(&store, &invented_model(), Value::Null, Some(&name)).unwrap_err().starts_with("STORED-RUN-NOT-REPLACED: "));
        assert!(save_in_place(&store, &edited_model(), Value::Null, None).unwrap_err().starts_with("STORED-RUN-NOT-HELD: "));
        assert_eq!(stored(&store), before);
        let saved = save_in_place(&store, &edited_model(), Value::Null, Some(&name)).expect("a run the session held is its to replace");
        assert!(saved.stored_run_name.is_none(), "the store holds no run after it");
    }
}

/// Source reads of the scripted-run build's quit and window close (`native_smoke_request_close`) beside the menu
/// click's Quit handling, and the close guard's own states for a quit and a window request. The command is compiled
/// only into the scripted-run build, so it is read here as source (`syn`, with span locations); none of these tests
/// runs the command, `request_quit`, the close-requested handler or the web view.
#[cfg(test)]
mod scripted_close_route_tests {
    use crate::close_guard::{CloseDecision, CloseGuard, CloseKind};
    use std::path::Path;
    use syn::visit::{self, Visit};

    fn source(file: &str) -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join(file)).unwrap()
    }

    /// Every `.rs` file under `src/`, at any depth: (path relative to `src/`, text).
    fn crate_sources() -> Vec<(String, String)> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        let mut dirs = vec![root.clone()];
        while let Some(dir) = dirs.pop() {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    dirs.push(path);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    let relative = path.strip_prefix(&root).unwrap().to_string_lossy().into_owned();
                    files.push((relative, std::fs::read_to_string(&path).unwrap()));
                }
            }
        }
        assert!(files.len() > 20, "the walk reads the crate's sources");
        files
    }

    fn normalized(text: &str) -> String {
        text.chars().filter(|c| !c.is_whitespace()).collect()
    }

    /// The text between two span locations, whitespace removed.
    fn between(text: &str, start: proc_macro2::LineColumn, end: proc_macro2::LineColumn) -> String {
        let lines: Vec<&str> = text.lines().collect();
        let mut out = String::new();
        for line in start.line..=end.line {
            let chars: Vec<char> = lines[line - 1].chars().collect();
            let from = if line == start.line { start.column } else { 0 };
            let to = if line == end.line { end.column } else { chars.len() };
            out.extend(chars[from..to].iter());
        }
        normalized(&out)
    }

    fn top_fn<'a>(file: &'a syn::File, name: &str) -> Option<&'a syn::ItemFn> {
        file.items.iter().find_map(|item| match item {
            syn::Item::Fn(function) if function.sig.ident == name => Some(function),
            _ => None,
        })
    }

    fn body(text: &str, function: &syn::ItemFn) -> String {
        let braces = function.block.brace_token.span;
        between(text, braces.open().start(), braces.close().end())
    }

    /// The source text between two span locations, exactly as written.
    fn span_text(text: &str, start: proc_macro2::LineColumn, end: proc_macro2::LineColumn) -> String {
        let lines: Vec<&str> = text.lines().collect();
        let mut out = Vec::new();
        for line in start.line..=end.line {
            let chars: Vec<char> = lines[line - 1].chars().collect();
            let from = if line == start.line { start.column } else { 0 };
            let to = if line == end.line { end.column } else { chars.len() };
            out.push(chars[from..to].iter().collect::<String>());
        }
        out.join("\n")
    }

    /// A whole function item as written: from its first outer attribute (doc comments included) or, without one, its
    /// visibility or `fn`, through its closing brace; so its attributes, visibility, qualifiers (`const`, `async`,
    /// `unsafe`, `extern`), signature and body.
    fn item_text(text: &str, function: &syn::ItemFn) -> String {
        let start = match (function.attrs.first(), &function.vis) {
            (Some(attr), _) => attr.pound_token.span.start(),
            (None, syn::Visibility::Public(token)) => token.span.start(),
            (None, _) => function.sig.constness.as_ref().map(|token| token.span.start())
                .or(function.sig.asyncness.as_ref().map(|token| token.span.start()))
                .or(function.sig.unsafety.as_ref().map(|token| token.span.start()))
                .unwrap_or_else(|| function.sig.fn_token.span.start()),
        };
        span_text(text, start, function.block.brace_token.span.close().end())
    }

    /// Source text as tokens, at every depth of its groups: identifiers, punctuation with its spacing, and literals
    /// exactly as written (a string literal keeps every character between its quotes); whitespace outside literals
    /// and comments other than doc comments do not count.
    fn tokens(text: &str) -> Vec<String> {
        fn walk(stream: proc_macro2::TokenStream, out: &mut Vec<String>) {
            for token in stream {
                match token {
                    proc_macro2::TokenTree::Ident(ident) => out.push(format!("ident {ident}")),
                    proc_macro2::TokenTree::Punct(punct) => out.push(format!("punct {} {:?}", punct.as_char(), punct.spacing())),
                    proc_macro2::TokenTree::Literal(literal) => out.push(format!("literal {literal}")),
                    proc_macro2::TokenTree::Group(group) => {
                        out.push(format!("open {:?}", group.delimiter()));
                        walk(group.stream(), out);
                        out.push(format!("close {:?}", group.delimiter()));
                    }
                }
            }
        }
        let mut out = Vec::new();
        walk(text.parse::<proc_macro2::TokenStream>().unwrap_or_else(|error| panic!("does not lex: {error}")), &mut out);
        out
    }

    /// The identifiers in macro tokens, inside their groups at every depth.
    fn macro_idents(tokens: proc_macro2::TokenStream, out: &mut Vec<String>) {
        for token in tokens {
            match token {
                proc_macro2::TokenTree::Ident(ident) => out.push(ident.to_string()),
                proc_macro2::TokenTree::Group(group) => macro_idents(group.stream(), out),
                _ => {}
            }
        }
    }

    /// Every identifier (macro tokens included, at every depth) and the menu event's first `if` (its Quit branch).
    #[derive(Default)]
    struct Read {
        idents: Vec<String>,
        quit_branch: Option<(proc_macro2::LineColumn, proc_macro2::LineColumn, proc_macro2::LineColumn)>,
    }
    impl<'ast> Visit<'ast> for Read {
        fn visit_ident(&mut self, node: &'ast proc_macro2::Ident) {
            self.idents.push(node.to_string());
        }
        fn visit_macro(&mut self, node: &'ast syn::Macro) {
            macro_idents(node.tokens.clone(), &mut self.idents);
            visit::visit_macro(self, node);
        }
        fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
            if node.method == "on_menu_event" {
                if let Some(syn::Expr::Closure(closure)) = node.args.first() {
                    if let syn::Expr::Block(block) = &*closure.body {
                        if let Some(syn::Stmt::Expr(syn::Expr::If(branch), _)) = block.block.stmts.first() {
                            let braces = branch.then_branch.brace_token.span;
                            self.quit_branch = Some((branch.if_token.span.end(), braces.open().start(), braces.close().end()));
                        }
                    }
                }
            }
            visit::visit_expr_method_call(self, node);
        }
    }

    /// The command as reviewed: the whole item, its doc comment and attributes, visibility, signature and body,
    /// compared token by token with literals exactly as written ([`tokens`]).
    const COMMAND: &str = r##"        /// A quit or a close of the main window, delivered by the route a person's takes.
        ///
        /// - `"quit"` calls `request_quit`, the function the SWBPIPE › Quit SWBPIPE menu click calls, and then returns
        ///   `Ok(())`; it has no error of its own. Where the main web view is missing or the close request cannot be
        ///   dispatched to it, `request_close`'s own fallback applies, as it does for the menu click: the request proceeds
        ///   without a prompt.
        /// - `"window"` asks the main window to close, so its close-requested handler runs. Only this arm returns
        ///   `NATIVE-WINDOW-UNAVAILABLE`, when there is no main window.
        /// - Any other kind returns `NATIVE-CLOSE-KIND-UNKNOWN`.
        ///
        /// Either request meets the unsaved-changes guard (`close_guard.rs`). The prompt is shown and answered in the page
        /// only where the web view acknowledges the request and its state needs a prompt; an attempt the web view does not
        /// acknowledge in time proceeds without one. This command answers no prompt, abandons no request and exits nothing
        /// of its own. Where the app then exits, the caller may never see the reply.
        #[tauri::command]
        pub fn native_smoke_request_close(app: AppHandle, kind: String) -> Result<(), String> {
            match kind.as_str() {
                "quit" => {
                    crate::request_quit(&app);
                    Ok(())
                }
                "window" => {
                    let window = app.get_webview_window("main").ok_or_else(|| "NATIVE-WINDOW-UNAVAILABLE: main webview is not installed".to_string())?;
                    window.close().map_err(|error| error.to_string())
                }
                other => Err(format!("NATIVE-CLOSE-KIND-UNKNOWN: {other:?}; the kind is \"quit\" or \"window\"")),
            }
        }"##;

    /// Identifiers the command must not name: it answers no prompt, abandons no request and exits nothing of its own.
    /// The denylist walks only the command's own body; a helper the command called would not be read. What closes that
    /// is the exact comparison with [`COMMAND`]: the item can call nothing but what that text calls.
    const REFUSED: [&str; 18] = [
        "exit", "process", "destroy", "eval", "finish_close", "request_close", "resolve", "resolve_close_request", "acknowledge", "acknowledge_close_request",
        "acknowledgement_deadline", "abandon_to_proceed", "CloseGuard", "CloseDecision", "state", "try_state", "emit", "prevent_close",
    ];

    /// What is wrong with the command in `native_smoke` (the text of `native_smoke.rs`): empty when the whole item is,
    /// token by token, [`COMMAND`], and its body names nothing on [`REFUSED`].
    fn command_problems(native_smoke: &str) -> Vec<String> {
        let file = syn::parse_file(native_smoke).unwrap();
        let Some(command) = top_fn(&file, "native_smoke_request_close") else { return vec!["no fn native_smoke_request_close".into()] };
        let mut problems = Vec::new();
        let found = item_text(native_smoke, command);
        if tokens(&found) != tokens(COMMAND) {
            problems.push(format!("the command differs from its reviewed text: {found}"));
        }
        let mut read = Read::default();
        read.visit_block(&command.block);
        problems.extend(REFUSED.iter().filter(|refused| read.idents.iter().any(|ident| ident == *refused)).map(|refused| format!("the command names {refused}")));
        problems
    }

    /// Every place `request_quit` is named outside test-only items, in any file of `files`: as an identifier anywhere
    /// in the code (a call, a path, a function pointer, an import) or inside macro tokens at any depth. Returns (the
    /// allowed sites found, each by its name, and every other occurrence as `file:line:column`). The allowed sites
    /// are three: the `fn request_quit` definition in `lib.rs`, the call in the menu event's Quit branch in `lib.rs`,
    /// and the `"quit"` arm of `native_smoke_request_close` in `native_smoke.rs`.
    fn request_quit_uses(files: &[(String, String)]) -> (Vec<String>, Vec<String>) {
        type At = proc_macro2::LineColumn;
        #[derive(Default)]
        struct Uses {
            at: Vec<At>,
        }
        fn macro_uses(stream: proc_macro2::TokenStream, at: &mut Vec<At>) {
            for token in stream {
                match token {
                    proc_macro2::TokenTree::Ident(ident) if ident == "request_quit" => at.push(ident.span().start()),
                    proc_macro2::TokenTree::Group(group) => macro_uses(group.stream(), at),
                    _ => {}
                }
            }
        }
        impl<'ast> Visit<'ast> for Uses {
            fn visit_item(&mut self, node: &'ast syn::Item) {
                let attrs: &[syn::Attribute] = match node {
                    syn::Item::Const(item) => &item.attrs,
                    syn::Item::Enum(item) => &item.attrs,
                    syn::Item::Fn(item) => &item.attrs,
                    syn::Item::Impl(item) => &item.attrs,
                    syn::Item::Macro(item) => &item.attrs,
                    syn::Item::Mod(item) => &item.attrs,
                    syn::Item::Static(item) => &item.attrs,
                    syn::Item::Struct(item) => &item.attrs,
                    syn::Item::Trait(item) => &item.attrs,
                    syn::Item::Type(item) => &item.attrs,
                    syn::Item::Use(item) => &item.attrs,
                    _ => &[],
                };
                let test_only = attrs.iter().any(|attr| attr.path().is_ident("cfg") && matches!(&attr.meta, syn::Meta::List(list) if list.tokens.to_string() == "test"));
                if !test_only {
                    visit::visit_item(self, node);
                }
            }
            fn visit_ident(&mut self, node: &'ast proc_macro2::Ident) {
                if node == "request_quit" {
                    self.at.push(node.span().start());
                }
            }
            fn visit_macro(&mut self, node: &'ast syn::Macro) {
                macro_uses(node.tokens.clone(), &mut self.at);
                visit::visit_macro(self, node);
            }
        }
        let within = |at: At, open: At, close: At| (open.line, open.column) <= (at.line, at.column) && (at.line, at.column) < (close.line, close.column);
        let mut allowed = Vec::new();
        let mut other = Vec::new();
        for (name, text) in files {
            let file = syn::parse_file(text).unwrap_or_else(|error| panic!("{name} does not parse: {error}"));
            let mut uses = Uses::default();
            uses.visit_file(&file);
            // The allowed sites of this file, by name and span.
            let mut sites: Vec<(&str, At, At)> = Vec::new();
            if name == "lib.rs" {
                if let Some(function) = top_fn(&file, "request_quit") {
                    let ident = function.sig.ident.span();
                    sites.push(("lib.rs definition", ident.start(), ident.end()));
                }
                let mut read = Read::default();
                read.visit_file(&file);
                if let Some((_, open, close)) = read.quit_branch {
                    sites.push(("lib.rs menu Quit branch", open, close));
                }
            }
            if name == "native_smoke.rs" {
                if let Some(command) = top_fn(&file, "native_smoke_request_close") {
                    for statement in &command.block.stmts {
                        if let syn::Stmt::Expr(syn::Expr::Match(matched), _) = statement {
                            for arm in &matched.arms {
                                let quit = matches!(&arm.pat, syn::Pat::Lit(pattern) if matches!(&pattern.lit, syn::Lit::Str(literal) if literal.value() == "quit"));
                                if let (true, syn::Expr::Block(block)) = (quit, &*arm.body) {
                                    let braces = block.block.brace_token.span;
                                    sites.push(("native_smoke.rs quit arm", braces.open().start(), braces.close().end()));
                                }
                            }
                        }
                    }
                }
            }
            for at in uses.at {
                match sites.iter().find(|(_, open, close)| within(at, *open, *close)) {
                    Some((site, _, _)) => allowed.push(site.to_string()),
                    None => other.push(format!("{name}:{}:{}", at.line, at.column + 1)),
                }
            }
        }
        allowed.sort();
        (allowed, other)
    }

    /// Where `lib` (the text of `lib.rs`) names the command: (inside an `app_invoke_handler!` in a `let` gated exactly
    /// on the native-smoke feature, anywhere else in its code).
    fn command_naming(lib: &str) -> (usize, usize) {
        #[derive(Default)]
        struct Named {
            depth: usize,
            gated: usize,
            other: usize,
        }
        impl<'ast> Visit<'ast> for Named {
            fn visit_local(&mut self, node: &'ast syn::Local) {
                let gate = node.attrs.iter().any(|attr| {
                    attr.path().is_ident("cfg") && matches!(&attr.meta, syn::Meta::List(list) if list.tokens.to_string() == "feature = \"native-smoke\"")
                });
                self.depth += usize::from(gate);
                visit::visit_local(self, node);
                self.depth -= usize::from(gate);
            }
            fn visit_ident(&mut self, node: &'ast proc_macro2::Ident) {
                if node == "native_smoke_request_close" {
                    self.other += 1;
                }
            }
            fn visit_macro(&mut self, node: &'ast syn::Macro) {
                let mut idents = Vec::new();
                macro_idents(node.tokens.clone(), &mut idents);
                let named = idents.iter().filter(|ident| *ident == "native_smoke_request_close").count();
                if self.depth > 0 && node.path.is_ident("app_invoke_handler") {
                    self.gated += named;
                } else {
                    self.other += named;
                }
                visit::visit_macro(self, node);
            }
        }
        let mut named = Named::default();
        named.visit_file(&syn::parse_file(lib).unwrap());
        (named.gated, named.other)
    }

    #[test]
    fn the_menu_clicks_quit_branch_calls_request_quit_whose_body_is_the_two_moved_lines() {
        let lib = source("lib.rs");
        let file = syn::parse_file(&lib).unwrap();
        assert_eq!(body(&lib, top_fn(&file, "request_quit").expect("fn request_quit")), "{ifrequest_close(app,close_guard::CloseKind::Quit){app.exit(0);}}");
        let mut read = Read::default();
        read.visit_file(&file);
        let (condition_start, open, close) = read.quit_branch.expect("on_menu_event begins with its Quit branch");
        assert_eq!(between(&lib, condition_start, open), "event.id().0==QUIT_MENU_ID");
        assert_eq!(between(&lib, open, close), "{request_quit(app);return;}");
        // The window's own close-requested handler: a close is held unless request_close approves it.
        assert!(lib.contains("if window.label() == \"main\" && !request_close(window.app_handle(), close_guard::CloseKind::Window) {\n                    api.prevent_close();"));
    }

    #[test]
    fn the_command_is_exactly_its_reviewed_text() {
        let smoke = source("native_smoke.rs");
        assert_eq!(command_problems(&smoke), Vec::<String>::new());
        // One extra statement in the quit arm.
        let added = smoke.replacen("crate::request_quit(&app);\n", "crate::request_quit(&app);\n            helper(&app);\n", 1);
        assert_ne!(added, smoke);
        assert!(command_problems(&added).iter().any(|problem| problem.starts_with("the command differs")));
        // The other arm changed to answer the guard.
        let other: String = smoke
            .lines()
            .map(|line| if line.trim_start().starts_with("other => Err(format!(\"NATIVE-CLOSE-KIND-UNKNOWN") { "        other => { crate::finish_close(&app, crate::close_guard::CloseKind::Quit); Err(other.to_string()) }" } else { line })
            .collect::<Vec<_>>()
            .join("\n");
        assert_ne!(normalized(&other), normalized(&smoke));
        let problems = command_problems(&other);
        assert!(problems.iter().any(|problem| problem.starts_with("the command differs")) && problems.contains(&"the command names finish_close".to_string()), "{problems:?}");
        // The signature changed.
        let signature = smoke.replacen("pub fn native_smoke_request_close(app: AppHandle, kind: String)", "pub fn native_smoke_request_close(app: AppHandle, kind: String, proceed: bool)", 1);
        assert_ne!(signature, smoke);
        assert!(command_problems(&signature).iter().any(|problem| problem.starts_with("the command differs")));
        // A string literal changed by one space.
        let literal = smoke.replacen("app.get_webview_window(\"main\")", "app.get_webview_window(\"main \")", 1);
        assert_ne!(literal, smoke);
        assert!(command_problems(&literal).iter().any(|problem| problem.starts_with("the command differs")));
        // A qualifier added to the signature.
        let qualified = smoke.replacen("pub fn native_smoke_request_close(", "pub async fn native_smoke_request_close(", 1);
        assert_ne!(qualified, smoke);
        assert!(command_problems(&qualified).iter().any(|problem| problem.starts_with("the command differs")));
        // The attribute removed.
        let unattributed = smoke.replacen("#[tauri::command]\npub fn native_smoke_request_close(", "pub fn native_smoke_request_close(", 1);
        assert_ne!(unattributed, smoke);
        assert!(command_problems(&unattributed).iter().any(|problem| problem.starts_with("the command differs")));
    }

    #[test]
    fn macro_tokens_are_read_inside_their_groups() {
        let file = syn::parse_file("fn f() { m!(a, (b, [{ exit(0) }])); }").unwrap();
        let mut read = Read::default();
        read.visit_file(&file);
        assert!(read.idents.iter().any(|ident| ident == "exit"), "{:?}", read.idents);
    }

    #[test]
    fn request_quit_is_named_only_at_its_definition_the_menu_branch_and_the_commands_quit_arm() {
        let files = crate_sources();
        let (allowed, other) = request_quit_uses(&files);
        assert_eq!(allowed, ["lib.rs definition", "lib.rs menu Quit branch", "native_smoke.rs quit arm"]);
        assert_eq!(other, Vec::<String>::new());
        // A call, a function pointer and a macro argument in a third file, at any depth of the tree, are each found.
        for sample in [
            "fn f(app: &tauri::AppHandle) { crate::request_quit(app); }",
            "fn f() { let quit = crate::request_quit::<tauri::Wry>; drop(quit); }",
            "fn f() { some_macro!(request_quit); }",
            "fn f() { some_macro!(a, (b, [crate::request_quit])); }",
        ] {
            let mut with = files.clone();
            with.push(("embedded_agent/sample.rs".to_string(), sample.to_string()));
            let (allowed, other) = request_quit_uses(&with);
            assert_eq!(allowed.len(), 3, "{sample}");
            assert_eq!(other.len(), 1, "{sample}: {other:?}");
            assert!(other[0].starts_with("embedded_agent/sample.rs:1:"), "{sample}: {other:?}");
        }
        // A second use beside an allowed site, in lib.rs itself, is found too.
        let lib = files.iter().find(|(name, _)| name == "lib.rs").unwrap().1.clone();
        let extra = lib.replacen("fn request_quit<", "fn quit_pointer() { let _ = request_quit::<tauri::Wry>; }\nfn request_quit<", 1);
        assert_ne!(extra, lib);
        let with: Vec<(String, String)> = files.iter().map(|(name, text)| (name.clone(), if name == "lib.rs" { extra.clone() } else { text.clone() })).collect();
        assert_eq!(request_quit_uses(&with).1.len(), 1);
    }

    #[test]
    fn the_command_is_named_only_in_the_scripted_run_builds_invoke_handler_list() {
        let lib = source("lib.rs");
        assert!(lib.contains("#[cfg(feature = \"native-smoke\")]\nmod native_smoke;\n"), "the module is compiled only into the scripted-run build");
        assert_eq!(command_naming(&lib), (1, 0));
        // Gated, but in another macro; and in app_invoke_handler, but ungated.
        assert_eq!(command_naming("fn run() { #[cfg(feature = \"native-smoke\")] let b = other!(native_smoke::native_smoke_request_close); }"), (0, 1));
        assert_eq!(command_naming("fn run() { let b = app_invoke_handler!(native_smoke::native_smoke_request_close); }"), (0, 1));
        // No other source of the crate names it but the module that defines it and lib.rs.
        let naming: Vec<String> = crate_sources().into_iter().filter(|(_, text)| text.contains("native_smoke_request_close")).map(|(name, _)| name).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        assert_eq!(naming, ["lib.rs", "native_smoke.rs"]);
    }

    /// The close guard's own states, driven directly, for a quit and a window request; the two answers are the ones
    /// the web view gives: keep open (`resolve(.., false)`, as after Cancel in the unsaved-changes prompt) and proceed
    /// (`resolve(.., true)`, as with no unsaved edits or after Discard). A first request is asked, never approved; an
    /// acknowledged attempt has no deadline; a repeat is a new attempt of the held request; keeping open proceeds
    /// nothing and the next request is asked again; proceeding returns the request's kind, after which a request
    /// proceeds without asking.
    #[test]
    fn the_guard_asks_a_first_quit_or_window_request_and_proceeds_only_once_it_is_resolved_to() {
        for kind in [CloseKind::Quit, CloseKind::Window] {
            let guard = CloseGuard::default();
            let CloseDecision::Ask { request_id, attempt, kind: asked } = guard.request(kind) else { panic!("a first request is asked") };
            assert_eq!(asked, kind);
            assert!(guard.acknowledge(request_id, attempt));
            assert_eq!(guard.acknowledgement_deadline(request_id, attempt), None, "an acknowledged attempt has no deadline");
            let CloseDecision::Ask { request_id: same, attempt: again, .. } = guard.request(CloseKind::Quit) else { panic!("the request is held") };
            assert_eq!((same, again), (request_id, attempt + 1));
            assert!(guard.acknowledge(request_id, again));
            assert_eq!(guard.resolve(request_id, false), None);
            assert!(matches!(guard.request(kind), CloseDecision::Ask { .. }));

            let guard = CloseGuard::default();
            let CloseDecision::Ask { request_id, attempt, .. } = guard.request(kind) else { panic!("a first request is asked") };
            assert!(guard.acknowledge(request_id, attempt));
            assert_eq!(guard.resolve(request_id, true), Some(kind));
            assert_eq!(guard.request(kind), CloseDecision::Proceed);
        }
    }
}

#[cfg(test)]
#[path = "model_settings_persistence_tests.rs"]
mod model_settings_persistence_tests;

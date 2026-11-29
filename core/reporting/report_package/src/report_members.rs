//! The native producers of a report input's row-scale members (DEL-08-01).
//!
//! A report input has members whose size follows the result's row count: the
//! result rows, the result export references, the result's Diagnostics
//! entries, the unit display summary's result units and the report context's
//! result coordinate systems. The desktop's builder
//! (`apps/desktop/src/features/report/renderableReportInput.ts`) writes them
//! from a whole result. The functions here produce the same members from the
//! same result, so that a host which holds the result can write them itself
//! and take from its caller only the members that do not follow the rows.
//!
//! Each producer's output equals the desktop builder's in canonical form
//! (RFC 8785), for a result the product reader admits and a run record made
//! for it. Outside that domain the two differ, and the native side refuses:
//! a row with no id, a unit or a diagnostic reference that is not text, and a
//! number the checked canonical form does not admit are each written out in
//! some form by the builder and refused here. One difference is not a
//! refusal: given a run record entry with no row digest the builder writes
//! `TBD`, and the producer writes the row's digest. The generic route's
//! numerical-health lines, which the builder appends to `result_rows`, are
//! not produced here: [`place_row_members`] keeps the caller's after the
//! source rows. [`result_document`] refuses a run with an excluded rule-pack
//! reference; [`received_result_document_base`] gives that run's document
//! base, with the exclusion diagnostics the builder adds.
//!
//! A report by handle (the host holds the result; the web view builds the
//! input without its row-scale members) uses three functions here:
//! [`report_facts`], the small members derived from every row, which the web
//! view inserts; [`place_row_members`], which places the row-scale members
//! into the input the web view sends and seals its sections; and
//! [`streamed_result_document`], the result document streamed from the held
//! source, whose derivative hash the facts carry. Parity for these is in
//! `tests/report_members_parity.rs` too, with the vectors the desktop's
//! builder writes in `fixtures/reports/invented/report_by_handle_vectors/`
//! (`apps/desktop/src/features/report/reportByHandleVectors.test.ts`).
//!
//! The rows and the Diagnostics are the projections the request checks
//! already apply ([`crate::bindings::expected_report_result_rows`],
//! [`crate::bindings::expected_report_diagnostics`]); the references carry the
//! row digest [`crate::bindings::check_report_result_refs`] requires. Parity:
//! `tests/report_members_parity.rs`, on report inputs the desktop's builder
//! wrote (`fixtures/reports/invented/exact_report_package_requests/`,
//! `fixtures/reports/invented/user_release_exact/`,
//! `fixtures/reports/invented/user_release_derivation_vectors.json` and the
//! render inputs of `fixtures/reports/invented/report_standing_witnesses/`).
//!
//! Nothing here binds a source to a job, decides what may leave, or renders:
//! the caller has bound the result before it derives from it. Standard claim
//! fence applies (claims taxonomy per DEC-081).

use crate::bindings::{expected_report_diagnostics, expected_report_result_rows, BINDING_MISMATCH, SOURCE_INVALID};
use crate::quantity_display::{source_displays_scaled_value, QUANTITY_DISPLAY_POLICY};
use crate::user_release::{current_received_origin, current_result_document_base, js_trim, report_envelope, session_provenance, sorted_unique};
use open_pipe_stress_result_export::derivative::{derive_document, digest, reference};
use serde_json::{json, Value};

/// A report input offered to [`place_members`] that already carries a member
/// the host derives, or that has no place for one.
pub const MEMBERS_NOT_PLACED: &str = "REPORT-MEMBERS-NOT-PLACED";

const RESULTS_SCHEMA: &str = "schemas/results.schema.yaml";
const STORAGE_CONVENTION: &str = "entered_units_preserved";

fn mismatch(what: impl std::fmt::Display) -> String {
    format!("{BINDING_MISMATCH}: {what}")
}

fn not_placed(what: impl std::fmt::Display) -> String {
    format!("{MEMBERS_NOT_PLACED}: {what}")
}

fn source_rows(source: &Value) -> Result<&Vec<Value>, String> {
    source["results"].as_array().ok_or_else(|| mismatch("the source has no result rows"))
}

/// The report's result rows: one per source row, in order
/// ([`expected_report_result_rows`], the report-row contract).
pub fn result_rows(source: &Value) -> Result<Vec<Value>, String> {
    expected_report_result_rows(source)
}

/// The report's `calculation_report.result_export_refs`: one entry per source
/// row, in order, naming the row and carrying the SHA-256 of its canonical
/// form, with the results schema reference, the private project class and the
/// session `provenance`. The desktop's builder reads the same reference and
/// digest from the run record's `result_refs`, which that record derives from
/// the row; this reads the row.
pub fn result_export_refs(source: &Value, provenance: &Value) -> Result<Vec<Value>, String> {
    source_rows(source)?
        .iter()
        .map(|row| {
            let id = row["id"].as_str().ok_or_else(|| mismatch("source row id"))?;
            let row_digest = digest(row).map_err(|detail| format!("{SOURCE_INVALID}: {detail}"))?;
            Ok(report_envelope(reference("Result", id), RESULTS_SCHEMA, Some(&row_digest), provenance))
        })
        .collect()
}

/// The report's entries for the result's diagnostics, in source order
/// ([`expected_report_diagnostics`]), each with the session `provenance`: the
/// first entries of `report_sections.diagnostics`.
pub fn result_diagnostics(source: &Value, provenance: &Value) -> Result<Vec<Value>, String> {
    Ok(expected_report_diagnostics(source)?
        .into_iter()
        .map(|mut entry| {
            entry["provenance"] = provenance.clone();
            entry
        })
        .collect())
}

/// The report's `unit_display_summary`: the storage convention, the model's
/// project units, the source rows' stored units (each once, in UTF-16 code
/// unit order, as the desktop sorts them), the display policy and
/// `conversion_performed`. A row with no unit, or an empty one, adds none; a
/// unit that is not text refuses.
pub fn unit_display_summary(model: &Value, source: &Value) -> Result<Value, String> {
    let units = model.pointer("/project/units").filter(|units| units.is_object()).ok_or_else(|| mismatch("the model's project units"))?;
    let mut stored = Vec::new();
    for row in source_rows(source)? {
        match row.get("unit") {
            None | Some(Value::Null) => {}
            Some(Value::String(unit)) if unit.is_empty() => {}
            Some(Value::String(unit)) => stored.push(unit.clone()),
            Some(_) => return Err(mismatch("a source row's unit is not text")),
        }
    }
    let result_units = sorted_unique(stored.into_iter());
    Ok(json!({
        "storage_convention": STORAGE_CONVENTION,
        "model_units": units,
        "result_units": result_units,
        "quantity_display_policy": QUANTITY_DISPLAY_POLICY,
        "conversion_performed": source_displays_scaled_value(source)
    }))
}

/// The report context's `result_coordinate_systems`: each coordinate system a
/// source row's metadata names, once, in UTF-16 code unit order. A name that
/// is blank after JavaScript's `trim`, or `TBD`, is not one.
pub fn result_coordinate_systems(source: &Value) -> Result<Vec<String>, String> {
    Ok(sorted_unique(
        source_rows(source)?
            .iter()
            .filter_map(|row| row.pointer("/metadata/coordinate_system").and_then(Value::as_str))
            .filter(|system| !js_trim(system).is_empty() && *system != "TBD")
            .map(str::to_string),
    ))
}

const SECTION_REFS: &str = "/calculation_report/report_section_refs";

/// The four members [`place_members`] writes: the object that holds each, its
/// key, and its name in a refusal.
const PLACED: [(&str, &str, &str); 4] = [
    ("", "result_rows", "result_rows"),
    ("/calculation_report", "result_export_refs", "calculation_report.result_export_refs"),
    ("/calculation_report/model_input_summary", "unit_display_summary", "calculation_report.model_input_summary.unit_display_summary"),
    ("/report_context", "result_coordinate_systems", "report_context.result_coordinate_systems"),
];

/// The report's one `report_section_refs` entry's checksum object.
fn sections_checksum(report: &mut Value) -> Result<&mut serde_json::Map<String, Value>, String> {
    report
        .pointer_mut(SECTION_REFS)
        .and_then(Value::as_array_mut)
        .filter(|refs| refs.len() == 1)
        .and_then(|refs| refs[0].get_mut("checksum"))
        .and_then(Value::as_object_mut)
        .ok_or_else(|| not_placed("the report input has no single calculation_report.report_section_refs entry with a checksum"))
}

/// A Diagnostics entry's code and affected object id, when both are text.
fn copy_key(entry: &Value) -> Option<(&str, &str)> {
    Some((entry.get("code")?.as_str()?, entry.get("affected_object")?.get("ref_id")?.as_str()?))
}

/// Writes the row-scale members into a report input that came without them:
/// `result_rows`, `calculation_report.result_export_refs`, the unit display
/// summary, `report_context.result_coordinate_systems`, and the result's
/// Diagnostics entries before the entries `report_sections.diagnostics`
/// already holds (the session's, which follow the result's). The provenance
/// is the session's for `model` ([`session_provenance`]).
///
/// A report input that already carries one of the four members refuses
/// ([`MEMBERS_NOT_PLACED`]), naming the member and no value: a host that
/// derives a member does not also take it from its caller. So does one with
/// no place for a member. Every refusal is decided before anything is
/// written, so a refused input is unchanged.
///
/// An entry a caller sends in `report_sections.diagnostics` with the code and
/// the affected object of one of the result's entries is a copy of it and
/// refuses, naming its index only: the rule the desktop host's
/// `report_session_diagnostics` applies to an entry after the result's. The
/// caller's other entries are kept as sent, after the result's. Whether they
/// are the session's is not examined here: that is the host's check, which
/// the exact-route and pressure-free Timoshenko bindings run (DEL-08-01's
/// scope records that other pressure-free reports have none). The generic
/// route's numerical-health lines, which the desktop appends to
/// `result_rows`, are not placed here.
///
/// The completed sections no longer have the checksum the input stated, so
/// its value is removed: a report input placed and not sealed
/// ([`seal_report_sections`]) does not decode as a renderer input.
pub fn place_members(report: &mut Value, model: &Value, source: &Value) -> Result<(), String> {
    let provenance = session_provenance(model)?;
    let rows = result_rows(source)?;
    let refs = result_export_refs(source, &provenance)?;
    let mut diagnostics = result_diagnostics(source, &provenance)?;
    let units = unit_display_summary(model, source)?;
    let systems = result_coordinate_systems(source)?;
    if !report.is_object() {
        return Err(not_placed("the report input is not an object"));
    }
    for (pointer, key, path) in PLACED {
        let object = report.pointer(pointer).and_then(Value::as_object).ok_or_else(|| not_placed(format_args!("the report input has no {pointer} object")))?;
        if object.get(key).is_some_and(|value| !value.is_null()) {
            return Err(not_placed(format_args!("the report input already carries {path}")));
        }
    }
    let session = report
        .pointer("/report_sections/diagnostics")
        .and_then(Value::as_array)
        .ok_or_else(|| not_placed("the report input has no report_sections.diagnostics list"))?;
    let of_the_result: std::collections::HashSet<(&str, &str)> = diagnostics.iter().filter_map(copy_key).collect();
    if let Some(index) = session.iter().position(|entry| copy_key(entry).is_some_and(|key| of_the_result.contains(&key))) {
        return Err(not_placed(format_args!("report_sections.diagnostics entry {index} copies a result diagnostic's code and affected object")));
    }
    drop(of_the_result);
    sections_checksum(report)?;
    // Nothing below refuses: every place was found above.
    for ((pointer, key, _), value) in PLACED.into_iter().zip([Value::Array(rows), Value::Array(refs), units, json!(systems)]) {
        if let Some(object) = report.pointer_mut(pointer).and_then(Value::as_object_mut) {
            object.insert(key.to_string(), value);
        }
    }
    if let Some(session) = report.pointer_mut("/report_sections/diagnostics").and_then(Value::as_array_mut) {
        diagnostics.append(session);
        *session = diagnostics;
    }
    sections_checksum(report)?.remove("value");
    Ok(())
}

/// Writes the checksum of the completed `report_sections` into the report's
/// one `calculation_report.report_section_refs` entry: the SHA-256 of the
/// sections' canonical form, as the desktop's builder computes it once every
/// section member is in place. Called after [`place_members`] and after any
/// other member the host writes into the sections.
///
/// Four things about the entry are required, and no more: its reference
/// names these sections (`report_sections`, their `report_section_id`), and
/// its checksum states SHA-256, RFC 8785 and that same reference as its
/// payload. An entry that fails one refuses and nothing is written. The
/// entry's other members (its schema reference, its provenance) are not
/// examined here.
pub fn seal_report_sections(report: &mut Value) -> Result<(), String> {
    let sections = report.get("report_sections").filter(|sections| sections.is_object()).ok_or_else(|| not_placed("the report input has no report_sections object"))?;
    let id = sections["report_section_id"].as_str().ok_or_else(|| not_placed("the report sections have no report_section_id"))?;
    let named = reference("report_sections", id);
    let checksum = digest(sections).map_err(|detail| format!("{SOURCE_INVALID}: {detail}"))?;
    let entry = report.pointer(SECTION_REFS).and_then(Value::as_array).filter(|refs| refs.len() == 1).map(|refs| &refs[0]);
    let stated = entry.and_then(|entry| entry.get("checksum"));
    let is_the_builders = entry.is_some_and(|entry| entry["ref"] == named)
        && stated.is_some_and(|stated| stated["algorithm"] == "sha256" && stated["canonicalization"] == "rfc8785_jcs" && stated["payload_ref"] == named);
    if !is_the_builders {
        return Err(not_placed("the report input's calculation_report.report_section_refs is not one SHA-256 RFC 8785 reference to its report_sections"));
    }
    sections_checksum(report)?.insert("value".to_string(), Value::String(checksum));
    Ok(())
}

/// The result export document the desktop's assembly builds for a received
/// result (`buildCurrentResultExport`): the document base from the run record
/// and the input manifest's reference and solver basis, the received-carrier
/// origin, and the derivative of `source`. Of the run record it reads the
/// `analysis_run` header and the count of its diagnostics, not its
/// `result_refs`.
///
/// Not every run the desktop's assembly accepts: a run record that carries a
/// diagnostic the source does not (a rule-pack reference exclusion) is refused
/// by the document base (`REPORT-USER-RELEASE-BASIS-INVALID`), where the
/// desktop's assembly adds a document diagnostic for it.
pub fn result_document(model: &Value, source: &Value, run_record: &Value, manifest_ref: &str, solver_basis: &Value) -> Result<Value, String> {
    let origin = current_received_origin(model, source, manifest_ref)?;
    let base = current_result_document_base(model, source, run_record, manifest_ref, solver_basis)?;
    derive_document(base, model, source, origin, None)
}

/// The derivative hash a result export `document` states, which an exact
/// report's admission binds as `derivative_sha256`.
pub fn derivative_sha256(document: &Value) -> Result<&str, String> {
    document
        .pointer("/result_envelope/reproducibility/derivative_hash/value")
        .and_then(Value::as_str)
        .ok_or_else(|| mismatch("the result document states no derivative hash"))
}

// ---------------------------------------------------------------------------
// Report by handle: the members a host that holds the result places itself,
// the document base of a run with an excluded rule-pack reference, the
// streamed result document, and the facts the web view inserts.
// ---------------------------------------------------------------------------

/// The route a report of `source` takes, by the source's semantic contract:
/// an exact route (pressure-3, pressure-source-1), the pressure-free
/// Timoshenko route, or the plain (Euler-Bernoulli) pressure-free route
/// (preview-physics-2). Only these four report identities
/// ([`crate::document_form::ADMITTED_SEMANTIC_CONTRACTS`]) take a report
/// ([`ReportRoute::admitted`]); [`ReportRoute::of`] classifies without
/// admitting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportRoute {
    Exact,
    PfTimoshenko,
    PressureFree,
}

impl ReportRoute {
    /// The route of `source` (`isExactReportSource`, `isPfTimoshenkoReportSource`).
    pub fn of(source: &Value) -> ReportRoute {
        match source.pointer("/producer/semantic_contract_id").and_then(Value::as_str) {
            Some(id) if crate::exact_sections::is_exact_identity(id) => ReportRoute::Exact,
            Some(id) if crate::pf_timoshenko::is_pf_timoshenko_identity(id) => ReportRoute::PfTimoshenko,
            _ => ReportRoute::PressureFree,
        }
    }

    /// The route of `source` when its identity is a report identity; otherwise the
    /// refusal the desktop's output policy gives a report of it: the retained-precision
    /// successors' (`RETAINED-PRECISION-OUTPUT-NOT-YET-AVAILABLE`, `outputPolicy.ts`, DEL-08-01
    /// REQ-016), and for any other identity [`crate::document_form::ROUTE_NOT_ADMITTED`].
    pub fn admitted(source: &Value) -> Result<ReportRoute, String> {
        use open_pipe_stress_result_export::semantic_contract::{PHYSICS_RETAINED_ID, PREVIEW_PHYSICS_RETAINED_ID};
        let id = source.pointer("/producer/semantic_contract_id").and_then(Value::as_str).unwrap_or_default();
        if crate::document_form::ADMITTED_SEMANTIC_CONTRACTS.contains(&id) {
            return Ok(ReportRoute::of(source));
        }
        Err(match id {
            PREVIEW_PHYSICS_RETAINED_ID => format!("{RETAINED_PRECISION_OUTPUT_NOT_YET_AVAILABLE}: {N_RETAINED_PRECISION_OUTPUT}"),
            PHYSICS_RETAINED_ID => format!("{RETAINED_PRECISION_OUTPUT_NOT_YET_AVAILABLE}: {N_RETAINED_PHYSICS_OUTPUT}"),
            _ => format!("{}: the source's identity is not one a report takes", crate::document_form::ROUTE_NOT_ADMITTED),
        })
    }

    /// The route's name in [`report_facts`]' `route`.
    pub fn name(self) -> &'static str {
        match self {
            ReportRoute::Exact => "exact",
            ReportRoute::PfTimoshenko => "pf_timoshenko",
            ReportRoute::PressureFree => "pressure_free",
        }
    }
}

/// The desktop output policy's refusal code for a retained-precision result on a report surface.
pub const RETAINED_PRECISION_OUTPUT_NOT_YET_AVAILABLE: &str = "RETAINED-PRECISION-OUTPUT-NOT-YET-AVAILABLE";
/// `N_RETAINED_PRECISION_OUTPUT` (`outputPolicy.ts`).
const N_RETAINED_PRECISION_OUTPUT: &str = "This output of retained-precision results (preview-physics-retained-1) is not available on the desktop; only the result JSON and stress-neutral exports admit a numerically eligible result. The result remains readable here; this is not a finding about the result.";
/// `N_RETAINED_PHYSICS_OUTPUT` (`outputPolicy.ts`).
const N_RETAINED_PHYSICS_OUTPUT: &str = "This output of retained-precision results (physics-retained-1) is not available on the desktop; only the result JSON and stress-neutral exports admit a numerically eligible result. The result remains readable here; this is not a finding about the result.";

/// The prefix of a numerical-health line's `row_id` (`renderableReportInput.ts`).
pub const NUMERICAL_HEALTH_ROW_PREFIX: &str = "numerical-health:";

/// The id prefix of a load case's numerical-integrity diagnostic, the only
/// integrity diagnostic id the health reader gives (`historical_health.rs`).
const NUMERICAL_INTEGRITY_ID_PREFIX: &str = "diagnostic:numerical-integrity:";

/// `NUMERICAL_HEALTH_STATE_TEXT` (`apps/desktop/src/features/results/numericalHealthText.ts`),
/// in its order: the words of each state a numerical-health line can state.
const NUMERICAL_HEALTH_STATE_TEXTS: [&str; 5] = ["solver checks found no problem", "sensitive", "quality unresolved", "solve failed", "not assessed"];

/// Whether `row` is a numerical-health line exactly as the desktop's builder
/// writes one after the source rows on the plain pressure-free route
/// (`renderableReportInput.ts`, `result_rows`): an object of exactly the five
/// members `row_id`, `label`, `case_ref`, `quantity_display` and
/// `source_ref`, each text, where `row_id` is `numerical-health:<case>` for a
/// non-empty `<case>`, `case_ref` is `load_case:<case>` for the same case,
/// `label` is `reportLineText(state)` for one of the five states
/// (`Numerical health of the ordinary solve: <state words>.`),
/// `quantity_display` is empty and `source_ref` is one of the two forms the
/// builder writes (`item.integrityDiagnosticId ?? "numerical_quality"`): the
/// same case's integrity diagnostic id, `diagnostic:numerical-integrity:<case>`
/// (the only id the reader gives, `historical_health.rs`, `integrity`), or
/// `numerical_quality` where the reader gives none. It carries none of the four bound
/// members (`kind`, `entity_ref`, `value_text`, `unit`), so the renderer and
/// its composer read it as a disclosure line, never as a result value.
pub fn is_numerical_health_row(row: &Value) -> bool {
    let Some(object) = row.as_object() else { return false };
    let member = |key: &str| object.get(key).and_then(Value::as_str);
    let (Some(row_id), Some(label), Some(case_ref), Some(quantity), Some(source_ref)) =
        (member("row_id"), member("label"), member("case_ref"), member("quantity_display"), member("source_ref"))
    else {
        return false;
    };
    let Some(case) = row_id.strip_prefix(NUMERICAL_HEALTH_ROW_PREFIX).filter(|case| !case.is_empty()) else { return false };
    object.len() == 5
        && case_ref.strip_prefix("load_case:") == Some(case)
        && quantity.is_empty()
        && (source_ref == "numerical_quality" || source_ref.strip_prefix(NUMERICAL_INTEGRITY_ID_PREFIX) == Some(case))
        && label
            .strip_prefix("Numerical health of the ordinary solve: ")
            .and_then(|rest| rest.strip_suffix('.'))
            .is_some_and(|words| NUMERICAL_HEALTH_STATE_TEXTS.contains(&words))
}

/// Writes the row-scale members into a report input the web view built
/// without them and seals its sections: the input of a report by handle,
/// whose host holds the result. It writes `result_rows` (the source rows'
/// projection, [`result_rows`], followed by the caller's numerical-health
/// lines), `calculation_report.result_export_refs` ([`result_export_refs`]),
/// the result's Diagnostics entries before the entries
/// `report_sections.diagnostics` already holds (the session's), and then
/// the checksum of the completed sections ([`seal_report_sections`]).
///
/// It differs from [`place_members`] in what the caller sends:
///
/// - The unit display summary and the result coordinate systems are the
///   caller's, inserted from [`report_facts`]; each must equal what the
///   source gives ([`unit_display_summary`], [`result_coordinate_systems`]),
///   or the input refuses ([`BINDING_MISMATCH`]).
/// - `result_rows` may be absent, null or an empty list. On the plain
///   pressure-free route ([`ReportRoute::PressureFree`]) it may instead hold
///   numerical-health lines only ([`is_numerical_health_row`]), at most one
///   per load case, which are kept, in their order, after the source rows,
///   as the desktop's builder appends them. Any other row, and on the exact and pressure-free
///   Timoshenko routes any row at all, refuses ([`MEMBERS_NOT_PLACED`]),
///   naming its index and no value.
/// - `calculation_report.result_export_refs` must be absent or null, and a
///   caller's Diagnostics entry that copies one of the result's refuses, as
///   in [`place_members`].
/// - The sections' checksum entry must be the builder's
///   ([`seal_report_sections`]' four conditions); the value it states, a
///   placeholder, is replaced.
///
/// Every refusal is decided before anything is written, so a refused input
/// is unchanged. What the result's Diagnostics entries add to the sections
/// is checked before it is written, so the seal cannot refuse afterwards.
pub fn place_row_members(report: &mut Value, model: &Value, source: &Value) -> Result<(), String> {
    let route = ReportRoute::admitted(source)?;
    let provenance = session_provenance(model)?;
    let mut rows = result_rows(source)?;
    let refs = result_export_refs(source, &provenance)?;
    let mut diagnostics = result_diagnostics(source, &provenance)?;
    if !report.is_object() {
        return Err(not_placed("the report input is not an object"));
    }
    let health = match report.get("result_rows") {
        None | Some(Value::Null) => &[][..],
        Some(Value::Array(caller)) => caller.as_slice(),
        Some(_) => return Err(not_placed("the report input's result_rows is not a list")),
    };
    if let Some(index) = health.iter().position(|row| route != ReportRoute::PressureFree || !is_numerical_health_row(row)) {
        return Err(not_placed(match route {
            ReportRoute::PressureFree => format!("result_rows entry {index} is not a numerical-health line"),
            other => format!("result_rows entry {index} is sent on the {} route, which takes no row from its caller", other.name()),
        }));
    }
    // The builder writes one line per load case.
    let mut cases = std::collections::HashSet::with_capacity(health.len());
    if let Some(index) = health.iter().position(|row| !cases.insert(row["row_id"].as_str())) {
        return Err(not_placed(format_args!("result_rows entry {index} is a second numerical-health line for its load case")));
    }
    drop(cases);
    let report_object = report.pointer("/calculation_report").and_then(Value::as_object).ok_or_else(|| not_placed("the report input has no /calculation_report object"))?;
    if report_object.get("result_export_refs").is_some_and(|value| !value.is_null()) {
        return Err(not_placed("the report input already carries calculation_report.result_export_refs"));
    }
    let (expected_summary, expected_systems) = (unit_display_summary(model, source)?, json!(result_coordinate_systems(source)?));
    let summary = report.pointer("/calculation_report/model_input_summary/unit_display_summary");
    if !summary.is_some_and(|summary| same_json(summary, &expected_summary)) {
        return Err(mismatch("calculation_report.model_input_summary.unit_display_summary is not the source's"));
    }
    if !report.pointer("/report_context/result_coordinate_systems").is_some_and(|systems| same_json(systems, &expected_systems)) {
        return Err(mismatch("report_context.result_coordinate_systems is not the source's"));
    }
    let session = report
        .pointer("/report_sections/diagnostics")
        .and_then(Value::as_array)
        .ok_or_else(|| not_placed("the report input has no report_sections.diagnostics list"))?;
    let of_the_result: std::collections::HashSet<(&str, &str)> = diagnostics.iter().filter_map(copy_key).collect();
    if let Some(index) = session.iter().position(|entry| copy_key(entry).is_some_and(|key| of_the_result.contains(&key))) {
        return Err(not_placed(format_args!("report_sections.diagnostics entry {index} copies a result diagnostic's code and affected object")));
    }
    drop(of_the_result);
    check_sections_reference(report)?;
    // The seal digests the sections: everything in them but the result's
    // entries is the caller's, and those are derived from the guarded source.
    open_pipe_stress_result_export::derivative::guard_json(&report["report_sections"]).map_err(|detail| format!("{SOURCE_INVALID}: {detail}"))?;
    // Nothing below refuses: every place and form was checked above.
    rows.extend(health.iter().cloned());
    report["result_rows"] = Value::Array(rows);
    report["calculation_report"]["result_export_refs"] = Value::Array(refs);
    if let Some(session) = report.pointer_mut("/report_sections/diagnostics").and_then(Value::as_array_mut) {
        diagnostics.append(session);
        *session = diagnostics;
    }
    seal_report_sections(report)
}

/// [`seal_report_sections`]' four conditions on the sections' reference,
/// checked without writing.
fn check_sections_reference(report: &Value) -> Result<(), String> {
    let id = report
        .pointer("/report_sections/report_section_id")
        .and_then(Value::as_str)
        .ok_or_else(|| not_placed("the report input has no report_sections object with a report_section_id"))?;
    let named = reference("report_sections", id);
    let entry = report.pointer(SECTION_REFS).and_then(Value::as_array).filter(|refs| refs.len() == 1).map(|refs| &refs[0]);
    let stated = entry.and_then(|entry| entry.get("checksum")).filter(|stated| stated.is_object());
    let is_the_builders = entry.is_some_and(|entry| entry["ref"] == named)
        && stated.is_some_and(|stated| stated["algorithm"] == "sha256" && stated["canonicalization"] == "rfc8785_jcs" && stated["payload_ref"] == named);
    if is_the_builders {
        Ok(())
    } else {
        Err(not_placed("the report input's calculation_report.report_section_refs is not one SHA-256 RFC 8785 reference to its report_sections"))
    }
}

// --- A run record's rule-pack reference diagnostics (`rulePackRefDiagnostics.ts`) ---

/// The model references a pack the local store does not hold for the project.
const RULE_PACK_REF_UNRESOLVED: &str = "MODEL-RULE-PACK-REF-UNRESOLVED";
/// The stored pack's checksum is not the one the model reference names.
const RULE_PACK_REF_CHECKSUM_MISMATCH: &str = "MODEL-RULE-PACK-REF-CHECKSUM-MISMATCH";
/// The `source` of a run record's rule-pack reference diagnostic.
const RULE_PACK_REF_DIAGNOSTIC_SOURCE: &str = "desktop/solve-rule-pack-resolution";
/// `recordRulePackRefAnnotations`' refusal of appended diagnostics that are
/// not exactly rule-pack reference diagnostics.
pub const RUN_DIAGNOSTICS_MISMATCH: &str = "ANALYSIS_SOURCE_DIAGNOSTICS_MISMATCH";
const EXCLUSION_REMEDIATION: &str =
    "Review the excluded rule-pack reference before relying on this exported result envelope; it is not among this run's rule-pack references.";

/// `rulePackIdentity`: `<rule_pack_id>@<version>`, each component with `%`
/// as `%25`, then `@` as `%40`.
fn rule_pack_identity(rule_pack_id: &str, version: &str) -> String {
    let component = |text: &str| text.replace('%', "%25").replace('@', "%40");
    format!("{}@{}", component(rule_pack_id), component(version))
}

/// `parseRulePackIdentity(identity) !== null`: two components around one
/// `@`, each `%` in them starting `%25` or `%40`, and the decoded pair
/// encoding back to `identity`.
fn rule_pack_identity_parses(identity: &str) -> bool {
    let parts: Vec<&str> = identity.split('@').collect();
    let decode = |component: &str| -> Option<String> {
        let mut decoded = String::with_capacity(component.len());
        let mut rest = component;
        while let Some(at) = rest.find('%') {
            decoded.push_str(&rest[..at]);
            let escape = &rest[at..];
            if escape.starts_with("%40") {
                decoded.push('@');
            } else if escape.starts_with("%25") {
                decoded.push('%');
            } else {
                return None;
            }
            rest = &escape[3..];
        }
        decoded.push_str(rest);
        Some(decoded)
    };
    match parts.as_slice() {
        [id, version] => match (decode(id), decode(version)) {
            (Some(id), Some(version)) => rule_pack_identity(&id, &version) == identity,
            _ => false,
        },
        _ => false,
    }
}

/// `rulePackRefDiagnostic(code, identity)`: the diagnostic its code and
/// identity determine, the identity shown to at most 160 code points.
fn rule_pack_ref_diagnostic(code: &str, identity: &str) -> Value {
    let shown: String = if identity.chars().count() > 160 {
        identity.chars().take(160).chain(std::iter::once('\u{2026}')).collect()
    } else {
        identity.to_string()
    };
    let reason = if code == RULE_PACK_REF_CHECKSUM_MISMATCH {
        "the stored pack's checksum was not the reference's at solve time"
    } else {
        "the local rule-pack store held no such pack for this project at solve time"
    };
    json!({
        "id": format!("diagnostic:rule-pack-ref:{identity}"),
        "code": code,
        "severity": "warning",
        "message": format!("Rule pack {shown} is referenced by the model, but {reason}; it is not among this run's rule-pack references."),
        "source": RULE_PACK_REF_DIAGNOSTIC_SOURCE,
        "affected_refs": [identity]
    })
}

/// `recordRulePackRefAnnotations(recorded, n)` on the diagnostics a run
/// record appends after its producer's: each exactly
/// `{source_annotation: rulePackRefDiagnostic(code, identity)}` for one of
/// the two codes and an identity that parses, no identity twice. Returns the
/// annotations in the record's order; anything else refuses
/// ([`RUN_DIAGNOSTICS_MISMATCH`]).
fn record_rule_pack_ref_annotations(appended: &[Value]) -> Result<Vec<&Value>, String> {
    let refused = || format!("{RUN_DIAGNOSTICS_MISMATCH}: the run record's diagnostics after the producer's are not exactly its rule-pack reference diagnostics");
    let mut seen: Vec<&str> = Vec::new();
    let mut annotations = Vec::with_capacity(appended.len());
    for item in appended {
        let annotation = item.as_object().filter(|object| object.len() == 1).and_then(|object| object.get("source_annotation")).filter(|a| a.is_object());
        let Some(annotation) = annotation else { return Err(refused()) };
        let code = annotation["code"].as_str().filter(|code| [RULE_PACK_REF_UNRESOLVED, RULE_PACK_REF_CHECKSUM_MISMATCH].contains(code));
        let identity = match annotation["affected_refs"].as_array().map(Vec::as_slice) {
            Some([Value::String(identity)]) if !identity.is_empty() => Some(identity.as_str()),
            _ => None,
        };
        let (Some(code), Some(identity)) = (code, identity) else { return Err(refused()) };
        if !rule_pack_identity_parses(identity) || seen.contains(&identity) || *annotation != rule_pack_ref_diagnostic(code, identity) {
            return Err(refused());
        }
        seen.push(identity);
        annotations.push(annotation);
    }
    Ok(annotations)
}

/// `carriesRulePackRefDiagnostic(item, annotation)`: `item` has the
/// annotation's code and names its reference, by the annotation's id or the
/// identity, as its `id`, among its `affected_refs`, or as its
/// `affected_object`'s `ref_id` or `ref`.
fn carries_rule_pack_ref_diagnostic(item: &Value, annotation: &Value) -> bool {
    let Some(object) = item.as_object() else { return false };
    if object.get("code") != Some(&annotation["code"]) {
        return false;
    }
    let names = [&annotation["id"], &annotation["affected_refs"][0]];
    let affected = object.get("affected_object").filter(|value| value.is_object() || value.is_array());
    let refs = object.get("affected_refs").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    object
        .get("id")
        .into_iter()
        .chain(refs)
        .chain(affected.and_then(|value| value.get("ref_id")))
        .chain(affected.and_then(|value| value.get("ref")))
        .any(|name| name.is_string() && names.contains(&name))
}

/// The result export document's base for a received result
/// (`currentResultDocumentBase`, `resultExportAdapter.ts`), for every run the
/// desktop's assembly accepts: the base
/// [`current_result_document_base`] builds, whose diagnostics are the
/// source's, followed by one document diagnostic for each rule-pack
/// reference the run record excludes (`documentDiagnostics`): each of the
/// record's rule-pack reference diagnostics after its producer's that no
/// source diagnostic and no document diagnostic already carries, in the
/// record's order, with the class Rust's rules give it, the desktop's
/// solve-time resolution as its source, the excluded reference as its
/// affected object and the derivative's provenance.
///
/// A run record with no such diagnostic gives exactly
/// [`current_result_document_base`]'s base. One whose diagnostics do not
/// begin with the source's, each as `{source_annotation: <diagnostic>}`, or
/// whose appended diagnostics are not exactly rule-pack reference
/// diagnostics, refuses as the desktop's Current builder refuses it
/// (`validateAnalysisRunV03`, [`RUN_DIAGNOSTICS_MISMATCH`]); one whose `run_id` is not the source's
/// or which does not state the run solved, refuses as `buildCurrentResultExport`
/// refuses it ([`CURRENT_RUN_BINDING_MISMATCH`], checked first), so the document
/// never names another run than the source's. Of the run record it reads the `analysis_run`
/// header, not its `result_refs`.
pub fn received_result_document_base(model: &Value, source: &Value, run_record: &Value, manifest_ref: &str, solver_basis: &Value) -> Result<Value, String> {
    ReportRoute::admitted(source)?;
    let invalid = |detail: &str| format!("{}: {detail}", crate::user_release::BASIS_INVALID);
    let run = run_record.get("analysis_run").ok_or_else(|| invalid("the run record has no analysis_run"))?;
    // In the desktop's order: the record is the source's run's, stated solved, then its
    // diagnostics.
    check_run(run, source)?;
    let annotations = record_diagnostics(source, run)?;
    let produced = source["diagnostics"].as_array().ok_or_else(|| invalid("/diagnostics is not a list"))?;
    let recorded = run["diagnostics"].as_array().ok_or_else(|| invalid("/diagnostics is not a list"))?;
    // The header the base reads, with only the producer's diagnostics: the
    // base then counts them as the source's.
    let header = json!({"analysis_run": {
        "run_id": run["run_id"],
        "diagnostics": &recorded[..produced.len()],
        "load_basis_refs": run["load_basis_refs"],
        "hashes": run["hashes"],
        "analysis_status": run["analysis_status"],
        "professional_boundary": run["professional_boundary"]
    }});
    let mut base = current_result_document_base(model, source, &header, manifest_ref, solver_basis)?;
    drop(header);
    let carried = base["result_envelope"]["diagnostics"].as_array().cloned().unwrap_or_default();
    let added: Vec<Value> = annotations
        .into_iter()
        .filter(|annotation| !produced.iter().chain(&carried).any(|item| carries_rule_pack_ref_diagnostic(item, annotation)))
        .map(|annotation| {
            let code = annotation["code"].as_str().unwrap_or_default();
            json!({
                "code": code,
                "class": crate::user_release::diagnostic_class(code, "warning"),
                "severity": "warning",
                "source": reference("desktop_component", RULE_PACK_REF_DIAGNOSTIC_SOURCE),
                "affected_object": reference("rule_pack_ref", annotation["affected_refs"][0].as_str().unwrap_or_default()),
                "message": annotation["message"],
                "remediation": EXCLUSION_REMEDIATION,
                "provenance": crate::user_release::derivative_provenance()
            })
        })
        .collect();
    if let Some(diagnostics) = base.pointer_mut("/result_envelope/diagnostics").and_then(Value::as_array_mut) {
        diagnostics.extend(added);
    }
    Ok(base)
}

/// The result export document the desktop's assembly builds for a received
/// result (`buildCurrentResultExport`), as one value, for every run it
/// accepts: [`result_document`] with the base
/// [`received_result_document_base`] gives, so a run with an excluded
/// rule-pack reference has its document too. For tests and small results;
/// a host that holds a result of ordinary size takes the streamed form
/// ([`streamed_result_document`]), which never holds the document. It reads
/// the source's run id (for the received-carrier origin) before the base
/// checks the report identity, so a source with no run id refuses under the
/// basis name (`REPORT-USER-RELEASE-BASIS-INVALID`), not the route's.
pub fn received_result_document(model: &Value, source: &Value, run_record: &Value, manifest_ref: &str, solver_basis: &Value) -> Result<Value, String> {
    let origin = current_received_origin(model, source, manifest_ref)?;
    let base = received_result_document_base(model, source, run_record, manifest_ref, solver_basis)?;
    derive_document(base, model, source, origin, None)
}

/// The same document, streamed: the
/// [`open_pipe_stress_result_document_stream::DocumentSource`] of the base
/// [`received_result_document_base`] gives and the received-carrier origin.
/// Its construction makes the first emission, so
/// [`DocumentSource::derivative_sha256`](open_pipe_stress_result_document_stream::DocumentSource::derivative_sha256)
/// is the derivative hash [`received_result_document`]'s document states,
/// without the document ever being one value; its second emission writes
/// the document's canonical bytes to a stage. It borrows `source`, refuses
/// where and as `derive_document` refuses, and holds a few facts per row.
///
/// Like [`received_result_document`], it reads the source's run id (for the
/// received-carrier origin) before the base checks the report identity, so a
/// source with no run id refuses under the basis name
/// (`REPORT-USER-RELEASE-BASIS-INVALID`), not the route's.
pub fn streamed_result_document<'a>(
    model: &Value,
    source: &'a Value,
    run_record: &Value,
    manifest_ref: &str,
    solver_basis: &Value,
) -> Result<open_pipe_stress_result_document_stream::DocumentSource<'a>, String> {
    let origin = current_received_origin(model, source, manifest_ref)?;
    let base = received_result_document_base(model, source, run_record, manifest_ref, solver_basis)?;
    open_pipe_stress_result_document_stream::DocumentSource::new(base, model, source, origin, None)
}

// --- The facts ---

/// What the host's custody of a delivered result states, which an
/// admission binds and the shared producer cannot see: the id of the job
/// that delivered it, the SHA-256 (lowercase hexadecimal) of the bytes it
/// delivered and the solver mode it was captured under.
#[derive(Clone, Copy, Debug)]
pub struct Custody<'a> {
    pub native_job_id: &'a str,
    pub received_bytes_sha256: &'a str,
    /// The solver mode the job was captured under (the host registry's), which the
    /// reader's invocation takes and the manifest's mode must be.
    pub solver_mode: &'a str,
}

/// What [`report_facts`] derives from: the model, the delivered source
/// result, the session's run record for it, the session's input manifest
/// (the manifest document itself, `CurrentSessionInputManifestEvidence.manifest`)
/// and the custody facts. The reader's standing is derived here, never
/// taken from the caller: a standing the facts would state must be the one
/// the reader gives for this source, model and invocation.
#[derive(Clone, Copy, Debug)]
pub struct FactsInputs<'a> {
    pub model: &'a Value,
    pub source: &'a Value,
    pub run_record: &'a Value,
    pub input_manifest: &'a Value,
    pub custody: Custody<'a>,
}

/// The technical-preview limitation's effect, which the exact and
/// pressure-free Timoshenko limitation entries share (`renderableReportInput.ts`).
fn technical_preview_effect() -> Value {
    json!({"mechanics_solve_qualified": true, "user_rule_check_qualified": false, "report_completeness": "qualified", "human_review_required": true})
}

fn is_lower_hex_64(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// The facts of a report by handle: the small members derived from every
/// row of the held result, which the web view inserts into the input it
/// builds without the row-scale members (so that its own export control
/// still reads them), and what a package by handle states of the result
/// document. One JSON object, every member always present:
///
/// ```text
/// {
///   "route": "exact" | "pf_timoshenko" | "pressure_free",       // ReportRoute::name
///   "unit_display_summary": {...},        // the whole member calculation_report.model_input_summary
///                                         // .unit_display_summary: storage_convention, model_units,
///                                         // result_units, quantity_display_policy, conversion_performed
///   "result_coordinate_systems": ["..."], // the member report_context.result_coordinate_systems
///   "admission": {                        // ExactAdmissionBinding, every route: the ten fields
///     "semantic_contract_id", "run_ref", "result_envelope_id",
///     "received_result_sha256", "model_sha256", "input_manifest_ref", "input_manifest_sha256",
///     "derivative_sha256",                // from the streamed producer, never an in-memory document
///     "native_job_id", "received_bytes_sha256"
///   },
///   "exact_route": {...} | null,          // exact route: the member exact_route
///                                         // {semantic_contract_id, admission, load_reference_states, headlines}
///   "exact_limitations": [{...}],         // exact route: the exact entries of report_sections.limitations,
///                                         // in order, each whole (with effect and provenance), to follow the
///                                         // technical-preview entry; [] on the other routes
///   "pf_timoshenko": {...} | null,        // pressure-free Timoshenko route: the member pf_timoshenko
///                                         // {semantic_contract_id, admission} a rendered report carries
///   "pf_timoshenko_limitation": {...} | null, // pressure-free Timoshenko route: its limitation entry, whole
///   "numerical_standing": {...} | null,   // exact and pressure-free Timoshenko routes: the member numerical_standing
///   "envelope": {                         // the result document's envelope, for a package's audit manifest
///     "solver_version": {...}, "unit_system_ref": {...}, "load_basis_refs": [...],
///     "model_hash": {...}                 // result_envelope.reproducibility.model_hash
///   }
/// }
/// ```
///
/// Each member equals, in canonical form, the member of that name the
/// desktop's builder writes for the same session (`renderableReportInput.ts`,
/// `exactReportAdmission.ts`, `resultExportAdapter.ts`), on the routes where
/// it writes one; which members a given report carries stays the web view's
/// decision, as today. The admission's input-manifest reference and hash
/// are the manifest's (`inputManifestRef(model_ref, sha256)`).
///
/// The source's identity must be a report identity ([`ReportRoute::admitted`]):
/// a retained-precision successor refuses as the desktop's output policy refuses
/// it on every report surface, and any other identity refuses by name.
///
/// Before it derives anything it makes the checks the desktop's Current
/// builder (`buildCurrentResultExport`, purpose `report`) and its admission
/// (`admitExactReportSource`) make on the session it is given, by their names
/// and in the order the desktop's own answers give
/// (`fixtures/reports/invented/report_by_handle_vectors/desktop_refusals.json`,
/// held by `by_handle_e_the_desktops_answers_*`): the reader reads the source
/// as solved under the invocation the job ran ([`CURRENT_RESULT_NOT_READABLE`],
/// `reader_readability::readability` over the standing derived here with the
/// custody's captured solver mode); its identity is a fresh one; the
/// manifest's model payload is the model; the record's version, semantic
/// contract, solver, model state, run, manifest, received-result and row
/// checksums, statuses, diagnostics, load bases and professional boundary
/// bind this source and this manifest; and the manifest's solver mode is the
/// captured one ([`CURRENT_NATIVE_INVOCATION_REQUIRED`]). Then, as the
/// admission does: on the exact and pressure-free Timoshenko routes, a
/// standing record the reader cannot derive refuses, and custody facts of
/// the wrong form refuse ([`REPORT_EXACT_ADMISSION_BINDING_MISMATCH`]; the job
/// id not blank, the bytes' hash lowercase hexadecimal). JSON values are
/// compared as the desktop compares them ([`same_json`]). On the plain
/// pressure-free route the desktop's rendered report builds no document and
/// makes none of these checks; a render there that needs only the unit
/// display summary and the coordinate systems takes [`unit_display_summary`]
/// and [`result_coordinate_systems`] directly.
///
/// What the caller must have established, because these facts do not:
/// - that the run record is intact and well formed: its own checksum
///   (`verifyAnalysisRunRecord`) and the rest of `validateAnalysisRunV03`,
///   whose native forms are the desktop host's
///   `analysis_run_v03_validate::verify_record` and `validate_v03`;
/// - that the run record is the session's own record, which those two
///   validators do not establish: a record re-sealed with another run name
///   passes both, and the report reads that name. The caller takes the record
///   from the session's own custody, or checks it against a digest it trusts;
/// - that the source is the bytes the custody's job delivered, the model the
///   text it was sent and the custody's solver mode the one the host's
///   registry captured (`hasNativeMechanicsInvocation`, the host's
///   `exact_source_binding`);
/// - that the surface admits the report at all: the host's render route
///   admission (`report_render_exact::check_render_route_admitted`) admits the
///   exact routes' surfaces and returns without a check for an input with no
///   exact route, so the report identities are refused here, not there;
/// - for a pressure-free report package, a numerically eligible standing
///   (the desktop's `CURRENT_NUMERICAL_INTEGRITY_NEEDS_RECOMPUTE`,
///   `reportPackageRequest.ts`), which a rendered report does not require and
///   these facts therefore do not enforce: the package by handle's native
///   admission (PR-6) makes it.
///
/// Nothing here decides what may leave or counts anything: that is the
/// export control's.
pub fn report_facts(inputs: &FactsInputs<'_>) -> Result<Value, String> {
    let FactsInputs { model, source, run_record, input_manifest, custody } = *inputs;
    let route = ReportRoute::admitted(source)?;
    let text = |value: &Value, what: &str| value.as_str().filter(|text| !js_trim(text).is_empty()).map(str::to_string).ok_or_else(|| mismatch(what));
    let solver_basis = &input_manifest["solver_basis"];
    // The reader's standing under the invocation the job ran (`exact_source_binding`): the
    // model and the solver mode the custody captured, never the manifest's, which is bound
    // to the captured one below (`hasNativeMechanicsInvocation`).
    let invocation = json!({"request": {"model": model, "materials": []}, "solver_mode": custody.solver_mode});
    let standing = &open_pipe_stress_result_export::reader_verdict::standing(source, Some(model), Some(&invocation));
    drop(invocation);
    let CurrentSession { model_sha256, input_manifest_sha256, manifest_ref } = check_current_session(model, source, run_record, input_manifest, standing, custody.solver_mode)?;
    let run = text(&source["run_id"], "the source's run_id")?;
    let identity = text(&source["producer"]["semantic_contract_id"], "the source's semantic_contract_id")?;

    // The envelope's members a package states: the base's, and the model hash
    // the document computes.
    let origin = current_received_origin(model, source, &manifest_ref)?;
    let base = received_result_document_base(model, source, run_record, &manifest_ref, solver_basis)?;
    let envelope = json!({
        "solver_version": base["result_envelope"]["solver_version"],
        "unit_system_ref": base["result_envelope"]["unit_system_ref"],
        "load_basis_refs": base["result_envelope"]["load_basis_refs"],
        "model_hash": open_pipe_stress_result_export::derivative::checksum(model, "model_payload", reference("model_payload", &run_ref_model(source)?))?
    });
    // The streamed producer's first emission ([`streamed_result_document`]).
    let derivative_sha256 = open_pipe_stress_result_document_stream::DocumentSource::new(base, model, source, origin, None)?.derivative_sha256().to_string();
    // `admitExactReportSource`, after the Current builder: the standing record
    // (`reportStanding`'s, for a source the reader reads as solved), then the binding's
    // fields in its order, the custody's last.
    let numerical_standing = match route {
        ReportRoute::PressureFree => Value::Null,
        _ => open_pipe_stress_report_standing::report_standing::historical_standing_record(source, model, standing)
            .map_err(|refusal| format!("{REPORT_EXACT_ADMISSION_BINDING_MISMATCH}: numerical_standing: {refusal}"))?,
    };
    if js_trim(custody.native_job_id).is_empty() {
        return Err(format!("{REPORT_EXACT_ADMISSION_BINDING_MISMATCH}: native_job_id"));
    }
    if !is_lower_hex_64(custody.received_bytes_sha256) {
        return Err(format!("{REPORT_EXACT_ADMISSION_BINDING_MISMATCH}: received_bytes_sha256"));
    }
    let admission = json!({
        "semantic_contract_id": identity,
        "run_ref": run,
        "result_envelope_id": format!("result-envelope:{run}"),
        "received_result_sha256": digest(source).map_err(|detail| format!("{SOURCE_INVALID}: {detail}"))?,
        "model_sha256": model_sha256,
        "input_manifest_ref": manifest_ref,
        "input_manifest_sha256": input_manifest_sha256,
        "derivative_sha256": derivative_sha256,
        "native_job_id": custody.native_job_id,
        "received_bytes_sha256": custody.received_bytes_sha256
    });

    let provenance = session_provenance(model)?;
    let whole = |entry: Value| {
        let mut entry = entry;
        entry["effect"] = technical_preview_effect();
        entry["provenance"] = provenance.clone();
        entry
    };
    let (mut exact_route, mut exact_limitations, mut pf_section, mut pf_limitation) = (Value::Null, Vec::new(), Value::Null, Value::Null);
    match route {
        ReportRoute::Exact => {
            let core = crate::exact_sections::expected_exact_route_core(source)?;
            exact_route = json!({
                "semantic_contract_id": core.semantic_contract_id,
                "admission": admission,
                "load_reference_states": core.load_reference_states,
                "headlines": serde_json::to_value(&core.headlines).map_err(|_| mismatch("the exact headlines"))?
            });
            for entry in crate::exact_sections::expected_exact_limitations(source, &core.run_ref)? {
                exact_limitations.push(whole(json!({
                    "limitation_id": entry.limitation_id,
                    "source": entry.source,
                    "affected_scope": entry.affected_scope,
                    "statement": entry.statement
                })));
            }
        }
        ReportRoute::PfTimoshenko => {
            pf_section = json!({"semantic_contract_id": identity, "admission": admission});
            pf_limitation = whole(crate::pf_timoshenko::expected_limitation(source, &run)?);
        }
        ReportRoute::PressureFree => {}
    }
    Ok(json!({
        "route": route.name(),
        "unit_display_summary": unit_display_summary(model, source)?,
        "result_coordinate_systems": result_coordinate_systems(source)?,
        "admission": admission,
        "exact_route": exact_route,
        "exact_limitations": exact_limitations,
        "pf_timoshenko": pf_section,
        "pf_timoshenko_limitation": pf_limitation,
        "numerical_standing": numerical_standing,
        "envelope": envelope
    }))
}

// --- The desktop's checks of the session (`buildCurrentResultExport`, `admitExactReportSource`) ---

/// The reader does not read the source as a solved result (`currentStandingAdmitted`, purpose `report`).
pub const CURRENT_RESULT_NOT_READABLE: &str = "CURRENT_RESULT_NOT_READABLE";
/// The source's identity is not one a fresh solve publishes (`isFreshSemanticResult`).
pub const CURRENT_SOURCE_IDENTITY_NOT_FRESH: &str = "CURRENT_SOURCE_IDENTITY_NOT_FRESH";
/// The input manifest's model reference is blank or not its payload's (`verifyCurrentSessionInputManifest`).
pub const INPUT_MANIFEST_HASH_MISMATCH: &str = "INPUT-MANIFEST-HASH-MISMATCH";
/// The manifest's model payload is not the model, or the source names another model.
pub const CURRENT_MODEL_PAYLOAD_MISMATCH: &str = "CURRENT_MODEL_PAYLOAD_MISMATCH";
/// The run record is not version 0.3.0.
pub const CURRENT_ANALYSIS_VERSION_UNSUPPORTED: &str = "CURRENT_ANALYSIS_VERSION_UNSUPPORTED";
/// The record's semantic contract is not the source's table binding.
pub const CURRENT_SEMANTIC_CONTRACT_MISMATCH: &str = "CURRENT_SEMANTIC_CONTRACT_MISMATCH";
/// The manifest's solver is not the source's producer.
pub const CURRENT_PRODUCER_BINDING_MISMATCH: &str = "CURRENT_PRODUCER_BINDING_MISMATCH";
/// The record's solver version is not the manifest's solver.
pub const CURRENT_SOLVER_BINDING_MISMATCH: &str = "CURRENT_SOLVER_BINDING_MISMATCH";
/// The record is not a DEL-14-02 record of the source model's preview state.
pub const CURRENT_MODEL_STATE_BINDING_MISMATCH: &str = "CURRENT_MODEL_STATE_BINDING_MISMATCH";
/// The record's run is not the source's, or the record or source does not state the run solved.
pub const CURRENT_RUN_BINDING_MISMATCH: &str = "CURRENT_RUN_BINDING_MISMATCH";
/// The record does not name the input manifest by its one reference and checksum.
pub const CURRENT_MANIFEST_BINDING_MISMATCH: &str = "CURRENT_MANIFEST_BINDING_MISMATCH";
/// A source row declares a dimension (a current carrier declares none).
pub const CURRENT_CARRIER_DIMENSION_PRESENT: &str = "CURRENT_CARRIER_DIMENSION_PRESENT";
/// The record does not carry exactly its two checksums.
pub const CURRENT_HASH_INVENTORY_MISMATCH: &str = "CURRENT_HASH_INVENTORY_MISMATCH";
/// The record's received-result checksum or row count is not the source's.
pub const CURRENT_RESULT_BINDING_MISMATCH: &str = "CURRENT_RESULT_BINDING_MISMATCH";
/// A source row has no single checksum reference of its own in the record.
pub const CURRENT_ROW_BINDING_MISMATCH: &str = "CURRENT_ROW_BINDING_MISMATCH";
/// The record's statuses are not exactly the three a current record states.
pub const CURRENT_STATUS_BINDING_MISMATCH: &str = "CURRENT_STATUS_BINDING_MISMATCH";
/// The record's load bases are not the model's (`validateAnalysisRunV03`).
pub const ANALYSIS_SOURCE_LOAD_BASIS_MISMATCH: &str = "ANALYSIS_SOURCE_LOAD_BASIS_MISMATCH";
/// The manifest's solver mode is not the one the job was captured under (`hasNativeMechanicsInvocation`).
pub const CURRENT_NATIVE_INVOCATION_REQUIRED: &str = "CURRENT_NATIVE_INVOCATION_REQUIRED";
/// The record's professional boundary makes a claim, or does not require human review.
pub const CURRENT_BOUNDARY_MISMATCH: &str = "CURRENT_BOUNDARY_MISMATCH";
/// The admission's refusal of a field it cannot bind (`REPORT_EXACT_ADMISSION_BINDING_MISMATCH`).
pub const REPORT_EXACT_ADMISSION_BINDING_MISMATCH: &str = "REPORT-EXACT-ADMISSION-BINDING-MISMATCH";

const CHECKED_PROFILE: &str = "openpipestress_jcs_ijson_v1";
const RULE_STATUSES: [&str; 3] = ["RULE_INPUTS_INCOMPLETE", "USER_RULE_CHECKED", "USER_RULE_FAILED"];

/// What [`check_current_session`] establishes of the manifest and the model.
struct CurrentSession {
    model_sha256: String,
    input_manifest_sha256: String,
    manifest_ref: String,
}

/// `proofChecksum(h, scope, type, id, profile)`: a SHA-256 record of `profile`
/// over `scope`, naming `type` `id`, with a lowercase hexadecimal value.
fn proof_checksum(h: &Value, scope: &str, object_type: &str, id: &str, profile: &str) -> bool {
    h["algorithm"] == "sha256"
        && h["canonicalization"] == profile
        && h["payload_scope"] == scope
        && h["payload_ref"]["object_type"] == object_type
        && h["payload_ref"]["ref"] == id
        && h["value"].as_str().is_some_and(is_lower_hex_64)
}

/// Two JSON values are one value, as the desktop compares them (`sameCheckedJson`,
/// `equalJson`): by their canonical text, so numbers compare as binary64 (`1` and `1.0`
/// are one number) and members in any order.
pub(crate) fn same_json(left: &Value, right: &Value) -> bool {
    open_pipe_stress_canonical_json::canonical_json(left) == open_pipe_stress_canonical_json::canonical_json(right)
}

/// Text that is not blank after JavaScript's `trim`.
fn is_text(value: &Value) -> bool {
    value.as_str().is_some_and(|text| !js_trim(text).is_empty())
}

/// `validateAnalysisRunV03`'s check of the record's diagnostics: a list beginning with
/// the producer's, each as `{source_annotation: <diagnostic>}` (compared as JSON values),
/// then exactly its rule-pack reference diagnostics, whose annotations are returned.
fn record_diagnostics<'r>(source: &Value, run: &'r Value) -> Result<Vec<&'r Value>, String> {
    let produced = source["diagnostics"].as_array().ok_or_else(|| format!("{}: /diagnostics is not a list", crate::user_release::BASIS_INVALID))?;
    let recorded = run["diagnostics"].as_array().ok_or_else(|| format!("{RUN_DIAGNOSTICS_MISMATCH}: the run record's diagnostics are not a list"))?;
    let wraps = |item: &Value, diagnostic: &Value| item.as_object().is_some_and(|object| object.len() == 1 && object.get("source_annotation").is_some_and(|annotation| same_json(annotation, diagnostic)));
    if recorded.len() < produced.len() || !recorded.iter().zip(produced).all(|(item, diagnostic)| wraps(item, diagnostic)) {
        return Err(format!("{RUN_DIAGNOSTICS_MISMATCH}: the run record's diagnostics do not begin with the source's"));
    }
    record_rule_pack_ref_annotations(&recorded[produced.len()..])
}

/// `buildCurrentResultExport`'s run check: the record is the source's run's, and both
/// state it solved.
fn check_run(run: &Value, source: &Value) -> Result<(), String> {
    let statuses = run["analysis_status"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let states = |status: &str| statuses.iter().any(|item| item == status);
    if run["run_id"] != source["run_id"] || !source["run_id"].is_string() || !states("MECHANICS_SOLVED") || !states("HUMAN_REVIEW_REQUIRED") || source["status"]["mechanics"] != "MECHANICS_SOLVED" {
        return Err(format!("{CURRENT_RUN_BINDING_MISMATCH}: the run record is not the source's run, or the run is not stated solved"));
    }
    Ok(())
}

/// The desktop's checks of the session a report's members are derived from,
/// in the order the desktop's own answers give (`desktop_refusals.json`,
/// `buildCurrentResultExport` with purpose `report`, then `admitExactReportSource`)
/// and by its names, each refusal `<NAME>: <what>`. `standing` is the reader's
/// standing of the source under the captured invocation, `captured_mode` the
/// solver mode the custody captured. Left to the caller, as [`report_facts`]
/// states: the output policy beyond the report identities, the record's own
/// checksum and the rest of its validation, and the live custody.
fn check_current_session(model: &Value, source: &Value, run_record: &Value, input_manifest: &Value, standing: &Value, captured_mode: &str) -> Result<CurrentSession, String> {
    let refuse = |name: &str, what: &str| Err(format!("{name}: {what}"));
    let readability = open_pipe_stress_report_standing::reader_readability::readability(source, standing);
    if readability["readable"] != true || readability["solved"] != true {
        return refuse(CURRENT_RESULT_NOT_READABLE, "the reader does not read the source as a solved result");
    }
    let (route, _) = open_pipe_stress_result_export::reader_verdict::route(source).map_err(|_| "SOURCE_SEMANTIC_CONTRACT_UNSUPPORTED".to_string())?;
    let binding = open_pipe_stress_result_export::reader_verdict::binding_of(route, source);
    if !binding["id"].as_str().is_some_and(open_pipe_stress_result_export::semantic_contract::is_fresh_identity) {
        return refuse(CURRENT_SOURCE_IDENTITY_NOT_FRESH, "the source's identity is not one a fresh solve publishes");
    }
    // `verifyCurrentSessionInputManifest`: the reference and hash are derived from
    // the manifest here, so only its model reference is checked.
    let model_ref = input_manifest["model_basis"]["model_ref"].as_str().filter(|text| !js_trim(text).is_empty());
    let Some(model_ref) = model_ref.filter(|text| input_manifest["model_basis"]["model_payload"]["project"]["id"] == *text) else {
        return refuse(INPUT_MANIFEST_HASH_MISMATCH, "the input manifest's model reference is blank or not its payload's");
    };
    let model_sha256 = digest(model).map_err(|detail| format!("{SOURCE_INVALID}: {detail}"))?;
    let payload = digest(&input_manifest["model_basis"]["model_payload"]).ok();
    if payload.as_deref() != Some(model_sha256.as_str()) || !same_json(&source["model_ref"], &model["project"]["id"]) {
        return refuse(CURRENT_MODEL_PAYLOAD_MISMATCH, "the input manifest's model payload is not the model, or the source names another model");
    }
    let input_manifest_sha256 = digest(input_manifest).map_err(|detail| format!("{SOURCE_INVALID}: {detail}"))?;
    let manifest_ref = crate::user_release::input_manifest_ref(model_ref, &input_manifest_sha256);
    if run_record["schema_version"] != "0.3.0" {
        return refuse(CURRENT_ANALYSIS_VERSION_UNSUPPORTED, "the run record is not version 0.3.0");
    }
    let run = &run_record["analysis_run"];
    if !same_json(&run["reproducibility"]["semantic_contract"], &binding) {
        return refuse(CURRENT_SEMANTIC_CONTRACT_MISMATCH, "the run record's semantic contract is not the source's");
    }
    let solver = &input_manifest["solver_basis"];
    // Stricter than the desktop where both sides lack the member: the manifest's solver
    // name and version are text here, so the envelope's solver version never states a null.
    if !is_text(&solver["solver_name"]) || !is_text(&solver["solver_version"]) || solver["solver_name"] != source["producer"]["component_name"] || solver["solver_version"] != source["producer"]["component_version"] {
        return refuse(CURRENT_PRODUCER_BINDING_MISMATCH, "the input manifest's solver is not text, or not the source's producer");
    }
    let expected_solver = json!({
        "solver_name": solver["solver_name"],
        "solver_version": solver["solver_version"],
        "build_ref": {"object_type": "ExternalReference", "ref": solver["solver_build_ref"]}
    });
    // Likewise the build reference is text.
    if !is_text(&solver["solver_build_ref"]) || !same_json(&run["solver_version"], &expected_solver) {
        return refuse(CURRENT_SOLVER_BINDING_MISMATCH, "the run record's solver version is not the input manifest's solver");
    }
    let state = format!("state:{}:preview", source["model_ref"].as_str().unwrap_or_default());
    if run_record["deliverable_id"] != "DEL-14-02" || run["model_state_ref"]["object_type"] != "ModelState" || run["model_state_ref"]["ref"] != state.as_str() {
        return refuse(CURRENT_MODEL_STATE_BINDING_MISMATCH, "the run record is not of the source model's preview state");
    }
    check_run(run, source)?;
    let reproducibility = &run["reproducibility"];
    let names_manifest = match (reproducibility["input_manifest_hashes"].as_array().map(Vec::as_slice), reproducibility["input_manifest_refs"].as_array().map(Vec::as_slice)) {
        (Some([hash]), Some([reference])) => {
            reference["object_type"] == "InputManifest"
                && proof_checksum(hash, "input_manifest", "InputManifest", &manifest_ref, "rfc8785_jcs")
                && hash["value"] == input_manifest_sha256.as_str()
                && reference["ref"] == manifest_ref.as_str()
        }
        _ => false,
    };
    if !names_manifest {
        return refuse(CURRENT_MANIFEST_BINDING_MISMATCH, "the run record does not name the input manifest by its one reference and checksum");
    }
    let rows = source["results"].as_array().ok_or_else(|| mismatch("the source has no result rows"))?;
    if rows.iter().any(|row| row.get("dimension").is_some()) {
        return refuse(CURRENT_CARRIER_DIMENSION_PRESENT, "a source row declares a dimension");
    }
    // `run.hashes.length`: a text has a length too.
    let inventory = match &run["hashes"] {
        Value::Array(hashes) => hashes.len(),
        Value::String(text) => text.encode_utf16().count(),
        _ => 0,
    };
    if inventory != 2 {
        return refuse(CURRENT_HASH_INVENTORY_MISMATCH, "the run record does not carry exactly its two checksums");
    }
    let hashes = run["hashes"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let received: Vec<&Value> = hashes.iter().filter(|hash| hash["payload_scope"] == "received_result").collect();
    let envelope = format!("result-envelope:{}", source["run_id"].as_str().unwrap_or_default());
    let source_digest = digest(source).map_err(|detail| format!("{SOURCE_INVALID}: {detail}"))?;
    let result_refs = run["result_refs"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let binds_result = matches!(received.as_slice(), [hash] if proof_checksum(hash, "received_result", "ResultEnvelope", &envelope, CHECKED_PROFILE) && hash["value"] == source_digest.as_str());
    if !binds_result || result_refs.len() != rows.len() {
        return refuse(CURRENT_RESULT_BINDING_MISMATCH, "the run record's received-result checksum or row count is not the source's");
    }
    // `firstMatchResultRefLookup`: a row's reference is the first that names its id.
    let mut first: std::collections::HashMap<&str, &Value> = std::collections::HashMap::with_capacity(result_refs.len());
    for entry in result_refs {
        if let Some(id) = entry["result_ref"]["ref"].as_str() {
            first.entry(id).or_insert(entry);
        }
    }
    let mut seen = std::collections::HashSet::with_capacity(rows.len());
    for row in rows {
        let id = row["id"].as_str().unwrap_or_default();
        let entry = first.get(id).copied();
        let bound = seen.insert(id)
            && entry.is_some_and(|entry| {
                entry["result_ref"]["object_type"] == "Result"
                    && entry["hash_refs"].as_array().is_some_and(|refs| refs.len() == 1)
                    && proof_checksum(&entry["hash_refs"][0], "result_row", "Result", id, CHECKED_PROFILE)
                    && digest(row).is_ok_and(|row_digest| entry["hash_refs"][0]["value"] == row_digest.as_str())
            });
        if !bound || !row["id"].is_string() {
            return Err(format!("{CURRENT_ROW_BINDING_MISMATCH}: source row {} has no single checksum reference of its own in the run record", seen.len()));
        }
    }
    let statuses = run["analysis_status"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let rule = statuses.iter().filter_map(Value::as_str).find(|status| RULE_STATUSES.contains(status));
    let mut found: Vec<&str> = statuses.iter().map(|status| status.as_str().unwrap_or("\u{0}not text")).collect();
    found.sort_unstable();
    let three = rule.map(|rule| {
        let mut expected = vec!["HUMAN_REVIEW_REQUIRED", "MECHANICS_SOLVED", rule];
        expected.sort_unstable();
        expected
    });
    if three.as_deref() != Some(found.as_slice()) {
        return refuse(CURRENT_STATUS_BINDING_MISMATCH, "the run record's statuses are not exactly the three a current record states");
    }
    // Here the desktop verifies the record's own checksum (the caller's), then runs
    // `validateAnalysisRunV03`, of which these are made here: the diagnostics, then the
    // load bases for the model (`modelLoadBasisRefs`: its load cases, then its combinations).
    record_diagnostics(source, run)?;
    let combinations = model["combinations"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let model_load_bases: Vec<Value> = model["load_cases"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[])
        .iter()
        .map(|case| json!({"object_type": "LoadCase", "ref": case["id"]}))
        .chain(combinations.iter().map(|combination| json!({"object_type": "Combination", "ref": combination["id"]})))
        .collect();
    if !same_json(&run["load_basis_refs"], &Value::Array(model_load_bases)) {
        return refuse(ANALYSIS_SOURCE_LOAD_BASIS_MISMATCH, "the run record's load bases are not the model's load cases and combinations");
    }
    let boundary = run["professional_boundary"].as_object();
    let bounded = boundary.is_some_and(|members| {
        members.get("human_review_required") == Some(&Value::Bool(true)) && members.iter().all(|(key, value)| key == "human_review_required" || *value == Value::Bool(false))
    });
    if !bounded {
        return refuse(CURRENT_BOUNDARY_MISMATCH, "the run record's professional boundary makes a claim or does not require human review");
    }
    // `hasNativeMechanicsInvocation(result, model, solver_mode)`: the manifest's mode is
    // the one the job was captured under.
    if solver["solver_mode"] != captured_mode {
        return refuse(CURRENT_NATIVE_INVOCATION_REQUIRED, "the input manifest's solver mode is not the one the job ran under");
    }
    Ok(CurrentSession { model_sha256, input_manifest_sha256, manifest_ref })
}

/// The source's `model_ref`, which the document's model hash names.
fn run_ref_model(source: &Value) -> Result<String, String> {
    source["model_ref"].as_str().map(str::to_string).ok_or_else(|| mismatch("the source names no model"))
}

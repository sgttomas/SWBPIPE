//! Report by handle in the desktop host (DEL-08-01; plan PR-4): the render, the
//! facts and the member counts of a report whose result this host holds. The
//! web view sends a handle (the solve job's id) and an input built without
//! the row-scale members (the skeleton); the host binds the held result by
//! its custody, places those members itself, controls them under the route
//! rule, renders, and keeps the document. Nothing here is registered as a
//! command yet: the render wiring registers these entries in `lib.rs`.
//!
//! One render route at every size (Agent 0): a render by handle never returns
//! its HTML or its print view to the web view. The person reads, prints and
//! saves the report from the native report window (`report_view`) and the
//! native routes (`rendered_report_routes`), whose Save HTML and Print are
//! decided natively on the held document ([`crate::rendered_report_routes::RenderCustody::admit_held`], through `save_held_in` and `print_held_document_in`).
//! The reply says what the report holds and what the routes admit.
//!
//! The three entries, each after the command's ingress:
//!
//! - [`report_facts_by_handle_in`]: the small members derived from every row
//!   (`report_package::report_members::report_facts`), which the web view
//!   inserts into the skeleton. The run record is built here from the held
//!   result (`analysis_run_v03_build`), so it is the session's own record by
//!   construction, never one the web view sends.
//! - [`report_member_counts_by_handle_in`]: the export control of the members
//!   the host places, counted per member, action and reason, with every
//!   concrete decision's record, for the panel's summary.
//! - [`render_calculation_report_by_handle_in`]: the render.
//!
//! The binding, in order: the skeleton's object form, step 0
//! ([`report_render_exact::check_render_route_admitted`]), the user-release refusal, the
//! route (the exact route, and the pressure-free Timoshenko route through the
//! binding that already exists; no other: an input with neither section is
//! refused by name, so the plain pressure-free route has no render by handle);
//! the exact route's local-private context; the wrapper's control (its route,
//! context and intent agree with each other and with the input's recorded
//! context); the handle names the admission's job; step 1, custody, and the
//! result held natively ([`SolveJobRegistry::held_result`]); the caps of the
//! two texts the web view still sends (the model and the input manifest);
//! step 2 on the held bytes and the intake text; the lease's growth; steps 3-5
//! ([`binding::read_delivered_source`] on the held text). Then the members are
//! placed (`place_row_members`) and the checks a resubmitted render makes once
//! its source is bound follow unchanged ([`super::check_bound_render`]): so a
//! render by handle and a render of the same input with its members already in
//! place are decided by the same code.
//!
//! The control (DEL-12-02; Agent 0's decisions on the plan): the skeleton the
//! web view controlled is controlled here again under the same request, and
//! any difference in its summary or block from the web view's refuses
//! ([`BY_HANDLE_CONTROL_MISMATCH`]); the whole placed input is controlled by
//! the control crate's fast path (`control_fixed_member`, `merge_members`),
//! with the members counted; a block, a redaction or an omission anywhere, the
//! route being lossless, withholds the whole render with its concrete path
//! findings ([`BY_HANDLE_WITHHELD`]); a block is never reduced to a count.
//!
//! The one place where a result row's metadata is read for these members is
//! `report_package::report_members` (`result_rows`, `result_export_refs`,
//! `unit_display_summary`, `result_coordinate_systems`), reached here only
//! through `place_row_members` and `report_facts`; this module reads no row.
//! Standard claim fence applies (claims taxonomy per DEC-081).

use super::{check_bound_render, check_exact_render_context, check_object_form, rederive, rederive_pf_timoshenko, refused, Rederive, PF_TIMOSHENKO_SECTION, RENDER_INPUT_POSITIONAL};
use crate::command_ingress::{text_parse_bytes, Args, ArgsDecoding, CommandError};
use crate::exact_source_binding::{self as binding, sections_mismatch};
use crate::memory_pool::Lease;
use crate::report_render_exact;
use crate::report_package_save::{MAX_INPUT_MANIFEST_TEXT_BYTES, MAX_MODEL_TEXT_BYTES, TOO_LARGE};
use crate::rendered_report_routes::{RenderCustody, RenderRequest, RenderTicket, SourceMark};
use crate::solve_jobs::{CustodyDigests, HeldResult, SolveJobRegistry};
use open_pipe_stress_export_control::{control_fixed_member, control_route, merge_members, Action, Content, ControlledExport, ExportContext, Records, RouteRequest, RULE_REVISION};
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::Arc;

/// An input a render by handle does not take: neither an `exact_route` nor a
/// pressure-free Timoshenko section. The plain pressure-free route has no
/// native binding, and none is built (the owner retired the pressure-free
/// route from what a person can create).
pub(crate) const BY_HANDLE_ROUTE_NOT_ADMITTED: &str = "REPORT-BY-HANDLE-ROUTE-NOT-ADMITTED";
/// The handle names another job than the admission's.
pub(crate) const BY_HANDLE_HANDLE_MISMATCH: &str = "REPORT-BY-HANDLE-HANDLE-MISMATCH";
/// The job's result is not held natively (a web-view-custody result, or one
/// already taken or disposed).
pub(crate) const BY_HANDLE_RESULT_NOT_HELD: &str = "REPORT-BY-HANDLE-RESULT-NOT-HELD";
/// The wrapper's control is not one this render takes, or the skeleton's
/// control here differs from the web view's.
pub(crate) const BY_HANDLE_CONTROL_MISMATCH: &str = "REPORT-BY-HANDLE-CONTROL-MISMATCH";
/// The skeleton's decisions here are not the web view's: its decisions digest
/// or its rule revision differs ([`SkeletonControl`]).
pub(crate) const BY_HANDLE_DECISIONS_MISMATCH: &str = "REPORT-BY-HANDLE-DECISIONS-MISMATCH";
/// The control of the placed input blocks, redacts or omits something: the
/// whole render is withheld, with its concrete path findings.
pub(crate) const BY_HANDLE_WITHHELD: &str = "REPORT-BY-HANDLE-WITHHELD";

/// The renderer input's route (`reportRedactionProjector.ts`,
/// `controlReportRendererInput`), lossless.
const RENDER_ROUTE_ID: &str = "DREP-IPC-003";

/// The members the host places, as the control crate names them, and their
/// segments.
const MEMBERS: [&str; 3] = ["$.result_rows", "$.calculation_report.result_export_refs", "$.report_sections.diagnostics"];
const SEGMENTS: [&[&str]; 3] = [&["result_rows"], &["calculation_report", "result_export_refs"], &["report_sections", "diagnostics"]];
const PLACED_MEMBERS: [open_pipe_stress_report_renderer::object_form::PlacedMember; 3] = [
    open_pipe_stress_report_renderer::object_form::PlacedMember::ResultRows,
    open_pipe_stress_report_renderer::object_form::PlacedMember::ResultExportRefs,
    open_pipe_stress_report_renderer::object_form::PlacedMember::Diagnostics,
];

/// At most this many concrete findings are named in a withheld render's
/// refusal; the count is exact.
const NAMED_FINDINGS: usize = 20;

/// The skeleton's control as the web view computed it (`controlReportRendererInput`
/// on the skeleton): its route, context and intent, whether it blocks, its
/// summary's counts, the rule revision it was decided under and the digest of
/// its decisions. The host decides the same skeleton again and refuses any
/// difference: the decisions digest compares what was decided at every path
/// (its class, labels, action and reason), not only how many
/// ([`BY_HANDLE_DECISIONS_MISMATCH`]; Agent 0's decision 1).
///
/// `decisions_sha256` is defined by the control crate
/// (`ControlledExport::decisions_sha256`, which the web view reproduces): the
/// SHA-256, in lowercase hexadecimal, of the UTF-8 text made of the rule
/// revision followed, for each decision line sorted by UTF-16 code units, by a
/// line feed and the line; a decision line is the JSON text without whitespace
/// of `[path, field_class, privacy_classification, redistribution_status,
/// review_status, export_context, action, reason_code, source_metadata_present]`.
/// Cross-language vectors: `fixtures/redaction_export_controls/skeleton_decision_vectors.json`.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct SkeletonControl {
    pub(crate) route_id: String,
    pub(crate) export_context: String,
    pub(crate) explicit_local_private_intent: bool,
    pub(crate) blocked: bool,
    pub(crate) decision_count: u64,
    pub(crate) finding_count: u64,
    pub(crate) redacted_count: u64,
    pub(crate) omitted_count: u64,
    pub(crate) warning_count: u64,
    pub(crate) blocking_count: u64,
    pub(crate) rule_revision: String,
    pub(crate) decisions_sha256: String,
}

/// The request the render's input is controlled under: the wrapper's context
/// and intent, never the payload's (`controlReportRendererInput`). Refuses a
/// control whose route is not the renderer input's, whose context is neither
/// of the two the render takes, whose intent is claimed outside the
/// local-private context or absent inside it, or whose context is not the
/// input's recorded one (`reportRenderService.ts`, `controlledContextConsistent`).
fn render_request<'a>(control: &SkeletonControl, input: &Value) -> Result<RouteRequest<'a>, String> {
    let mismatch = |what: &str| format!("{BY_HANDLE_CONTROL_MISMATCH}: {what}");
    if control.route_id != RENDER_ROUTE_ID {
        return Err(mismatch("the control is not the renderer input's route DREP-IPC-003"));
    }
    let (export_context, intent) = match (control.export_context.as_str(), control.explicit_local_private_intent) {
        ("local_private", true) => (ExportContext::LocalPrivate, true),
        ("public_report", false) => (ExportContext::PublicReport, false),
        _ => return Err(mismatch("the control's context and intent are not a local-private render's with its selection or a public render's")),
    };
    if input.pointer("/report_context/export_context").and_then(Value::as_str) != Some(control.export_context.as_str()) {
        return Err(mismatch("the control's context is not the input's recorded export context"));
    }
    Ok(RouteRequest { route_id: RENDER_ROUTE_ID, export_context, explicit_local_private_intent: intent, require_lossless_materialization: true })
}

/// The route a skeleton takes by its sections, and the section's admission.
fn route_of(input: &Value) -> Result<(&'static str, Rederive), String> {
    let exact = input.get("exact_route").is_some_and(|route| !route.is_null());
    let pf_timoshenko = input.get(PF_TIMOSHENKO_SECTION).is_some_and(|section| !section.is_null());
    match (exact, pf_timoshenko) {
        (true, true) => Err(sections_mismatch(PF_TIMOSHENKO_SECTION).message),
        (true, false) => {
            check_exact_render_context(input)?;
            Ok(("exact_route", rederive))
        }
        (false, true) => Ok((PF_TIMOSHENKO_SECTION, rederive_pf_timoshenko)),
        (false, false) => Err(format!(
            "{BY_HANDLE_ROUTE_NOT_ADMITTED}: a report by handle is rendered for an exact-route or pressure-free Timoshenko result only; this input carries neither section."
        )),
    }
}

/// The object form of the skeleton as the completed input will hold it (DEL-08-01;
/// round one of PR 695, finding B1). The shared check
/// (`report_render_exact::check_object_form`) decodes the whole renderer input
/// and passes an input that does not decode, and a skeleton lacks the result
/// rows and the row references, so on the skeleton as sent it would check
/// nothing. It is run here on a copy of the skeleton with those two lists
/// present and empty, which must decode as a renderer input; the entries
/// placed later are checked entry by entry ([`check_placed_object_form`]).
/// Together these establish the object form of the completed input while
/// holding a typed copy of the skeleton only (and of one placed entry at a
/// time), never of the whole input: on the larger standing witness the
/// skeleton is 434,960 bytes of JSON against 6,220,628 for the whole input
/// (4,453 rows), measured; on the reference system the whole input is
/// estimated at about 100 MB.
fn check_skeleton_object_form(input: &Value) -> Result<(), String> {
    let mut completed = input.clone();
    if let Some(object) = completed.as_object_mut() {
        if object.get("result_rows").is_none_or(Value::is_null) {
            object.insert("result_rows".into(), Value::Array(Vec::new()));
        }
        if let Some(report) = object.get_mut("calculation_report").and_then(Value::as_object_mut) {
            if report.get("result_export_refs").is_none_or(Value::is_null) {
                report.insert("result_export_refs".into(), Value::Array(Vec::new()));
            }
        }
    }
    check_object_form(&completed)?;
    open_pipe_stress_report_renderer::decode_renderable_report_input(completed).map(drop)
}

/// The placed members' object form, entry by entry, as the renderer decodes an
/// entry of each list: placement writes only objects where the renderer reads
/// structs, and this states it in code (any other entry refuses as a
/// positional input does).
fn check_placed_object_form(input: &Value) -> Result<(), String> {
    for (path, member) in SEGMENTS.iter().zip(PLACED_MEMBERS) {
        let entries = member_ref(input, path).and_then(Value::as_array).ok_or_else(|| format!("{RENDER_INPUT_POSITIONAL}: the render input has no list at {}.", member.path()))?;
        if let Some(at) = open_pipe_stress_report_renderer::object_form::placed_entries_positional_path(member, entries) {
            return Err(format!("{RENDER_INPUT_POSITIONAL}: the render input writes a struct in positional (array) form at {at}."));
        }
    }
    Ok(())
}

/// The checks before any custody query, on the skeleton alone, in the order of
/// the module docs; returns the section name and its re-derivation.
fn check_skeleton(input: &Value) -> Result<(&'static str, Rederive), String> {
    check_skeleton_object_form(input)?;
    // Step 0 under the production set, the render's only one (`report_render_exact_tests`'
    // forwarding graph names this root).
    report_render_exact::check_render_route_admitted(input, report_render_exact::PRODUCTION)?;
    crate::refuse_user_release_render(input)?;
    route_of(input)
}

/// The caps of the two texts a render by handle still takes from the web view.
fn check_text_sizes(intake: &str, manifest: &str) -> Result<(), String> {
    for (what, bytes, cap) in [("model", intake.len() as u64, MAX_MODEL_TEXT_BYTES), ("input_manifest", manifest.len() as u64, MAX_INPUT_MANIFEST_TEXT_BYTES)] {
        if bytes > cap {
            return Err(format!("{TOO_LARGE}: /{what}: The {what} text is {bytes} bytes; at most {cap} are admitted."));
        }
    }
    Ok(())
}

/// Step 1 for `handle` and the held share of its result.
fn held_in_custody(admission: &Value, handle: &str, registry: &SolveJobRegistry) -> Result<(CustodyDigests, Arc<HeldResult>), CommandError> {
    if admission.get("native_job_id").and_then(Value::as_str) != Some(handle) {
        return Err(CommandError::Command(format!("{BY_HANDLE_HANDLE_MISMATCH}: the handle is not the solve job the report's admission names.")));
    }
    let digests = binding::check_custody(admission, &|job| registry.custody_binding(job)).map_err(refused)?;
    let held = registry
        .held_result(handle)
        .map_err(|_| CommandError::Command(format!("{BY_HANDLE_RESULT_NOT_HELD}: the result this report was admitted for is not held natively by this app; a report by handle is made only from a held result.")))?;
    Ok((digests, held))
}

/// The lease's growth before the held text is parsed: the render's own
/// ([`super::exact_render_growth_bytes`]: the priced parses of the held text,
/// the intake and the manifest, and W M_r) and M_r once more for the members
/// placed here, which no ingress priced (a provision, not a measured bound).
fn growth_bytes(held: &str, intake: &str, manifest: &str) -> Result<u64, String> {
    let placed = text_parse_bytes(held, ArgsDecoding::Moved)
        .map_err(|invalid| format!("{}: result: the text is not JSON ({} at byte {}).", binding::SOURCE_NOT_DELIVERED, invalid.reason, invalid.offset))?;
    Ok(super::exact_render_growth_bytes(held, intake, manifest)?.saturating_add(placed))
}

/// The bound input of a render by handle, its members placed and checked. Its
/// fields are private to this module and it is made only by [`place`] (round
/// one of PR 695, finding B3).
struct Placed {
    input: Value,
    /// The skeleton as the web view sent it, whose control is compared.
    skeleton: Value,
    request: RouteRequest<'static>,
    control: SkeletonControl,
}

/// The arguments of the render and the member counts: the handle, the
/// skeleton, the intake and input-manifest texts and the wrapper's control.
fn place_args(args: &mut Args, registry: &SolveJobRegistry, lease: &mut Lease) -> Result<Placed, CommandError> {
    let handle: String = args.decode("jobId")?;
    let skeleton = args.value("input")?;
    let intake: String = args.decode("exactIntakeText")?;
    let manifest: String = args.decode("inputManifestText")?;
    let control: SkeletonControl = args.decode("skeletonControl")?;
    place(&handle, skeleton, &intake, &manifest, control, registry, lease)
}

/// [`place_args`] on decoded arguments: the binding of the module docs, the
/// placement, the checks of a bound render and the control.
fn place(
    handle: &str,
    skeleton: Value,
    intake: &str,
    manifest: &str,
    control: SkeletonControl,
    registry: &SolveJobRegistry,
    lease: &mut Lease,
) -> Result<Placed, CommandError> {
    let (section, rederive_section) = check_skeleton(&skeleton).map_err(CommandError::Command)?;
    let request = render_request(&control, &skeleton).map_err(CommandError::Command)?;
    let admission = &skeleton[section]["admission"];
    let (digests, held) = held_in_custody(admission, handle, registry)?;
    check_text_sizes(intake, manifest).map_err(CommandError::Command)?;
    binding::check_delivered_texts(admission, &digests, Some(held.text()), Some(intake)).map_err(refused)?;
    let growth = growth_bytes(held.text(), intake, manifest).map_err(CommandError::Command)?;
    lease.grow_to(lease.bytes().saturating_add(growth)).map_err(|refusal| CommandError::Ingress(registry.refuse(refusal)))?;
    let bound = binding::read_delivered_source(admission, &digests, held.text(), intake).map_err(refused)?;
    drop(held);
    let mut input = skeleton.clone();
    open_pipe_stress_report_package::report_members::place_row_members(&mut input, &bound.model, &bound.source).map_err(CommandError::Command)?;
    check_placed_object_form(&input).map_err(CommandError::Command)?;
    let admission = input[section]["admission"].clone();
    check_bound_render(&input, &admission, &digests, &bound, intake.len() as u64, manifest, registry, lease, rederive_section)?;
    drop(bound);
    Ok(Placed { input, skeleton, request, control })
}

/// The skeleton's control here, compared with the web view's: any difference
/// in its block or its counts refuses.
fn check_skeleton_control(placed: &Placed) -> Result<(), String> {
    let here = control_route(Content::Value(&placed.skeleton), &placed.request, Records::All, false).map_err(|error| format!("{BY_HANDLE_CONTROL_MISMATCH}: {error}"))?;
    if placed.control.rule_revision != RULE_REVISION {
        return Err(format!("{BY_HANDLE_DECISIONS_MISMATCH}: the web view's control names another rule revision than this host's ({RULE_REVISION})."));
    }
    if here.decisions_sha256().as_deref() != Some(placed.control.decisions_sha256.as_str()) {
        return Err(format!("{BY_HANDLE_DECISIONS_MISMATCH}: the skeleton's decisions here are not the web view's (their digests differ)."));
    }
    let summary = here.summary;
    let theirs = &placed.control;
    let same = here.blocked == theirs.blocked
        && summary.decision_count == theirs.decision_count
        && summary.finding_count == theirs.finding_count
        && summary.redacted_count == theirs.redacted_count
        && summary.omitted_count == theirs.omitted_count
        && summary.warning_count == theirs.warning_count
        && summary.blocking_count == theirs.blocking_count;
    if !same || theirs.blocked {
        return Err(format!(
            "{BY_HANDLE_CONTROL_MISMATCH}: the skeleton's control here (blocked {}, {} decisions, {} blocking) is not the web view's, or blocks.",
            here.blocked, summary.decision_count, summary.blocking_count
        ));
    }
    Ok(())
}

/// The control of the whole placed input, by the fast path: the input with
/// the three members emptied, controlled with the members counted, merged with
/// each member's control. Members are taken out of the input and put back, so
/// the input is never copied.
fn control_placed(input: &mut Value, request: &RouteRequest<'_>) -> Result<(ControlledExport, Vec<open_pipe_stress_export_control::MemberControl>), String> {
    // Every member is a list before anything is taken: one that is not is refused, never
    // written back uncontrolled, and no member is created where none is.
    if let Some(path) = SEGMENTS.iter().find(|path| !member_ref(input, path).is_some_and(Value::is_array)) {
        return Err(format!("{BY_HANDLE_WITHHELD}: the placed input has no list at {}.", path.join(".")));
    }
    let mut taken: Vec<Value> = Vec::with_capacity(SEGMENTS.len());
    for path in SEGMENTS {
        let slot = member_mut(input, path).expect("checked a list above");
        taken.push(std::mem::replace(slot, Value::Array(Vec::new())));
    }
    let decided = (|| {
        let records = Records::Counted(&MEMBERS);
        let bare = control_route(Content::Value(input), request, records, false).map_err(|error| error.to_string())?;
        let mut members = Vec::with_capacity(SEGMENTS.len());
        for (path, entries) in SEGMENTS.iter().zip(&taken) {
            let entries = entries.as_array().map(Vec::as_slice).expect("checked a list above");
            members.push(control_fixed_member(input, path, entries, 0, request, records).map_err(|error| error.to_string())?);
        }
        let merged = merge_members(bare, members.clone()).map_err(|error| error.to_string())?;
        Ok((merged, members))
    })();
    for (path, entries) in SEGMENTS.iter().zip(taken) {
        *member_mut(input, path).expect("checked a list above") = entries;
    }
    decided.map_err(|detail: String| format!("{BY_HANDLE_WITHHELD}: the placed input could not be controlled ({detail})."))
}

/// The member at `path`, if every step is an object member (never inserted).
fn member_mut<'v>(input: &'v mut Value, path: &[&str]) -> Option<&'v mut Value> {
    path.iter().try_fold(input, |node, key| node.as_object_mut()?.get_mut(*key))
}

/// The member at `path`, read.
fn member_ref<'v>(input: &'v Value, path: &[&str]) -> Option<&'v Value> {
    path.iter().try_fold(input, |node, key| node.as_object()?.get(*key))
}

/// Refuses a control that does not admit the placed input exactly as it is,
/// naming its concrete decisions (path, action and reason; never a value).
fn check_admitted(merged: &ControlledExport) -> Result<(), String> {
    if merged.admits_content_unchanged() {
        return Ok(());
    }
    let concrete: Vec<String> = merged
        .records
        .iter()
        .filter(|record| !matches!(record.action, Action::Include | Action::WarningOnly))
        .map(|record| format!("{} {} {}", record.path, record.action.as_str(), record.reason_code.as_str()))
        .collect();
    let named = concrete.iter().take(NAMED_FINDINGS).cloned().collect::<Vec<_>>().join("; ");
    Err(format!(
        "{BY_HANDLE_WITHHELD}: the report's controlled export does not admit it unchanged on route {RENDER_ROUTE_ID} ({} blocking, {} redacted, {} omitted; {} concrete decisions{}{named}).",
        merged.summary.blocking_count,
        merged.summary.redacted_count,
        merged.summary.omitted_count,
        concrete.len(),
        if concrete.is_empty() { "" } else { ": " }
    ))
}

/// What the members' control says, for the panel's summary: per member its
/// entries, summary, counts and concrete records, and the whole input's
/// summary and block.
fn counts_reply(merged: &ControlledExport, members: &[open_pipe_stress_export_control::MemberControl]) -> Value {
    let records = |records: &[open_pipe_stress_export_control::DecisionRecord]| -> Vec<Value> {
        records.iter().map(|record| serde_json::to_value(record).unwrap_or(Value::Null)).collect()
    };
    json!({
        "route_id": merged.route_id,
        "export_context": merged.export_context.as_str(),
        "explicit_local_private_intent": merged.explicit_local_private_intent,
        "rule_revision": merged.decided_for.rule_revision,
        "blocked": merged.blocked,
        "summary": serde_json::to_value(merged.summary).unwrap_or(Value::Null),
        "members": members.iter().map(|member| json!({
            "member": member.member,
            "entries": member.entries,
            "summary": serde_json::to_value(member.summary).unwrap_or(Value::Null),
            "member_counts": serde_json::to_value(&member.member_counts).unwrap_or(Value::Null),
            "records": records(&member.records)
        })).collect::<Vec<_>>()
    })
}

/// What a render by handle hands its custody to record (round two of PR 695): its export
/// context, its wrapper-owned intent, its canonical HTML and hash and its gates. Its fields are
/// private to this module, so only the render by handle ([`render_placed`]) makes one, and the
/// routes' one held-completion entry (`rendered_report_routes::complete_held_render`) takes
/// nothing else.
pub(crate) struct HeldRender<'a> {
    export_context: Option<&'a str>,
    explicit_local_private_intent: bool,
    html: &'a str,
    sha256_hex: &'a str,
    export_blocked: bool,
    content_withheld: bool,
}

impl<'a> HeldRender<'a> {
    /// The render's parts, in the held completion's order.
    pub(crate) fn parts(&self) -> (Option<&'a str>, bool, &'a str, &'a str, bool, bool) {
        (self.export_context, self.explicit_local_private_intent, self.html, self.sha256_hex, self.export_blocked, self.content_withheld)
    }
}

/// The request a by-handle command names (DEL-08-01 REQ-022): the report
/// source number it was prepared for (`source`, `{incarnation, sequence}`) and
/// the ordinal its source owner allocated (`request`), as the render command
/// takes them.
fn request_args(args: &mut Args) -> Result<RenderRequest, CommandError> {
    let source: SourceMark = args.decode("source")?;
    let ordinal: u64 = args.decode("request")?;
    Ok(RenderRequest { source, ordinal })
}

fn route_refusal(error: crate::rendered_report_routes::RouteError) -> CommandError {
    CommandError::Command(format!("{}: {}", error.code, error.message))
}

/// The member counts by handle: the binding, the placement and the control,
/// without a render. Its reply is [`counts_reply`]'s. It records nothing, so it
/// takes no render ticket: its request must be current at entry and again
/// before it answers (its source the registered one, no later request entered),
/// so a count whose source changed meanwhile is refused, not answered.
pub(crate) fn report_member_counts_by_handle_in(args: &mut Args, registry: &SolveJobRegistry, lease: &mut Lease, custody: &RenderCustody) -> Result<Value, CommandError> {
    let request = request_args(args)?;
    custody.check_request_current(request).map_err(route_refusal)?;
    let mut placed = place_args(args, registry, lease)?;
    check_skeleton_control(&placed).map_err(CommandError::Command)?;
    let (merged, members) = control_placed(&mut placed.input, &placed.request).map_err(CommandError::Command)?;
    custody.check_request_current(request).map_err(route_refusal)?;
    Ok(counts_reply(&merged, &members))
}

/// The render by handle: its entry takes a render ticket on `custody` for the
/// source and request it names, as the render command's entry does
/// (`rendered_report_routes::begin_render_in`, which retires the render
/// before it); then [`place_args`], and [`render_placed`], whose completion is
/// recorded only while that ticket and source are current. A registered source
/// change retires the render, its Save and its Print. The reply carries no
/// HTML and no print view.
pub(crate) fn render_calculation_report_by_handle_in(args: &mut Args, registry: &SolveJobRegistry, lease: &mut Lease, custody: &RenderCustody) -> Result<Value, CommandError> {
    let ticket = crate::rendered_report_routes::begin_render_in(custody, request_args(args)?).map_err(CommandError::Command)?;
    let placed = place_args(args, registry, lease)?;
    render_placed(placed, custody, registry.pool(), ticket).map_err(CommandError::Command)
}

/// The render of a placed input (the part of the render by handle after its
/// binding): its own refusal of a user-released input and of a context that is
/// not its request's, the control, the renderer, the record, the reply. Private
/// to this module, called only by [`render_calculation_report_by_handle_in`]
/// (`report_render_exact_tests`' graph closes it), and checking for itself
/// what the reach scan admits it on (round one of PR 695, finding B3).
fn render_placed(mut placed: Placed, custody: &RenderCustody, pool: &Arc<crate::memory_pool::MemoryPool>, ticket: RenderTicket) -> Result<Value, String> {
    // A user-released document leaves only through route 010, whatever reached this function.
    crate::refuse_user_release_render(&placed.input)?;
    let context = placed.input.pointer("/report_context/export_context").and_then(Value::as_str).map(str::to_string);
    if context.as_deref() != Some(placed.request.export_context.as_str()) {
        return Err(format!("{BY_HANDLE_CONTROL_MISMATCH}: the input's recorded export context is not the one its control was made under."));
    }
    check_skeleton_control(&placed)?;
    let (merged, members) = control_placed(&mut placed.input, &placed.request)?;
    check_admitted(&merged)?;
    let Placed { input, request, skeleton, control: _ } = placed;
    drop(skeleton);
    let holds = holds(&input);
    let renderable = open_pipe_stress_report_renderer::decode_renderable_report_input(input)?;
    let mut outcome = open_pipe_stress_report_renderer::render_calculation_report(&renderable);
    drop(renderable);
    let intent = request.explicit_local_private_intent;
    let held = HeldRender {
        export_context: context.as_deref(),
        explicit_local_private_intent: intent,
        html: &outcome.html,
        sha256_hex: &outcome.sha256_hex,
        export_blocked: outcome.export_blocked,
        content_withheld: outcome.content_withheld,
    };
    crate::rendered_report_routes::complete_held_render(custody, pool, ticket, &held)?;
    let context = context.as_deref().unwrap_or("");
    let open = !outcome.export_blocked && !outcome.content_withheld;
    use crate::rendered_report_routes::{held_route_decision, HeldRoute};
    let save_open = open && held_route_decision(HeldRoute::Save, context, intent, outcome.html.as_bytes());
    // The print view, decided as the held Print entry decides it
    // (`rendered_report_print::print_held_document_in`): its HTML's control and its print view's.
    let (print_byte_count, print_sha256_hex, print_open) = {
        let derived_print_html = if outcome.content_withheld {
            String::new()
        } else {
            open_pipe_stress_report_renderer::derived_print_view(&outcome.html, &outcome.sha256_hex)
        };
        let print_open = open
            && held_route_decision(HeldRoute::Print, context, intent, outcome.html.as_bytes())
            && held_route_decision(HeldRoute::Print, context, intent, derived_print_html.as_bytes());
        (derived_print_html.len(), crate::rendered_report_routes::sha256_hex(derived_print_html.as_bytes()), print_open)
    };
    // The reply holds no document: the HTML is taken out of the outcome before it is
    // serialized (Agent 0's ruling 4), so no copy of it is made for the reply.
    let byte_count = outcome.html.len();
    drop(std::mem::take(&mut outcome.html));
    let mut reply = serde_json::to_value(&outcome).map_err(|error| error.to_string())?;
    if let Some(object) = reply.as_object_mut() {
        object.remove("html");
        object.insert("byte_count".into(), json!(byte_count));
        object.insert("print_byte_count".into(), json!(print_byte_count));
        object.insert("print_sha256_hex".into(), json!(print_sha256_hex));
        object.insert("holds".into(), holds);
        object.insert("routes".into(), json!({"save": save_open, "print": print_open, "view": open}));
        object.insert("member_control".into(), counts_reply(&merged, &members));
    }
    Ok(reply)
}

/// What the panel says the report holds, read from the placed input's
/// members (their lengths and the unit display summary the facts gave), never
/// from a row.
fn holds(input: &Value) -> Value {
    let length = |pointer: &str| input.pointer(pointer).and_then(Value::as_array).map_or(0, Vec::len);
    json!({
        "result_rows": length("/result_rows"),
        "result_export_refs": length("/calculation_report/result_export_refs"),
        "diagnostics": length("/report_sections/diagnostics"),
        "unit_display_summary": input.pointer("/calculation_report/model_input_summary/unit_display_summary").cloned().unwrap_or(Value::Null),
        "export_context": input.pointer("/report_context/export_context").cloned().unwrap_or(Value::Null)
    })
}

/// The facts by handle (`report_members::report_facts`): the custody of the
/// handle's held result, the intake text bound to the job's intake digest, the
/// run record built here from the held result and the session's input
/// manifest, rule-check aggregate and rule-pack exclusions
/// (`analysis_run_v03_build`), then the facts. The reply is the facts.
pub(crate) fn report_facts_by_handle_in(args: &mut Args, registry: &SolveJobRegistry, lease: &mut Lease) -> Result<Value, CommandError> {
    let handle: String = args.decode("jobId")?;
    let intake: String = args.decode("exactIntakeText")?;
    let input_manifest = args.value("inputManifest")?;
    let aggregate = args.value("ruleCheckAggregate")?;
    let exclusions = args.value("rulePackExclusions")?;
    report_facts_by_handle(&handle, &intake, input_manifest, aggregate, exclusions, registry, lease)
}

/// [`report_facts_by_handle_in`] on decoded arguments.
pub(crate) fn report_facts_by_handle(
    handle: &str,
    intake: &str,
    input_manifest: Value,
    aggregate: Value,
    exclusions: Value,
    registry: &SolveJobRegistry,
    lease: &mut Lease,
) -> Result<Value, CommandError> {
    let digests = binding::check_custody(&json!({"native_job_id": handle}), &|job| registry.custody_binding(job)).map_err(refused)?;
    let held = registry
        .held_result(handle)
        .map_err(|_| CommandError::Command(format!("{BY_HANDLE_RESULT_NOT_HELD}: the result is not held natively by this app; a report by handle is made only from a held result.")))?;
    check_text_sizes(intake, "").map_err(CommandError::Command)?;
    if crate::solve_jobs::sha256_in_place(intake.as_bytes()) != digests.intake_sha256 {
        return Err(refused(binding::not_delivered("model")));
    }
    // The run record, built from the held result (its own parse, under its own leases).
    let builder_args = serde_json::to_vec(&json!({"jobId": handle, "inputManifest": input_manifest, "ruleCheckAggregate": aggregate, "rulePackExclusions": exclusions}))
        .map_err(|error| CommandError::Command(error.to_string()))?;
    let copy = registry.acquire_interactive_ingress_capped(crate::ingress::allocation_envelope(builder_args.len() as u64).unwrap_or(u64::MAX)).map_err(CommandError::Ingress)?;
    let (record_bytes, record_lease) = crate::analysis_run_v03_build::run_record_bytes_within(registry.clone(), builder_args, copy, u64::MAX)
        .map_err(|error| CommandError::Command(format!("{error:?}")))?;
    // The record's parse is priced and the command's lease grown by it before the parse; the
    // lease is held until the command ends, so it covers the tree while it lives.
    let record_text = std::str::from_utf8(&record_bytes).map_err(|error| CommandError::Command(error.to_string()))?;
    let record_parse = text_parse_bytes(record_text, ArgsDecoding::Moved)
        .map_err(|invalid| CommandError::Command(format!("the run record is not JSON ({} at byte {})", invalid.reason, invalid.offset)))?;
    let growth = super::exact_render_growth_bytes(held.text(), intake, "{}").map_err(CommandError::Command)?.saturating_add(record_parse);
    lease.grow_to(lease.bytes().saturating_add(growth)).map_err(|refusal| CommandError::Ingress(registry.refuse(refusal)))?;
    let run_record: Value = serde_json::from_str(record_text).map_err(|error| CommandError::Command(error.to_string()))?;
    drop((record_bytes, record_lease));
    let source: Value = serde_json::from_str(held.text()).map_err(|_| refused(binding::not_delivered("result")))?;
    drop(held);
    let model: Value = serde_json::from_str(intake).map_err(|_| refused(binding::not_delivered("model")))?;
    let received: String = digests.result_sha256.iter().map(|byte| format!("{byte:02x}")).collect();
    let manifest = input_manifest.get("manifest").unwrap_or(&Value::Null);
    let facts = open_pipe_stress_report_package::report_members::report_facts(&open_pipe_stress_report_package::report_members::FactsInputs {
        model: &model,
        source: &source,
        run_record: &run_record,
        input_manifest: manifest,
        custody: open_pipe_stress_report_package::report_members::Custody {
            native_job_id: handle,
            received_bytes_sha256: &received,
            solver_mode: digests.solver_mode.as_str(),
        },
    })
    .map_err(CommandError::Command)?;
    Ok(facts)
}

#[cfg(test)]
mod tests;

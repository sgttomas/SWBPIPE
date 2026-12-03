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
//! decided natively on the held document ([`crate::rendered_report_routes::RenderCustody::admit_held`]).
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

use super::{check_bound_render, check_exact_render_context, check_object_form, rederive, rederive_pf_timoshenko, refused, Rederive, PF_TIMOSHENKO_SECTION};
use crate::command_ingress::{text_parse_bytes, Args, ArgsDecoding, CommandError};
use crate::exact_source_binding::{self as binding, sections_mismatch};
use crate::memory_pool::Lease;
use crate::report_render_exact;
use crate::report_package_save::{MAX_INPUT_MANIFEST_TEXT_BYTES, MAX_MODEL_TEXT_BYTES, TOO_LARGE};
use crate::solve_jobs::{CustodyDigests, HeldResult, SolveJobRegistry};
use open_pipe_stress_export_control::{control_fixed_member, control_route, merge_members, Action, Content, ControlledExport, ExportContext, Records, RouteRequest};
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

/// At most this many concrete findings are named in a withheld render's
/// refusal; the count is exact.
const NAMED_FINDINGS: usize = 20;

/// The skeleton's control as the web view computed it (`controlReportRendererInput`
/// on the skeleton): its route, context and intent, whether it blocks, and its
/// summary's counts.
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

/// The checks before any custody query, on the skeleton alone, in the order of
/// the module docs; returns the section name and its re-derivation.
fn check_skeleton(input: &Value) -> Result<(&'static str, Rederive), String> {
    check_object_form(input)?;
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

/// The bound input of a render by handle, its members placed and checked.
pub(crate) struct Placed {
    pub(crate) input: Value,
    /// The skeleton as the web view sent it, whose control is compared.
    pub(crate) skeleton: Value,
    pub(crate) request: RouteRequest<'static>,
    pub(crate) control: SkeletonControl,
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
pub(crate) fn place(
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
    let admission = input[section]["admission"].clone();
    check_bound_render(&input, &admission, &digests, &bound, intake.len() as u64, manifest, registry, lease, rederive_section)?;
    drop(bound);
    Ok(Placed { input, skeleton, request, control })
}

/// The skeleton's control here, compared with the web view's: any difference
/// in its block or its counts refuses.
fn check_skeleton_control(placed: &Placed) -> Result<(), String> {
    let here = control_route(Content::Value(&placed.skeleton), &placed.request, Records::Blocking(0), false).map_err(|error| format!("{BY_HANDLE_CONTROL_MISMATCH}: {error}"))?;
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
pub(crate) fn control_placed(input: &mut Value, request: &RouteRequest<'_>) -> Result<(ControlledExport, Vec<open_pipe_stress_export_control::MemberControl>), String> {
    let taken: Vec<Value> = SEGMENTS.iter().map(|path| std::mem::replace(member_mut(input, path), Value::Array(Vec::new()))).collect();
    let decided = (|| {
        let records = Records::Counted(&MEMBERS);
        let bare = control_route(Content::Value(input), request, records, false).map_err(|error| error.to_string())?;
        let mut members = Vec::with_capacity(SEGMENTS.len());
        for (path, entries) in SEGMENTS.iter().zip(&taken) {
            let entries = entries.as_array().map(Vec::as_slice).unwrap_or(&[]);
            members.push(control_fixed_member(input, path, entries, 0, request, records).map_err(|error| error.to_string())?);
        }
        let merged = merge_members(bare, members.clone()).map_err(|error| error.to_string())?;
        Ok((merged, members))
    })();
    for (path, entries) in SEGMENTS.iter().zip(taken) {
        *member_mut(input, path) = entries;
    }
    decided.map_err(|detail: String| format!("{BY_HANDLE_WITHHELD}: the placed input could not be controlled ({detail})."))
}

/// The member at `path`, which [`place`] has written as a list.
fn member_mut<'v>(input: &'v mut Value, path: &[&str]) -> &'v mut Value {
    path.iter().fold(input, |node, key| &mut node[*key])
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

/// The member counts by handle: the binding, the placement and the control,
/// without a render. Its reply is [`counts_reply`]'s.
pub(crate) fn report_member_counts_by_handle_in(args: &mut Args, registry: &SolveJobRegistry, lease: &mut Lease) -> Result<Value, CommandError> {
    let mut placed = place_args(args, registry, lease)?;
    check_skeleton_control(&placed).map_err(CommandError::Command)?;
    let (merged, members) = control_placed(&mut placed.input, &placed.request).map_err(CommandError::Command)?;
    Ok(counts_reply(&merged, &members))
}

/// A render by handle's whole outcome, before its reply: the renderer's
/// outcome, the derived print view, and what is returned.
pub(crate) struct Rendered {
    pub(crate) outcome: open_pipe_stress_report_renderer::RenderOutcome,
    pub(crate) derived_print_html: String,
    pub(crate) reply: Value,
}

/// The render by handle: [`place_args`], the skeleton's control compared, the
/// placed input controlled and admitted unchanged, then the render, recorded
/// with the wrapper's context and intent (`record_held_render`). The reply
/// carries no HTML and no print view.
pub(crate) fn render_calculation_report_by_handle_in(args: &mut Args, registry: &SolveJobRegistry, lease: &mut Lease) -> Result<Value, CommandError> {
    let placed = place_args(args, registry, lease)?;
    render_placed(placed).map(|rendered| rendered.reply).map_err(CommandError::Command)
}

/// The render of a placed input (the part of the render by handle after its
/// binding): the control, the renderer, the record, the reply.
pub(crate) fn render_placed(mut placed: Placed) -> Result<Rendered, String> {
    check_skeleton_control(&placed)?;
    let (merged, members) = control_placed(&mut placed.input, &placed.request)?;
    check_admitted(&merged)?;
    let Placed { input, request, skeleton, control: _ } = placed;
    drop(skeleton);
    let holds = holds(&input);
    let export_context = input.pointer("/report_context/export_context").and_then(Value::as_str).map(str::to_string);
    let renderable = open_pipe_stress_report_renderer::decode_renderable_report_input(input)?;
    let outcome = open_pipe_stress_report_renderer::render_calculation_report(&renderable);
    drop(renderable);
    let intent = request.explicit_local_private_intent;
    crate::rendered_report_routes::record_held_render(export_context.as_deref(), intent, &outcome.html, &outcome.sha256_hex, outcome.export_blocked, outcome.content_withheld)?;
    let derived_print_html = if outcome.content_withheld {
        String::new()
    } else {
        open_pipe_stress_report_renderer::derived_print_view(&outcome.html, &outcome.sha256_hex)
    };
    let context = export_context.as_deref().unwrap_or("");
    let open = !outcome.export_blocked && !outcome.content_withheld;
    use crate::rendered_report_routes::{held_route_decision, HeldRoute};
    let save_open = open && held_route_decision(HeldRoute::Save, context, intent, outcome.html.as_bytes());
    // The print of a local-private render: its HTML's control and its print view's, as the
    // panel checks both before either sink (`localPrivateSinks`).
    let print_open = open
        && held_route_decision(HeldRoute::Print, context, intent, outcome.html.as_bytes())
        && held_route_decision(HeldRoute::Print, context, intent, derived_print_html.as_bytes());
    let mut reply = serde_json::to_value(&outcome).map_err(|error| error.to_string())?;
    if let Some(object) = reply.as_object_mut() {
        object.remove("html");
        object.insert("byte_count".into(), json!(outcome.html.len()));
        object.insert("print_byte_count".into(), json!(derived_print_html.len()));
        object.insert("print_sha256_hex".into(), json!(crate::rendered_report_routes::sha256_hex(derived_print_html.as_bytes())));
        object.insert("holds".into(), holds);
        object.insert("routes".into(), json!({"save": save_open, "print": print_open, "view": open}));
        object.insert("member_control".into(), counts_reply(&merged, &members));
    }
    Ok(Rendered { outcome, derived_print_html, reply })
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
    let run_record: Value = serde_json::from_slice(&record_bytes).map_err(|error| CommandError::Command(error.to_string()))?;
    drop((record_bytes, record_lease));
    let growth = super::exact_render_growth_bytes(held.text(), intake, "{}").map_err(CommandError::Command)?;
    lease.grow_to(lease.bytes().saturating_add(growth)).map_err(|refusal| CommandError::Ingress(registry.refuse(refusal)))?;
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
